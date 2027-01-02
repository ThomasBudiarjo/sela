//! Alert templates (M3-04, EW8-OBS-094): messages kept in the library with
//! their formatting, to be used again.
use super::{DEFAULT_PASSES, Display, MAX_MESSAGE_CHARS, MAX_PASSES, clean, token::Token};
use crate::{
    format::{Align, MAX_FONT_NAME, SlideFormat},
    scene::{OutlineStyle, ShadowStyle, TextStyle},
    storage::Id,
};

pub const MAX_TEMPLATES: usize = 200;
pub const MAX_NAME_CHARS: usize = 100;

/// EW's editor only switches these two on or off. Sizes are for alert text,
/// in the units of a slide's outline and shadow; they are Sela's.
const OUTLINE: OutlineStyle = OutlineStyle {
    color: [0, 0, 0],
    size: 3,
    opacity: 100,
    edge: crate::format::LineEdge::OUTER,
};
const SHADOW: ShadowStyle = ShadowStyle {
    color: [0, 0, 0],
    angle: 315,
    offset: 6,
    blur: 4,
    opacity: 90,
};

/// The formatting row of the editor. The default is what "Reset Styles"
/// brings back, and how a simple message alert looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// `None`: the bundled family.
    pub font: Option<String>,
    /// `None`: white or near-black, whichever reads on the message box.
    pub color: Option<[u8; 3]>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub shadow: bool,
    pub outline: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font: None,
            color: None,
            bold: true,
            italic: false,
            underline: false,
            shadow: false,
            outline: false,
        }
    }
}

impl Style {
    /// What `fonts::Fonts::resolve` needs to find the face.
    pub fn format(&self) -> SlideFormat {
        SlideFormat {
            font: self.font.clone(),
            bold: Some(self.bold),
            italic: Some(self.italic),
            ..SlideFormat::default()
        }
    }

    /// The drawn style; `automatic` is the color for `color: None`.
    pub fn text(&self, automatic: [u8; 3], align: Align) -> TextStyle {
        TextStyle {
            color: self.color.unwrap_or(automatic),
            align,
            underline: self.underline,
            italic: self.italic,
            outline: self.outline.then_some(OUTLINE),
            shadow: self.shadow.then_some(SHADOW),
            ..TextStyle::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    pub id: Id,
    pub name: String,
    /// One line, as `clean` leaves it.
    pub text: String,
    pub style: Style,
    pub display: Display,
    /// Used by `Display::Static` only.
    pub align: Align,
    /// Display Count: 1 to `MAX_PASSES`, or `None` until it is removed or
    /// `until` expires.
    pub passes: Option<u8>,
    /// The token whose end is the end of the message, if its text has it.
    pub until: Option<Id>,
}

/// All templates and tokens of a library, each by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub templates: Vec<Template>,
    pub tokens: Vec<Token>,
}

impl Template {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            name: String::new(),
            text: String::new(),
            style: Style::default(),
            display: Display::default(),
            align: Align::Center,
            passes: Some(DEFAULT_PASSES),
            until: None,
        }
    }

    pub fn is_valid(&self) -> bool {
        let line = |text: &str, max| !text.is_empty() && clean(text, max) == text;
        line(&self.name, MAX_NAME_CHARS)
            && line(&self.text, MAX_MESSAGE_CHARS)
            && self
                .passes
                .is_none_or(|passes| (1..=MAX_PASSES).contains(&passes) && self.until.is_none())
            && self
                .style
                .font
                .as_ref()
                .is_none_or(|font| line(font, MAX_FONT_NAME) && font.len() <= MAX_FONT_NAME)
    }
}

/// By name, as the drop-down and the editor list them.
pub fn sort(list: &mut [Template]) {
    list.sort_by_cached_key(|t| (t.name.to_lowercase(), t.id.0));
}
