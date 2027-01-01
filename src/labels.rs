//! The table of slide labels (Options › Slide Labels, EW8-OBS-056, EW8-OBS-120):
//! the names a label can have, their colors, and the letter that with an optional
//! number and Enter jumps Live to such a slide (EW8-OBS-052). The names also begin
//! a part in songs from an EasyWorship library.
use crate::slides::Slide;

/// Most rows of the table, and the longest name in bytes.
pub const MAX_LABELS: usize = 64;
pub const MAX_NAME: usize = 64;

/// Slides without a label, with one the table does not have, and of Bible verses.
/// These rows are always there, at the end.
pub const EMPTY: &str = "<EMPTY>";
pub const OTHER: &str = "<OTHER>";
pub const SCRIPTURE: &str = "<SCRIPTURE>";
const SPECIAL: [&str; 3] = [EMPTY, OTHER, SCRIPTURE];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub name: String,
    /// Behind the label and of its text; `None` is the program's own choice.
    pub colors: [Option<[u8; 3]>; 2],
    /// A lower-case letter from a to z; several rows may have the same.
    pub key: Option<char>,
}

impl Label {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            colors: [None; 2],
            key: None,
        }
    }

    pub fn is_special(&self) -> bool {
        SPECIAL.contains(&self.name.as_str())
    }

    /// `c,651365,-,BRIDGE`, as the settings file has it.
    pub fn render(&self) -> String {
        let key = self.key.unwrap_or('-');
        let [fill, ink] = self.colors.map(|color| match color {
            Some([r, g, b]) => format!("{r:02x}{g:02x}{b:02x}"),
            None => "-".into(),
        });
        format!("{key},{fill},{ink},{}", self.name)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.splitn(4, ',');
        let key = match parts.next()? {
            "-" => None,
            key => Some(key.parse().ok().filter(char::is_ascii_lowercase)?),
        };
        let mut color = || match parts.next()? {
            "-" => Some(None),
            digits if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) => {
                let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
                Some(Some([r, g, b]))
            }
            _ => None,
        };
        let colors = [color()?, color()?];
        let name = parts.next()?.to_owned();
        let label = Self { name, colors, key };
        (label.is_special() || name_ok(&label.name)).then_some(label)
    }
}

/// Whether a row can have this name: one line with a letter or digit, and not like
/// the names of the special rows.
pub fn name_ok(name: &str) -> bool {
    name.len() <= MAX_NAME
        && name.trim() == name
        && !name.starts_with('<')
        && !name.contains(char::is_control)
        && name.contains(char::is_alphanumeric)
}

/// Spaces and hyphens do not tell names apart: "Pre-Chorus", "prechorus".
fn folded(name: &str) -> impl Iterator<Item = char> {
    let letters = name.chars().filter(|c| !is_gap(*c));
    letters.flat_map(lower)
}

/// In lower case, with one form for the letters that have two.
fn lower(c: char) -> impl Iterator<Item = char> {
    let letters = c.to_lowercase().filter(|c| *c != '\u{307}');
    letters.map(|c| if c == '\u{3c2}' { '\u{3c3}' } else { c })
}

fn is_gap(c: char) -> bool {
    c == '-' || c.is_whitespace()
}

/// Whether two rows would have the same labels.
pub fn same_name(a: &str, b: &str) -> bool {
    folded(a).eq(folded(b))
}

/// What follows `name` in `label`, when it begins with it.
fn after<'a>(label: &'a str, name: &str) -> Option<&'a str> {
    let mut wanted = folded(name).peekable();
    let mut rest = label.chars();
    while wanted.peek().is_some() {
        let letter = rest.next()?;
        if !is_gap(letter) && !lower(letter).all(|c| wanted.next() == Some(c)) {
            return None;
        }
    }
    let rest = rest.as_str();
    let digit = |c: char| c.is_ascii_digit();
    // "Part 21" does not begin with "Part 2".
    (!name.ends_with(digit) || !rest.starts_with(digit)).then_some(rest)
}

/// The number of "Verse 2", and 1 for one without; `None` when more follows.
fn number(rest: &str) -> Option<u32> {
    let digits = rest.trim();
    let all = digits.bytes().all(|b| b.is_ascii_digit());
    all.then(|| digits.parse().unwrap_or(1))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Labels(Vec<Label>);

impl Default for Labels {
    /// The names and keys of EasyWorship's table.
    fn default() -> Self {
        let rows = [
            ("BRIDGE", Some('b')),
            ("CHORUS", Some('c')),
            ("END", Some('e')),
            ("ENDING", Some('e')),
            ("INTERLUDE", None),
            ("INTRO", Some('i')),
            ("INTRODUCTION", Some('i')),
            ("MISC", Some('m')),
            ("PRE-CHORUS", Some('r')),
            ("SLIDE", None),
            ("TAG", Some('t')),
            ("VAMP", None),
            ("VERSE", Some('v')),
            (EMPTY, None),
            (OTHER, None),
            (SCRIPTURE, Some('s')),
        ];
        let rows = rows.map(|(name, key)| Label {
            key,
            ..Label::named(name)
        });
        Self(rows.into())
    }
}

impl Labels {
    /// In the order of EasyWorship: by name, then the special rows, which are added
    /// when they are missing. Of two rows with one name the first stays.
    pub fn new(rows: impl IntoIterator<Item = Label>) -> Self {
        let mut names: Vec<Label> = Vec::new();
        let mut special = SPECIAL.map(|_| None);
        for row in rows {
            if let Some(at) = SPECIAL.iter().position(|name| *name == row.name) {
                special[at].get_or_insert(row);
            } else if names.len() < MAX_LABELS - SPECIAL.len()
                && name_ok(&row.name)
                && !names.iter().any(|known| same_name(&known.name, &row.name))
            {
                names.push(row);
            }
        }
        names.sort_by_cached_key(|row| row.name.to_lowercase());
        for (name, row) in SPECIAL.iter().zip(special) {
            names.push(row.unwrap_or_else(|| Label::named(name)));
        }
        Self(names)
    }

    pub fn rows(&self) -> &[Label] {
        &self.0
    }

    pub fn special(&self, name: &str) -> &Label {
        let row = self.0.iter().find(|row| row.name == name);
        row.expect("the special rows are always there")
    }

    /// The longest name that `label` begins with, and what follows it.
    fn longest<T>(&self, label: &str, rest: impl Fn(&str) -> Option<T>) -> Option<(&Label, T)> {
        let names = self.0.iter().filter(|row| !row.is_special());
        let found = names.filter_map(|row| Some((row, rest(after(label.trim(), &row.name)?)?)));
        found.max_by_key(|(row, _)| folded(&row.name).count())
    }

    /// Splits a slide label such as "Verse 2" into its row and number; a label
    /// without a number counts as number 1.
    pub fn parse(&self, label: &str) -> Option<(&Label, u32)> {
        self.longest(label, number)
    }

    /// The row whose colors a label has. "Chorus (soft)" is a chorus too.
    pub fn row(&self, label: &str) -> &Label {
        if label.trim().is_empty() {
            return self.special(EMPTY);
        }
        let ends = |rest: &str| (!rest.starts_with(char::is_alphabetic)).then_some(());
        match self.longest(label, ends) {
            Some((row, ())) => row,
            None => self.special(OTHER),
        }
    }

    /// The first slide of a song whose row has `key` and, when given, `number`.
    pub fn find(&self, slides: &[Slide], key: char, number: Option<u32>) -> Option<usize> {
        slides.iter().position(|slide| {
            // "Verse 2a" has the colors of a verse, but it is not verse 1.
            let other = || Some((self.row(&slide.label), 1)).filter(|(row, _)| row.is_special());
            let found = self.parse(&slide.label).or_else(other);
            found.is_some_and(|(row, own)| {
                row.key == Some(key) && number.is_none_or(|wanted| wanted == own)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(names: &[&str]) -> Labels {
        Labels::new(names.iter().map(|name| Label::named(name)))
    }

    #[test]
    fn labels_parse_into_a_row_and_a_number() {
        let labels = Labels::default();
        let parsed = |label| labels.parse(label).map(|(row, n)| (row.name.as_str(), n));
        assert_eq!(parsed("Verse 2"), Some(("VERSE", 2)));
        assert_eq!(parsed(" verse12 "), Some(("VERSE", 12)));
        assert_eq!(parsed("Chorus"), Some(("CHORUS", 1)));
        for label in ["Pre-Chorus 3", "prechorus 3", "Pre chorus3"] {
            assert_eq!(parsed(label), Some(("PRE-CHORUS", 3)), "{label}");
        }
        // END is a name too, and so is INTRO.
        assert_eq!(parsed("Ending"), Some(("ENDING", 1)));
        assert_eq!(parsed("Introduction 2"), Some(("INTRODUCTION", 2)));
        assert_eq!(parsed("Interlude"), Some(("INTERLUDE", 1)));
        for label in ["", "7", "Verse a", "Verses", "Reff", "<OTHER>"] {
            assert_eq!(parsed(label), None, "{label}");
        }
    }

    #[test]
    fn a_name_may_end_in_a_number_and_the_longest_is_meant() {
        let labels = with(&["Part", "Part 2", "A"]);
        let parsed = |label| labels.parse(label).map(|(row, n)| (row.name.as_str(), n));
        assert_eq!(parsed("Part 3"), Some(("Part", 3)));
        assert_eq!(parsed("part 2"), Some(("Part 2", 1)));
        assert_eq!(labels.row("Amen").name, OTHER, "not the row A");
        assert_eq!(labels.row("A!").name, "A");
    }

    #[test]
    fn every_label_has_a_row_for_its_colors() {
        let labels = Labels::default();
        for (label, row) in [
            ("Chorus (soft)", "CHORUS"),
            ("Verse 2a", "VERSE"),
            ("", EMPTY),
            ("  ", EMPTY),
            ("Reff", OTHER),
            ("Chorusline", OTHER),
        ] {
            assert_eq!(labels.row(label).name, row, "{label:?}");
        }
    }

    #[test]
    fn a_table_is_sorted_has_each_name_once_and_ends_with_the_special_rows() {
        let mut first = Label::named("reff");
        first.key = Some('f');
        let mut other = Label::named(OTHER);
        other.colors[0] = Some([1, 2, 3]);
        let rows = ["Verse", "RE-FF", "", "-", "<x>", " a", "Bait"].map(Label::named);
        let rows = [other.clone(), first.clone()].into_iter().chain(rows);
        let labels = Labels::new(rows);
        let names: Vec<_> = labels.rows().iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Bait", "reff", "Verse", EMPTY, OTHER, SCRIPTURE]);
        assert_eq!((&labels.rows()[1], labels.special(OTHER)), (&first, &other));
        let many: Vec<_> = (0..100).map(|n| Label::named(&format!("row{n}"))).collect();
        assert_eq!(Labels::new(many).rows().len(), MAX_LABELS);
        assert_eq!(
            Labels::new(Labels::default().rows().to_vec()),
            Labels::default()
        );
    }

    #[test]
    fn a_row_round_trips_and_a_damaged_one_is_none() {
        let row = Label {
            name: "Reff, 2nd".into(),
            colors: [Some([0, 10, 255]), None],
            key: Some('f'),
        };
        assert_eq!(row.render(), "f,000aff,-,Reff, 2nd");
        assert_eq!(Label::parse(&row.render()), Some(row));
        for bad in [
            "",
            "-,-,-",
            "-,-,-,",
            "F,-,-,Reff",
            "ff,-,-,Reff",
            "1,-,-,Reff",
            "-,00ff,-,Reff",
            "-,+0000f,-,Reff",
            "-,-,-,<REFF>",
        ] {
            assert_eq!(Label::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn find_picks_the_first_slide_of_a_row_with_the_key() {
        let slide = |label: &str| Slide {
            elements: Default::default(),
            verse: None,
            label: label.into(),
            text: String::new(),
            format: Default::default(),
            background: None,
        };
        let slides = [
            "Verse 1", "Chorus", "", "Verse 2", "Chorus", "Ending", "End", "Reff 2",
        ]
        .map(slide);
        let mut labels = Labels::default();
        for (key, number, at) in [
            ('v', Some(1), Some(0)),
            ('v', Some(2), Some(3)),
            ('v', None, Some(0)),
            ('c', None, Some(1)),
            ('v', Some(3), None),
            ('b', None, None),
            // Two rows have it.
            ('e', None, Some(5)),
            ('x', None, None),
        ] {
            assert_eq!(labels.find(&slides, key, number), at, "{key} {number:?}");
        }
        for (row, key) in labels.0.iter_mut().rev().skip(1).zip(['o', 'u']) {
            row.key = Some(key);
        }
        assert_eq!(labels.find(&slides, 'o', None), Some(7));
        assert_eq!(labels.find(&slides, 'u', None), Some(2));
    }

    #[test]
    fn only_a_number_after_the_name_is_jumped_to() {
        let slide = |label: &str| Slide {
            elements: Default::default(),
            verse: None,
            label: label.into(),
            text: String::new(),
            format: Default::default(),
            background: None,
        };
        let labels = Labels::default();
        let slides = ["Verse 2a", "Chorus 2 (soft)", "Verse 1", "Chorus 1"].map(slide);
        assert_eq!(labels.find(&slides, 'v', Some(1)), Some(2));
        assert_eq!(labels.find(&slides[..2], 'v', None), None);
        assert_eq!(labels.find(&slides, 'c', Some(1)), Some(3));
    }

    #[test]
    fn a_name_that_ends_in_a_number_is_not_the_begin_of_another() {
        let labels = with(&["Verse", "Verse 1"]);
        let parsed = |label| labels.parse(label).map(|(row, n)| (row.name.as_str(), n));
        assert_eq!(parsed("Verse 1"), Some(("Verse 1", 1)));
        assert_eq!(parsed("Verse 10"), Some(("Verse", 10)));
        assert_eq!(labels.row("Verse 12").name, "Verse");
    }

    #[test]
    fn letters_with_two_small_forms_are_one() {
        let labels = with(&["ΟΙΚΟΣ", "GİRİŞ"]);
        for (label, row) in [("οικος 2", "ΟΙΚΟΣ"), ("giriş 2", "GİRİŞ")] {
            assert_eq!(
                labels.parse(label).map(|(row, n)| (&*row.name, n)),
                Some((row, 2))
            );
        }
        assert!(same_name("ΟΙΚΟΣ", "οικος"));
    }
}
