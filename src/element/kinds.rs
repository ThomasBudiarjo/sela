//! The kinds of slide of the Presentation Editor (M4-01b, EW8-OBS-118), which
//! EasyWorship calls themes: each comes with text boxes for some of its words.
//! Where the boxes stand is a best guess (PP-ED-10).
use super::{Element, Elements, Frame, Masters};
use crate::format::{Align, Size, SlideFormat, VAlign};
use std::borrow::Cow;

/// Which words of a slide a box holds. The code is stored.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
#[repr(u8)]
pub enum Role {
    Title = 1,
    Subtitle = 2,
    Content = 3,
    Scripture = 4,
}

impl Role {
    /// In the order they are read.
    pub const ALL: [Self; 4] = [Self::Title, Self::Subtitle, Self::Content, Self::Scripture];

    pub(super) fn code(self) -> u8 {
        self as u8
    }

    pub(super) fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.code() == code)
    }
}

/// The code is stored.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
#[repr(u8)]
pub enum SlideKind {
    Title = 1,
    TitleContent = 2,
    Content = 3,
    Blank = 4,
    Scripture = 5,
}

impl SlideKind {
    /// In the order of EasyWorship's Masters tab.
    pub const ALL: [Self; 5] = [
        Self::Title,
        Self::TitleContent,
        Self::Content,
        Self::Blank,
        Self::Scripture,
    ];

    pub(super) fn code(self) -> u8 {
        self as u8
    }

    pub(super) fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    /// The words it has a box for.
    pub fn roles(self) -> &'static [Role] {
        match self {
            Self::Title => &[Role::Title, Role::Subtitle],
            Self::TitleContent => &[Role::Title, Role::Content],
            Self::Content => &[Role::Content],
            Self::Blank => &[],
            Self::Scripture => &[Role::Scripture],
        }
    }

    /// Its empty box for `role`, before a master is changed.
    pub(super) fn space(self, role: Role) -> Element {
        let (top, height, size, valign) = match (self, role) {
            (Self::Title, Role::Title) => (270, 300, 120, VAlign::Bottom),
            (Self::Title, _) => (590, 220, 64, VAlign::Top),
            (_, Role::Title) => (60, 180, 88, VAlign::Middle),
            (Self::TitleContent, _) => (270, 750, 64, VAlign::Top),
            _ => (60, 960, 72, VAlign::Middle),
        };
        // Verses fill their box, as in one the Scripture list makes.
        let size = (role != Role::Scripture).then_some(Size::Fixed(size));
        let frame = Frame {
            left: 96,
            top,
            width: 1728,
            height,
        };
        Element {
            role: Some(role),
            format: SlideFormat {
                size,
                align: Some(Align::Center),
                valign: Some(valign),
                ..SlideFormat::default()
            },
            ..Element::text(frame)
        }
    }
}

impl Elements {
    /// Those of a new slide, before a master is changed.
    pub fn of_kind(kind: SlideKind) -> Self {
        let roles = kind.roles().iter();
        Self {
            list: roles.map(|role| kind.space(*role)).collect(),
            kind: Some(kind),
            ..Self::default()
        }
    }

    /// The box for the words of `role`.
    pub fn holding(&self, role: Role) -> Option<&Element> {
        self.list.iter().find(|e| e.role == Some(role))
    }

    pub fn holding_mut(&mut self, role: Role) -> Option<&mut Element> {
        self.list.iter_mut().find(|e| e.role == Some(role))
    }

    /// What the slide says: the words of its boxes with a role, as they are
    /// read. Those of other text boxes are decoration.
    pub fn spoken(&self) -> String {
        let boxes = Role::ALL.iter().filter_map(|role| self.holding(*role));
        let words = boxes.map(|e| e.words.trim());
        let words: Vec<_> = words.filter(|words| !words.is_empty()).collect();
        words.join("\n")
    }

    /// What a slide with `text` and these says.
    pub(crate) fn said<'a>(&self, text: &'a str) -> Cow<'a, str> {
        match text.trim().is_empty() && self.says_kind() {
            true => Cow::Owned(self.spoken()),
            false => Cow::Borrowed(text),
        }
    }

    /// Makes the slide one of `kind`, as `masters` have it. Its title stays the title and its other
    /// words the other words. Words the new kind has no box for stay on the
    /// slide as a text box; a box that was changed keeps its place and look. The
    /// same kind again brings back a box that was removed.
    pub fn turn_into(&mut self, kind: SlideKind, masters: &Masters) {
        let before = self.kind.replace(kind);
        let mut fresh = Vec::new();
        for role in kind.roles() {
            let title = *role == Role::Title;
            let same = |e: &Element| e.role.is_some_and(|had| (had == Role::Title) == title);
            let space = masters.space(kind, *role);
            let Some(at) = self.list.iter().position(same) else {
                fresh.push(space);
                continue;
            };
            let element = &mut self.list[at];
            let untouched = before.zip(element.role).is_some_and(|(kind, had)| {
                let words = element.words.clone();
                *element
                    == Element {
                        words,
                        ..masters.space(kind, had)
                    }
            });
            if untouched {
                let words = std::mem::take(&mut element.words);
                *element = Element { words, ..space };
            } else {
                element.role = Some(*role);
            }
        }
        self.retain(|e| {
            let placed = e.role.is_none_or(|role| kind.roles().contains(&role));
            placed || !e.words.trim().is_empty()
        });
        for element in &mut self.list {
            let role = element.role;
            element.role = role.filter(|role| kind.roles().contains(role));
        }
        // Behind what else is in front of the words.
        let at = self.behind;
        self.list.splice(at..at, fresh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(kind: SlideKind, words: &[(Role, &str)]) -> Elements {
        let mut elements = Elements::of_kind(kind);
        for (role, words) in words {
            elements.holding_mut(*role).unwrap().words = (*words).into();
        }
        elements
    }

    fn boxes(elements: &Elements) -> Vec<(Option<Role>, &str)> {
        let list = elements.list.iter();
        list.map(|e| (e.role, e.words.as_str())).collect()
    }

    #[test]
    fn every_kind_is_valid_and_stored_with_its_boxes() {
        for kind in SlideKind::ALL {
            let elements = Elements::of_kind(kind);
            assert!(elements.is_valid() && !elements.is_default(), "{kind:?}");
            let bytes = elements.encode();
            assert_eq!(bytes[0], 3);
            assert_eq!(Elements::decode(&bytes), Some(elements));
            for len in 0..bytes.len() {
                assert_eq!(Elements::decode(&bytes[..len]), None, "{len}");
            }
            let mut unknown = bytes.clone();
            unknown[4] = 6;
            assert_eq!(Elements::decode(&unknown), None);
            // Without a kind or a role it would be an older codec.
            unknown[4] = 0;
            let roles = !kind.roles().is_empty();
            assert_eq!(Elements::decode(&unknown).is_some(), roles, "{kind:?}");
        }
        let mut role = Elements::of_kind(SlideKind::Content).encode();
        *role.last_mut().unwrap() = 5;
        assert_eq!(Elements::decode(&role), None);
    }

    #[test]
    fn a_slide_says_its_title_first_and_no_other_text_box() {
        let mut slide = said(
            SlideKind::TitleContent,
            &[(Role::Content, "Sunday\n9 am "), (Role::Title, "Welcome")],
        );
        slide.list.reverse();
        let frame = slide.list[0].frame;
        slide.list.push(Element {
            words: "Hall B".into(),
            ..Element::text(frame)
        });
        assert_eq!(slide.spoken(), "Welcome\nSunday\n9 am");
        assert_eq!(Elements::of_kind(SlideKind::Title).spoken(), "");
    }

    #[test]
    fn another_kind_keeps_the_words() {
        let words = [(Role::Title, "Welcome"), (Role::Subtitle, "Sunday")];
        let mut slide = said(SlideKind::Title, &words);
        slide.turn_into(SlideKind::TitleContent, Masters::built_in());
        let same = [(Role::Title, "Welcome"), (Role::Content, "Sunday")];
        assert_eq!(slide, said(SlideKind::TitleContent, &same));
        // There is no place for a title here.
        slide.turn_into(SlideKind::Scripture, Masters::built_in());
        assert_eq!(
            boxes(&slide),
            [(None, "Welcome"), (Some(Role::Scripture), "Sunday")]
        );
        slide.turn_into(SlideKind::Blank, Masters::built_in());
        assert_eq!(boxes(&slide), [(None, "Welcome"), (None, "Sunday")]);
        assert_eq!(slide.kind, Some(SlideKind::Blank));
        // What became a text box stays one.
        slide.turn_into(SlideKind::Content, Masters::built_in());
        assert_eq!(slide.list.len(), 3);
        assert_eq!(slide.holding(Role::Content).unwrap().words, "");
    }

    #[test]
    fn empty_boxes_go_and_changed_ones_keep_their_place() {
        let mut slide = Elements::of_kind(SlideKind::Title);
        slide.holding_mut(Role::Title).unwrap().frame.left = 300;
        slide.turn_into(SlideKind::TitleContent, Masters::built_in());
        let title = slide.holding(Role::Title).unwrap();
        assert_eq!((title.frame.left, title.frame.top), (300, 270));
        assert_eq!(slide.list.len(), 2);
        slide.turn_into(SlideKind::Blank, Masters::built_in());
        assert!(slide.is_empty() && !slide.is_default());
    }

    #[test]
    fn a_slide_keeps_its_kind_over_a_theme() {
        let theme = super::super::tests::rich();
        let slide = said(SlideKind::Title, &[(Role::Title, "Welcome")]);
        for shown in [slide.over(&theme), slide.dressed(&theme)] {
            assert_eq!((shown.kind, &*shown.spoken()), (slide.kind, "Welcome"));
        }
    }
}
