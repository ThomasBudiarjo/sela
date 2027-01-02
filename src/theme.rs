//! Themes (M1-08, M1-08c): a named look (text format, background, elements,
//! copyright) that songs, verses, presentations and schedule items render with.
//! No GPUI types.
//!
//! Inheritance is field by field and fixed (docs/themes.md):
//!
//! - Text format: the slide's own field, else the theme's field, else the
//!   built-in default (white, centered, auto size, 32 px inset).
//! - Background: the slide's own, else the master of its kind (M4-01b), else the
//!   song master (M1-05h), else the
//!   theme background, else black (EW8-OBS-037..041: the Master is a layout
//!   of the song's theme; Sela keeps the song master in between).
//! - Elements (M4-01a): the theme's stand on every slide, behind those of the
//!   masters (`Song::laid_out`) and the slide's own,
//!   unless the slide says otherwise or is only a picture.
//! - Copyright strip: drawn when the song has copyright text and the theme
//!   shows the copyright element (EW8-OBS-032 Theme Elements, EW8-OBS-063).
//!
//! Which theme: a schedule item's theme snapshot, else the song's library
//! theme, else the library default of its kind, else the built-in theme.
use crate::{
    background::{Aspect, Background},
    element::{self, Elements, Masters},
    format::SlideFormat,
    scene::Extent,
    storage::Song,
};
use sha2::{Digest, Sha256};

/// Longest theme name, in bytes.
pub const MAX_NAME: usize = 128;
/// Encoded size bound, checked by storage and schedule files before decoding.
pub const MAX_ENCODED: usize = 1024 + element::MAX_MASTERS_ENCODED;
/// Themes a library holds; a save past it is refused.
pub const MAX_THEMES: usize = 256;
/// WCAG 2 contrast below which text is flagged (the large-text AA level;
/// lyrics are large text).
pub const MIN_CONTRAST: f32 = 3.0;
/// Image and output aspect ratios closer than this (relative) count as equal.
pub const ASPECT_TOLERANCE: f32 = 0.02;

/// A song theme, as every theme was before there were kinds.
const CODEC: u8 = 1;
/// A theme of another kind: codec 1 and the kind's byte.
const KIND_CODEC: u8 = 2;
/// A theme of any kind with elements: codec 2 and those.
const ELEMENTS_CODEC: u8 = 3;
/// A presentation theme with masters, which say its look and its elements.
const MASTERS_CODEC: u8 = 4;

/// What a theme is made for (EW8 Themes tab). It says where the theme is
/// listed and what it can be the default of; its look fits anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Song,
    Scripture,
    Presentation,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Song, Self::Scripture, Self::Presentation];

    /// The kind's place in `ALL`, also its stored byte.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// What a song or a passage asks of the library's themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wish {
    pub kind: Kind,
    /// The theme the song names; `None` follows the default of its kind.
    pub theme: Option<ThemeId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThemeId(pub [u8; 16]);

impl ThemeId {
    /// The built-in theme; never stored in a library.
    pub const BUILT_IN: Self = Self([0; 16]);

    /// CPU-only allocation (time, process, counter); never the built-in id.
    pub fn allocate() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let mut hash = Sha256::new();
        hash.update(b"sela-theme");
        hash.update(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
                .to_le_bytes(),
        );
        hash.update(std::process::id().to_le_bytes());
        hash.update(COUNTER.fetch_add(1, Ordering::Relaxed).to_le_bytes());
        let mut id: [u8; 16] = hash.finalize()[..16].try_into().unwrap();
        if id == [0; 16] {
            id[0] = 1;
        }
        Self(id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Theme {
    pub id: ThemeId,
    pub kind: Kind,
    pub name: String,
    /// The theme's text look; every unset field keeps the built-in default.
    pub format: SlideFormat,
    /// The theme's Master background; `None` is black.
    pub background: Option<Background>,
    /// What stands on every slide besides its words.
    pub elements: Elements,
    /// Of a presentation theme: the Master and that of each kind of slide
    /// (M4-01b). `elements` and all of `format` but its placement are what the
    /// Master says (`with_masters`). `None` is Sela's own in the look of this theme.
    pub masters: Option<Box<Masters>>,
    /// Theme Elements › copyright (EW8-OBS-032).
    pub show_copyright: bool,
}

impl Theme {
    /// Sela's look before themes existed: the theme every song had until
    /// M1-08, so an untouched library renders exactly as before.
    pub fn built_in() -> Self {
        Self {
            id: ThemeId::BUILT_IN,
            kind: Kind::Song,
            name: "Default".into(),
            format: SlideFormat::default(),
            background: None,
            elements: Elements::default(),
            masters: None,
            show_copyright: true,
        }
    }

    pub fn is_built_in(&self) -> bool {
        self.id == ThemeId::BUILT_IN
    }

    /// A new song theme with the built-in look.
    pub fn new(name: &str) -> Self {
        Self {
            id: ThemeId::allocate(),
            name: name.to_owned(),
            ..Self::built_in()
        }
    }

    /// How it has the slides of a presentation.
    pub fn masters(&self) -> Masters {
        match &self.masters {
            Some(masters) => (**masters).clone(),
            None => Masters::in_look(&self.format, &self.elements),
        }
    }

    pub fn with_masters(self, masters: Masters) -> Self {
        Self {
            format: self.format.placement().over(&masters.look()),
            elements: masters.standing(None),
            masters: (masters != *Masters::built_in()).then(|| masters.into()),
            ..self
        }
    }

    pub fn is_valid(&self) -> bool {
        let masters = self.masters.as_ref().is_none_or(|masters| {
            self.kind == Kind::Presentation
                && masters.is_valid()
                && !masters.is_timed()
                && masters.theme().is_none()
                && self.format == self.format.placement().over(&masters.look())
                && self.elements == masters.standing(None)
        });
        masters
            && name_ok(&self.name)
            && self.format.is_valid()
            && self.background.as_ref().is_none_or(Background::is_valid)
            && self.elements.is_valid()
            && !self.elements.says_theme()
            && !self.elements.says_kind()
    }

    /// What fills its background and its elements, for whoever looks after the
    /// files.
    pub fn fills(&self) -> impl Iterator<Item = &Background> {
        let masters = self.masters.iter().flat_map(|masters| masters.fills());
        let own = self.background.iter().chain(self.elements.fills());
        own.chain(masters)
    }

    pub fn fills_mut(&mut self) -> impl Iterator<Item = &mut Background> {
        let own = self.background.iter_mut();
        let masters = self.masters.iter_mut().flat_map(|m| m.fills_mut());
        own.chain(self.elements.fills_mut()).chain(masters)
    }

    /// How its words and those of its elements look.
    pub fn formats(&self) -> impl Iterator<Item = &SlideFormat> {
        let masters = self.masters.iter().flat_map(|masters| masters.formats());
        let own = std::iter::once(&self.format).chain(self.elements.formats());
        own.chain(masters)
    }

    /// Renders like the built-in theme (whatever its name or id).
    pub fn is_neutral(&self) -> bool {
        self.format.is_default()
            && self.background.is_none()
            && self.elements.is_empty()
            && self.masters.is_none()
            && self.show_copyright
    }

    /// Identity of the rendered look: 0 for a neutral theme (so items that
    /// never had a theme keep their old projection key), else a stable hash
    /// of format, background and elements. Names, kinds
    /// and ids do not matter.
    pub fn key(&self) -> u64 {
        if self.is_neutral() {
            return 0;
        }
        let mut hash = Sha256::new();
        hash.update(self.format.encode());
        hash.update(
            self.background
                .as_ref()
                .map(Background::encode)
                .unwrap_or_default(),
        );
        hash.update([u8::from(self.show_copyright)]);
        if !self.elements.is_empty() {
            hash.update(self.elements.encode());
        }
        if let Some(masters) = &self.masters {
            hash.update(masters.encode());
        }
        u64::from_le_bytes(hash.finalize()[..8].try_into().unwrap()).max(1)
    }

    /// Identity of the whole theme value (id and name included), for telling
    /// apart two snapshots that render alike.
    pub fn stamp(&self) -> u64 {
        let digest = Sha256::digest(self.encode());
        u64::from_le_bytes(digest[..8].try_into().unwrap())
    }

    /// Canonical bytes: codec, id, name, format and background blobs (empty
    /// for none), the copyright flag, the kind unless it is a song theme without
    /// elements, and the elements. Of a theme with masters those come last, and of its
    /// format only the placement is there: they say the rest.
    pub fn encode(&self) -> Vec<u8> {
        let codec = match self.kind {
            _ if self.masters.is_some() => MASTERS_CODEC,
            _ if !self.elements.is_empty() => ELEMENTS_CODEC,
            Kind::Song => CODEC,
            _ => KIND_CODEC,
        };
        let mut out = vec![codec];
        out.extend_from_slice(&self.id.0);
        out.push(self.name.len().min(usize::from(u8::MAX)) as u8);
        out.extend_from_slice(self.name.as_bytes());
        let format = match codec {
            MASTERS_CODEC => self.format.placement(),
            _ => self.format.clone(),
        };
        let format = match format.is_default() {
            true => Vec::new(),
            false => format.encode(),
        };
        out.push(format.len() as u8);
        out.extend_from_slice(&format);
        let background = self
            .background
            .as_ref()
            .map(Background::encode)
            .unwrap_or_default();
        out.extend_from_slice(&(background.len() as u16).to_le_bytes());
        out.extend_from_slice(&background);
        out.push(u8::from(self.show_copyright));
        if codec != CODEC {
            out.push(self.kind.index() as u8);
        }
        if codec == ELEMENTS_CODEC {
            out.extend(self.elements.encode());
        }
        if let Some(masters) = &self.masters {
            out.extend(masters.encode());
        }
        out
    }

    /// Strict inverse of `encode`: unknown codec or flags, trailing bytes and
    /// invalid values are rejected.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_ENCODED {
            return None;
        }
        let mut rest = bytes;
        let mut take = |len: usize| -> Option<&[u8]> {
            let (head, tail) = rest.split_at_checked(len)?;
            rest = tail;
            Some(head)
        };
        let codec = take(1)?[0];
        if !(CODEC..=MASTERS_CODEC).contains(&codec) {
            return None;
        }
        let id = ThemeId(take(16)?.try_into().ok()?);
        let len = usize::from(take(1)?[0]);
        let name = std::str::from_utf8(take(len)?).ok()?.to_owned();
        let len = usize::from(take(1)?[0]);
        let format = match take(len)? {
            [] => SlideFormat::default(),
            bytes => SlideFormat::decode(bytes)?,
        };
        let len = usize::from(u16::from_le_bytes(take(2)?.try_into().ok()?));
        let background = match take(len)? {
            [] => None,
            bytes => Some(Background::decode(bytes)?),
        };
        let show_copyright = match take(1)? {
            [0] => false,
            [1] => true,
            _ => return None,
        };
        let kind = match codec {
            CODEC => Kind::Song,
            _ => match take(1)? {
                [0] if codec == ELEMENTS_CODEC => Kind::Song,
                [1] => Kind::Scripture,
                [2] => Kind::Presentation,
                _ => return None,
            },
        };
        let elements = match codec {
            ELEMENTS_CODEC => Elements::decode(std::mem::take(&mut rest))?,
            _ => Elements::default(),
        };
        let theme = Self {
            id,
            kind,
            name,
            format,
            background,
            elements,
            masters: None,
            show_copyright,
        };
        let theme = match codec {
            MASTERS_CODEC if theme.format == theme.format.placement() => {
                theme.with_masters(Masters::decode(std::mem::take(&mut rest))?)
            }
            MASTERS_CODEC => return None,
            _ => theme,
        };
        (rest.is_empty() && theme.is_valid()).then_some(theme)
    }

    /// The text color the theme draws, built-in white when unset.
    pub fn text_color(&self) -> [u8; 3] {
        self.format.color.unwrap_or([255, 255, 255])
    }
}

/// A theme name: trimmed non-empty, at most `MAX_NAME` bytes, no controls.
pub fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= MAX_NAME && !name.chars().any(char::is_control)
}

/// The song as it renders under `theme`: every slide's format laid over the
/// theme's, the theme's elements behind its own, and the theme background as the
/// master when the song has none. A slide that is only a picture stays that. The
/// boxes of a presentation that are as its masters have them are as the theme's
/// have them. A presentation with a theme in it shows no other.
/// The song's own data is never changed, so removing a theme restores it.
pub fn apply(song: &Song, theme: &Theme) -> Song {
    if theme.is_neutral() || song.masters().theme().is_some() {
        return song.laid_out().into_owned();
    }
    let kinds = song.sections.iter().any(|s| s.elements.kind.is_some());
    let masters = kinds.then(|| theme.masters());
    let mut boxed = std::borrow::Cow::Borrowed(song);
    if let Some(masters) = &masters {
        let (before, after) = (song.masters(), song.masters().over(masters));
        for section in &mut boxed.to_mut().sections {
            after.reach(before, &mut section.elements);
        }
    }
    let mut out = boxed.laid_out().into_owned();
    // Its pictures may be that of the master.
    let deck = crate::deck::is_deck(song);
    for (section, own) in out.sections.iter_mut().zip(&song.sections) {
        section.format = section.format.over(&theme.format);
        if deck || crate::look::is_picture(own) {
            continue;
        }
        let kind = masters.as_ref().zip(section.elements.kind);
        let Some((masters, kind)) = kind else {
            section.elements = section.elements.over(&theme.elements);
            continue;
        };
        section.elements = section.elements.over(&masters.backdrop(Some(kind)));
        if section.background.is_none() && song.master.is_none() {
            section.background = masters.of(kind).background.clone();
        }
    }
    if out.master.is_none() {
        out.master = theme.background.clone();
    }
    out
}

/// The theme in a presentation is the one that shows (M4-01b).
fn says_copyright(song: &Song, theme: &Theme) -> bool {
    let own = song.masters().theme();
    own.map_or(theme.show_copyright, |own| own.show_copyright)
}

/// The copyright strip text under `theme` (`slides::copyright_strip`), or
/// `None` when the theme hides the copyright element.
pub fn copyright_strip(song: &Song, theme: &Theme) -> Option<String> {
    says_copyright(song, theme)
        .then(|| crate::slides::copyright_strip(song))
        .flatten()
}

/// The song's copyright strip (`slides::CopyrightStrip`) under `theme`, or
/// `None` when the theme hides the copyright element; the Copyright Info
/// options still shape its text when a cue is built.
pub fn copyright_of(song: &Song, theme: &Theme) -> Option<crate::slides::CopyrightStrip> {
    says_copyright(song, theme)
        .then(|| crate::slides::CopyrightStrip::of(song))
        .flatten()
}

/// Library themes plus the chosen default of each kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeSet {
    /// Sorted by name (case-insensitive), then id.
    pub themes: Vec<Theme>,
    /// The library's default of each kind, as in `Kind::ALL`; `None` is the
    /// built-in theme.
    pub defaults: [Option<ThemeId>; 3],
}

/// Which theme a song resolved to and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolution {
    pub theme: Theme,
    /// The song named a theme the library no longer has; the default was
    /// used instead (shown as a warning, never silently).
    pub missing: Option<ThemeId>,
}

impl ThemeSet {
    pub fn get(&self, id: ThemeId) -> Option<&Theme> {
        self.themes.iter().find(|t| t.id == id)
    }

    /// The default theme of `kind` (EW8-OBS-019 "Set As Default Song Theme").
    pub fn default_theme(&self, kind: Kind) -> Theme {
        self.defaults[kind.index()]
            .and_then(|id| self.get(id))
            .cloned()
            .unwrap_or_else(Theme::built_in)
    }

    /// The theme a song or a passage renders with.
    pub fn resolve(&self, wish: Wish) -> Resolution {
        let found = match wish.theme {
            Some(ThemeId::BUILT_IN) => Some(Theme::built_in()),
            named => named.and_then(|id| self.get(id)).cloned(),
        };
        Resolution {
            missing: wish.theme.filter(|_| found.is_none()),
            theme: found.unwrap_or_else(|| self.default_theme(wish.kind)),
        }
    }

    /// Sorts by name, then id, as the library lists them.
    pub fn sort(&mut self) {
        self.themes.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
    }
}

/// WCAG 2 relative luminance of an sRGB color.
pub fn luminance(rgb: [u8; 3]) -> f32 {
    let channel = |c: u8| {
        let c = f32::from(c) / 255.;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

/// WCAG 2 contrast ratio between two luminances (1.0 to 21.0).
pub fn contrast(a: f32, b: f32) -> f32 {
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

/// The contrast between the theme's text and a background of mean
/// luminance `background`, when it is below `MIN_CONTRAST` and no enabled
/// outline separates the text. An outline of enough contrast to the
/// background counts as separation. Nothing is said of a theme with elements
/// behind the text: the text may well stand on one of them.
pub fn low_contrast(theme: &Theme, background: f32) -> Option<f32> {
    if theme.elements.behind > 0 {
        return None;
    }
    let ratio = contrast(luminance(theme.text_color()), background);
    let outlined = theme.format.outline.is_some_and(|o| {
        o.enabled && o.opacity >= 50 && contrast(luminance(o.color), background) >= MIN_CONTRAST
    });
    (ratio < MIN_CONTRAST && !outlined).then_some(ratio)
}

/// What fitting an image of `image` pixels to an `output` canvas does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AspectIssue {
    /// Stretch distorts it by this many percent.
    Distorted(u16),
    /// Maintain adds black bars.
    Bars,
    /// Zoom crops this many percent of the image.
    Cropped(u16),
}

/// The visible effect of a mismatched image aspect ratio, or `None` when the
/// ratios agree within `ASPECT_TOLERANCE`.
pub fn aspect_issue(image: Extent, output: Extent, aspect: Aspect) -> Option<AspectIssue> {
    if [image.width, image.height, output.width, output.height].contains(&0) {
        return None;
    }
    let ratio = |e: Extent| e.width as f32 / e.height as f32;
    let (from, to) = (ratio(image), ratio(output));
    let off = (from / to).max(to / from);
    if off - 1. <= ASPECT_TOLERANCE {
        return None;
    }
    let percent = ((off - 1.) * 100.).round().min(f32::from(u16::MAX)) as u16;
    Some(match aspect {
        Aspect::Stretch => AspectIssue::Distorted(percent),
        Aspect::Maintain => AspectIssue::Bars,
        Aspect::Zoom => AspectIssue::Cropped(((1. - 1. / off) * 100.).round() as u16),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        arrangement::SectionId,
        format::{Align, Margins, Outline, Size},
        storage::{Id, Section},
    };

    pub(crate) fn styled() -> Theme {
        Theme {
            id: ThemeId([7; 16]),
            kind: Kind::Song,
            name: "Evening Navy".into(),
            format: SlideFormat {
                font: Some("Fixture Sans".into()),
                bold: Some(true),
                color: Some([255, 230, 120]),
                align: Some(Align::Left),
                size: Some(Size::Fixed(64)),
                margins: Some(Margins {
                    left: 120,
                    right: 120,
                    top: 60,
                    bottom: 60,
                }),
                ..Default::default()
            },
            background: Some(Background::color([10, 20, 70])),
            elements: Elements::default(),
            masters: None,
            show_copyright: false,
        }
    }

    pub(crate) fn song() -> Song {
        Song {
            masters: Default::default(),
            title: "Theme Fixture".into(),
            authors: "Original Author".into(),
            copyright: "Original Copyright".into(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            variants: Vec::new(),
            sections: vec![
                Section {
                    elements: Default::default(),
                    id: SectionId(Id([1; 16])),
                    label: "Verse".into(),
                    lyrics: "plain slide".into(),
                    format: SlideFormat::default(),
                    background: None,
                },
                Section {
                    elements: Default::default(),
                    id: SectionId(Id([2; 16])),
                    label: "Chorus".into(),
                    lyrics: "own look".into(),
                    format: SlideFormat {
                        italic: Some(true),
                        color: Some([255, 255, 255]),
                        ..Default::default()
                    },
                    background: Some(Background::color([90, 0, 0])),
                },
            ],
            master: None,
            looping: false,
        }
    }

    #[test]
    fn themes_round_trip_and_reject_bad_bytes() {
        for theme in [Theme::built_in(), styled(), Theme::new("Ünïcode 主题")] {
            let bytes = theme.encode();
            assert!(bytes.len() <= MAX_ENCODED);
            assert_eq!(Theme::decode(&bytes), Some(theme));
        }
        let bytes = styled().encode();
        for len in 0..bytes.len() {
            assert_eq!(Theme::decode(&bytes[..len]), None, "{len}");
        }
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(Theme::decode(&trailing), None);
        let mut codec = bytes.clone();
        codec[0] = 2;
        assert_eq!(Theme::decode(&codec), None);
        let mut flag = bytes.clone();
        *flag.last_mut().unwrap() = 2;
        assert_eq!(Theme::decode(&flag), None);
        for name in ["", "   ", "tab\tname"] {
            let bad = Theme {
                name: name.into(),
                ..styled()
            };
            assert!(!bad.is_valid());
            assert_eq!(Theme::decode(&bad.encode()), None, "{name:?}");
        }
        let long = Theme {
            name: "n".repeat(MAX_NAME + 1),
            ..styled()
        };
        assert!(!long.is_valid());
        let longest = Theme {
            name: "n".repeat(MAX_NAME),
            format: crate::format::tests::full(),
            background: Some(Background::image(crate::background::ImageRef {
                name: format!("{}.png", "a".repeat(200)),
                sha256: [3; 32],
            })),
            ..styled()
        };
        assert!(longest.encode().len() <= MAX_ENCODED);
        assert_eq!(Theme::decode(&longest.encode()), Some(longest));
    }

    #[test]
    fn slide_then_master_then_theme_then_default() {
        let theme = styled();
        let themed = apply(&song(), &theme);
        // Slide 1 has nothing of its own: the theme's fields and background.
        assert_eq!(themed.sections[0].format, theme.format);
        assert_eq!(themed.master, theme.background);
        let slide = crate::slides::slides(&themed);
        assert_eq!(slide[0].background, theme.background);
        // Slide 2 keeps every field it set and its own background; the rest
        // comes from the theme.
        assert_eq!(themed.sections[1].format.italic, Some(true));
        assert_eq!(themed.sections[1].format.color, Some([255, 255, 255]));
        assert_eq!(themed.sections[1].format.font, theme.format.font);
        assert_eq!(slide[1].background, Some(Background::color([90, 0, 0])));
        // A song master beats the theme background.
        let mut mastered = song();
        mastered.master = Some(Background::color([0, 90, 0]));
        let themed = apply(&mastered, &theme);
        assert_eq!(themed.master, Some(Background::color([0, 90, 0])));
        // The built-in theme changes nothing at all.
        assert_eq!(apply(&song(), &Theme::built_in()), song());
        // Lyrics, labels and ids are never touched.
        let themed = apply(&song(), &theme);
        for (a, b) in themed.sections.iter().zip(&song().sections) {
            assert_eq!((a.id, &a.label, &a.lyrics), (b.id, &b.label, &b.lyrics));
        }
    }

    #[test]
    fn copyright_element_follows_the_theme() {
        assert_eq!(
            copyright_strip(&song(), &Theme::built_in()).as_deref(),
            Some("Theme Fixture - Original Author\nOriginal Copyright")
        );
        assert_eq!(copyright_strip(&song(), &styled()), None);
        let mut bare = song();
        bare.copyright.clear();
        assert_eq!(copyright_strip(&bare, &Theme::built_in()), None);
    }

    #[test]
    fn keys_track_the_rendered_look_only() {
        assert_eq!(Theme::built_in().key(), 0);
        assert_eq!(
            Theme::new("Plain copy").key(),
            0,
            "neutral themes share key 0"
        );
        let a = styled();
        let renamed = Theme {
            name: "Other name".into(),
            id: ThemeId([9; 16]),
            ..a.clone()
        };
        assert_eq!(a.key(), renamed.key());
        assert_ne!(a.key(), 0);
        let recolored = Theme {
            background: Some(Background::color([10, 20, 71])),
            ..a.clone()
        };
        assert_ne!(a.key(), recolored.key());
        let hidden = Theme {
            show_copyright: false,
            ..Theme::built_in()
        };
        assert_ne!(hidden.key(), 0);
        let mut boxed = Theme::built_in();
        boxed.elements = standing(&["Church"], 0);
        assert!(!boxed.is_neutral());
        let other = boxed.key();
        assert_ne!(other, 0);
        boxed.elements.behind = 1;
        assert_ne!(boxed.key(), other);
    }

    #[test]
    fn resolution_prefers_song_theme_then_default_and_reports_missing() {
        let mut set = ThemeSet {
            themes: vec![styled(), Theme::new("Second")],
            ..Default::default()
        };
        let wish = |theme| Wish {
            kind: Kind::Song,
            theme,
        };
        assert!(set.resolve(wish(None)).theme.is_built_in());
        assert_eq!(set.resolve(wish(Some(styled().id))).theme, styled());
        set.defaults[0] = Some(set.themes[1].id);
        assert_eq!(set.resolve(wish(None)).theme, set.themes[1]);
        let gone = ThemeId([42; 16]);
        let resolution = set.resolve(wish(Some(gone)));
        assert_eq!(resolution.missing, Some(gone));
        assert_eq!(resolution.theme, set.themes[1]);
        let built_in = set.resolve(wish(Some(ThemeId::BUILT_IN)));
        assert!(built_in.theme.is_built_in() && built_in.missing.is_none());
        set.defaults[0] = Some(gone);
        let vanished = set.default_theme(Kind::Song);
        assert!(vanished.is_built_in(), "a vanished default");
        set.sort();
        assert_eq!(set.themes[0].name, "Evening Navy");
    }

    #[test]
    fn each_kind_has_its_own_default() {
        let mut set = ThemeSet {
            themes: vec![styled(), Theme::new("Second")],
            ..Default::default()
        };
        set.defaults = [None, Some(styled().id), Some(set.themes[1].id)];
        let look = |kind| set.resolve(Wish { kind, theme: None }).theme;
        assert!(look(Kind::Song).is_built_in());
        assert_eq!(look(Kind::Scripture), styled());
        assert_eq!(look(Kind::Presentation), set.themes[1]);
    }

    #[test]
    fn a_kind_is_stored_and_song_themes_keep_their_bytes() {
        let song = styled();
        assert_eq!(song.encode()[0], 1, "an older Sela reads song themes");
        for (kind, byte) in [(Kind::Scripture, 1), (Kind::Presentation, 2)] {
            let theme = Theme { kind, ..styled() };
            let bytes = theme.encode();
            assert_eq!((bytes[0], bytes.last()), (2, Some(&byte)));
            assert_eq!(theme.key(), song.key(), "it looks the same");
            assert_eq!(Theme::decode(&bytes), Some(theme));
            for wrong in [0, 3] {
                let mut bytes = bytes.clone();
                *bytes.last_mut().unwrap() = wrong;
                assert_eq!(Theme::decode(&bytes), None, "kind {wrong}");
            }
            assert_eq!(Theme::decode(&bytes[..bytes.len() - 1]), None);
        }
    }

    /// Titles in red on every master, content to the left, a logo on all, and a
    /// gray background for titles.
    pub(crate) fn church() -> Theme {
        use element::{Role, SlideKind};
        let mut elements = Masters::built_in().elements(None).clone();
        elements.holding_mut(Role::Title).unwrap().format.color = Some([200, 0, 0]);
        let content = elements.holding_mut(Role::Content).unwrap();
        content.format.align = Some(Align::Left);
        content.format.size = Some(Size::Fixed(44));
        content.frame.left = 250;
        elements.add(element::tests::picture("Logo.png"));
        elements.boxes_in_front(None);
        let mut masters = Masters::built_in().with(None, elements);
        masters.of_mut(SlideKind::Title).background = Some(Background::color([60; 3]));
        Theme {
            kind: Kind::Presentation,
            background: Some(Background::color([10, 20, 70])),
            ..Theme::new("Church")
        }
        .with_masters(masters)
    }

    #[test]
    fn masters_of_a_theme_say_its_look_and_are_stored_alone() {
        let theme = church();
        assert!(theme.is_valid());
        // Size and place are of the box, not of words elsewhere.
        let look = SlideFormat {
            align: Some(Align::Left),
            ..Default::default()
        };
        assert_eq!(theme.format, look);
        assert_eq!(theme.elements.list, [element::tests::picture("Logo.png")]);
        let bytes = theme.encode();
        assert_eq!(bytes[0], 4, "an older Sela says it cannot read it");
        assert_eq!(Theme::decode(&bytes), Some(theme.clone()));
        for len in 0..bytes.len() {
            assert_eq!(Theme::decode(&bytes[..len]), None, "{len}");
        }
        assert_eq!(Theme::decode(&[&bytes[..], &[0]].concat()), None);
        // What the masters say is not said twice.
        let bold = SlideFormat {
            bold: Some(true),
            ..Default::default()
        };
        let (at, bold) = (18 + theme.name.len(), bold.encode());
        assert_eq!(bytes[at], 0);
        let twice = [&bytes[..at], &[bold.len() as u8], &bold, &bytes[at + 1..]];
        assert_eq!(Theme::decode(&twice.concat()), None);
        // How words stand that are in no box is the theme's own to say.
        let mut placed = theme.clone();
        placed.format.size = Some(Size::Fixed(40));
        placed.format.valign = Some(crate::format::VAlign::Bottom);
        assert!(placed.is_valid());
        assert_eq!(Theme::decode(&placed.encode()), Some(placed.clone()));
        let again = placed.clone().with_masters(placed.masters());
        assert_eq!(again, placed);
        // Masters alone are a look too.
        let mut title = Masters::built_in().elements(None).clone();
        title.holding_mut(element::Role::Title).unwrap().format.bold = Some(true);
        let masters = Masters::built_in().with(None, title);
        let only = Theme {
            kind: Kind::Presentation,
            ..Theme::new("Only")
        };
        let only = only.with_masters(masters);
        assert!(only.format.is_default() && !only.is_neutral());
        // What looks the same in songs is another theme.
        let bare = Theme {
            masters: None,
            ..theme.clone()
        };
        assert_ne!(bare.key(), theme.key());
        // Masters as Sela has them are none.
        let plain = theme.clone().with_masters(Masters::built_in().clone());
        assert_eq!((&plain.masters, plain.encode()[0]), (&None, 2));
        assert!(plain.format.is_default() && plain.elements.is_empty());

        let refused = |change: &dyn Fn(&mut Theme)| {
            let mut bad = theme.clone();
            change(&mut bad);
            assert!(!bad.is_valid());
        };
        refused(&|t| t.kind = Kind::Song);
        refused(&|t| t.format.bold = Some(true));
        refused(&|t| t.elements = Elements::default());
        let timing = crate::timing::Timing::new(crate::timing::Advance::Fixed, 5000, false);
        let own = theme.masters();
        for masters in [own.with_timing(None, timing), Masters::of_theme(&theme)] {
            let bad = theme.clone().with_masters(masters);
            assert!(!bad.is_valid());
            assert_eq!(Theme::decode(&bad.encode()), None);
        }
    }

    /// Each slide is of this kind; its first box says the kind.
    pub(crate) fn slides_of(kinds: &[element::SlideKind]) -> Song {
        let mut song = song();
        song.sections.truncate(1);
        let bare = song.sections.remove(0);
        for kind in kinds {
            let mut elements = Elements::of_kind(*kind);
            if let Some(first) = elements.list.first_mut() {
                first.words = format!("{kind:?}");
            }
            song.sections.push(Section {
                id: SectionId::allocate(),
                lyrics: String::new(),
                elements,
                ..bare.clone()
            });
        }
        song
    }

    #[test]
    fn a_theme_styles_the_title_and_the_content_of_a_presentation() {
        use element::{Role, SlideKind};
        let theme = church();
        let mut song = slides_of(&SlideKind::ALL);
        // One title has a color and a place of its own.
        let own = song.sections[1].elements.holding_mut(Role::Title).unwrap();
        own.format.color = Some([0, 200, 0]);
        own.frame.left = 5;
        let themed = apply(&song, &theme);
        let at = |kind: SlideKind, role| {
            let slide = &themed.sections[kind as usize - 1];
            slide.elements.holding(role).unwrap()
        };
        let red = Some([200, 0, 0]);
        assert_eq!(at(SlideKind::Title, Role::Title).format.color, red);
        let own = at(SlideKind::TitleContent, Role::Title);
        assert_eq!((own.format.color, own.frame.left), (Some([0, 200, 0]), 5));
        let body = at(SlideKind::TitleContent, Role::Content);
        assert_eq!(body.format.color, None);
        assert_eq!(body.format.align, Some(Align::Left));
        assert_eq!(body.format.size, Some(Size::Fixed(44)));
        assert_eq!(body.frame.left, 250);
        // Verses go on filling their box.
        let verses = at(SlideKind::Scripture, Role::Scripture);
        assert_eq!(verses.format.align, Some(Align::Left));
        let verse_box = SlideKind::Scripture.space(Role::Scripture);
        assert_eq!(verses.format.size, verse_box.format.size);
        for (section, kind) in themed.sections.iter().zip(SlideKind::ALL) {
            let logos = section.elements.list.iter().filter(|e| e.file().is_some());
            assert_eq!(logos.count(), 1, "{kind:?}");
            let gray = Some(Background::color([60; 3]));
            let expected = gray.filter(|_| kind == SlideKind::Title);
            assert_eq!(section.background, expected);
        }
        assert_eq!(themed.master, theme.background);
        // What the presentation has on its masters is over that of the theme.
        let mut elements = song.masters().elements(None).clone();
        elements.holding_mut(Role::Title).unwrap().format.color = Some([0, 0, 200]);
        song.set_masters(song.masters().with(None, elements));
        let themed = apply(&song, &theme);
        let title = themed.sections[0].elements.holding(Role::Title).unwrap();
        assert_eq!(title.format.color, Some([0, 0, 200]));
        let body = themed.sections[1].elements.holding(Role::Content).unwrap();
        assert_eq!(body.frame.left, 250);
        song.master = Some(Background::color([1; 3]));
        let themed = apply(&song, &theme);
        assert_eq!(themed.sections[0].background, None, "nor behind it");
        assert_eq!(themed.master, song.master);
        // A theme that has no masters is its look in every box.
        let song = slides_of(&SlideKind::ALL);
        let themed = apply(&song, &styled());
        let title = themed.sections[0].elements.holding(Role::Title).unwrap();
        assert_eq!(title.format.color, styled().format.color);
        assert_eq!(title.format.font, styled().format.font);
        let space = SlideKind::Title.space(Role::Title);
        assert_eq!(title.format.size, space.format.size);
    }

    /// The words of each element, and how many are behind those of the slide.
    fn told(section: &Section) -> (Vec<&str>, usize) {
        let list = section.elements.list.iter();
        let words = list.map(|e| e.file().unwrap_or(&e.words)).collect();
        (words, section.elements.behind)
    }

    fn standing(names: &[&str], behind: usize) -> Elements {
        let named = |name: &&str| match name.split_once('.') {
            Some((_, "mp4")) => element::tests::film(name),
            Some(_) => element::tests::picture(name),
            None => element::Element {
                words: (*name).into(),
                ..element::Element::text(element::tests::FRAME)
            },
        };
        Elements {
            kind: Default::default(),
            list: names.iter().map(named).collect(),
            behind,
            alone: false,
        }
    }

    #[test]
    fn elements_are_stored_in_a_codec_of_their_own() {
        for kind in Kind::ALL {
            let mut theme = Theme { kind, ..styled() };
            theme.elements = standing(&["Church", "Logo.png", "Waves.mp4"], 2);
            let bytes = theme.encode();
            assert_eq!(bytes[0], 3, "an older Sela says it cannot read it");
            assert_eq!(Theme::decode(&bytes), Some(theme.clone()));
            for len in 0..bytes.len() {
                assert_eq!(Theme::decode(&bytes[..len]), None, "{len}");
            }
            assert_eq!(Theme::decode(&[&bytes[..], &[0]].concat()), None);
            // Only a slide says that of its theme.
            theme.elements.alone = true;
            assert!(!theme.is_valid());
            assert_eq!(Theme::decode(&theme.encode()), None);
            // And only a slide is of a kind.
            theme.elements.alone = false;
            theme.elements.kind = Some(element::SlideKind::Blank);
            assert!(!theme.is_valid());
            assert_eq!(Theme::decode(&theme.encode()), None);
        }
        let bare = Theme {
            kind: Kind::Scripture,
            ..styled()
        };
        let mut empty = bare.encode();
        empty[0] = 3;
        assert_eq!(Theme::decode(&empty), None, "none are not stored");
        // As much as a slide holds fits.
        let mut full = styled();
        let words = "a".repeat(900);
        full.elements = standing(&vec![words.as_str(); element::MAX_ELEMENTS], 3);
        assert!(full.is_valid() && full.encode().len() > 25_000);
        assert_eq!(Theme::decode(&full.encode()), Some(full));
    }

    #[test]
    fn what_stands_on_a_theme_is_on_every_slide_behind_its_own() {
        let mut theme = styled();
        theme.elements = standing(&["back", "Waves.mp4", "front"], 2);
        let mut song = song();
        song.sections[1].elements = standing(&["own back", "own front"], 1);
        let themed = apply(&song, &theme);
        assert_eq!(
            told(&themed.sections[0]),
            (vec!["back", "Waves.mp4", "front"], 2)
        );
        let both = vec!["back", "Waves.mp4", "own back", "front", "own front"];
        assert_eq!(told(&themed.sections[1]), (both, 3));
        // The slide's own video is the one that is played.
        song.sections[1].elements = standing(&["Fire.mp4"], 0);
        let themed = apply(&song, &theme);
        let one = vec!["back", "front", "Fire.mp4"];
        assert_eq!(told(&themed.sections[1]), (one, 1));
        // One that shows none of them.
        song.sections[1].elements.alone = true;
        let themed = apply(&song, &theme);
        assert_eq!(told(&themed.sections[1]), (vec!["Fire.mp4"], 0));
        // One that is only a picture stays that.
        song.sections[1].elements = Elements::default();
        song.sections[1].lyrics.clear();
        song.sections[1].background = Some(Background::image(crate::background::ImageRef {
            name: "Sun.png".into(),
            sha256: [1; 32],
        }));
        let themed = apply(&song, &theme);
        assert!(themed.sections[1].elements.is_empty());
        assert_eq!(themed.sections[0].elements, theme.elements);
        // So does a presentation of pictures, also over that of its master.
        song.sections.remove(0);
        song.master = song.sections[0].background.take();
        assert!(crate::deck::is_deck(&song));
        assert!(crate::deck::is_deck(&apply(&song, &theme)));
    }

    /// The slide, the master of its kind, the Master, the theme (M4-01b).
    #[test]
    fn masters_are_between_a_slide_and_its_theme() {
        use element::{Element, Masters, SlideKind};
        let colors = [[1; 3], [2; 3], [3; 3]].map(|rgb| Some(Background::color(rgb)));
        let [slide, kind, master] = colors;
        let mut song = song();
        song.sections.truncate(1);
        song.sections[0].lyrics.clear();
        song.sections[0].background = None;
        song.master = None;
        let words = |words: &str| Element {
            words: words.into(),
            ..Element::text(element::tests::FRAME)
        };
        for (kind, said) in [
            (SlideKind::Title, "Welcome"),
            (SlideKind::Blank, ""),
            (SlideKind::Title, "Bye"),
        ] {
            let mut section = song.sections[0].clone();
            section.id = SectionId::allocate();
            section.elements = Elements::of_kind(kind);
            if let Some(first) = section.elements.list.first_mut() {
                first.words = said.into();
            }
            song.sections.push(section);
        }
        // One that was made without a kind has words of its own.
        song.sections[0].lyrics = "Old".into();
        let mut masters = Masters::built_in().clone();
        for page in [None, Some(SlideKind::Title)] {
            let mut elements = masters.elements(page).clone();
            elements.add(words(page.map_or("all", |_| "titles")));
            elements.boxes_in_front(None);
            masters = masters.with(page, elements);
        }
        masters.of_mut(SlideKind::Title).background = kind.clone();
        song.set_masters(masters);
        song.sections[3].background = slide.clone();
        song.sections[3].elements.alone = true;
        let theme = Theme {
            elements: standing(&["theme"], 0),
            ..styled()
        };
        let backgrounds = |song: &Song, theme: &Theme| {
            let slides = crate::slides::slides(&apply(song, theme));
            slides.into_iter().map(|s| s.background).collect::<Vec<_>>()
        };
        let own = theme.background.clone();
        let expected = [own.clone(), kind.clone(), own, slide.clone()];
        assert_eq!(backgrounds(&song, &theme), expected);
        song.master = master.clone();
        let expected = [master.clone(), kind.clone(), master.clone(), slide.clone()];
        for theme in [&theme, &Theme::built_in()] {
            assert_eq!(backgrounds(&song, theme), expected);
        }
        let themed = apply(&song, &theme);
        // Behind words that are in no box.
        assert_eq!(told(&themed.sections[0]), (vec!["all", "theme"], 1));
        let title = vec!["theme", "all", "titles", "Welcome", ""];
        assert_eq!(told(&themed.sections[1]), (title, 0));
        assert_eq!(told(&themed.sections[2]), (vec!["theme", "all"], 0));
        assert_eq!(told(&themed.sections[3]), (vec!["Bye", ""], 0));
        // The same without a theme, and what was laid out stays so.
        let shown = song.laid_out().into_owned();
        assert_eq!(apply(&song, &Theme::built_in()), shown);
        assert!(shown.masters.is_none());
        assert_eq!(*shown.laid_out(), shown);
        let slides = crate::slides::slides(&song);
        let shown: Vec<_> = slides.into_iter().map(|slide| slide.background).collect();
        assert_eq!(shown, [master.clone(), kind, master, slide]);
        // A picture on a master makes no slide one that is only a picture.
        let mut masters = Masters::built_in().clone();
        let photo = element::tests::picture("Sun.png").fill.map(|f| f.with);
        masters.of_mut(SlideKind::Blank).background = photo.clone();
        let mut on_photo = song.clone();
        on_photo.set_masters(masters);
        let themed = apply(&on_photo, &theme);
        assert_eq!(themed.sections[2].background, photo);
        assert_eq!(told(&themed.sections[2]).0, ["theme"]);
        // A slide that is only a picture stays that.
        let picture = song.sections[0].clone();
        song.sections = vec![Section {
            lyrics: String::new(),
            background: element::tests::picture("Sun.png").fill.map(|f| f.with),
            ..picture
        }];
        assert_eq!(song.laid_out().sections, song.sections);
        assert!(crate::deck::is_deck(&song));
        // Also with a text box on it, as for a theme.
        song.sections[0].elements.add(words("box"));
        assert_eq!(song.laid_out().sections, song.sections);
        song.sections[0].elements = Elements::of_kind(SlideKind::Blank);
        assert!(crate::deck::is_presentation(&song) && !crate::deck::is_deck(&song));
    }

    #[test]
    fn contrast_follows_wcag_and_outlines_separate() {
        assert!((contrast(luminance([255, 255, 255]), luminance([0, 0, 0])) - 21.).abs() < 0.01);
        assert!((contrast(luminance([0, 0, 0]), luminance([0, 0, 0])) - 1.).abs() < 0.01);
        let white_on_yellow = Theme {
            background: Some(Background::color([255, 255, 0])),
            ..Theme::built_in()
        };
        let ratio = low_contrast(&white_on_yellow, luminance([255, 255, 0])).unwrap();
        assert!(ratio < 1.2, "{ratio}");
        assert_eq!(low_contrast(&Theme::built_in(), luminance([0, 0, 0])), None);
        let outlined = Theme {
            format: SlideFormat {
                outline: Some(Outline {
                    enabled: true,
                    color: [0, 0, 0],
                    size: 7,
                    opacity: 100,
                    edge: Default::default(),
                }),
                ..Default::default()
            },
            ..white_on_yellow.clone()
        };
        assert_eq!(low_contrast(&outlined, luminance([255, 255, 0])), None);
        let disabled = Theme {
            format: SlideFormat {
                outline: Some(Outline {
                    enabled: false,
                    color: [0, 0, 0],
                    size: 7,
                    opacity: 100,
                    edge: Default::default(),
                }),
                ..Default::default()
            },
            ..white_on_yellow
        };
        assert!(low_contrast(&disabled, luminance([255, 255, 0])).is_some());
        // White on a dark box says nothing of the yellow around it.
        let mut boxed = disabled;
        boxed.elements = crate::element::tests::rich();
        assert_eq!(low_contrast(&boxed, luminance([255, 255, 0])), None);
        boxed.elements.behind = 0;
        assert!(low_contrast(&boxed, luminance([255, 255, 0])).is_some());
    }

    #[test]
    fn aspect_issues_name_the_visible_effect() {
        let hd = Extent {
            width: 1920,
            height: 1080,
        };
        let four_three = Extent {
            width: 1024,
            height: 768,
        };
        assert_eq!(aspect_issue(hd, hd, Aspect::Stretch), None);
        assert_eq!(
            aspect_issue(
                Extent {
                    width: 1280,
                    height: 720
                },
                hd,
                Aspect::Zoom
            ),
            None
        );
        assert_eq!(
            aspect_issue(four_three, hd, Aspect::Stretch),
            Some(AspectIssue::Distorted(33))
        );
        assert_eq!(
            aspect_issue(four_three, hd, Aspect::Maintain),
            Some(AspectIssue::Bars)
        );
        assert_eq!(
            aspect_issue(four_three, hd, Aspect::Zoom),
            Some(AspectIssue::Cropped(25))
        );
        // A 16:9 image on a 4:3 (landscape) output.
        assert_eq!(
            aspect_issue(hd, four_three, Aspect::Zoom),
            Some(AspectIssue::Cropped(25))
        );
        assert_eq!(
            aspect_issue(
                Extent {
                    width: 0,
                    height: 1
                },
                hd,
                Aspect::Zoom
            ),
            None
        );
    }
}
