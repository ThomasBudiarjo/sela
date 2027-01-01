//! Capitals of Options › Main Output › Format (M1-16a, EW8-OBS-119). They change
//! what is shown, never the song or the translation.
use std::sync::LazyLock;
use unicode_segmentation::UnicodeSegmentation;

/// The two check boxes of EasyWorship as one choice: with both, all letters are
/// capitals.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Capitals {
    AsWritten,
    /// "Capitalize first word of each line": its first letter.
    Lines,
    /// "Capitalize all words": every letter.
    Words,
}

impl Capitals {
    pub const ALL: [Self; 3] = [Self::AsWritten, Self::Lines, Self::Words];
}

/// Longest list of words, as text.
pub const MAX_LIST: usize = 1000;

/// "Automatically capitalize first character of these words".
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Listed {
    pub on: bool,
    pub words: Vec<String>,
}

impl Default for Listed {
    /// The words in the picture of EasyWorship's manual, where its list goes on.
    /// On in EasyWorship; off here, so that no song changes by itself.
    fn default() -> Self {
        Self {
            on: false,
            words: Self::parse("CHRIST, FATHER, GOD, HE, HIS, HIM"),
        }
    }
}

impl Listed {
    /// The words of a text, each once, whatever is between them.
    pub fn parse(text: &str) -> Vec<String> {
        let mut words: Vec<String> = Vec::new();
        let mut length = 0;
        // A mark without a letter would take the space before it into its word.
        let pieces = text.split(|c: char| c == ',' || c.is_whitespace());
        for word in pieces.flat_map(str::unicode_words) {
            length += word.len() + 1;
            if length > MAX_LIST + 1 {
                break;
            }
            if !words
                .iter()
                .any(|w| w.to_lowercase() == word.to_lowercase())
            {
                words.push(word.to_owned());
            }
        }
        words
    }

    /// What `parse` reads, without commas when it is too long with them.
    pub fn text(&self) -> String {
        let text = self.words.join(", ");
        match text.len() <= MAX_LIST {
            true => text,
            false => self.words.join(" "),
        }
    }

    /// In lower case, and none while it is off.
    pub fn wanted(&self) -> Vec<String> {
        let words = self.words.iter().filter(|_| self.on);
        words.map(|word| word.to_lowercase()).collect()
    }
}

/// `text` as it is shown. `listed` are words in lower case that begin with a
/// capital; "God's" is the word "God" too.
pub fn write(text: &str, capitals: Option<Capitals>, listed: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    if capitals == Some(Capitals::Words) {
        for c in text.chars() {
            match c.to_uppercase().all(drawn) {
                true => out.extend(c.to_uppercase()),
                false => out.push(c),
            }
        }
        return out;
    }
    let is_listed = |word: &str| {
        let word = word.to_lowercase();
        listed.contains(&word)
    };
    let capital = |out: &mut String, word: &str| {
        let mut rest = word.chars();
        if let Some(letter) = rest.next() {
            let mut capital = letter.to_uppercase();
            let one = capital.next().filter(|c| capital.len() == 0 && drawn(*c));
            out.push(one.unwrap_or(letter));
            out.push_str(rest.as_str());
        }
    };
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            out.push('\n');
        }
        let mut first = capitals == Some(Capitals::Lines);
        for piece in line.split_word_bounds() {
            if !piece.contains(char::is_alphanumeric) {
                out.push_str(piece);
                continue;
            }
            let begins = std::mem::take(&mut first);
            let whole = !listed.is_empty() && is_listed(piece);
            // "God's" has the word "God", and "l'\u{e9}ternel" the word after the mark.
            for (at, part) in piece.split_inclusive(['\'', '\u{2019}']).enumerate() {
                let word = part.trim_end_matches(['\'', '\u{2019}']);
                let own = at == 0 && (begins || whole) || !listed.is_empty() && is_listed(word);
                match own {
                    true => capital(&mut out, part),
                    false => out.push_str(part),
                }
            }
        }
    }
    out
}

/// Whether the bundled font has it. Some scripts, such as Georgian, have capitals
/// that hardly any font has: with one, the slide would not be shown at all.
fn drawn(c: char) -> bool {
    static FACE: LazyLock<Option<ttf_parser::Face<'static>>> =
        LazyLock::new(|| ttf_parser::Face::parse(crate::fonts::BUNDLED, 0).ok());
    c.is_ascii()
        || FACE
            .as_ref()
            .is_some_and(|face| crate::stage::draws(face, c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_letters_or_the_first_of_each_line() {
        let text =
            "\u{201c}the lord\nit's 10,000 reasons\n10,000 reasons\n\n \u{e9}ternel stra\u{df}e";
        let of = |how| write(text, how, &[]);
        assert_eq!(of(None), text);
        assert_eq!(of(Some(Capitals::AsWritten)), text);
        assert_eq!(
            of(Some(Capitals::Lines)),
            "\u{201c}The lord\nIt's 10,000 reasons\n10,000 reasons\n\n \u{c9}ternel stra\u{df}e"
        );
        assert_eq!(
            of(Some(Capitals::Words)),
            "\u{201c}THE LORD\nIT'S 10,000 REASONS\n10,000 REASONS\n\n \u{c9}TERNEL STRASSE"
        );
    }

    #[test]
    fn listed_words_begin_with_a_capital_wherever_they_are_whole() {
        let listed = Listed {
            on: true,
            words: Listed::parse("TUHAN, he,mu; God  he"),
        };
        assert_eq!(listed.text(), "TUHAN, he, mu, God");
        let mark = Listed::parse("a  \u{2003}\u{d40}");
        assert_eq!(mark, ["a", "\u{d40}"]);
        let of = |how| {
            let text = "the god's love, he's tuhan\nkasih-mu, (HE) godly mule hE";
            write(text, how, &listed.wanted())
        };
        assert_eq!(
            of(None),
            "the God's love, He's Tuhan\nkasih-Mu, (HE) godly mule HE"
        );
        assert_eq!(
            of(Some(Capitals::Lines)),
            "The God's love, He's Tuhan\nKasih-Mu, (HE) godly mule HE"
        );
        let off = Listed {
            on: false,
            ..listed
        };
        assert!(off.wanted().is_empty());
    }

    #[test]
    fn a_listed_word_may_stand_after_an_apostrophe() {
        let listed = ["\u{e9}ternel", "qur'an", "he"].map(String::from);
        assert_eq!(
            write(
                "l'\u{e9}ternel, d\u{2019}\u{e9}ternel, qur'an, he's",
                None,
                &listed
            ),
            "l'\u{c9}ternel, d\u{2019}\u{c9}ternel, Qur'an, He's"
        );
        let lines = Some(Capitals::Lines);
        assert_eq!(write("l'\u{e9}ternel", lines, &listed), "L'\u{c9}ternel");
    }

    #[test]
    fn a_capital_that_fonts_lack_is_not_used() {
        for text in [
            "\u{10d3}\u{10d8}\u{10d3}\u{10d4}\u{10d1}\u{10d0}",
            "\u{fb01}rst",
        ] {
            assert_eq!(write(text, Some(Capitals::Lines), &[]), text);
        }
        let georgian = "\u{10d3}\u{10d8}";
        assert_eq!(write(georgian, Some(Capitals::Words), &[]), georgian);
    }

    #[test]
    fn a_long_list_is_cut_after_a_whole_word() {
        let long: Vec<String> = (0..400).map(|n| format!("word{n}")).collect();
        let listed = Listed {
            on: true,
            words: Listed::parse(&long.join(" ")),
        };
        let text = listed.text();
        assert!(text.len() <= MAX_LIST && text.len() > MAX_LIST - 12);
        assert_eq!(Listed::parse(&text), listed.words);
        // All that the field takes is kept, however short the words are.
        let short: Vec<String> = (100..350).map(|n| n.to_string()).collect();
        let words = Listed::parse(&short.join(" "));
        assert_eq!(words, short);
        let listed = Listed { on: true, words };
        assert!(listed.text().len() <= MAX_LIST);
        assert_eq!(Listed::parse(&listed.text()), short);
    }
}
