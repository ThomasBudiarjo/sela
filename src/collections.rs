//! Song collections (M1-04): folders and collections as a tree, and the rules
//! that fill a collection by itself. Framework independent; `storage` keeps
//! them in the library and works out which songs each one holds.
//!
//! From EasyWorship's manual (help.easyworship.com, "Collections" and "Song,
//! Scripture, Presentation and Theme Collections"): folders hold folders and
//! collections but no songs, a folder shows the songs of every collection
//! under it, and a collection either holds the songs put into it or, with
//! Match on, the songs its rules find.
use crate::{import::batch::title_key, storage::Id};
use std::collections::HashSet;

/// Most folders and collections in one library.
pub const MAX_COLLECTIONS: usize = 512;
/// Longest name, in characters.
pub const MAX_NAME_CHARS: usize = 80;
/// Most rules of one collection.
pub const MAX_RULES: usize = 16;
/// Longest text of a rule, in bytes.
pub const MAX_RULE_BYTES: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Title,
    Author,
    Copyright,
    Administrator,
    Words,
    Any,
}

impl Field {
    /// The order of EasyWorship's list.
    pub const ALL: [Field; 6] = [
        Self::Title,
        Self::Author,
        Self::Copyright,
        Self::Administrator,
        Self::Words,
        Self::Any,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Contains,
    Is,
}

impl Test {
    pub const ALL: [Test; 2] = [Self::Contains, Self::Is];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub field: Field,
    pub test: Test,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matching {
    All,
    Any,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Songs {
        /// `None`: the songs put into it. Otherwise the songs `rules` find.
        matching: Option<Matching>,
        /// Kept while `matching` is off, so turning it on brings them back.
        rules: Vec<Rule>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Collection {
    pub id: Id,
    /// The folder it is in; `None` at the top.
    pub parent: Option<Id>,
    pub name: String,
    pub kind: Kind,
}

impl Collection {
    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }

    /// Songs can be put into it and taken out of it.
    pub fn is_picked(&self) -> bool {
        matches!(self.kind, Kind::Songs { matching: None, .. })
    }

    /// Within the limits, and one line each.
    pub fn is_valid(&self) -> bool {
        let line = |text: &str| !text.contains(char::is_control);
        let rules_ok = match &self.kind {
            Kind::Folder => true,
            Kind::Songs { rules, .. } => {
                rules.len() <= MAX_RULES
                    && rules
                        .iter()
                        .all(|rule| rule.text.len() <= MAX_RULE_BYTES && line(&rule.text))
            }
        };
        let name = self.name.trim();
        rules_ok && line(&self.name) && !name.is_empty() && name.chars().count() <= MAX_NAME_CHARS
    }
}

/// The text of one song that rules look at.
#[derive(Clone, Copy, Debug, Default)]
pub struct SongText<'a> {
    pub title: &'a str,
    pub author: &'a str,
    pub copyright: &'a str,
    pub administrator: &'a str,
    pub words: &'a str,
}

/// Rules made ready to test many songs. Case, punctuation and line breaks
/// make no difference, as when an import looks for duplicates.
pub struct Matcher {
    matching: Matching,
    rules: Vec<(Field, Test, String)>,
}

impl Matcher {
    /// `None` when no rule has a letter or digit to look for: such a
    /// collection is empty instead of holding the whole library.
    pub fn new(matching: Matching, rules: &[Rule]) -> Option<Self> {
        let rules: Vec<_> = rules
            .iter()
            .map(|rule| (rule.field, rule.test, title_key(&rule.text)))
            .filter(|(_, _, text)| !text.is_empty())
            .collect();
        (!rules.is_empty()).then_some(Self { matching, rules })
    }

    /// Whether `SongText::words` is looked at.
    pub fn reads_words(&self) -> bool {
        self.rules
            .iter()
            .any(|(field, ..)| matches!(field, Field::Words | Field::Any))
    }

    pub fn matches(&self, song: SongText<'_>) -> bool {
        // In `Field::ALL` order; each is folded once, when first needed.
        let raw = [
            song.title,
            song.author,
            song.copyright,
            song.administrator,
            song.words,
        ];
        let mut folded: [Option<String>; 5] = Default::default();
        let mut holds = |(field, test, wanted): &(Field, Test, String)| {
            let (from, to) = match field {
                Field::Any => (0, raw.len()),
                field => (*field as usize, *field as usize + 1),
            };
            (from..to).any(|at| {
                let text = folded[at].get_or_insert_with(|| title_key(raw[at]));
                match test {
                    Test::Contains => text.contains(wanted.as_str()),
                    Test::Is => text == wanted,
                }
            })
        };
        match self.matching {
            Matching::All => self.rules.iter().all(&mut holds),
            Matching::Any => self.rules.iter().any(&mut holds),
        }
    }
}

/// The rows of the tree: place in `list` and depth. Names sort without
/// regard to case, folders among collections; what is in a folder of `closed`
/// is left out.
pub fn rows(list: &[Collection], closed: &HashSet<Id>) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..list.len()).collect();
    order.sort_by_cached_key(|&index| (list[index].name.to_lowercase(), list[index].id.0));
    let children = |parent: Option<Id>, depth: usize| {
        order
            .iter()
            .rev()
            .filter(|&&index| list[index].parent == parent)
            .map(|&index| (index, depth))
            .collect::<Vec<_>>()
    };
    let mut rows = Vec::with_capacity(list.len());
    let mut open = children(None, 0);
    while let Some((index, depth)) = open.pop() {
        rows.push((index, depth));
        if !closed.contains(&list[index].id) {
            open.extend(children(Some(list[index].id), depth + 1));
        }
    }
    rows
}

/// `id` and everything under it. Ends also for folders that contain each
/// other, which only a damaged library has.
pub fn under(list: &[Collection], id: Id) -> HashSet<Id> {
    let mut found = HashSet::from([id]);
    let mut open = vec![id];
    while let Some(parent) = open.pop() {
        for child in list.iter().filter(|c| c.parent == Some(parent)) {
            if found.insert(child.id) {
                open.push(child.id);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(field: Field, test: Test, text: &str) -> Rule {
        Rule {
            field,
            test,
            text: text.into(),
        }
    }

    const SONG: SongText<'static> = SongText {
        title: "Morning Lantern",
        author: "Ada Writer",
        copyright: "© 2001 Harbor Music",
        administrator: "Northwind",
        words: "Shine on the water\nshine, until the dawn",
    };

    #[test]
    fn each_field_is_looked_at_alone_and_any_field_looks_at_all() {
        let finds = |field, text: &str| {
            Matcher::new(Matching::All, &[rule(field, Test::Contains, text)])
                .unwrap()
                .matches(SONG)
        };
        for (field, text) in [
            (Field::Title, "lantern"),
            (Field::Author, "ADA"),
            (Field::Copyright, "2001 harbor"),
            (Field::Administrator, "north"),
            // Across a line break and a comma.
            (Field::Words, "water shine until"),
        ] {
            assert!(finds(field, text), "{field:?}");
            assert!(finds(Field::Any, text), "{field:?} through Any Field");
            for other in Field::ALL {
                assert_eq!(
                    finds(other, text),
                    other == field || other == Field::Any,
                    "{text:?} in {other:?}"
                );
            }
        }
        // Two fields never join into one hit.
        assert!(!finds(Field::Any, "lantern ada"));
    }

    #[test]
    fn is_wants_the_whole_field_and_contains_a_part() {
        let title = |test, text: &str| {
            Matcher::new(Matching::All, &[rule(Field::Title, test, text)])
                .unwrap()
                .matches(SONG)
        };
        assert!(title(Test::Is, "morning lantern!"));
        assert!(!title(Test::Is, "lantern"));
        assert!(title(Test::Contains, "ning lan"));
    }

    #[test]
    fn all_needs_every_rule_any_needs_one_and_blank_rules_do_not_count() {
        let hit = rule(Field::Title, Test::Contains, "lantern");
        let miss = rule(Field::Author, Test::Contains, "nobody");
        let blank = rule(Field::Title, Test::Contains, " ' ");
        let matches = |matching, rules: &[Rule]| {
            Matcher::new(matching, rules).is_some_and(|m| m.matches(SONG))
        };
        let both = [hit.clone(), miss.clone()];
        assert!(!matches(Matching::All, &both));
        assert!(matches(Matching::Any, &both));
        assert!(matches(Matching::All, &[hit, blank.clone()]));
        assert!(!matches(Matching::Any, &[miss, blank.clone()]));
        for matching in [Matching::All, Matching::Any] {
            assert!(!matches(matching, &[]));
            assert!(!matches(matching, std::slice::from_ref(&blank)));
        }
    }

    fn node(id: u8, parent: Option<u8>, name: &str) -> Collection {
        Collection {
            id: Id([id; 16]),
            parent: parent.map(|p| Id([p; 16])),
            name: name.into(),
            kind: Kind::Folder,
        }
    }

    #[test]
    fn the_tree_sorts_by_name_and_hides_what_a_closed_folder_holds() {
        let list = [
            node(1, None, "holiday"),
            node(2, Some(1), "Easter"),
            node(3, None, "Backgrounds"),
            node(4, Some(1), "christmas"),
            node(5, Some(2), "Tomb"),
            node(6, None, "Zeal"),
        ];
        let shown = |closed: &[u8]| {
            let closed = closed.iter().map(|id| Id([*id; 16])).collect();
            rows(&list, &closed)
                .into_iter()
                .map(|(index, depth)| (list[index].name.as_str(), depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shown(&[]),
            [
                ("Backgrounds", 0),
                ("holiday", 0),
                ("christmas", 1),
                ("Easter", 1),
                ("Tomb", 2),
                ("Zeal", 0),
            ]
        );
        assert_eq!(
            shown(&[1]),
            [("Backgrounds", 0), ("holiday", 0), ("Zeal", 0)]
        );
        assert_eq!(under(&list, Id([1; 16])).len(), 4);
        assert_eq!(under(&list, Id([5; 16])).len(), 1);
    }

    #[test]
    fn folders_that_contain_each_other_end_and_are_not_shown() {
        let list = [
            node(1, Some(2), "A"),
            node(2, Some(1), "B"),
            node(3, None, "C"),
        ];
        assert_eq!(rows(&list, &HashSet::new()), [(2, 0)]);
        assert_eq!(under(&list, Id([1; 16])).len(), 2);
    }
}
