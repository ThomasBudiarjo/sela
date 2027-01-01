//! What stands on a slide besides its words (M4-01a, EW8-OBS-116): text boxes,
//! shapes, pictures and a video, each with a place, an order and a style. No GPUI types.
//!
//! Places are pixels of a canvas of 1920 by 1080, as in EasyWorship's Arrange
//! tab. On an output of another shape the canvas is centered and as large as
//! fits, so nothing falls off.
mod edit;
mod kinds;
mod masters;
pub mod paint;
mod pictures;
mod shapes;

use crate::{
    background::{Aspect, Background, Fill, ImageRef, VideoRef},
    format::{self, MAX_OPACITY, SlideFormat},
    i18n::Msg,
    playback::Clip,
    t, videos,
};
pub use edit::{Align, Order, Place, Side};
pub use kinds::{Role, SlideKind};
pub use masters::{Layout, MAX_ENCODED as MAX_MASTERS_ENCODED, Masters, Origin};
pub use pictures::Pictures;
pub use shapes::{Group, Shape};

pub const CANVAS: (u32, u32) = (1920, 1080);
/// Elements of one slide.
pub const MAX_ELEMENTS: usize = 32;
/// Words of one element.
pub const MAX_WORDS: usize = 2048;
pub const MAX_LINES: usize = 32;
/// Encoded size of a slide's elements, checked before decoding.
pub const MAX_ENCODED: usize = 32 * 1024;
/// Furthest a side is from the canvas' corner, and longest a side is.
pub const MAX_PLACE: i32 = 9999;
pub const MIN_SIDE: u32 = 4;
pub const MAX_SIDE: u32 = 4000;
pub const MAX_BORDER: u8 = 100;
pub const MAX_DISTANCE: u8 = 100;

/// Bumped when an older Sela would misread the bytes.
const CODEC: u8 = 1;
/// A slide that says something of its theme's elements: `alone`, `themed`.
const THEME_CODEC: u8 = 2;
/// A slide of a presentation: `kind`, and the `role` of its boxes.
const KIND_CODEC: u8 = 3;

/// Unrotated, in canvas pixels.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Frame {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

impl Frame {
    pub fn is_valid(&self) -> bool {
        let place = -MAX_PLACE..=MAX_PLACE;
        let side = MIN_SIDE..=MAX_SIDE;
        place.contains(&self.left)
            && place.contains(&self.top)
            && side.contains(&self.width)
            && side.contains(&self.height)
    }
}

/// What fills an element, and how much of it is seen.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Filling {
    pub with: Background,
    pub opacity: u8,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Border {
    pub color: [u8; 3],
    pub size: u8,
    pub opacity: u8,
}

/// A mirror image below the element.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Reflection {
    /// How much of the element it shows, in percent.
    pub size: u8,
    pub distance: u8,
    pub blur: u8,
    pub opacity: u8,
}

impl Default for Reflection {
    fn default() -> Self {
        Self {
            size: 50,
            distance: 0,
            blur: 2,
            opacity: 50,
        }
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Element {
    pub shape: Shape,
    /// Its reshape point, in percent (`Shape::adjust`).
    pub adjust: u8,
    pub frame: Frame,
    /// Degrees, clockwise.
    pub rotate: u16,
    /// Mirrored, left to right and upside down. Words stay readable.
    pub flip: (bool, bool),
    pub fill: Option<Filling>,
    pub border: Option<Border>,
    pub shadow: Option<format::Shadow>,
    pub reflection: Option<Reflection>,
    pub opacity: u8,
    pub locked: bool,
    pub words: String,
    /// Of `words`. The margins are inside the box; `None` is `INSET`.
    pub format: SlideFormat,
    /// It came with a theme for this one slide, and goes with the next one.
    pub themed: bool,
    /// Which words of a presentation's slide it holds.
    pub role: Option<Role>,
}

/// Around the words of an element.
pub const INSET: u16 = 12;

impl Element {
    /// A shape as the Shape list puts it on a slide.
    pub fn shape(shape: Shape, frame: Frame) -> Self {
        Self {
            shape,
            adjust: shape.adjust().unwrap_or(0),
            frame,
            rotate: 0,
            flip: (false, false),
            fill: Some(Filling {
                with: Background::color([68, 114, 196]),
                opacity: MAX_OPACITY,
            }),
            border: None,
            shadow: None,
            reflection: None,
            opacity: MAX_OPACITY,
            locked: false,
            words: String::new(),
            format: SlideFormat::default(),
            themed: false,
            role: None,
        }
    }

    /// An empty text box.
    pub fn text(frame: Frame) -> Self {
        Self {
            fill: None,
            ..Self::shape(Shape::Rectangle, frame)
        }
    }

    /// A picture as the Media button puts it on a slide: whole, in its frame.
    pub fn picture(image: ImageRef, frame: Frame) -> Self {
        Self {
            fill: Some(Filling {
                with: Background {
                    fill: Fill::Media(Some(image)),
                    aspect: Aspect::Maintain,
                },
                opacity: MAX_OPACITY,
            }),
            ..Self::shape(Shape::Rectangle, frame)
        }
    }

    /// A video as the Media button puts it on a slide: whole, in its frame, and
    /// played once.
    pub fn film(video: VideoRef, frame: Frame) -> Self {
        let mut element = Self::shape(Shape::Rectangle, frame);
        element.fill = Some(Filling {
            with: Background {
                fill: Fill::Video {
                    video,
                    repeat: false,
                    clip: Clip::default(),
                },
                aspect: Aspect::Maintain,
            },
            opacity: MAX_OPACITY,
        });
        element
    }

    /// The video it shows.
    pub fn video(&self) -> Option<&VideoRef> {
        self.fill.as_ref()?.with.video_ref()
    }

    /// Another file in the place of its own: the style stays, and how a video was
    /// played.
    pub fn replace(&mut self, mut with: Fill) {
        let Some(filling) = &mut self.fill else {
            return;
        };
        if let Fill::Video { repeat, clip, .. } = &mut with {
            if let Fill::Video {
                repeat: before,
                clip: part,
                ..
            } = &filling.with.fill
            {
                (*repeat, clip.level) = (*before, part.level);
            }
            // A video has none.
            self.reflection = None;
        }
        filling.with.fill = with;
    }

    /// The name of the file it shows.
    pub fn file(&self) -> Option<&str> {
        let image = self.image().map(|image| image.name.as_str());
        image.or_else(|| Some(self.video()?.name.as_str()))
    }

    /// The picture it shows.
    pub fn image(&self) -> Option<&ImageRef> {
        self.fill.as_ref()?.with.image_ref()
    }

    pub fn is_valid(&self) -> bool {
        let fill = self.fill.as_ref().is_none_or(|fill| {
            let empty = matches!(fill.with.fill, Fill::None | Fill::Media(None));
            !empty && fill.with.is_valid() && fill.opacity <= MAX_OPACITY
        });
        let border = self
            .border
            .is_none_or(|b| (1..=MAX_BORDER).contains(&b.size) && b.opacity <= MAX_OPACITY);
        let shadow = SlideFormat {
            shadow: self.shadow,
            ..SlideFormat::default()
        };
        let reflection = self.reflection.is_none_or(|r| {
            (1..=100).contains(&r.size)
                && r.distance <= MAX_DISTANCE
                && r.blur <= format::MAX_SHADOW_BLUR
                && r.opacity <= MAX_OPACITY
        });
        self.adjust <= 100
            && self.frame.is_valid()
            && self.rotate < 360
            && fill
            && border
            && shadow.is_valid()
            && reflection
            // Its mirror image would have to be played too.
            && (self.reflection.is_none() || self.video().is_none())
            && self.opacity <= MAX_OPACITY
            && self.words.len() <= MAX_WORDS
            && self.words.split('\n').count() <= MAX_LINES
            && self.format.is_valid()
    }

    fn encode(&self, out: &mut Vec<u8>) {
        out.extend([self.shape as u8, self.adjust]);
        for place in [self.frame.left, self.frame.top] {
            out.extend(place.to_le_bytes());
        }
        for side in [self.frame.width, self.frame.height] {
            out.extend(side.to_le_bytes());
        }
        out.extend(self.rotate.to_le_bytes());
        let flags = [
            self.flip.0,
            self.flip.1,
            self.locked,
            self.fill.is_some(),
            self.border.is_some(),
            self.shadow.is_some(),
            self.reflection.is_some(),
            self.themed,
        ];
        let flags = flags.iter().enumerate();
        out.push(flags.fold(0, |all, (bit, on)| all | u8::from(*on) << bit));
        out.push(self.opacity);
        let blob = |out: &mut Vec<u8>, bytes: &[u8]| {
            out.extend((bytes.len() as u16).to_le_bytes());
            out.extend(bytes);
        };
        if let Some(fill) = &self.fill {
            blob(out, &fill.with.encode());
            out.push(fill.opacity);
        }
        if let Some(border) = &self.border {
            out.extend(border.color);
            out.extend([border.size, border.opacity]);
        }
        if let Some(s) = &self.shadow {
            out.push(u8::from(s.enabled));
            out.extend(s.color);
            out.extend(s.angle.to_le_bytes());
            out.extend([s.offset, s.blur, s.opacity]);
        }
        if let Some(r) = &self.reflection {
            out.extend([r.size, r.distance, r.blur, r.opacity]);
        }
        blob(out, self.words.as_bytes());
        match self.format.is_default() {
            true => blob(out, &[]),
            false => blob(out, &self.format.encode()),
        }
    }

    fn decode(r: &mut Reader) -> Option<Self> {
        let shape = Shape::from_code(r.u8()?)?;
        let adjust = r.u8()?;
        let frame = Frame {
            left: r.i32()?,
            top: r.i32()?,
            width: r.i32()?.try_into().ok()?,
            height: r.i32()?.try_into().ok()?,
        };
        let rotate = r.u16()?;
        let flags = r.u8()?;
        let has = |bit: u8| flags >> bit & 1 == 1;
        Some(Self {
            shape,
            adjust,
            frame,
            rotate,
            flip: (has(0), has(1)),
            locked: has(2),
            themed: has(7),
            role: None,
            opacity: r.u8()?,
            fill: match has(3) {
                true => Some(Filling {
                    with: Background::decode(r.blob()?)?,
                    opacity: r.u8()?,
                }),
                false => None,
            },
            border: match has(4) {
                true => Some(Border {
                    color: r.rgb()?,
                    size: r.u8()?,
                    opacity: r.u8()?,
                }),
                false => None,
            },
            shadow: match has(5) {
                true => Some(format::Shadow {
                    enabled: match r.u8()? {
                        0 => false,
                        1 => true,
                        _ => return None,
                    },
                    color: r.rgb()?,
                    angle: r.u16()?,
                    offset: r.u8()?,
                    blur: r.u8()?,
                    opacity: r.u8()?,
                }),
                false => None,
            },
            reflection: match has(6) {
                true => Some(Reflection {
                    size: r.u8()?,
                    distance: r.u8()?,
                    blur: r.u8()?,
                    opacity: r.u8()?,
                }),
                false => None,
            },
            words: std::str::from_utf8(r.blob()?).ok()?.to_owned(),
            format: match r.blob()? {
                [] => SlideFormat::default(),
                bytes => SlideFormat::decode(bytes)?,
            },
        })
    }
}

/// Says that a slide is shown without this file of an element.
pub fn left_out(name: &str) -> String {
    match videos::extension(name) {
        Some(_) => t!(Msg::ElementVideoMissing, name = name),
        None => t!(Msg::ElementPictureMissing, name = name),
    }
}

/// The elements of a slide, the hindmost first.
#[derive(Clone, Debug, Default, Hash, PartialEq, Eq)]
pub struct Elements {
    pub list: Vec<Element>,
    /// How many of them are behind the slide's own words.
    pub behind: usize,
    /// Those of the theme are not on this slide.
    pub alone: bool,
    /// Of a slide made in the Presentation Editor.
    pub kind: Option<SlideKind>,
}

impl Elements {
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Whether they say something of the theme's elements, which an older Sela
    /// does not know.
    pub fn says_theme(&self) -> bool {
        self.alone || self.says_dressed()
    }

    /// Whether a theme for this one slide put some of them there.
    pub fn says_dressed(&self) -> bool {
        self.list.iter().any(|e| e.themed)
    }

    /// Nothing to store.
    pub fn is_default(&self) -> bool {
        self.is_empty() && !self.alone && self.kind.is_none()
    }

    /// These of a slide together with those of its theme, which are behind them
    /// on each side of the words. Of two videos the slide's own is played.
    pub fn over(&self, theme: &Self) -> Self {
        if self.alone {
            return self.clone();
        }
        let mut all = theme.clone();
        if self.videos() > 0 {
            all.retain(|e| e.video().is_none());
        }
        all.join(self.clone());
        all.kind = self.kind;
        all
    }

    /// Without what a theme for this one slide did.
    pub fn undressed(&self) -> Self {
        let mut own = self.clone();
        own.retain(|e| !e.themed);
        own.alone = false;
        own
    }

    /// With the elements of `theme`, whatever theme the other slides follow.
    pub fn dressed(&self, theme: &Self) -> Self {
        let mut theme = theme.clone();
        for element in &mut theme.list {
            element.themed = true;
        }
        Self {
            alone: true,
            ..self.undressed().over(&theme)
        }
    }

    fn retain(&mut self, keep: impl Fn(&Element) -> bool) {
        self.behind = self.sides()[0].iter().filter(|e| keep(e)).count();
        self.list.retain(keep);
    }

    pub fn is_valid(&self) -> bool {
        self.list.len() <= MAX_ELEMENTS
            && self.behind <= self.list.len()
            // One decoder beside that of the background.
            && self.videos() <= 1
            && Role::ALL.iter().all(|role| {
                let holding = self.list.iter().filter(|e| e.role == Some(*role));
                holding.count() <= 1
            })
            && self.list.iter().all(Element::is_valid)
            && self.encode().len() <= MAX_ENCODED
    }

    /// How many are videos. A slide plays one.
    pub fn videos(&self) -> usize {
        self.list.iter().filter(|e| e.video().is_some()).count()
    }

    /// What fills the one that is a video.
    pub fn film(&self) -> Option<&Background> {
        self.fills().find(|fill| fill.video_ref().is_some())
    }

    /// About what they take in memory.
    pub fn bytes(&self) -> usize {
        let name = |e: &Element| e.file().map_or(0, str::len);
        let of = |e: &Element| std::mem::size_of_val(e) + e.words.len() + name(e);
        self.list.iter().map(of).sum()
    }

    /// How the words of those that have some are written.
    pub fn formats(&self) -> impl Iterator<Item = &SlideFormat> {
        let boxes = self.list.iter().filter(|e| !e.words.trim().is_empty());
        boxes.map(|element| &element.format)
    }

    /// Adds those of another slide, in front of these but on the same side of
    /// the words.
    pub fn join(&mut self, mut other: Self) {
        let front = other.list.split_off(other.behind.min(other.list.len()));
        let at = self.behind;
        self.behind += other.list.len();
        self.list.splice(at..at, other.list);
        self.list.extend(front);
    }

    /// Those behind the words, and those in front of them.
    pub fn sides(&self) -> [&[Element]; 2] {
        let (behind, front) = self.list.split_at(self.behind.min(self.list.len()));
        [behind, front]
    }

    /// What fills them, for whoever looks after the files of a slide.
    pub fn fills(&self) -> impl Iterator<Item = &Background> {
        self.list
            .iter()
            .filter_map(|e| Some(&e.fill.as_ref()?.with))
    }

    pub fn fills_mut(&mut self) -> impl Iterator<Item = &mut Background> {
        let list = self.list.iter_mut();
        list.filter_map(|e| Some(&mut e.fill.as_mut()?.with))
    }

    /// Whether a slide of a presentation says what it is, which an older Sela
    /// does not know.
    pub fn says_kind(&self) -> bool {
        self.kind.is_some() || self.list.iter().any(|e| e.role.is_some())
    }

    /// The first that can hold them.
    fn codec(&self) -> u8 {
        match (self.says_kind(), self.says_theme()) {
            (true, _) => KIND_CODEC,
            (false, true) => THEME_CODEC,
            (false, false) => CODEC,
        }
    }

    /// Canonical bytes. Callers store nothing for a slide without elements.
    pub fn encode(&self) -> Vec<u8> {
        let codec = self.codec();
        let mut out = vec![codec, self.list.len() as u8, self.behind as u8];
        if codec >= THEME_CODEC {
            out.push(self.alone.into());
        }
        if codec >= KIND_CODEC {
            out.push(self.kind.map_or(0, SlideKind::code));
        }
        for element in &self.list {
            element.encode(&mut out);
            if codec >= KIND_CODEC {
                out.push(element.role.map_or(0, Role::code));
            }
        }
        out
    }

    /// Strict inverse of `encode`: what is unknown, left over, out of range or
    /// empty is refused.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_ENCODED {
            return None;
        }
        let mut r = Reader(bytes);
        let codec = r.u8()?;
        if !(CODEC..=KIND_CODEC).contains(&codec) {
            return None;
        }
        let count = usize::from(r.u8()?);
        let behind = usize::from(r.u8()?);
        let alone = match codec {
            CODEC => false,
            _ => match r.u8()? {
                0 => false,
                1 => true,
                _ => return None,
            },
        };
        let kind = match codec {
            KIND_CODEC => match r.u8()? {
                0 => None,
                code => Some(SlideKind::from_code(code)?),
            },
            _ => None,
        };
        if count > MAX_ELEMENTS {
            return None;
        }
        let list = (0..count).map(|_| {
            let mut element = Element::decode(&mut r)?;
            if codec == KIND_CODEC {
                element.role = match r.u8()? {
                    0 => None,
                    code => Some(Role::from_code(code)?),
                };
            }
            Some(element)
        });
        let elements = Self {
            list: list.collect::<Option<_>>()?,
            behind,
            alone,
            kind,
        };
        let canonical = elements.codec() == codec;
        (r.0.is_empty() && canonical && !elements.is_default() && elements.is_valid())
            .then_some(elements)
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn rgb(&mut self) -> Option<[u8; 3]> {
        self.take(3)?.try_into().ok()
    }
    fn blob(&mut self) -> Option<&'a [u8]> {
        let len = usize::from(self.u16()?);
        self.take(len)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::format::{Margins, Shadow, Size};

    pub(crate) const FRAME: Frame = Frame {
        left: 480,
        top: 270,
        width: 960,
        height: 540,
    };

    /// One of everything.
    pub(crate) fn rich() -> Elements {
        let banner = Element {
            adjust: 40,
            rotate: 359,
            flip: (true, false),
            border: Some(Border {
                color: [1, 2, 3],
                size: 8,
                opacity: 90,
            }),
            shadow: Some(Shadow {
                enabled: true,
                color: [4, 5, 6],
                angle: 315,
                offset: 10,
                blur: 5,
                opacity: 60,
            }),
            reflection: Some(Reflection::default()),
            opacity: 80,
            locked: true,
            words: "Selamat datang\nüç".into(),
            format: SlideFormat {
                font: Some("Inter".into()),
                size: Some(Size::Fixed(60)),
                margins: Some(Margins::default()),
                ..SlideFormat::default()
            },
            ..Element::shape(
                Shape::Ribbon,
                Frame {
                    left: -30,
                    top: -9999,
                    width: 4,
                    height: 4000,
                },
            )
        };
        Elements {
            kind: Default::default(),
            list: vec![
                Element::shape(Shape::Ellipse, FRAME),
                banner,
                Element::text(FRAME),
            ],
            behind: 1,
            alone: false,
        }
    }

    #[test]
    fn elements_round_trip_and_damage_is_refused() {
        let elements = rich();
        assert!(elements.is_valid());
        let bytes = elements.encode();
        assert_eq!(Elements::decode(&bytes), Some(elements));
        for len in 0..bytes.len() {
            assert_eq!(Elements::decode(&bytes[..len]), None, "{len}");
        }
        assert_eq!(Elements::decode(&[&bytes[..], &[0]].concat()), None);
        assert_eq!(Elements::decode(&[CODEC, 0, 0]), None, "none is not stored");
        for (at, bad) in [(0, 9), (2, 4), (3, 250)] {
            let mut bytes = bytes.clone();
            bytes[at] = bad;
            assert_eq!(Elements::decode(&bytes), None, "{at}");
        }
    }

    #[test]
    fn what_a_slide_says_of_its_theme_is_stored_only_when_it_does() {
        assert_eq!(rich().encode()[0], CODEC, "an older Sela reads these");
        let alone = Elements {
            alone: true,
            ..Elements::default()
        };
        assert!(alone.is_empty() && !alone.is_default());
        let mut dressed = rich();
        dressed.list[1].themed = true;
        for elements in [alone, dressed, rich().dressed(&rich())] {
            let bytes = elements.encode();
            assert_eq!(bytes[0], THEME_CODEC);
            assert_eq!(Elements::decode(&bytes), Some(elements));
            for len in 0..bytes.len() {
                assert_eq!(Elements::decode(&bytes[..len]), None, "{len}");
            }
            let mut older = bytes.clone();
            older[0] = CODEC;
            assert_eq!(Elements::decode(&older), None);
            let mut damaged = bytes;
            damaged[3] = 2;
            assert_eq!(Elements::decode(&damaged), None);
        }
        // Nothing said is the first codec.
        assert_eq!(Elements::decode(&[THEME_CODEC, 0, 0, 0]), None);
        let mut idle = rich().encode();
        idle[0] = THEME_CODEC;
        idle.insert(3, 0);
        assert_eq!(Elements::decode(&idle), None);
    }

    #[test]
    fn a_slide_is_dressed_by_one_theme_at_a_time() {
        let one = |words: &str, behind| Elements {
            kind: Default::default(),
            list: vec![Element {
                words: words.into(),
                ..Element::text(FRAME)
            }],
            behind,
            alone: false,
        };
        let words = |elements: &Elements| -> Vec<String> {
            elements.list.iter().map(|e| e.words.clone()).collect()
        };
        let own = one("own", 1);
        let first = own.dressed(&one("first", 1));
        assert_eq!(
            (words(&first), first.behind),
            (vec!["first".into(), "own".into()], 2)
        );
        let second = first.dressed(&one("second", 0));
        assert_eq!(
            (words(&second), second.behind),
            (vec!["own".into(), "second".into()], 1)
        );
        // It has those of that theme, not those of the item's.
        assert_eq!(second.over(&one("item", 1)), second);
        assert_eq!(second.undressed(), own);
        let bare = second.dressed(&Elements::default());
        assert!(bare.alone && words(&bare) == ["own"]);
    }

    /// Masters with a picture `all` and words on the Master, and a picture `blank`
    /// behind blank slides.
    pub(crate) fn masters(all: ImageRef, blank: ImageRef) -> Masters {
        let own = Masters::built_in();
        let mut elements = own.elements(None).clone();
        elements.add(Element::picture(all, FRAME));
        let mut words = Element::text(FRAME);
        words.words = "Church".into();
        words.format.font = Some("Font of the master".into());
        elements.add(words);
        elements.boxes_in_front(None);
        let mut masters = own.with(None, elements);
        masters.of_mut(SlideKind::Blank).background = Some(Background::image(blank));
        masters
    }

    pub(crate) fn film(name: &str) -> Element {
        let video = crate::background::tests::video(name, true);
        Element::film(video.video_ref().unwrap().clone(), FRAME)
    }

    pub(crate) fn picture(name: &str) -> Element {
        let image = ImageRef {
            name: name.into(),
            sha256: [7; 32],
        };
        Element::picture(image, FRAME)
    }

    #[test]
    fn a_video_in_the_place_of_a_picture_has_no_reflection() {
        let mut element = picture("Sun.png");
        element.reflection = Some(Reflection::default());
        element.replace(film("Waves.mp4").fill.unwrap().with.fill);
        assert_eq!(element.file(), Some("Waves.mp4"));
        assert!(element.is_valid());
    }

    #[test]
    fn pictures_and_one_video_are_stored_and_unsafe_names_are_not() {
        let one = |element: Element| Elements {
            kind: Default::default(),
            list: vec![element],
            behind: 0,
            alone: false,
        };
        let sun = one(picture("Sun ☀.png"));
        assert_eq!(Elements::decode(&sun.encode()), Some(sun.clone()));
        assert!(!one(picture("../sun.png")).is_valid());
        let mut empty = picture("a.png");
        empty.fill.as_mut().unwrap().with.fill = Fill::Media(None);
        assert!(!empty.is_valid());
        let mut waves = film("Waves.mp4");
        if let Fill::Video { repeat, clip, .. } = &mut waves.fill.as_mut().unwrap().with.fill {
            (*repeat, clip.level.percent) = (true, 30);
        }
        let mut both = one(waves.clone());
        both.list.push(picture("Sun.png"));
        assert_eq!(Elements::decode(&both.encode()), Some(both.clone()));
        assert_eq!(both.film(), both.list[0].fill.as_ref().map(|f| &f.with));
        both.list.push(film("Fire.mp4"));
        assert!(!both.is_valid(), "one is played");
        waves.reflection = Some(Reflection::default());
        assert!(!waves.is_valid());
        assert!(!film("../waves.mp4").is_valid());
        // As many as a slide holds, with the longest names.
        let long = picture(&format!("{}.png", "a".repeat(251)));
        let full = Elements {
            kind: Default::default(),
            list: vec![long; MAX_ELEMENTS],
            behind: 3,
            alone: false,
        };
        assert!(full.is_valid());
    }

    #[test]
    fn values_out_of_range_are_refused() {
        type Spoil = fn(&mut Element);
        let bad: [Spoil; 10] = [
            |e| e.frame.width = 0,
            |e| e.frame.height = 4001,
            |e| e.frame.left = 10_000,
            |e| e.rotate = 360,
            |e| e.opacity = 101,
            |e| e.words = "a".repeat(MAX_WORDS + 1),
            |e| e.words = "\n".repeat(MAX_LINES),
            |e| e.fill.as_mut().unwrap().opacity = 101,
            |e| e.fill.as_mut().unwrap().with.fill = Fill::None,
            |e| {
                e.border = Some(Border {
                    color: [0; 3],
                    size: 0,
                    opacity: 100,
                })
            },
        ];
        for (at, spoil) in bad.into_iter().enumerate() {
            let mut elements = rich();
            spoil(&mut elements.list[0]);
            assert!(!elements.is_valid(), "{at}");
            assert_eq!(Elements::decode(&elements.encode()), None, "{at}");
        }
        let mut titles = rich();
        titles.list = vec![Element::text(FRAME); 2];
        titles.list[0].role = Some(Role::Title);
        assert!(titles.is_valid());
        titles.list[1].role = Some(Role::Title);
        assert!(!titles.is_valid());
        let mut many = rich();
        many.list = vec![many.list[0].clone(); MAX_ELEMENTS + 1];
        assert!(!many.is_valid());
    }
}
