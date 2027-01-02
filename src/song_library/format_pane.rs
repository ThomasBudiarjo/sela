//! Song Editor Format pane: the Slide tab's Background section
//! (EW8-OBS-032, 037..043) and the Text › Style subset of EasyWorship's
//! Format inspector (EW8-OBS-027..029). Formatting and backgrounds are per
//! slide (EW8-OBS-033, 041); every change is one whole-document undo step, a
//! whole slider or dial drag included. Original GPUI code on GPUI primitives
//! only.
use super::canvas::{Grip, Run};
use super::element_pane::{ROW, shape_name};
use super::*;
use crate::ui::theme::{self, ACCENT, BORDER, FAINT};
use sela::background::{Background, Fill, VideoRef};
use sela::element::{MAX_BORDER, MAX_DISTANCE, MAX_PLACE, MAX_SIDE, MIN_SIDE};
use sela::format::{
    Align, MAX_FIXED_SIZE, MAX_OPACITY, MAX_OUTLINE_SIZE, MAX_SHADOW_BLUR, MAX_SHADOW_OFFSET,
    Outline, Shadow, Size, SlideFormat, VAlign,
};
use sela::storage::MediaFile;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

pub(super) const WIDTH: f32 = 284.;
const TAB: isize = 1000;
/// The tabs of an element, after the margins of a theme.
const ELEMENT: isize = 200;
/// EW8-OBS-029 theme values; a slide that turns Outline or Shadow on starts
/// from these.
pub(super) const OUTLINE: Outline = Outline {
    enabled: true,
    color: [0, 0, 0],
    size: 7,
    opacity: 100,
    edge: sela::format::LineEdge::OUTER,
};
pub(super) const SHADOW: Shadow = Shadow {
    enabled: true,
    color: [0, 0, 0],
    angle: 315,
    offset: 18,
    blur: 9,
    opacity: 90,
};
const WHITE: [u8; 3] = [255, 255, 255];
/// "Do not auto size text" starts from the fitted size (EW8-OBS-028); this
/// stands in until the preview of the current slide has landed.
pub(super) const FALLBACK_SIZE: u16 = 72;
/// A▾/A▴ step in 1080-reference px. EW's step is unobserved (Sela choice).
pub(super) const SIZE_STEP: u16 = 2;
const BUNDLED: &str = "DejaVu Sans";
/// EW's first Color Fill (EW8-OBS-038).
pub(super) const COLOR_FILL: [u8; 3] = [0, 0, 255];
/// Media picker thumbnails: 20 KiB each, at most `MEDIA_THUMBS` of them.
const MEDIA_THUMB: Extent = Extent {
    width: 96,
    height: 54,
};
const MEDIA_THUMBS: usize = 256;

actions!(
    format_pane,
    [
        MenuUp,
        MenuDown,
        MenuConfirm,
        MenuDismiss,
        StepDown,
        StepUp,
        MenuPreviousCategory,
        MenuNextCategory,
        MenuExtendUp,
        MenuExtendDown
    ]
);

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", MenuUp, Some("SelaMenu")),
        KeyBinding::new("down", MenuDown, Some("SelaMenu")),
        KeyBinding::new("shift-up", MenuExtendUp, Some("SelaMenu")),
        KeyBinding::new("shift-down", MenuExtendDown, Some("SelaMenu")),
        KeyBinding::new("enter", MenuConfirm, Some("SelaMenu")),
        KeyBinding::new("escape", MenuDismiss, Some("SelaMenu")),
        // Select Media… categories (Videos, Images) from the keyboard.
        KeyBinding::new("left", MenuPreviousCategory, Some("SelaMenu")),
        KeyBinding::new("right", MenuNextCategory, Some("SelaMenu")),
        KeyBinding::new("left", StepDown, Some("SelaSlider")),
        KeyBinding::new("down", StepDown, Some("SelaSlider")),
        KeyBinding::new("right", StepUp, Some("SelaSlider")),
        KeyBinding::new("up", StepUp, Some("SelaSlider")),
    ]);
}

/// Numeric settings with a number field (and mostly a slider or dial): of the
/// words first, then those of an element of the slide (`element_pane`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Num {
    Size,
    OutlineSize,
    OutlineOpacity,
    Angle,
    Offset,
    Blur,
    ShadowOpacity,
    FillOpacity,
    BorderSize,
    BorderOpacity,
    DropAngle,
    DropOffset,
    DropBlur,
    DropOpacity,
    MirrorSize,
    MirrorDistance,
    MirrorBlur,
    MirrorOpacity,
    Opacity,
    Left,
    Top,
    Width,
    Height,
    Rotate,
    /// Of a video.
    Volume,
}
const COUNT: usize = 25;
pub(super) const NUMS: [Num; COUNT] = [
    Num::Size,
    Num::OutlineSize,
    Num::OutlineOpacity,
    Num::Angle,
    Num::Offset,
    Num::Blur,
    Num::ShadowOpacity,
    Num::FillOpacity,
    Num::BorderSize,
    Num::BorderOpacity,
    Num::DropAngle,
    Num::DropOffset,
    Num::DropBlur,
    Num::DropOpacity,
    Num::MirrorSize,
    Num::MirrorDistance,
    Num::MirrorBlur,
    Num::MirrorOpacity,
    Num::Opacity,
    Num::Left,
    Num::Top,
    Num::Width,
    Num::Height,
    Num::Rotate,
    Num::Volume,
];

impl Num {
    fn index(self) -> usize {
        self as usize
    }
    /// Of an element, not of words.
    pub(super) fn of_element(self) -> bool {
        self as usize > Num::ShadowOpacity as usize
    }
    pub(super) fn range(self) -> (i32, i32) {
        match self {
            Num::Size => (1, MAX_FIXED_SIZE.into()),
            Num::OutlineSize => (1, MAX_OUTLINE_SIZE.into()),
            Num::OutlineOpacity
            | Num::ShadowOpacity
            | Num::FillOpacity
            | Num::BorderOpacity
            | Num::DropOpacity
            | Num::MirrorOpacity
            | Num::Opacity => (0, MAX_OPACITY.into()),
            Num::Angle | Num::DropAngle | Num::Rotate => (0, 359),
            Num::Offset | Num::DropOffset => (0, MAX_SHADOW_OFFSET.into()),
            Num::Blur | Num::DropBlur | Num::MirrorBlur => (0, MAX_SHADOW_BLUR.into()),
            Num::BorderSize => (1, MAX_BORDER.into()),
            Num::MirrorSize => (1, 100),
            Num::Volume => (0, 100),
            Num::MirrorDistance => (0, MAX_DISTANCE.into()),
            Num::Left | Num::Top => (-MAX_PLACE, MAX_PLACE),
            Num::Width | Num::Height => (MIN_SIDE as i32, MAX_SIDE as i32),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Num::Size => t!(Msg::NumSize),
            Num::OutlineSize => t!(Msg::NumOutlineSize),
            Num::OutlineOpacity => t!(Msg::NumOutlineOpacity),
            Num::Angle | Num::DropAngle => t!(Msg::NumShadowAngle),
            Num::Offset | Num::DropOffset => t!(Msg::NumShadowOffset),
            Num::Blur | Num::DropBlur => t!(Msg::NumShadowBlur),
            Num::ShadowOpacity | Num::DropOpacity => t!(Msg::NumShadowOpacity),
            Num::FillOpacity => t!(Msg::NumFillOpacity),
            Num::BorderSize => t!(Msg::NumBorderSize),
            Num::BorderOpacity => t!(Msg::NumBorderOpacity),
            Num::MirrorSize => t!(Msg::NumReflectionSize),
            Num::MirrorDistance => t!(Msg::NumReflectionDistance),
            Num::MirrorBlur => t!(Msg::NumReflectionBlur),
            Num::MirrorOpacity => t!(Msg::NumReflectionOpacity),
            Num::Opacity => t!(Msg::ElementOpacity),
            Num::Left => t!(Msg::MarginLeft),
            Num::Top => t!(Msg::MarginTop),
            Num::Width => t!(Msg::ElementWidth),
            Num::Height => t!(Msg::ElementHeight),
            Num::Rotate => t!(Msg::ElementRotate),
            Num::Volume => t!(Msg::OutputVolume),
        }
    }
    /// The shown value: the slide's own, else what the setting would turn on
    /// with (the fitted size, EW8-OBS-029 theme values).
    pub(super) fn get(self, f: &SlideFormat, fitted: u16) -> i32 {
        let o = f.outline.unwrap_or(OUTLINE);
        let s = f.shadow.unwrap_or(SHADOW);
        match self {
            Num::Size => match f.size {
                Some(Size::Fixed(n)) => n.into(),
                _ => fitted.into(),
            },
            Num::OutlineSize => o.size.into(),
            Num::OutlineOpacity => o.opacity.into(),
            Num::Angle => s.angle.into(),
            Num::Offset => s.offset.into(),
            Num::Blur => s.blur.into(),
            _ => s.opacity.into(),
        }
    }
    /// Callers keep `v` inside `range`.
    pub(super) fn set(self, f: &mut SlideFormat, v: i32) {
        let byte = v.clamp(0, u8::MAX.into()) as u8;
        match self {
            Num::Size => f.size = Some(Size::Fixed(v as u16)),
            Num::OutlineSize | Num::OutlineOpacity => {
                let mut o = f.outline.unwrap_or(OUTLINE);
                if self == Num::OutlineSize {
                    o.size = byte;
                } else {
                    o.opacity = byte;
                }
                f.outline = Some(o);
            }
            _ => {
                let mut s = f.shadow.unwrap_or(SHADOW);
                match self {
                    Num::Angle => s.angle = v as u16,
                    Num::Offset => s.offset = byte,
                    Num::Blur => s.blur = byte,
                    _ => s.opacity = byte,
                }
                f.shadow = Some(s);
            }
        }
    }
    /// Size edits need "Do not auto size text"; outline and shadow values
    /// need their effect turned on, as in EW's disabled controls.
    pub(super) fn enabled(self, f: &SlideFormat) -> bool {
        match self {
            Num::Size => matches!(f.size, Some(Size::Fixed(_))),
            Num::OutlineSize | Num::OutlineOpacity => f.outline.is_some_and(|o| o.enabled),
            _ => f.shadow.is_some_and(|s| s.enabled),
        }
    }
    fn step(self, value: i32, up: bool) -> i32 {
        let (lo, hi) = self.range();
        match (self, up) {
            (Num::Angle | Num::DropAngle | Num::Rotate, true) => (value + 1) % 360,
            (Num::Angle | Num::DropAngle | Num::Rotate, false) => (value + 359) % 360,
            (_, true) => (value + 1).min(hi),
            (_, false) => (value - 1).max(lo),
        }
    }
    /// Layout-order tab index of the slider (or dial) and the number field.
    fn tabs(self) -> (isize, isize) {
        let base = match self {
            Num::Size => 1,
            Num::OutlineSize => 17,
            Num::OutlineOpacity => 19,
            Num::Angle => 23,
            Num::Offset => 25,
            Num::Blur => 27,
            Num::ShadowOpacity => 29,
            Num::FillOpacity => ELEMENT + 2,
            Num::BorderSize => ELEMENT + 6,
            Num::BorderOpacity => ELEMENT + 8,
            Num::DropAngle => ELEMENT + 12,
            Num::DropOffset => ELEMENT + 14,
            Num::DropBlur => ELEMENT + 16,
            Num::DropOpacity => ELEMENT + 18,
            Num::MirrorSize => ELEMENT + 21,
            Num::MirrorDistance => ELEMENT + 23,
            Num::MirrorBlur => ELEMENT + 25,
            Num::MirrorOpacity => ELEMENT + 27,
            Num::Opacity => ELEMENT + 29,
            Num::Left => ELEMENT + 40,
            Num::Width => ELEMENT + 42,
            Num::Top => ELEMENT + 44,
            Num::Height => ELEMENT + 46,
            Num::Rotate => ELEMENT + 49,
            Num::Volume => -3,
        };
        (TAB + base, TAB + base + 1)
    }
}

/// The color settings. `Background` is the slide's Color Fill, which lives
/// on the section rather than its format, and the last three are those of an
/// element: `Library::color_of` and `pick_color` handle them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Text,
    Outline,
    Shadow,
    Background,
    Fill,
    Border,
    Drop,
}
impl Pick {
    pub(super) fn get(self, f: &SlideFormat) -> [u8; 3] {
        match self {
            Pick::Text => f.color.unwrap_or(WHITE),
            Pick::Outline => f.outline.unwrap_or(OUTLINE).color,
            Pick::Shadow => f.shadow.unwrap_or(SHADOW).color,
            _ => COLOR_FILL,
        }
    }
    pub(super) fn set(self, f: &mut SlideFormat, color: [u8; 3]) {
        match self {
            Pick::Text => f.color = Some(color),
            Pick::Outline => {
                f.outline = Some(Outline {
                    color,
                    ..f.outline.unwrap_or(OUTLINE)
                })
            }
            Pick::Shadow => {
                f.shadow = Some(Shadow {
                    color,
                    ..f.shadow.unwrap_or(SHADOW)
                })
            }
            _ => {}
        }
    }
    fn enabled(self, f: &SlideFormat) -> bool {
        match self {
            Pick::Outline => f.outline.is_some_and(|o| o.enabled),
            Pick::Shadow => f.shadow.is_some_and(|s| s.enabled),
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Menu {
    Font,
    Size,
    Color(Pick),
    Outline,
    Shadow,
    Fill,
    Aspect,
    /// Select Media…: the profile's files and Import…. With one of them chosen
    /// on the slide, Replace Media….
    Media,
    /// The toolbar's Media button: the same list for a new element.
    Insert,
    ElementFill,
    Border,
    Drop,
    Mirror,
    /// The toolbar's Shape list (`element_pane`).
    Shapes,
    /// The toolbar's Scripture list (`verse_pane`), which has its own rows.
    Verses,
    /// The toolbar's Theme list of a presentation (`theme_list`).
    Kinds,
    /// How a slide gives way to the next (`times_pane`).
    Advance,
}

/// EW8-OBS-027: the Slide pane, and a Text tab beside it for the slide's
/// text. Of a chosen element: Style, Text and Arrange (EW8-OBS-116).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Slide,
    Text,
    Style,
    /// In the place of Text, for a picture or a video.
    Media,
    Arrange,
}

/// What a file from the list is for. It is read first, and by then another slide
/// or element may be chosen; it is not put there. Places in the list of elements
/// change meanwhile, so an element is known by what it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// Of the slide or master, whether that was in the Layouts tab, and whether
    /// all slides were selected.
    Background(Option<SectionId>, bool, bool),
    New(SectionId),
    Element(SectionId, Box<sela::element::Element>),
}

/// Fill ▾ rows (EW8-OBS-038). `Master` is Sela's: a slide following the
/// song master (EW has no reset, EW8-OBS-041); it is not offered while
/// editing the master itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FillChoice {
    Master,
    None,
    Color,
    Gradient,
    Media,
}
impl FillChoice {
    pub(super) fn rows(master: bool) -> &'static [FillChoice] {
        use FillChoice::*;
        if master {
            &[None, Color, Gradient, Media]
        } else {
            &[Master, None, Color, Gradient, Media]
        }
    }
    fn label(self) -> &'static str {
        match self {
            FillChoice::Master => t!(Msg::SongMaster),
            FillChoice::None => t!(Msg::FillNone),
            FillChoice::Color => t!(Msg::FillColor),
            FillChoice::Gradient => t!(Msg::FillGradient),
            FillChoice::Media => t!(Msg::FillMedia),
        }
    }
    /// What `shown` displays as; `None` when the targets differ.
    pub(super) fn of(shown: &Shown, master: bool) -> Option<FillChoice> {
        match shown {
            Shown::Mixed => None,
            Shown::Own(None) if master => Some(FillChoice::None),
            Shown::Own(None) => Some(FillChoice::Master),
            Shown::Own(Some(b)) => Some(match b.fill {
                Fill::None => FillChoice::None,
                Fill::Color(_) => FillChoice::Color,
                Fill::Media(_) | Fill::Video { .. } => FillChoice::Media,
            }),
        }
    }
    /// The background choosing this row gives, from the shown one: a new
    /// Color Fill starts blue and a new Media Fill without an image
    /// (EW8-OBS-038); the current color, image and aspect stay otherwise.
    /// No master is the same as a master with no fill.
    pub(super) fn apply(self, shown: &Shown, master: bool) -> Option<Background> {
        let current = match shown {
            Shown::Own(Some(b)) => Some(b.clone()),
            _ => None,
        };
        let aspect = current.as_ref().map(|b| b.aspect).unwrap_or_default();
        let fill = match (self, current.map(|b| b.fill)) {
            (FillChoice::Master | FillChoice::Gradient, _) => return None,
            (FillChoice::None, _) if master => return None,
            (FillChoice::None, _) => Fill::None,
            (FillChoice::Color, Some(Fill::Color(rgb))) => Fill::Color(rgb),
            (FillChoice::Color, _) => Fill::Color(COLOR_FILL),
            (FillChoice::Media, Some(Fill::Media(image))) => Fill::Media(image),
            (FillChoice::Media, Some(video @ Fill::Video { .. })) => video,
            (FillChoice::Media, _) => Fill::Media(None),
        };
        Some(Background { fill, aspect })
    }
}

/// The background the Slide pane shows: the master while editing it, else
/// the caret slide's own, or `Mixed` when a whole-song selection holds
/// different ones (EW shows blank values then, EW8-OBS-042).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    Mixed,
    Own(Option<Background>),
}

pub(super) const ASPECTS: [Aspect; 3] = [Aspect::Maintain, Aspect::Stretch, Aspect::Zoom];

fn aspect_label(aspect: Aspect) -> &'static str {
    match aspect {
        Aspect::Maintain => t!(Msg::AspectMaintain),
        Aspect::Stretch => t!(Msg::AspectStretch),
        Aspect::Zoom => t!(Msg::AspectZoom),
    }
}

/// The image name without its extension, as EW's picker shows it
/// (EW8-OBS-039).
pub(super) fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// Select Media… categories (EW8-OBS-039 lists Videos first, then Images;
/// Feeds and collections are not built).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MediaKind {
    #[default]
    Videos,
    Images,
}

/// A file from the list, read.
enum Picked {
    Image(ImageRef),
    Video(VideoRef),
}

impl Picked {
    fn fill(self) -> Fill {
        match self {
            Self::Image(image) => Fill::Media(Some(image)),
            Self::Video(video) => Fill::Video {
                video,
                repeat: false,
                clip: Default::default(),
            },
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Image(image) => &image.name,
            Self::Video(video) => &video.name,
        }
    }
}

impl MediaKind {
    /// Of a file on a slide.
    pub(super) fn of(element: &sela::element::Element) -> Self {
        match element.video() {
            Some(_) => Self::Videos,
            None => Self::Images,
        }
    }
}

/// What the operator calls a file: its title in the Media tab (M2-06).
fn media_title(kind: MediaKind, name: &str, cx: &App) -> String {
    let file = match kind {
        MediaKind::Videos => MediaFile::Video(name.to_owned()),
        MediaKind::Images => MediaFile::Image(name.to_owned()),
    };
    match cx.try_global::<super::MediaTitles>() {
        Some(titles) => titles.0.title(&file).to_owned(),
        None => file.title().to_owned(),
    }
}

/// Profile videos or images for Select Media…, listed and thumbnailed off
/// the UI thread one job at a time.
#[derive(Default)]
pub(super) struct Media {
    /// The category listed in `names`.
    pub(super) kind: MediaKind,
    /// `None` until listed; the error text when listing failed.
    pub(super) names: Option<Result<Vec<String>, String>>,
    /// By name, for the first `MEDIA_THUMBS` names; `None` = unreadable.
    pub(super) thumbs: HashMap<String, Option<Arc<RenderImage>>>,
    pub(super) task: Option<Task<()>>,
    /// The Import… running from this picker: one at a time (the Busy
    /// bound), shown in the status line, and the Import row turns into
    /// Cancel import for a video.
    pub(super) importing: Option<MediaImport>,
}

/// One Select Media… import in progress. Dropping it (the import ended,
/// or the editor window closed and took the pane with it) cancels a video
/// copy still running, so nothing keeps copying for a closed editor.
pub(super) struct MediaImport {
    pub(super) name: String,
    pub(super) kind: MediaKind,
    cancel: Arc<AtomicBool>,
}

impl MediaImport {
    pub(super) fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    pub(super) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    /// The flag the copy polls between chunks (tests watch it too).
    #[cfg(test)]
    pub(super) fn flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    #[cfg(test)]
    pub(super) fn new(name: &str, kind: MediaKind) -> Self {
        Self {
            name: name.into(),
            kind,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Drop for MediaImport {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Why a Select Media… import did not add a file.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum MediaImportError {
    Cancelled,
    Failed(String),
}

/// Copies `path` into the profile like the Media tab's import: an image
/// directly, a video after FFmpeg probed it, in chunks that stop once
/// `cancel` is set. Blocks: background threads only.
pub(super) fn import_media_file(
    kind: MediaKind,
    profile: &std::path::Path,
    path: &std::path::Path,
    tools: Option<sela::media::decode::Tools>,
    cancel: &AtomicBool,
) -> Result<String, MediaImportError> {
    match kind {
        MediaKind::Images => {
            sela::images::import(profile, path).map_err(|e| MediaImportError::Failed(e.to_string()))
        }
        MediaKind::Videos => {
            let tools = tools.ok_or_else(|| {
                MediaImportError::Failed(sela::videos::Error::Unavailable.message())
            })?;
            sela::videos::import(profile, path, &tools, &mut || {
                cancel.load(Ordering::Acquire)
            })
            .map(|imported| imported.name)
            .map_err(|error| match error {
                sela::videos::Error::Cancelled => MediaImportError::Cancelled,
                error => MediaImportError::Failed(error.message()),
            })
        }
    }
}

/// Focusable pane buttons, in layout order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ctl {
    Font,
    Size,
    SizeDown,
    SizeUp,
    Color,
    Bold,
    Italic,
    Underline,
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
    OutlineType,
    OutlineColor,
    ShadowMode,
    ShadowColor,
    TabSlide,
    TabText,
    Fill,
    BackgroundColor,
    SelectMedia,
    Aspect,
    Repeat,
    EditLayouts,
    TabStyle,
    TabArrange,
    ElementFill,
    FillColor,
    Border,
    BorderColor,
    Drop,
    DropColor,
    Mirror,
    Back,
    Front,
    Backward,
    Forward,
    AlignLeft,
    AlignCenter,
    AlignRight,
    AlignTop,
    AlignMiddle,
    AlignBottom,
    Keep,
    FlipAcross,
    FlipDown,
    Lock,
    Unlock,
    TabMedia,
    // Of the other panes (`times_pane`).
    Advance,
    LoopSlide,
    TimeAll,
    LoopPresentation,
}
const CTLS: usize = 55;
impl Ctl {
    fn tab(self) -> isize {
        TAB + match self {
            Ctl::Font => 0,
            Ctl::Size => 2,
            Ctl::SizeDown => 3,
            Ctl::SizeUp => 4,
            Ctl::Color => 5,
            Ctl::Bold => 6,
            Ctl::Italic => 7,
            Ctl::Underline => 8,
            Ctl::Left => 9,
            Ctl::Center => 10,
            Ctl::Right => 11,
            Ctl::Top => 12,
            Ctl::Middle => 13,
            Ctl::Bottom => 14,
            Ctl::OutlineType => 15,
            Ctl::OutlineColor => 16,
            Ctl::ShadowMode => 21,
            Ctl::ShadowColor => 22,
            // The tabs come first; the Slide tab's controls follow them.
            Ctl::TabSlide => -10,
            Ctl::TabText | Ctl::TabMedia => -9,
            Ctl::Fill => -8,
            Ctl::BackgroundColor => -7,
            Ctl::SelectMedia => -6,
            Ctl::Aspect => -5,
            Ctl::Repeat => -4,
            Ctl::EditLayouts => -3,
            Ctl::TabStyle => -10,
            Ctl::TabArrange => -8,
            Ctl::ElementFill => ELEMENT,
            Ctl::FillColor => ELEMENT + 1,
            Ctl::Border => ELEMENT + 4,
            Ctl::BorderColor => ELEMENT + 5,
            Ctl::Drop => ELEMENT + 10,
            Ctl::DropColor => ELEMENT + 11,
            Ctl::Mirror => ELEMENT + 20,
            Ctl::Back
            | Ctl::Front
            | Ctl::Backward
            | Ctl::Forward
            | Ctl::AlignLeft
            | Ctl::AlignCenter
            | Ctl::AlignRight
            | Ctl::AlignTop
            | Ctl::AlignMiddle
            | Ctl::AlignBottom => ELEMENT + 30 + (self as isize - Ctl::Back as isize),
            Ctl::Keep => ELEMENT + 48,
            Ctl::FlipAcross => ELEMENT + 51,
            Ctl::FlipDown => ELEMENT + 52,
            Ctl::Lock => ELEMENT + 53,
            Ctl::Unlock => ELEMENT + 54,
            Ctl::Advance | Ctl::LoopPresentation => 0,
            Ctl::LoopSlide => 2,
            Ctl::TimeAll => 3,
        }
    }
}

#[derive(Clone)]
pub(super) struct Open {
    pub(super) menu: Menu,
    pub(super) highlight: usize,
    restore: Option<FocusHandle>,
}

type Handler = Rc<dyn Fn(&mut Library, &mut Window, &mut Context<Library>)>;

/// A slider or dial of the pane, or an element on the canvas.
pub(super) enum Drag {
    Num(Num),
    Element(Box<Grip>),
}

pub(super) struct Pane {
    pub(super) nums: [Entity<TextInput>; COUNT],
    /// Value last loaded into each number field; `None` reloads it.
    shown: [Option<String>; COUNT],
    pub(super) hex: Entity<TextInput>,
    hex_shown: Option<String>,
    buttons: [FocusHandle; CTLS],
    sliders: [FocusHandle; COUNT],
    pub(super) menu_focus: FocusHandle,
    pub(super) menu: Option<Open>,
    /// A click outside closed this menu at this position; the same click
    /// on its trigger must not reopen it.
    dismissed: Option<(Menu, Point<Pixels>)>,
    /// Mouse-down position of the pane click being handled.
    pub(super) click_at: Option<Point<Pixels>>,
    /// What is being dragged, here or on the canvas, and the document before.
    pub(super) drag: Option<(Drag, Document)>,
    /// Slider and dial bounds from the last paint, by `Num` index.
    pub(super) tracks: Rc<RefCell<[Option<Bounds<Pixels>>; COUNT]>>,
    fonts: UniformListScrollHandle,
    subscriptions: Vec<Subscription>,
    /// Kept while the pane is closed: EW reopens on the last tab.
    pub(super) tab: Tab,
    /// The same for a chosen element.
    pub(super) element_tab: Tab,
    pub(super) media: Media,
    /// Kept while the pane is closed, as the tab is.
    pub(super) page: super::times_pane::Page,
    pub(super) times: super::times_pane::Times,
}

impl Pane {
    pub(super) fn new(cx: &mut Context<Library>) -> Self {
        let field = |max: usize, tab: isize, cx: &mut Context<Library>| {
            cx.new(|cx| {
                let mut input =
                    TextInput::new("", false, max, tab, cx).expect("empty text is valid");
                input.set_flow(false);
                // Undo/Redo bubble to the document; a value only enters it
                // on commit.
                input.use_document_history(|_, _| {});
                input
            })
        };
        Self {
            nums: std::array::from_fn(|i| field(8, NUMS[i].tabs().1, cx)),
            shown: Default::default(),
            hex: field(16, TAB + 40, cx),
            hex_shown: None,
            buttons: std::array::from_fn(|_| cx.focus_handle()),
            sliders: std::array::from_fn(|i| {
                cx.focus_handle().tab_stop(true).tab_index(NUMS[i].tabs().0)
            }),
            menu_focus: cx.focus_handle(),
            menu: None,
            dismissed: None,
            click_at: None,
            drag: None,
            tracks: Rc::new(RefCell::new([None; COUNT])),
            fonts: UniformListScrollHandle::new(),
            subscriptions: Vec::new(),
            tab: Tab::Text,
            element_tab: Tab::Style,
            media: Media::default(),
            page: Default::default(),
            times: super::times_pane::Times::new(field(32, TAB + 1, cx)),
        }
    }
    pub(super) fn inputs(&self) -> impl Iterator<Item = &Entity<TextInput>> {
        self.nums.iter().chain([&self.hex, &self.times.delay])
    }
    /// Reload every field from the draft on the next render.
    pub(super) fn reload(&mut self) {
        self.shown = Default::default();
        self.hex_shown = None;
    }
}

/// `#RRGGBB` (the `#` optional, any case).
pub(super) fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub(super) fn hex(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

fn rgb_of(color: [u8; 3]) -> Rgba {
    rgb(u32::from_be_bytes([0, color[0], color[1], color[2]]))
}

/// Slider value at `x` across a track starting at `left`, rounded and
/// clamped to the setting's range.
pub(super) fn slider_value(num: Num, x: f32, left: f32, width: f32) -> i32 {
    let (lo, hi) = num.range();
    let fraction = if width > 0. {
        ((x - left) / width).clamp(0., 1.)
    } else {
        0.
    };
    (lo as f32 + fraction * (hi - lo) as f32).round() as i32
}

/// Dial angle for a pointer offset from the dial center in screen
/// coordinates (y down), in the renderer's convention: degrees
/// counterclockwise from the right, so 315 points down-right.
pub(super) fn dial_angle(dx: f32, dy: f32) -> u16 {
    if dx == 0. && dy == 0. {
        return 0;
    }
    let degrees = (-dy).atan2(dx).to_degrees().rem_euclid(360.).round() as u16;
    degrees % 360
}

/// Screen offset of the dial's indicator at `angle`, `radius` from center.
pub(super) fn dial_point(angle: u16, radius: f32) -> (f32, f32) {
    let theta = f32::from(angle).to_radians();
    (radius * theta.cos(), -radius * theta.sin())
}

fn hsl(hue: f32, saturation: f32, lightness: f32) -> [u8; 3] {
    let c = (1. - (2. * lightness - 1.).abs()) * saturation;
    let h = hue / 60.;
    let x = c * (1. - (h % 2. - 1.).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let m = lightness - c / 2.;
    [r, g, b].map(|v| ((v + m) * 255.).round().clamp(0., 255.) as u8)
}

/// Swatch rows: a grey ramp from white to black above a hue × lightness grid
/// (EW8-OBS-028 layout; Sela's own colors).
pub(crate) fn palette() -> Vec<Vec<[u8; 3]>> {
    const COLUMNS: usize = 12;
    let mut rows = vec![
        (0..COLUMNS)
            .map(|i| {
                let v = (255. * (1. - i as f32 / (COLUMNS - 1) as f32)).round() as u8;
                [v, v, v]
            })
            .collect::<Vec<_>>(),
    ];
    for lightness in [0.85, 0.7, 0.55, 0.4, 0.25] {
        rows.push(
            (0..COLUMNS)
                .map(|i| hsl(i as f32 * 360. / COLUMNS as f32, 0.8, lightness))
                .collect(),
        );
    }
    rows
}

/// Font trigger text and whether it can open: the list waits for the
/// background scan.
pub(super) fn font_label(
    catalog: Option<&sela::fonts::Catalog>,
    f: &SlideFormat,
) -> (String, bool) {
    let name = f.font.clone().unwrap_or_else(|| BUNDLED.into());
    (name, catalog.is_some())
}

pub(super) fn label(text: &'static str) -> Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(theme::MUTED))
        .child(text)
}

pub(super) fn section(title: &'static str) -> Div {
    div()
        .mt_3()
        .mb_1()
        .pb_1()
        .border_b_1()
        .border_color(rgb(theme::BORDER))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED))
        .child(title)
}

fn inert_box(content: impl IntoElement) -> Div {
    div()
        .flex_shrink_0()
        .h(px(26.))
        .min_w(px(26.))
        .px_1()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .text_size(px(12.))
        .text_color(rgb(FAINT))
        .child(content)
}

/// Three bars aligned like the text they set.
fn align_icon(align: Align) -> Div {
    let bar = |w: f32| div().w(px(w)).h(px(2.)).bg(rgb(theme::MUTED));
    div()
        .w(px(14.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .map(|d| match align {
            Align::Left => d.items_start(),
            Align::Center => d.items_center(),
            Align::Right => d.items_end(),
        })
        .child(bar(14.))
        .child(bar(9.))
        .child(bar(14.))
}

/// Two bars inside a frame, at its top, middle or bottom.
fn valign_icon(valign: VAlign) -> Div {
    let bar = |w: f32| div().w(px(w)).h(px(2.)).bg(rgb(theme::MUTED));
    div()
        .size(px(14.))
        .border_1()
        .border_color(rgb(theme::INACTIVE))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(1.))
        .py(px(1.))
        .map(|d| match valign {
            VAlign::Top => d.justify_start(),
            VAlign::Middle => d.justify_center(),
            VAlign::Bottom => d.justify_end(),
        })
        .child(bar(8.))
        .child(bar(5.))
}

impl Library {
    /// What the pane shows: the chosen element, else the caret (or selected)
    /// slide.
    pub(super) fn pane_format(&self) -> SlideFormat {
        if let Some(element) = self.element() {
            return element.format.clone();
        }
        self.draft
            .sections
            .get(self.section)
            .map(|s| s.format.clone())
            .unwrap_or_default()
    }

    /// Slides a format change applies to: every slide during a whole-song
    /// selection (EW8-OBS-035), otherwise the caret slide.
    pub(super) fn format_targets(&self) -> Range<usize> {
        if self.all {
            return 0..self.draft.sections.len();
        }
        let index = self
            .section
            .min(self.draft.sections.len().saturating_sub(1));
        index..(index + 1).min(self.draft.sections.len())
    }

    /// Fitted size of the current slide in 1080-reference px, once the
    /// preview of exactly this slide has landed.
    pub(super) fn fitted(&self, cx: &App) -> Option<u16> {
        let key = slide_key(&self.preview_slide(cx)?);
        let preview = self.preview.as_ref().filter(|p| p.key == key)?;
        match self.chosen() {
            // Those of masters are drawn before the slide's own.
            Some(at) => {
                let (list, behind) = (&key.3.list, key.3.behind);
                let own = self.elements()?;
                let below = match at < own.behind {
                    true => behind.checked_sub(own.behind)?,
                    false => list.len().checked_sub(own.list.len())?,
                };
                preview.sizes.get(below + at).copied().flatten()
            }
            None => preview.fitted,
        }
    }

    /// One formatting change on the chosen element, else on every target slide,
    /// as one undo step.
    /// Invalid results are refused and leave the draft unchanged.
    pub(super) fn apply_format(
        &mut self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut SlideFormat),
    ) -> bool {
        if self.element().is_some() {
            return self.change_element(cx, |element| change(&mut element.format));
        }
        if self.locked() {
            return false;
        }
        self.drag_end(cx);
        let mut song = self.current(cx);
        for index in self.format_targets() {
            change(&mut song.sections[index].format);
            if !song.sections[index].format.is_valid() {
                self.reject_status(t!(Msg::FormatOutOfRange));
                cx.notify();
                return false;
            }
        }
        if !valid_draft(&song) {
            self.reject_status(t!(Msg::SongWouldExceed));
            cx.notify();
            return false;
        }
        self.clear_rejection();
        self.record(song);
        cx.notify();
        true
    }

    pub(super) fn pane_background(&self) -> Shown {
        if self.layouts {
            return Shown::Own(match self.master {
                Some(kind) => self.draft.masters().of(kind).background.clone(),
                None => self.draft.master.clone(),
            });
        }
        let mut backgrounds = self.draft.sections[self.format_targets()]
            .iter()
            .map(|s| &s.background);
        let Some(first) = backgrounds.next() else {
            return Shown::Own(None);
        };
        if backgrounds.all(|b| b == first) {
            Shown::Own(first.clone())
        } else {
            Shown::Mixed
        }
    }

    /// One background change on the master (Layouts tab) or on every target
    /// slide, as one undo step; refused like `apply_format`.
    pub(super) fn apply_background(
        &mut self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Option<Background>),
    ) -> bool {
        if self.locked() {
            return false;
        }
        self.drag_end(cx);
        let mut song = self.current(cx);
        if self.layouts {
            self.change_master_background(&mut song, change);
        } else {
            for index in self.format_targets() {
                change(&mut song.sections[index].background);
            }
        }
        if !valid_draft(&song) {
            self.reject_status(t!(Msg::BackgroundNotStored));
            cx.notify();
            return false;
        }
        self.clear_rejection();
        self.record(song);
        cx.notify();
        true
    }

    /// The color a swatch trigger and its popover show.
    pub(super) fn color_of(&self, pick: Pick) -> [u8; 3] {
        if let Some(color) = self.element().and_then(|element| pick.of(element)) {
            return color;
        }
        match (pick, self.pane_background()) {
            (
                Pick::Background,
                Shown::Own(Some(Background {
                    fill: Fill::Color(rgb),
                    ..
                })),
            ) => rgb,
            _ => pick.get(&self.pane_format()),
        }
    }

    pub(super) fn choose_fill(&mut self, choice: FillChoice, cx: &mut Context<Self>) {
        if choice == FillChoice::Gradient {
            return;
        }
        let value = choice.apply(&self.pane_background(), self.on_top());
        self.apply_background(cx, |b| *b = value.clone());
    }

    /// Choosing an image resets the aspect to the owner's default, Zoom, as
    /// EW resets it to its own default (EW8-OBS-040).
    pub(super) fn choose_image(&mut self, image: ImageRef, cx: &mut Context<Self>) {
        self.apply_background(cx, |b| *b = Some(Background::image(image.clone())));
    }

    /// Choosing a video keeps the aspect default (Zoom) and repeats
    /// (UNOBSERVED best guess for EW's Repeating Auto).
    pub(super) fn choose_video(&mut self, video: VideoRef, cx: &mut Context<Self>) {
        self.apply_background(cx, |b| *b = Some(Background::video(video.clone())));
    }

    /// Repeating of the chosen video, or of the slide's background.
    pub(super) fn toggle_repeat(&mut self, cx: &mut Context<Self>) {
        let turn = |shown: Option<&mut Background>| {
            if let Some(Background {
                fill: Fill::Video { repeat, .. },
                ..
            }) = shown
            {
                *repeat = !*repeat;
            }
        };
        if self.element().is_some() {
            self.change_element(cx, |e| turn(e.fill.as_mut().map(|fill| &mut fill.with)));
        } else {
            self.apply_background(cx, |b| turn(b.as_mut()));
        }
    }

    /// Switches Select Media… to another category and lists it.
    pub(super) fn media_category(&mut self, kind: MediaKind, cx: &mut Context<Self>) {
        if self.pane.media.kind == kind {
            return;
        }
        self.pane.media.kind = kind;
        self.pane.media.names = None;
        self.pane.media.task = None;
        if let Some(open) = &mut self.pane.menu {
            open.highlight = 0;
        }
        self.list_media(cx);
        cx.notify();
    }

    /// What a row of this list would change; `None` when nothing can be.
    fn media_target(&self, menu: Menu) -> Option<Target> {
        match (menu, self.element()) {
            (Menu::Insert, _) => self.slide_key().map(Target::New),
            (_, Some(element)) => {
                let slide = self.slide_key()?;
                Some(Target::Element(slide, element.clone().into()))
            }
            _ => Some(self.background_target()),
        }
    }

    /// The background of the slides or the master shown.
    pub(super) fn background_target(&self) -> Target {
        Target::Background(self.page_id(), self.layouts, self.all)
    }

    /// A file that was read, for what it was chosen for.
    fn put_media(&mut self, media: Picked, size: Extent, target: Target, cx: &mut Context<Self>) {
        match target {
            Target::Background(..) if target == self.background_target() => match media {
                Picked::Image(image) => self.choose_image(image, cx),
                Picked::Video(video) => self.choose_video(video, cx),
            },
            Target::New(slide) if self.slide_key() == Some(slide) => self.add_media(
                size,
                |frame| match media {
                    Picked::Image(image) => sela::element::Element::picture(image, frame),
                    Picked::Video(video) => sela::element::Element::film(video, frame),
                },
                cx,
            ),
            Target::Element(slide, was)
                if self.slide_key() == Some(slide) && self.element() == Some(&was) =>
            {
                self.change_element(cx, |element| element.replace(media.fill()));
            }
            _ => {
                self.reject_status(t!(Msg::PictureNotPlaced, name = media.name()));
                cx.notify();
            }
        }
    }

    /// Lists this category for its thumbnail unless a list is open.
    pub(super) fn list_kind(&mut self, kind: MediaKind, cx: &mut Context<Self>) {
        if self.pane.menu.is_none() && self.pane.media.kind != kind {
            self.pane.media.kind = kind;
            self.pane.media.names = None;
            self.pane.media.task = None;
        }
        if self.pane.media.names.is_none() {
            self.list_media(cx);
        }
    }

    /// Starts listing the profile's videos or images (the chosen category)
    /// unless that is under way.
    pub(super) fn list_media(&mut self, cx: &mut Context<Self>) {
        if self.pane.media.task.is_some() {
            return;
        }
        let Some(profile) = self.backdrops.profile.clone() else {
            self.pane.media.names = Some(Err(t!(Msg::NoProfileImages).into()));
            return;
        };
        let kind = self.pane.media.kind;
        let names = cx.background_executor().spawn(async move {
            match kind {
                MediaKind::Images => sela::images::list(&profile).map_err(|e| e.to_string()),
                MediaKind::Videos => sela::videos::list(&profile).map_err(|e| e.message()),
            }
        });
        self.pane.media.task = Some(cx.spawn(async move |this, cx| {
            let names = names.await;
            let _ = this.update(cx, |this, cx| {
                this.pane.media.task = None;
                if this.pane.media.kind != kind {
                    return;
                }
                for (_, old) in this.pane.media.thumbs.drain() {
                    if let Some(old) = old {
                        cx.drop_image(old, None);
                    }
                }
                this.pane.media.names =
                    Some(names.map_err(|e| t!(Msg::ImagesUnavailable, error = e)));
                this.next_media_thumb(cx);
                cx.notify();
            });
        }));
    }

    /// Thumbnails the next listed image without one, one at a time.
    fn next_media_thumb(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self.backdrops.profile.clone() else {
            return;
        };
        let Some(Ok(names)) = &self.pane.media.names else {
            return;
        };
        let Some(name) = names
            .iter()
            .take(MEDIA_THUMBS)
            .find(|n| !self.pane.media.thumbs.contains_key(*n))
            .cloned()
        else {
            return;
        };
        let kind = self.pane.media.kind;
        let raster = cx.background_executor().spawn({
            let name = name.clone();
            async move {
                let mut rgba = match kind {
                    MediaKind::Images => {
                        sela::images::thumbnail(&profile, &name, MEDIA_THUMB).ok()?
                    }
                    // A video's thumbnail is its first frame (EW8-OBS-039
                    // shows thumbnails; which frame is unobserved).
                    MediaKind::Videos => {
                        let video = sela::videos::video_ref(&profile, &name).ok()?;
                        sela::videos::poster(
                            &profile,
                            sela::videos::tools().as_ref(),
                            &video,
                            Aspect::Zoom,
                            MEDIA_THUMB,
                            Duration::ZERO,
                        )
                        .ok()?
                        .to_vec()
                    }
                };
                for pixel in rgba.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                image_from(&rgba, MEDIA_THUMB)
            }
        });
        self.pane.media.task = Some(cx.spawn(async move |this, cx| {
            let thumb = raster.await;
            let _ = this.update(cx, |this, cx| {
                this.pane.media.task = None;
                if this.pane.media.kind != kind {
                    return this.list_media(cx);
                }
                if let Some(Some(old)) = this.pane.media.thumbs.insert(name, thumb) {
                    cx.drop_image(old, None);
                }
                this.next_media_thumb(cx);
                cx.notify();
            });
        }));
    }

    /// Pins the file's current bytes off the UI thread, then puts it there.
    fn pick_media(&mut self, name: String, target: Target, cx: &mut Context<Self>) {
        let Some(profile) = self.backdrops.profile.clone() else {
            return;
        };
        // A new element is as large as its file is shown.
        let sized = matches!(target, Target::New(_));
        let pinned = cx.background_executor().spawn({
            let name = name.clone();
            async move {
                if sela::videos::valid_name(&name) {
                    let video = sela::videos::video_ref(&profile, &name);
                    let size = || {
                        let tools = sela::videos::tools();
                        sela::videos::size(&profile, &name, tools.as_ref())
                    };
                    let size = if sized { size() } else { Ok(PREVIEW) };
                    let both = video.and_then(|video| Ok((Picked::Video(video), size?)));
                    return both.map_err(|e| e.to_string());
                }
                let image = sela::images::image_ref(&profile, &name);
                let size = match sized {
                    true => sela::images::size(&profile, &name),
                    false => Ok(PREVIEW),
                };
                let both = image.and_then(|image| Ok((Picked::Image(image), size?)));
                both.map_err(|e| e.to_string())
            }
        });
        cx.spawn(async move |this, cx| {
            let pinned = pinned.await;
            // Nothing changes while the song is being stored.
            while this.read_with(cx, |this, _| this.locked()).unwrap_or(false) {
                let soon = std::time::Duration::from_millis(50);
                cx.background_executor().timer(soon).await;
            }
            let _ = this.update(cx, |this, cx| match pinned {
                Ok((media, size)) => this.put_media(media, size, target, cx),
                Err(e) => {
                    this.reject_status(t!(Msg::ImageUnusable, name = name, error = e));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Import… copies a chosen PNG or JPEG, or a video FFmpeg can play,
    /// into the profile (as the Media tab's import does) and puts it on the
    /// slide. While one runs the row is Cancel import (a video) or
    /// shows the import (an image); a second import is refused.
    pub(super) fn import_media(
        &mut self,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_menu(window, cx);
        if let Some(import) = &self.pane.media.importing {
            if import.kind == MediaKind::Videos {
                import.cancel();
                self.set_status(t!(Msg::ImportCancelling));
            } else {
                self.set_status(t!(Msg::ImportBusy));
            }
            cx.notify();
            return;
        }
        if self.backdrops.profile.is_none() {
            self.set_status(t!(Msg::NoProfileImport));
            cx.notify();
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!(Msg::ImportPrompt).into()),
        });
        let kind = self.pane.media.kind;
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.start_media_import(kind, path, target, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Starts the chosen import on a background thread, unless one runs.
    pub(super) fn start_media_import(
        &mut self,
        kind: MediaKind,
        path: std::path::PathBuf,
        target: Target,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.backdrops.profile.clone() else {
            self.set_status(t!(Msg::NoProfileImport));
            return;
        };
        if self.pane.media.importing.is_some() {
            self.set_status(t!(Msg::ImportBusy));
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cancel = Arc::new(AtomicBool::new(false));
        self.pane.media.importing = Some(MediaImport {
            name: name.clone(),
            kind,
            cancel: cancel.clone(),
        });
        self.set_status(t!(Msg::ImportingName, name = name));
        let tools = sela::videos::tools();
        let job = cx
            .background_executor()
            .spawn(async move { import_media_file(kind, &profile, &path, tools, &cancel) });
        cx.spawn(async move |this, cx| {
            let imported = job.await;
            let _ = this.update(cx, |this, cx| {
                this.pane.media.importing = None;
                match imported {
                    Ok(name) => {
                        this.set_status(t!(Msg::ImportedName, name = name));
                        this.pane.media.names = None;
                        this.pick_media(name, target, cx);
                    }
                    Err(MediaImportError::Cancelled) => {
                        this.set_status(sela::videos::Error::Cancelled.message());
                    }
                    Err(MediaImportError::Failed(e)) => {
                        this.set_status(t!(Msg::ImportFailed, error = e));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Edit Slide Layouts: the Layouts tab edits the song master
    /// (EW8-OBS-043); `false` closes it.
    pub(super) fn edit_layouts(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() || self.layouts == open {
            return;
        }
        self.exit_all(cx);
        self.layouts = open;
        self.pane.menu = None;
        if open {
            self.pane.tab = Tab::Slide;
            // The masters of a presentation have a time too.
            if !self.format || !self.presentation {
                self.pane.page = Default::default();
            }
            self.format = true;
            // The Words cells are not rendered here; Fill ▾ takes the focus
            // so keys continue in the pane and Undo and Save bubble up.
            self.pane.buttons[Ctl::Fill as usize].focus(window, cx);
        } else {
            let index = self.section;
            self.focus_cell(index, LYRICS, usize::MAX, window, cx);
        }
        cx.notify();
    }

    fn num_value(&self, num: Num, fitted: u16) -> i32 {
        match self.element() {
            Some(element) if num.of_element() => num.of(element),
            _ => num.get(&self.pane_format(), fitted),
        }
    }

    fn num_enabled(&self, num: Num) -> bool {
        match self.element() {
            Some(element) if num.of_element() => num.on(element),
            element => {
                !num.of_element() && element.is_none_or(|e| !e.locked) && {
                    num.enabled(&self.pane_format())
                }
            }
        }
    }

    fn apply_num(&mut self, num: Num, value: i32, cx: &mut Context<Self>) {
        let keep = self.canvas.keep;
        match num.of_element() {
            true => self.change_element(cx, |element| num.put(element, value, keep)),
            false => self.apply_format(cx, |f| num.set(f, value)),
        };
    }

    fn commit_num(&mut self, num: Num, cx: &mut Context<Self>) {
        let i = num.index();
        let text = self.pane.nums[i].read(cx).text().trim().to_owned();
        let fitted = self.fitted(cx).unwrap_or(FALLBACK_SIZE);
        if self.locked() || !self.num_enabled(num) || self.pane.shown[i].as_deref() == Some(&text) {
            self.pane.shown[i] = None;
            cx.notify();
            return;
        }
        let (lo, hi) = num.range();
        match text.parse::<i32>() {
            Ok(value) if (lo..=hi).contains(&value) => {
                if value != self.num_value(num, fitted) {
                    self.apply_num(num, value, cx);
                }
            }
            _ => {
                self.reject_status(t!(
                    Msg::NumRangeInvalid,
                    field = num.label(),
                    lo = lo,
                    hi = hi
                ));
            }
        }
        self.pane.shown[i] = None;
        cx.notify();
    }

    /// Stores what is typed in a number field, before the pane shows another
    /// element: the focus leaves the field only after that.
    pub(super) fn commit_typed(&mut self, cx: &mut Context<Self>) {
        self.commit_margins(cx);
        for num in NUMS {
            let i = num.index();
            let text = self.pane.nums[i].read(cx).text().trim();
            if self.pane.shown[i]
                .as_deref()
                .is_some_and(|shown| shown != text)
            {
                self.commit_num(num, cx);
            }
        }
    }

    pub(super) fn step_num(&mut self, num: Num, up: bool, cx: &mut Context<Self>) {
        if !self.num_enabled(num) {
            return;
        }
        let value = num.step(self.num_value(num, FALLBACK_SIZE), up);
        if self.on_masters() && self.element().is_some() {
            let keep = self.canvas.keep;
            return self.go_on(Run::Step(num), cx, |e| match num.of_element() {
                true => num.put(e, value, keep),
                false => num.set(&mut e.format, value),
            });
        }
        self.apply_num(num, value, cx);
    }

    pub(super) fn step_size(&mut self, up: bool, cx: &mut Context<Self>) {
        let base = match self.pane_format().size {
            Some(Size::Fixed(n)) => n,
            _ => self.fitted(cx).unwrap_or(FALLBACK_SIZE),
        };
        let size = if up {
            base.saturating_add(SIZE_STEP).min(MAX_FIXED_SIZE)
        } else {
            base.saturating_sub(SIZE_STEP).max(1)
        };
        let size = Some(Size::Fixed(size));
        if self.on_masters() && self.element().is_some() {
            return self.go_on(Run::Step(Num::Size), cx, |e| e.format.size = size);
        }
        self.apply_format(cx, |f| f.size = size);
    }

    pub(super) fn toggle_style(&mut self, ctl: Ctl, cx: &mut Context<Self>) {
        let format = self.pane_format();
        let on = |flag: Option<bool>| Some(flag != Some(true));
        match ctl {
            Ctl::Bold => {
                let value = on(format.bold);
                self.apply_format(cx, |f| f.bold = value)
            }
            Ctl::Italic => {
                let value = on(format.italic);
                self.apply_format(cx, |f| f.italic = value)
            }
            _ => {
                let value = on(format.underline);
                self.apply_format(cx, |f| f.underline = value)
            }
        };
    }

    /// Menu rows: label, enabled, checked.
    pub(super) fn menu_rows(&self, menu: Menu, cx: &App) -> Vec<(String, bool, bool)> {
        let format = self.pane_format();
        match menu {
            Menu::Font => {
                let families = sela::fonts::shared().catalog();
                std::iter::once((
                    t!(Msg::BundledFont, name = BUNDLED),
                    true,
                    format.font.is_none(),
                ))
                .chain(families.iter().flat_map(|c| c.families()).map(|name| {
                    (
                        name.clone(),
                        true,
                        format.font.as_deref() == Some(name.as_str()),
                    )
                }))
                .collect()
            }
            Menu::Size => {
                let fixed = matches!(format.size, Some(Size::Fixed(_)));
                vec![
                    (t!(Msg::SizeFixed).into(), true, fixed),
                    (t!(Msg::SizeAuto).into(), true, !fixed),
                    (t!(Msg::SizeReset).into(), true, false),
                ]
            }
            Menu::Outline => {
                let on = format.outline.is_some_and(|o| o.enabled);
                vec![
                    (t!(Msg::FillNone).into(), true, !on),
                    (t!(Msg::OutlineOuter).into(), true, on),
                    (t!(Msg::OutlineCenter).into(), false, false),
                    (t!(Msg::OutlineInner).into(), false, false),
                ]
            }
            Menu::Shadow => {
                let on = format.shadow.is_some_and(|s| s.enabled);
                vec![
                    (t!(Msg::FillNone).into(), true, !on),
                    (t!(Msg::ShadowEnabled).into(), true, on),
                ]
            }
            Menu::Fill => {
                let shown = FillChoice::of(&self.pane_background(), self.on_top());
                FillChoice::rows(self.on_top())
                    .iter()
                    .map(|&row| {
                        (
                            row.label().into(),
                            row != FillChoice::Gradient,
                            shown == Some(row),
                        )
                    })
                    .collect()
            }
            Menu::Aspect => {
                let picture = self.shown_media().and_then(|e| e.fill.as_ref());
                let shown = match (picture, self.pane_background()) {
                    (Some(fill), _) => Some(fill.with.aspect),
                    (_, Shown::Own(Some(b))) => Some(b.aspect),
                    _ => None,
                };
                ASPECTS
                    .iter()
                    .map(|&a| (aspect_label(a).into(), true, shown == Some(a)))
                    .collect()
            }
            Menu::Media | Menu::Insert => {
                let chosen = match self.pane_background() {
                    _ if menu == Menu::Insert => None,
                    _ if self.element().is_some() => {
                        let file = self.element().and_then(|element| element.file());
                        file.map(str::to_owned)
                    }
                    Shown::Own(Some(b)) => b
                        .image_ref()
                        .map(|i| i.name.clone())
                        .or_else(|| b.video_ref().map(|v| v.name.clone())),
                    _ => None,
                };
                let names = match &self.pane.media.names {
                    Some(Ok(names)) => names.as_slice(),
                    _ => &[],
                };
                names
                    .iter()
                    .map(|n| (stem(n).to_owned(), true, chosen.as_ref() == Some(n)))
                    .chain(std::iter::once(match &self.pane.media.importing {
                        // Cancel import while a video copies; an image
                        // import is short and only shown.
                        Some(import) if import.kind == MediaKind::Videos => (
                            t!(Msg::MediaImportCancel).to_owned(),
                            !import.cancelled(),
                            false,
                        ),
                        Some(import) => (t!(Msg::ImportingName, name = import.name), false, false),
                        None => (
                            t!(Msg::ImportMenuItem).to_owned(),
                            self.backdrops.profile.is_some(),
                            false,
                        ),
                    }))
                    .collect()
            }
            Menu::ElementFill | Menu::Border | Menu::Drop | Menu::Mirror => self.style_rows(menu),
            Menu::Shapes => {
                let shapes = self.found_shapes(cx);
                shapes
                    .map(|s| (shape_name(s).into(), true, false))
                    .collect()
            }
            Menu::Kinds => self.kind_rows(cx),
            Menu::Advance => self.advance_rows(),
            Menu::Color(_) | Menu::Verses => Vec::new(),
        }
    }

    pub(super) fn open_menu(&mut self, menu: Menu, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        let dismissed = self.pane.dismissed.take();
        if let (Some((closed, down)), Some(at)) = (dismissed, self.pane.click_at)
            && closed == menu
            && down == at
        {
            return;
        }
        if self.pane.menu.as_ref().is_some_and(|o| o.menu == menu) {
            self.close_menu(window, cx);
            return;
        }
        if matches!(menu, Menu::Shapes | Menu::Kinds) {
            let (id, name) = match menu {
                Menu::Shapes => ("shape-search", t!(Msg::ShapeSearch)),
                _ => ("theme-search", t!(Msg::ThemeSearch)),
            };
            self.canvas.search.update(cx, |f, cx| {
                f.set_placeholder(name);
                f.set_accessible(id, name);
                let _ = f.set_text("", cx);
            });
        }
        let highlight = self
            .menu_rows(menu, cx)
            .iter()
            .position(|(_, _, checked)| *checked)
            .unwrap_or(0);
        let restore = self
            .pane
            .menu
            .take()
            .map_or_else(|| window.focused(cx), |open| open.restore);
        self.pane.menu = Some(Open {
            menu,
            highlight,
            restore,
        });
        if matches!(menu, Menu::Media | Menu::Insert) {
            // Opens on the chosen media's category; Videos first otherwise.
            // A new element is a picture more often than a video.
            let kind = match self.pane_background() {
                _ if menu == Menu::Insert => MediaKind::Images,
                _ if self.element().is_some() => self.element().map_or_default(MediaKind::of),
                Shown::Own(Some(b)) if b.image_ref().is_some() => MediaKind::Images,
                _ => MediaKind::Videos,
            };
            if kind != self.pane.media.kind {
                self.pane.media.kind = kind;
                self.pane.media.names = None;
                self.pane.media.task = None;
            }
            self.list_media(cx);
        }
        if menu == Menu::Shapes {
            let search = self.canvas.search.read(cx).focus_handle(cx);
            search.focus(window, cx);
        } else if menu == Menu::Verses {
            self.open_lookup(window, cx);
        } else if let Menu::Color(_) = menu {
            self.pane.hex_shown = None;
            self.pane.hex.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            self.pane.menu_focus.focus(window, cx);
        }
        if menu == Menu::Font {
            self.pane
                .fonts
                .scroll_to_item(highlight, ScrollStrategy::Center);
        }
        cx.notify();
    }

    pub(super) fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.pane.menu.take() {
            if let Some(restore) = open.restore {
                restore.focus(window, cx);
            }
            cx.notify();
        }
    }

    fn menu_step(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        match self.pane.menu.as_ref().map(|open| open.menu) {
            Some(Menu::Shapes) => self.move_shape(if down { ROW } else { -ROW }, cx),
            Some(Menu::Verses) => self.step_verse(down, false, cx),
            Some(Menu::Kinds) => self.move_in_themes((0, if down { 1 } else { -1 }), window, cx),
            _ => self.move_highlight(down, cx),
        }
    }

    fn move_highlight(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(open) = self.pane.menu.clone() else {
            return;
        };
        let rows = self.menu_rows(open.menu, cx);
        let mut index = open.highlight;
        for _ in 0..rows.len() {
            index = if down {
                (index + 1).min(rows.len().saturating_sub(1))
            } else {
                index.saturating_sub(1)
            };
            if rows.get(index).is_some_and(|r| r.1) {
                break;
            }
        }
        if let Some(open) = self.pane.menu.as_mut() {
            open.highlight = index;
        }
        if open.menu == Menu::Font {
            self.pane
                .fonts
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Applies a menu row and closes the menu.
    pub(super) fn choose(
        &mut self,
        menu: Menu,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.menu_rows(menu, cx).get(index).is_some_and(|r| r.1) {
            return;
        }
        match (menu, index) {
            (Menu::Font, 0) => {
                self.apply_format(cx, |f| f.font = None);
            }
            (Menu::Font, i) => {
                let Some(name) = sela::fonts::shared()
                    .catalog()
                    .and_then(|c| c.families().get(i - 1).cloned())
                else {
                    return;
                };
                self.apply_format(cx, |f| f.font = Some(name.clone()));
            }
            (Menu::Size, 0) => {
                let size = match self.pane_format().size {
                    Some(Size::Fixed(n)) => n,
                    _ => self
                        .fitted(cx)
                        .unwrap_or(FALLBACK_SIZE)
                        .clamp(1, MAX_FIXED_SIZE),
                };
                self.apply_format(cx, |f| f.size = Some(Size::Fixed(size)));
            }
            (Menu::Size, 1) => {
                self.apply_format(cx, |f| f.size = Some(Size::Auto));
            }
            (Menu::Size, _) => {
                self.apply_format(cx, |f| f.size = None);
            }
            (Menu::Outline, 0) => {
                self.apply_format(cx, |f| {
                    f.outline = f.outline.map(|o| Outline {
                        enabled: false,
                        ..o
                    })
                });
            }
            (Menu::Outline, _) => {
                self.apply_format(cx, |f| {
                    f.outline = Some(Outline {
                        enabled: true,
                        ..f.outline.unwrap_or(OUTLINE)
                    })
                });
            }
            (Menu::Shadow, 0) => {
                self.apply_format(cx, |f| {
                    f.shadow = f.shadow.map(|s| Shadow {
                        enabled: false,
                        ..s
                    })
                });
            }
            (Menu::Shadow, _) => {
                self.apply_format(cx, |f| {
                    f.shadow = Some(Shadow {
                        enabled: true,
                        ..f.shadow.unwrap_or(SHADOW)
                    })
                });
            }
            (Menu::Fill, i) => {
                if let Some(&choice) = FillChoice::rows(self.on_top()).get(i) {
                    self.choose_fill(choice, cx);
                }
            }
            (Menu::Aspect, i) if self.shown_media().is_some() => {
                let aspect = ASPECTS[i.min(ASPECTS.len() - 1)];
                self.change_element(cx, |element| {
                    if let Some(fill) = &mut element.fill {
                        fill.with.aspect = aspect;
                    }
                });
            }
            (Menu::Aspect, i) => {
                let aspect = ASPECTS[i.min(ASPECTS.len() - 1)];
                self.apply_background(cx, |b| {
                    if let Some(b) = b {
                        b.aspect = aspect;
                    }
                });
            }
            (Menu::Media | Menu::Insert, i) => {
                let target = self.media_target(menu);
                let name = match &self.pane.media.names {
                    Some(Ok(names)) => names.get(i).cloned(),
                    _ => None,
                };
                self.close_menu(window, cx);
                if menu == Menu::Insert {
                    // Not back to the words: a caret there would let go of the
                    // new element.
                    self.canvas.focus.focus(window, cx);
                }
                match (target, name) {
                    (Some(target), Some(name)) => self.pick_media(name, target, cx),
                    (Some(target), None) => self.import_media(target, window, cx),
                    _ => {}
                }
                return;
            }
            (Menu::ElementFill | Menu::Border | Menu::Drop | Menu::Mirror, _) => {
                self.choose_style(menu, index, cx);
            }
            (Menu::Shapes, i) => {
                let shape = self.found_shapes(cx).nth(i);
                self.close_menu(window, cx);
                if let Some(shape) = shape {
                    self.add_shape(shape, window, cx);
                }
                return;
            }
            (Menu::Kinds, i) => {
                self.close_menu(window, cx);
                return match SlideKind::ALL.get(i) {
                    Some(kind) => self.change_kind(*kind, window, cx),
                    None => self.choose_theme(i - SlideKind::ALL.len(), window, cx),
                };
            }
            (Menu::Advance, i) => self.choose_advance(i, cx),
            (Menu::Color(_) | Menu::Verses, _) => {}
        }
        self.close_menu(window, cx);
    }

    pub(super) fn pick_color(
        &mut self,
        pick: Pick,
        color: [u8; 3],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if pick == Pick::Background {
            self.apply_background(cx, |b| {
                let aspect = b.as_ref().map(|b| b.aspect).unwrap_or_default();
                *b = Some(Background {
                    fill: Fill::Color(color),
                    aspect,
                });
            });
        } else if self.element().is_some_and(|e| pick.of(e).is_some()) {
            self.change_element(cx, |element| pick.put(element, color));
        } else {
            self.apply_format(cx, |f| pick.set(f, color));
        }
        self.close_menu(window, cx);
    }

    fn commit_hex(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.pane.hex.read(cx).text().to_owned();
        match parse_hex(&text) {
            Some(color) => self.pick_color(pick, color, window, cx),
            None => {
                self.reject_status(t!(Msg::HexInvalid));
                self.pane.hex_shown = None;
                cx.notify();
            }
        }
    }

    pub(super) fn drag_start(&mut self, num: Num, position: Point<Pixels>, cx: &mut Context<Self>) {
        if self.locked() || !self.num_enabled(num) {
            return;
        }
        self.drag_begin(Drag::Num(num), cx);
        self.drag_to(position, false, cx);
    }

    pub(super) fn drag_begin(&mut self, drag: Drag, cx: &mut Context<Self>) {
        self.drag_end(cx);
        self.record(self.current(cx));
        let before = Document {
            song: self.draft.clone(),
            section: self.section,
        };
        self.pane.drag = Some((drag, before));
    }

    /// Follows the pointer without history; the drag becomes one undo step
    /// when it ends.
    pub(super) fn drag_to(&mut self, position: Point<Pixels>, shift: bool, cx: &mut Context<Self>) {
        let num = match &self.pane.drag {
            None => return,
            Some((Drag::Num(num), _)) => *num,
            Some((Drag::Element(grip), _)) if !self.holds(grip) => return self.drag_end(cx),
            Some((Drag::Element(grip), _)) => {
                if let Some(element) = self.dragged(grip, position, shift) {
                    let mut song = self.draft.clone();
                    self.put_element(&mut song, |old| *old = element);
                    self.drag_shown(song, cx);
                }
                return;
            }
        };
        let Some(bounds) = self.pane.tracks.borrow()[num.index()] else {
            return;
        };
        let value = if matches!(num, Num::Angle | Num::DropAngle | Num::Rotate) {
            let center = bounds.center();
            let angle = dial_angle(
                f32::from(position.x - center.x),
                f32::from(position.y - center.y),
            );
            num.dialed(angle).into()
        } else {
            slider_value(
                num,
                f32::from(position.x),
                f32::from(bounds.origin.x),
                f32::from(bounds.size.width),
            )
        };
        let mut song = self.draft.clone();
        if num.of_element() {
            self.put_element(&mut song, |element| num.put(element, value, false));
        } else if self.element().is_some() {
            self.put_element(&mut song, |element| num.set(&mut element.format, value));
        } else {
            for index in self.format_targets() {
                num.set(&mut song.sections[index].format, value);
            }
        }
        self.drag_shown(song, cx);
    }

    fn drag_shown(&mut self, song: Song, cx: &mut Context<Self>) {
        if song != self.draft
            && song.sections.iter().all(|s| s.format.is_valid())
            && valid_draft(&song)
        {
            self.draft = song;
            cx.notify();
        }
    }

    pub(super) fn drag_end(&mut self, cx: &mut Context<Self>) {
        if let Some((_, before)) = self.pane.drag.take() {
            if before.song != self.draft {
                self.history.record(before);
                self.confirm_delete = false;
            }
            cx.notify();
        }
    }

    /// Brings the number fields (and an open color field) in line with the
    /// shown slide, and installs the focus-out commits once a window exists.
    pub(super) fn sync_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane.subscriptions.is_empty() {
            for num in NUMS {
                let handle = self.pane.nums[num.index()].read(cx).focus_handle(cx);
                self.pane.subscriptions.push(cx.on_focus_out(
                    &handle,
                    window,
                    move |s, _, _, cx| s.commit_num(num, cx),
                ));
            }
            // Focus leaving the open menu (Tab, or a click the capture
            // listener did not see) closes it.
            let hex = self.pane.hex.read(cx).focus_handle(cx);
            for handle in [self.pane.menu_focus.clone(), hex] {
                self.pane
                    .subscriptions
                    .push(cx.on_focus_out(&handle, window, |s, _, w, cx| {
                        let hex = s.pane.hex.read(cx).focus_handle(cx);
                        if s.pane.menu.is_some()
                            && !s.pane.menu_focus.is_focused(w)
                            && !hex.is_focused(w)
                        {
                            s.pane.menu = None;
                            cx.notify();
                        }
                    }));
            }
        }
        let fitted = self.fitted(cx).unwrap_or(FALLBACK_SIZE);
        let locked = self.locked();
        for num in NUMS {
            let i = num.index();
            let value = self.num_value(num, fitted).to_string();
            let input = self.pane.nums[i].clone();
            if self.pane.shown[i].as_deref() != Some(value.as_str()) {
                input.update(cx, |f, cx| {
                    let _ = f.set_text(&value, cx);
                });
                self.pane.shown[i] = Some(value);
            }
            let still = locked || !self.num_enabled(num);
            input.update(cx, |f, _| f.set_read_only(still));
        }
        self.pane.hex.update(cx, |f, _| f.set_read_only(locked));
        if let Some(Open {
            menu: Menu::Color(pick),
            ..
        }) = self.pane.menu
        {
            let value = hex(self.color_of(pick));
            if self.pane.hex_shown.as_deref() != Some(value.as_str()) {
                self.pane.hex.update(cx, |f, cx| {
                    let _ = f.set_text(&value, cx);
                });
                self.pane.hex_shown = Some(value);
            }
        }
    }

    pub(super) fn pane_button(
        &self,
        ctl: Ctl,
        content: impl IntoElement,
        pressed: bool,
        enabled: bool,
        cx: &mut Context<Self>,
        on: impl Fn(&mut Library, &mut Window, &mut Context<Library>) + 'static,
    ) -> Stateful<Div> {
        let on: Handler = Rc::new(on);
        let base = div()
            .id(("format-control", ctl as usize))
            .debug_selector(move || format!("format-{ctl:?}"))
            .role(Role::Button)
            .accessibility_id(format!("format-{ctl:?}"))
            .flex_shrink_0()
            .h(px(26.))
            .min_w(px(26.))
            .px_1()
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .rounded(px(4.))
            .border_1()
            .text_size(px(12.));
        if !enabled {
            return base
                .border_color(rgb(theme::BORDER))
                .text_color(rgb(FAINT))
                .opacity(0.6)
                .child(content);
        }
        let activate = on.clone();
        base.track_focus(
            &self.pane.buttons[ctl as usize]
                .clone()
                .tab_stop(true)
                .tab_index(ctl.tab()),
        )
        .key_context("SelaControl")
        .cursor_pointer()
        .border_color(rgb(if pressed { theme::ACCENT } else { BORDER }))
        .bg(rgb(if pressed {
            theme::FOCUS_BG
        } else {
            theme::FIELD
        }))
        .text_color(rgb(if pressed {
            theme::FOCUS_TEXT
        } else {
            theme::TEXT
        }))
        .hover(|d| d.border_color(rgb(theme::ACCENT)))
        .focus_visible(|d| d.border_color(rgb(ACCENT)))
        // Keep the caret (and a whole-song selection) in Words.
        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
        .on_action(cx.listener(move |s, _: &ActivateControl, w, cx| {
            w.prevent_default();
            activate(s, w, cx)
        }))
        .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
            let ClickEvent::Mouse(click) = e else {
                return;
            };
            s.pane.click_at = Some(click.down.position);
            on(s, w, cx);
            s.pane.click_at = None;
        }))
        .child(content)
    }

    /// A dropdown trigger; a click that just dismissed its own menu does not
    /// reopen it.
    pub(super) fn trigger(
        &self,
        ctl: Ctl,
        menu: Menu,
        content: impl IntoElement,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.pane_button(
            ctl,
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(content),
                )
                .child(div().text_color(rgb(theme::MUTED)).child("▾")),
            false,
            enabled,
            cx,
            move |s, w, cx| s.open_menu(menu, w, cx),
        )
    }

    pub(super) fn popover(&self, content: impl IntoElement, cx: &mut Context<Self>) -> Div {
        div().absolute().top(relative(1.)).left_0().child(
            deferred(
                anchored()
                    .offset(point(px(0.), px(4.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        div()
                            .id("format-popover")
                            .occlude()
                            .key_context("SelaMenu")
                            .track_focus(&self.pane.menu_focus)
                            .on_action(
                                cx.listener(|s, _: &MenuUp, w, cx| s.menu_step(false, w, cx)),
                            )
                            .on_action(
                                cx.listener(|s, _: &MenuDown, w, cx| s.menu_step(true, w, cx)),
                            )
                            .on_action(cx.listener(|s, _: &MenuConfirm, w, cx| {
                                match s.pane.menu.clone() {
                                    Some(open) if open.menu == Menu::Verses => s.add_verses(cx),
                                    Some(open) => s.choose(open.menu, open.highlight, w, cx),
                                    None => {}
                                }
                            }))
                            .on_action(cx.listener(|s, _: &MenuExtendUp, _, cx| {
                                if s.pane.menu.as_ref().is_some_and(|o| o.menu == Menu::Verses) {
                                    s.step_verse(false, true, cx);
                                }
                            }))
                            .on_action(cx.listener(|s, _: &MenuExtendDown, _, cx| {
                                if s.pane.menu.as_ref().is_some_and(|o| o.menu == Menu::Verses) {
                                    s.step_verse(true, true, cx);
                                }
                            }))
                            .on_action(cx.listener(|s, _: &MenuDismiss, w, cx| s.close_menu(w, cx)))
                            .on_action(cx.listener(|s, _: &MenuPreviousCategory, w, cx| {
                                match s.pane.menu.as_ref().map(|open| open.menu) {
                                    Some(Menu::Media | Menu::Insert) => {
                                        s.media_category(MediaKind::Videos, cx)
                                    }
                                    Some(Menu::Shapes) => s.move_shape(-1, cx),
                                    Some(Menu::Verses) => s.step_bible(false, cx),
                                    Some(Menu::Kinds) => s.move_in_themes((-1, 0), w, cx),
                                    _ => {}
                                }
                            }))
                            .on_action(cx.listener(|s, _: &MenuNextCategory, w, cx| {
                                match s.pane.menu.as_ref().map(|open| open.menu) {
                                    Some(Menu::Media | Menu::Insert) => {
                                        s.media_category(MediaKind::Images, cx)
                                    }
                                    Some(Menu::Shapes) => s.move_shape(1, cx),
                                    Some(Menu::Verses) => s.step_bible(true, cx),
                                    Some(Menu::Kinds) => s.move_in_themes((1, 0), w, cx),
                                    _ => {}
                                }
                            }))
                            // Capture phase: the clicked element still
                            // takes focus afterwards if it accepts it.
                            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, w, cx| {
                                if let Some(open) = s.pane.menu.take() {
                                    s.pane.dismissed = Some((open.menu, e.position));
                                    if let Some(restore) = open.restore {
                                        restore.focus(w, cx);
                                    }
                                    cx.notify();
                                }
                            }))
                            .p_1()
                            .rounded(px(theme::RADIUS_PANEL))
                            .border_1()
                            .border_color(rgb(theme::FIELD_BORDER))
                            .bg(rgb(theme::FIELD))
                            .shadow_md()
                            .text_size(px(12.))
                            .child(content),
                    ),
            )
            .with_priority(1),
        )
    }

    pub(super) fn menu_list(&self, menu: Menu, cx: &mut Context<Self>) -> AnyElement {
        let highlight = self.pane.menu.as_ref().map_or(0, |o| o.highlight);
        let rows = self.menu_rows(menu, cx);
        let row = move |i: usize,
                        (text, enabled, checked): (String, bool, bool),
                        cx: &mut Context<Self>| {
            div()
                .id(("format-menu-row", i))
                .debug_selector(move || format!("format-menu-{i}"))
                .h(px(26.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(4.))
                .when(i == highlight && enabled, |d| d.bg(rgb(theme::FOCUS_BG)))
                .text_color(rgb(if enabled { theme::TEXT } else { FAINT }))
                .child(div().w(px(10.)).child(if checked { "●" } else { "" }))
                .child(text)
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |s, _, w, cx| s.choose(menu, i, w, cx)))
                })
        };
        if menu == Menu::Font {
            let count = rows.len();
            let current = self.pane_format().font;
            return div()
                .w(px(280.))
                .h(px(320.))
                .child(
                    uniform_list(
                        "format-fonts",
                        count,
                        cx.processor(move |s: &mut Library, range: Range<usize>, _, cx| {
                            let highlight = s.pane.menu.as_ref().map_or(0, |o| o.highlight);
                            let families = sela::fonts::shared().catalog();
                            range
                                .filter_map(|i| {
                                    let name = if i == 0 {
                                        BUNDLED.to_owned()
                                    } else {
                                        families.as_ref()?.families().get(i - 1)?.clone()
                                    };
                                    let checked = if i == 0 {
                                        current.is_none()
                                    } else {
                                        current.as_deref() == Some(name.as_str())
                                    };
                                    Some(
                                        div()
                                            .id(("format-font", i))
                                            .debug_selector(move || format!("format-font-{i}"))
                                            .h(px(28.))
                                            .px_2()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .rounded(px(4.))
                                            .cursor_pointer()
                                            .when(i == highlight, |d| d.bg(rgb(theme::FOCUS_BG)))
                                            .when(checked, |d| d.font_weight(FontWeight::SEMIBOLD))
                                            .hover(|d| d.bg(rgb(theme::HOVER)))
                                            .on_click(cx.listener(move |s, _, w, cx| {
                                                s.choose(Menu::Font, i, w, cx)
                                            }))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .child(if i == 0 {
                                                        t!(Msg::BundledFont, name = BUNDLED)
                                                    } else {
                                                        name.clone()
                                                    }),
                                            )
                                            // EW8-OBS-028: a sample in the
                                            // family itself. Only visible rows
                                            // render, so GPUI loads only those.
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .max_w(px(130.))
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_size(px(15.))
                                                    .font_family(SharedString::from(name.clone()))
                                                    .child(name),
                                            ),
                                    )
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .track_scroll(&self.pane.fonts)
                    .size_full(),
                )
                .into_any_element();
        }
        div()
            .min_w(px(200.))
            .flex()
            .flex_col()
            .when(menu == Menu::Size, |d| {
                d.child(
                    div()
                        .px_2()
                        .py_1()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(t!(Msg::AutoSizing)),
                )
            })
            .children(rows.into_iter().enumerate().map(|(i, r)| {
                let separator = menu == Menu::Size && i == 2;
                div()
                    .when(separator, |d| {
                        d.mt_1()
                            .pt_1()
                            .border_t_1()
                            .border_color(rgb(theme::BORDER))
                    })
                    .child(row(i, r, cx))
            }))
            .into_any_element()
    }

    fn color_popover(&self, pick: Pick, cx: &mut Context<Self>) -> AnyElement {
        let current = self.color_of(pick);
        div()
            .w(px(268.))
            .p_1()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_3()
                    .text_size(px(12.))
                    .child(
                        div()
                            .border_b_2()
                            .border_color(rgb(ACCENT))
                            .child(t!(Msg::SwatchesTab)),
                    )
                    .child(div().text_color(rgb(FAINT)).child(t!(Msg::SpectrumTab)))
                    .child(div().text_color(rgb(FAINT)).child(t!(Msg::ValuesTab))),
            )
            .children(palette().into_iter().enumerate().map(|(r, row)| {
                div()
                    .flex()
                    .gap(px(2.))
                    .when(r == 0, |d| d.mb_1())
                    .children(row.into_iter().enumerate().map(|(c, color)| {
                        div()
                            .id(("format-swatch", r * 16 + c))
                            .size(px(18.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(if color == current {
                                ACCENT
                            } else {
                                theme::FIELD_BORDER
                            }))
                            .when(color == current, |d| d.border_2())
                            .bg(rgb_of(color))
                            .cursor_pointer()
                            .on_click(
                                cx.listener(move |s, _, w, cx| s.pick_color(pick, color, w, cx)),
                            )
                    }))
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(label(t!(Msg::HexValueLabel)))
                    .child(
                        div()
                            .w(px(96.))
                            .h(px(26.))
                            .px_1()
                            .flex()
                            .items_center()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(theme::FIELD))
                            .on_action(cx.listener(move |s, _: &text_input::Enter, w, cx| {
                                s.commit_hex(pick, w, cx)
                            }))
                            .child(self.pane.hex.clone()),
                    ),
            )
            .into_any_element()
    }

    /// A trigger with its popover when open.
    pub(super) fn dropdown(
        &self,
        menu: Menu,
        trigger: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.pane.menu.as_ref().is_some_and(|o| o.menu == menu);
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .child(trigger.w_full())
            .when(open, |d| {
                let content = match menu {
                    Menu::Color(pick) => self.color_popover(pick, cx),
                    Menu::Media => self.media_popover(menu, cx),
                    Menu::Shapes => self.shape_popover(cx),
                    _ => self.menu_list(menu, cx),
                };
                d.child(self.popover(content, cx))
            })
    }

    pub(super) fn color_dropdown(&self, ctl: Ctl, pick: Pick, cx: &mut Context<Self>) -> Div {
        let format = self.pane_format();
        let element = self.element().and_then(|e| pick.of(e).map(|_| pick.on(e)));
        let enabled = element.unwrap_or(pick.enabled(&format));
        let color = self.color_of(pick);
        div().w(px(64.)).flex_shrink_0().child(
            self.dropdown(
                Menu::Color(pick),
                self.trigger(
                    ctl,
                    Menu::Color(pick),
                    div()
                        .w(px(32.))
                        .h(px(14.))
                        .rounded(px(2.))
                        .border_1()
                        .border_color(rgb(theme::INACTIVE))
                        .bg(rgb_of(color)),
                    enabled,
                    cx,
                ),
                cx,
            ),
        )
    }

    pub(super) fn number(&self, num: Num, enabled: bool, cx: &mut Context<Self>) -> Div {
        let arrow = move |up: bool, cx: &mut Context<Self>| {
            div()
                .id(("format-spin", num.index() * 2 + usize::from(up)))
                .h(px(11.))
                .w(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(8.))
                .text_color(rgb(theme::MUTED))
                .child(if up { "▲" } else { "▼" })
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .hover(|d| d.text_color(rgb(ACCENT)))
                        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                        .on_click(cx.listener(move |s, _, _, cx| s.step_num(num, up, cx)))
                })
        };
        div()
            .w(px(64.))
            .flex_shrink_0()
            .h(px(26.))
            .pl_1()
            .flex()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(theme::FIELD))
            .when(!enabled, |d| d.opacity(0.5))
            .on_action(cx.listener(move |s, _: &text_input::Enter, _, cx| s.commit_num(num, cx)))
            .on_action(cx.listener(move |s, _: &text_input::Up, _, cx| {
                s.commit_num(num, cx);
                s.step_num(num, true, cx)
            }))
            .on_action(cx.listener(move |s, _: &text_input::Down, _, cx| {
                s.commit_num(num, cx);
                s.step_num(num, false, cx)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.pane.nums[num.index()].clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(arrow(true, cx))
                    .child(arrow(false, cx)),
            )
    }

    fn track_bounds(&self, num: Num) -> impl IntoElement {
        let tracks = self.pane.tracks.clone();
        let i = num.index();
        canvas(
            move |bounds, _, _| tracks.borrow_mut()[i] = Some(bounds),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn slider(&self, num: Num, enabled: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let (lo, hi) = num.range();
        let value = self.num_value(num, FALLBACK_SIZE);
        let fraction = (value - lo) as f32 / (hi - lo) as f32;
        let fill = if enabled { ACCENT } else { theme::DISABLED };
        div()
            .id(("format-slider", num.index()))
            .debug_selector(move || format!("format-slider-{num:?}"))
            .flex_1()
            .h(px(22.))
            .relative()
            .flex()
            .items_center()
            .rounded(px(4.))
            .when(enabled, |d| {
                d.track_focus(&self.pane.sliders[num.index()])
                    .key_context("SelaSlider")
                    .cursor_pointer()
                    .focus_visible(|d| d.bg(rgb(theme::FOCUS_BG)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                            w.prevent_default();
                            s.drag_start(num, e.position, cx)
                        }),
                    )
                    .on_action(
                        cx.listener(move |s, _: &StepDown, _, cx| s.step_num(num, false, cx)),
                    )
                    .on_action(cx.listener(move |s, _: &StepUp, _, cx| s.step_num(num, true, cx)))
            })
            .child(self.track_bounds(num))
            .child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgb(theme::BORDER))
                    .child(
                        div()
                            .h_full()
                            .w(relative(fraction))
                            .rounded_full()
                            .bg(rgb(fill)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(fraction))
                    .ml(px(-6.))
                    .size(px(12.))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(fill))
                    .bg(rgb(theme::FIELD)),
            )
    }

    pub(super) fn dial(&self, num: Num, enabled: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let angle = num.dialed(self.num_value(num, 0) as u16);
        let (dx, dy) = dial_point(angle, 8.);
        let ink = if enabled { ACCENT } else { theme::DISABLED };
        div()
            .id(("format-dial", num.index()))
            .debug_selector(move || match num {
                Num::Angle => "format-dial".into(),
                _ => format!("format-dial-{num:?}"),
            })
            .flex_shrink_0()
            .size(px(28.))
            .relative()
            .rounded_full()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(theme::CHROME))
            .when(enabled, |d| {
                d.track_focus(&self.pane.sliders[num.index()])
                    .key_context("SelaSlider")
                    .cursor_pointer()
                    .focus_visible(|d| d.border_color(rgb(ACCENT)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                            w.prevent_default();
                            s.drag_start(num, e.position, cx)
                        }),
                    )
                    .on_action(
                        cx.listener(move |s, _: &StepDown, _, cx| s.step_num(num, false, cx)),
                    )
                    .on_action(cx.listener(move |s, _: &StepUp, _, cx| s.step_num(num, true, cx)))
            })
            .child(self.track_bounds(num))
            .child(
                div()
                    .absolute()
                    .left(px(13. + dx - 3.))
                    .top(px(13. + dy - 3.))
                    .size(px(6.))
                    .rounded_full()
                    .bg(rgb(ink)),
            )
    }

    pub(super) fn slider_row(&self, num: Num, enabled: bool, cx: &mut Context<Self>) -> Div {
        div()
            .mt_1()
            .flex()
            .flex_col()
            .child(label(match num {
                Num::OutlineSize | Num::BorderSize | Num::MirrorSize => t!(Msg::NumSize),
                Num::Offset | Num::DropOffset => t!(Msg::OffsetLabel),
                Num::MirrorDistance => t!(Msg::DistanceLabel),
                Num::Volume => t!(Msg::OutputVolume),
                Num::Blur | Num::DropBlur | Num::MirrorBlur => t!(Msg::BlurLabel),
                _ => t!(Msg::OpacityLabel),
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.slider(num, enabled, cx))
                    .child(self.number(num, enabled, cx)),
            )
    }

    pub(super) fn format_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.sync_pane(window, cx);
        let element = self.element().is_some();
        let has_file = self.shown_media().is_some();
        let tab = if self.layouts && !element {
            Tab::Slide
        } else if element {
            // One tab for what is in the element, whatever that is.
            match (self.pane.element_tab, has_file) {
                (Tab::Text, true) => Tab::Media,
                (Tab::Media, false) => Tab::Text,
                (tab, _) => tab,
            }
        } else {
            self.pane.tab
        };
        let style = (tab == Tab::Style).then(|| self.style_tab(cx));
        let arrange = (tab == Tab::Arrange).then(|| self.arrange_tab(cx));
        let slide = (tab == Tab::Slide).then(|| self.slide_tab(cx));
        let text = (tab == Tab::Text).then(|| self.text_tab(cx));
        let media = (tab == Tab::Media).then(|| self.media_tab(cx));
        div()
            .id("format-pane")
            // Runs after a clicked field focuses itself (bubble order), so
            // only clicks on chrome or disabled controls keep the caret.
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .w(px(WIDTH))
            .flex_shrink_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(rgb(theme::SURFACE))
            .border_l_1()
            .border_color(rgb(theme::BORDER))
            // EW8-OBS-027: the Slide pane with a Text tab beside it; the
            // Layouts tab edits the master in a Slide pane alone
            // (EW8-OBS-043).
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .px_2()
                    .pt_1()
                    .gap_1()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .text_size(px(12.))
                    .when(!element, |d| {
                        d.child(self.tab_button(Ctl::TabSlide, Tab::Slide, tab, cx))
                    })
                    .when(element, |d| {
                        d.child(self.tab_button(Ctl::TabStyle, Tab::Style, tab, cx))
                    })
                    .when((!self.layouts || element) && !has_file, |d| {
                        d.child(self.tab_button(Ctl::TabText, Tab::Text, tab, cx))
                    })
                    .when(has_file, |d| {
                        d.child(self.tab_button(Ctl::TabMedia, Tab::Media, tab, cx))
                    })
                    .when(element, |d| {
                        d.child(self.tab_button(Ctl::TabArrange, Tab::Arrange, tab, cx))
                    }),
            )
            .child(
                div()
                    .id("format-pane-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_3()
                    .pb_3()
                    .children(slide)
                    .children(style)
                    .children(text)
                    .children(media)
                    .children(arrange)
                    // Theme mode (M1-08): Theme Elements under the Slide
                    // tab, margins under the Text tab.
                    .children(
                        (tab == Tab::Slide)
                            .then(|| self.theme_elements(cx))
                            .flatten(),
                    )
                    .children((tab == Tab::Text).then(|| self.theme_margins(cx)).flatten()),
            )
            .into_any_element()
    }

    fn tab_button(
        &self,
        ctl: Ctl,
        value: Tab,
        active: Tab,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let select = move |s: &mut Library, cx: &mut Context<Library>| {
            match s.element().is_some() {
                true => s.pane.element_tab = value,
                false => s.pane.tab = value,
            }
            s.pane.menu = None;
            cx.notify();
        };
        div()
            .id(("format-tab", ctl as usize))
            .debug_selector(move || format!("format-{ctl:?}"))
            .role(Role::Tab)
            .accessibility_id(format!("format-{ctl:?}"))
            .aria_selected(value == active)
            .track_focus(
                &self.pane.buttons[ctl as usize]
                    .clone()
                    .tab_stop(true)
                    .tab_index(ctl.tab()),
            )
            .key_context("SelaControl")
            .px_2()
            .py_1()
            .cursor_pointer()
            .border_b_2()
            .border_color(rgb(if value == active {
                ACCENT
            } else {
                theme::SURFACE
            }))
            .text_color(rgb(if value == active {
                theme::TEXT
            } else {
                theme::MUTED
            }))
            .hover(|d| d.text_color(rgb(theme::TEXT)))
            .focus_visible(|d| d.bg(rgb(theme::FOCUS_BG)))
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .on_action(cx.listener(move |s, _: &ActivateControl, w, cx| {
                w.prevent_default();
                select(s, cx)
            }))
            .on_click(cx.listener(move |s, _, _, cx| select(s, cx)))
            .child(match value {
                Tab::Slide => t!(Msg::SlideTab),
                Tab::Text => t!(Msg::EditorText),
                Tab::Style => t!(Msg::StyleTab),
                Tab::Media => t!(Msg::EditorMedia),
                Tab::Arrange => t!(Msg::ArrangeTab),
            })
    }

    /// EW8-OBS-032 Slide pane, Background section only: Fill ▾, the color
    /// or the image with Select Media… and Aspect Ratio ▾, then Edit Slide
    /// Layouts. Theme Elements are in `theme_mode`. Media Usage, Repeating, Rotate, flip and
    /// Opacity are not built (M1-05q, M1-05r).
    fn slide_tab(&mut self, cx: &mut Context<Self>) -> Div {
        let shown = self.pane_background();
        let choice = FillChoice::of(&shown, self.on_top());
        let (kind, below) = self.followed();
        let described = describe(below, cx);
        let follows = match kind {
            Some(kind) => t!(
                Msg::FollowsKind,
                name = super::presentation_mode::kind_name(kind),
                description = described
            ),
            None => t!(Msg::FollowsMaster, description = described),
        };
        let layout = match self.layouts {
            true => self.master,
            false => {
                let section = self.draft.sections.get(self.section);
                section.and_then(|section| section.elements.kind)
            }
        };
        let swatch = match (&shown, self.layouts) {
            (Shown::Own(Some(own)), true) => Some(own),
            _ => below,
        };
        let swatch = match plan(swatch) {
            Plan::Color(rgb) => rgb,
            Plan::Image(..) | Plan::Video(..) => [0x30, 0x34, 0x3a],
        };
        let own = match &shown {
            Shown::Own(Some(b)) => Some(b.clone()),
            _ => None,
        };
        let image = own.as_ref().and_then(|b| b.image_ref().cloned());
        let video = own.as_ref().and_then(|b| match &b.fill {
            Fill::Video { video, repeat, .. } => Some((video.clone(), *repeat)),
            _ => None,
        });
        let media_name = image
            .as_ref()
            .map(|i| i.name.clone())
            .or_else(|| video.as_ref().map(|(v, _)| v.name.clone()));
        if media_name.is_some() {
            let kind = match image {
                Some(_) => MediaKind::Images,
                None => MediaKind::Videos,
            };
            self.list_kind(kind, cx);
        }
        let aspect = own.as_ref().map_or(Aspect::default(), |b| b.aspect);
        div()
            .flex()
            .flex_col()
            .child(section(t!(Msg::SectionSlideLayout)))
            // EW8-OBS-037: one layout, the Master.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(48.))
                            .h(px(27.))
                            .rounded(px(2.))
                            .border_1()
                            .border_color(rgb(theme::INACTIVE))
                            .bg(rgb_of(swatch)),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .child(super::master_mode::master_name(layout)),
                    ),
            )
            .child(section(t!(Msg::SectionBackground)))
            .child(self.dropdown(
                Menu::Fill,
                self.trigger(
                    Ctl::Fill,
                    Menu::Fill,
                    choice.map_or("", FillChoice::label),
                    true,
                    cx,
                ),
                cx,
            ))
            .when(choice == Some(FillChoice::Master), |d| {
                d.child(
                    div()
                        .debug_selector(|| "format-master-note".into())
                        .mt_1()
                        .text_size(px(11.))
                        .text_color(rgb(theme::MUTED))
                        .child(follows),
                )
            })
            .when(choice == Some(FillChoice::Color), |d| {
                d.child(
                    div()
                        .mt_1()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(div().w(px(46.)).child(label(t!(Msg::ColorLabel))))
                        .child(self.color_dropdown(Ctl::BackgroundColor, Pick::Background, cx)),
                )
            })
            .when(choice == Some(FillChoice::Media), |d| {
                d.child(self.media_shown(media_name.as_deref(), self.pane.media.kind, cx))
                    .child(self.media_picker(t!(Msg::SelectMedia), true, cx))
                    .child(self.aspect_row(aspect, true, cx))
                    // EW8-OBS-032: Repeating, enabled for a video (disabled for
                    // an image, so not shown for one here).
                    .when_some(video.as_ref().map(|(_, repeat)| *repeat), |d, repeat| {
                        d.child(self.repeat_row(repeat, true, cx))
                    })
            })
            .when(!self.layouts && self.theme.is_none(), |d| {
                d.child(div().mt_3().flex().child(self.pane_button(
                    Ctl::EditLayouts,
                    t!(Msg::EditSlideLayouts),
                    false,
                    true,
                    cx,
                    |s, w, cx| {
                        let slide = s.draft.sections.get(s.section);
                        match s.presentation {
                            true => {
                                let kind = slide.and_then(|slide| slide.elements.kind);
                                s.show_master(kind, w, cx)
                            }
                            false => s.edit_layouts(true, w, cx),
                        }
                    },
                )))
            })
    }

    /// The thumbnail and name of a chosen file.
    pub(super) fn media_shown(&self, name: Option<&str>, kind: MediaKind, cx: &App) -> Div {
        let thumb = name.and_then(|name| self.pane.media.thumbs.get(name).cloned().flatten());
        div()
            .mt_1()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w(px(96.))
                    .h(px(54.))
                    .flex_shrink_0()
                    .rounded(px(2.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(theme::INACTIVE))
                    .bg(rgb(theme::BLACK))
                    .children(thumb.map(|t| img(t).size_full())),
            )
            .child(
                div()
                    .debug_selector(|| "format-media-name".into())
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(12.))
                    .child(name.map_or_else(
                        || t!(Msg::FillNone).to_owned(),
                        |name| media_title(kind, name, cx),
                    )),
            )
    }

    /// Select Media… or Replace Media… with its list.
    pub(super) fn media_picker(
        &self,
        label: &'static str,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = |s: &mut Library, w: &mut Window, cx: &mut Context<Library>| {
            s.open_menu(Menu::Media, w, cx)
        };
        let button = self.pane_button(Ctl::SelectMedia, label, false, enabled, cx, open);
        let list = self.dropdown(Menu::Media, button, cx);
        div().mt_1().flex().child(list)
    }

    pub(super) fn repeat_row(&self, on: bool, enabled: bool, cx: &mut Context<Self>) -> Div {
        let state = if on {
            t!(Msg::RepeatingOn)
        } else {
            t!(Msg::RepeatingOff)
        };
        let turn = |s: &mut Library, _: &mut Window, cx: &mut Context<Library>| s.toggle_repeat(cx);
        let button = self.pane_button(Ctl::Repeat, state, on, enabled, cx, turn);
        div()
            .mt_1()
            .flex()
            .items_center()
            .gap_1()
            .child(div().w(px(80.)).child(label(t!(Msg::RepeatingLabel))))
            .child(button.debug_selector(|| "format-repeat".into()))
    }

    pub(super) fn aspect_row(&self, aspect: Aspect, enabled: bool, cx: &mut Context<Self>) -> Div {
        let shown = aspect_label(aspect);
        let trigger = self.trigger(Ctl::Aspect, Menu::Aspect, shown, enabled, cx);
        div()
            .mt_1()
            .flex()
            .items_center()
            .gap_1()
            .child(div().w(px(80.)).child(label(t!(Msg::AspectRatioLabel))))
            .child(self.dropdown(Menu::Aspect, trigger, cx))
    }

    pub(super) fn media_popover(&self, menu: Menu, cx: &mut Context<Self>) -> AnyElement {
        const COLUMNS: usize = 3;
        let highlight = self.pane.menu.as_ref().map_or(0, |o| o.highlight);
        let rows = self.menu_rows(menu, cx);
        let count = rows.len() - 1;
        let import_enabled = rows[count].1;
        let import_label = rows[count].0.clone();
        let status = |text: String, color: theme::Color| {
            div()
                .p_2()
                .text_size(px(12.))
                .text_color(rgb(color))
                .child(text)
                .into_any_element()
        };
        let videos = self.pane.media.kind == MediaKind::Videos;
        let body = match &self.pane.media.names {
            None => Empty.into_any_element(),
            Some(Err(e)) => status(e.clone(), theme::WARNING),
            Some(Ok(_)) if count == 0 && videos => status(t!(Msg::NoVideosYet).into(), FAINT),
            Some(Ok(_)) if count == 0 => status(t!(Msg::NoImagesYet).into(), FAINT),
            Some(Ok(_)) => div()
                .h(px(260.))
                .child(
                    uniform_list(
                        "media-grid",
                        count.div_ceil(COLUMNS),
                        cx.processor(move |s: &mut Library, range: Range<usize>, _, cx| {
                            let rows = s.menu_rows(menu, cx);
                            let highlight = s.pane.menu.as_ref().map_or(0, |o| o.highlight);
                            let names = match &s.pane.media.names {
                                Some(Ok(names)) => names.clone(),
                                _ => Vec::new(),
                            };
                            range
                                .map(|row| {
                                    div().flex().gap_1().children(
                                        (row * COLUMNS..(row * COLUMNS + COLUMNS).min(names.len()))
                                            .map(|i| {
                                                let thumb = s
                                                    .pane
                                                    .media
                                                    .thumbs
                                                    .get(&names[i])
                                                    .cloned()
                                                    .flatten();
                                                let checked = rows[i].2;
                                                div()
                                                    .id(("media-item", i))
                                                    .debug_selector(move || {
                                                        format!("media-item-{i}")
                                                    })
                                                    .w(px(96.))
                                                    .p(px(2.))
                                                    .flex()
                                                    .flex_col()
                                                    .rounded(px(4.))
                                                    .border_1()
                                                    .border_color(rgb(if checked {
                                                        ACCENT
                                                    } else {
                                                        theme::FIELD
                                                    }))
                                                    .when(i == highlight, |d| {
                                                        d.bg(rgb(theme::FOCUS_BG))
                                                    })
                                                    .cursor_pointer()
                                                    .hover(|d| d.bg(rgb(theme::HOVER)))
                                                    .on_click(cx.listener(move |s, _, w, cx| {
                                                        s.choose(menu, i, w, cx)
                                                    }))
                                                    .child(
                                                        div()
                                                            .w(px(90.))
                                                            .h(px(50.))
                                                            .bg(rgb(theme::BLACK))
                                                            .children(
                                                                thumb.map(|t| img(t).size_full()),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(11.))
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .child(media_title(
                                                                s.pane.media.kind,
                                                                &names[i],
                                                                cx,
                                                            )),
                                                    )
                                            }),
                                    )
                                })
                                .collect::<Vec<_>>()
                        }),
                    )
                    .size_full(),
                )
                .into_any_element(),
        };
        div()
            .w(px(306.))
            .flex()
            .flex_col()
            .gap_1()
            // EW8-OBS-039 lists Videos, Images and Feeds in a category ▾;
            // Sela has Videos and Images as two category buttons.
            .child(
                div().flex().gap_1().px_1().children(
                    [
                        (MediaKind::Videos, Msg::VideosHeader, "media-videos"),
                        (MediaKind::Images, Msg::ImagesHeader, "media-images"),
                    ]
                    .into_iter()
                    .map(|(kind, msg, id)| {
                        let active = self.pane.media.kind == kind;
                        div()
                            .id(id)
                            .debug_selector(move || id.into())
                            .role(Role::Tab)
                            .aria_label(t!(msg))
                            .aria_selected(active)
                            .accessibility_id(id)
                            .px_2()
                            .py_1()
                            .rounded(px(4.))
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(if active { theme::TEXT } else { theme::MUTED }))
                            .when(active, |d| d.bg(rgb(theme::HOVER)))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |s, _, _, cx| s.media_category(kind, cx)))
                            .child(t!(msg))
                    }),
                ),
            )
            .child(body)
            .child(
                div()
                    .id("media-import")
                    .debug_selector(|| "media-import".into())
                    .role(Role::MenuItem)
                    .aria_label(import_label.clone())
                    .accessibility_id("media-import")
                    .mt_1()
                    .pt_1()
                    .h(px(28.))
                    .px_2()
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .when(highlight == count && import_enabled, |d| {
                        d.bg(rgb(theme::FOCUS_BG))
                    })
                    .text_color(rgb(if import_enabled { theme::TEXT } else { FAINT }))
                    .child(import_label)
                    .when(import_enabled, |d| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |s, _, w, cx| s.choose(menu, count, w, cx)))
                    }),
            )
            .into_any_element()
    }
}

/// The master as the Slide pane names it for a slide that follows it.
fn describe(master: Option<&Background>, cx: &App) -> String {
    match master.map(|b| &b.fill) {
        None | Some(Fill::None) => t!(Msg::DescribeNoFill).into(),
        Some(Fill::Color(rgb)) => t!(Msg::DescribeColorFill, hex = hex(*rgb)),
        Some(Fill::Media(None)) => t!(Msg::DescribeMediaNoImage).into(),
        Some(Fill::Media(Some(image))) => t!(
            Msg::DescribeMedia,
            name = media_title(MediaKind::Images, &image.name, cx),
            aspect = aspect_label(master.map_or(Aspect::default(), |b| b.aspect))
        ),
        Some(Fill::Video { video, .. }) => t!(
            Msg::DescribeMedia,
            name = media_title(MediaKind::Videos, &video.name, cx),
            aspect = aspect_label(master.map_or(Aspect::default(), |b| b.aspect))
        ),
    }
}

impl Library {
    fn text_tab(&self, cx: &mut Context<Self>) -> Div {
        let format = self.pane_format();
        let catalog = sela::fonts::shared().catalog();
        let (font, font_ready) = font_label(catalog.as_deref(), &format);
        let fixed = matches!(format.size, Some(Size::Fixed(_)));
        let outline = format.outline.is_some_and(|o| o.enabled);
        let shadow = format.shadow.is_some_and(|s| s.enabled);
        let style = |ctl: Ctl, content: Div, pressed: bool, cx: &mut Context<Self>| {
            self.pane_button(ctl, content, pressed, true, cx, move |s, _, cx| {
                s.toggle_style(ctl, cx)
            })
        };
        let align = |ctl: Ctl, value: Align, cx: &mut Context<Self>| {
            self.pane_button(
                ctl,
                align_icon(value),
                format.align.unwrap_or(Align::Center) == value,
                true,
                cx,
                move |s, _, cx| {
                    s.apply_format(cx, |f| f.align = Some(value));
                },
            )
        };
        let valign = |ctl: Ctl, value: VAlign, cx: &mut Context<Self>| {
            self.pane_button(
                ctl,
                valign_icon(value),
                format.valign.unwrap_or(VAlign::Middle) == value,
                true,
                cx,
                move |s, _, cx| {
                    s.apply_format(cx, |f| f.valign = Some(value));
                },
            )
        };
        let size_box = if fixed {
            div()
                .flex_1()
                .flex()
                .gap_1()
                .child(self.number(Num::Size, true, cx).flex_1())
                .child(div().w(px(30.)).child(self.dropdown(
                    Menu::Size,
                    self.trigger(Ctl::Size, Menu::Size, "", true, cx),
                    cx,
                )))
        } else {
            div().flex_1().flex().child(self.dropdown(
                Menu::Size,
                self.trigger(Ctl::Size, Menu::Size, t!(Msg::SizeAutoTrigger), true, cx),
                cx,
            ))
        };
        div()
            .child(
                div()
                    .mt_2()
                    .mx_auto()
                    .flex()
                    .w(px(150.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .text_size(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .py(px(3.))
                            .flex()
                            .justify_center()
                            .bg(rgb(theme::FOCUS_BG))
                            .text_color(rgb(theme::FOCUS_TEXT))
                            .child(t!(Msg::StyleTab)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .py(px(3.))
                            .flex()
                            .justify_center()
                            .text_color(rgb(FAINT))
                            .child(t!(Msg::LayoutTabInert)),
                    ),
            )
            .child(section(t!(Msg::SectionFont)))
            .child(self.dropdown(
                Menu::Font,
                self.trigger(Ctl::Font, Menu::Font, font, font_ready, cx),
                cx,
            ))
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(46.)).child(label(t!(Msg::NumSize))))
                    .child(size_box)
                    .child(
                        self.pane_button(Ctl::SizeDown, "A▾", false, true, cx, |s, _, cx| {
                            s.step_size(false, cx)
                        }),
                    )
                    .child(
                        self.pane_button(Ctl::SizeUp, "A▴", false, true, cx, |s, _, cx| {
                            s.step_size(true, cx)
                        }),
                    ),
            )
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().w(px(46.)).child(label(t!(Msg::ColorLabel))))
                    .child(self.color_dropdown(Ctl::Color, Pick::Text, cx)),
            )
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(style(
                        Ctl::Bold,
                        div().font_weight(FontWeight::BOLD).child("B"),
                        format.bold == Some(true),
                        cx,
                    ))
                    .child(style(
                        Ctl::Italic,
                        div().italic().child("I"),
                        format.italic == Some(true),
                        cx,
                    ))
                    .child(style(
                        Ctl::Underline,
                        div().underline().child("U"),
                        format.underline == Some(true),
                        cx,
                    ))
                    .child(inert_box("X²"))
                    .child(inert_box("X₂"))
                    .child(div().flex_1())
                    .child(inert_box("⇤"))
                    .child(inert_box("⇥")),
            )
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(align(Ctl::Left, Align::Left, cx))
                    .child(align(Ctl::Center, Align::Center, cx))
                    .child(align(Ctl::Right, Align::Right, cx))
                    .child(div().w(px(10.)))
                    .child(valign(Ctl::Top, VAlign::Top, cx))
                    .child(valign(Ctl::Middle, VAlign::Middle, cx))
                    .child(valign(Ctl::Bottom, VAlign::Bottom, cx)),
            )
            .child(section(t!(Msg::SectionOutline)))
            .child(self.dropdown(
                Menu::Outline,
                self.trigger(
                    Ctl::OutlineType,
                    Menu::Outline,
                    if outline {
                        t!(Msg::OutlineOuter)
                    } else {
                        t!(Msg::FillNone)
                    },
                    true,
                    cx,
                ),
                cx,
            ))
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(self.color_dropdown(Ctl::OutlineColor, Pick::Outline, cx))
                    .child(inert_box(t!(Msg::RoundInert)).flex_1().justify_between()),
            )
            .child(self.slider_row(Num::OutlineSize, outline, cx))
            .child(self.slider_row(Num::OutlineOpacity, outline, cx))
            .child(section(t!(Msg::SectionShadow)))
            .child(self.dropdown(
                Menu::Shadow,
                self.trigger(
                    Ctl::ShadowMode,
                    Menu::Shadow,
                    if shadow {
                        t!(Msg::ShadowEnabled)
                    } else {
                        t!(Msg::FillNone)
                    },
                    true,
                    cx,
                ),
                cx,
            ))
            .child(div().mt_1().flex().child(self.color_dropdown(
                Ctl::ShadowColor,
                Pick::Shadow,
                cx,
            )))
            .child(
                div()
                    .mt_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(46.)).child(label(t!(Msg::AngleLabel))))
                    .child(self.dial(Num::Angle, shadow, cx))
                    .child(self.number(Num::Angle, shadow, cx)),
            )
            .child(self.slider_row(Num::Offset, shadow, cx))
            .child(self.slider_row(Num::Blur, shadow, cx))
            .child(self.slider_row(Num::ShadowOpacity, shadow, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn hex_round_trips_and_rejects_malformed_values() {
        assert_eq!(parse_hex("#ff0080"), Some([255, 0, 128]));
        assert_eq!(parse_hex(" 00FF00 "), Some([0, 255, 0]));
        for bad in ["", "#fff", "#12345g", "#1234567", "1234+6"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
        assert_eq!(hex([255, 0, 128]), "#FF0080");
        assert_eq!(parse_hex(&hex([1, 2, 3])), Some([1, 2, 3]));
    }

    #[test]
    fn slider_maps_position_to_range_and_clamps() {
        assert_eq!(slider_value(Num::OutlineSize, 100., 100., 200.), 1);
        assert_eq!(slider_value(Num::OutlineSize, 300., 100., 200.), 50);
        assert_eq!(slider_value(Num::OutlineSize, 500., 100., 200.), 50);
        assert_eq!(slider_value(Num::ShadowOpacity, 0., 100., 200.), 0);
        assert_eq!(slider_value(Num::ShadowOpacity, 200., 100., 200.), 50);
        assert_eq!(slider_value(Num::Blur, 150., 100., 0.), 0);
    }

    #[test]
    fn dial_uses_the_renderer_angle_convention() {
        assert_eq!(dial_angle(10., 0.), 0);
        assert_eq!(dial_angle(0., -10.), 90);
        assert_eq!(dial_angle(-10., 0.), 180);
        assert_eq!(dial_angle(10., 10.), 315, "down-right, the EW theme shadow");
        assert_eq!(dial_angle(0., 0.), 0);
        for angle in [0, 45, 90, 180, 270, 315, 359] {
            let (dx, dy) = dial_point(angle, 10.);
            assert_eq!(dial_angle(dx, dy), angle);
        }
    }

    #[test]
    fn values_default_to_the_theme_and_set_keeps_the_rest() {
        let mut f = SlideFormat::default();
        assert_eq!(Num::OutlineSize.get(&f, 0), 7);
        assert_eq!(Num::Angle.get(&f, 0), 315);
        assert_eq!(Num::Size.get(&f, 64), 64);
        assert!(!Num::Size.enabled(&f) && !Num::Blur.enabled(&f));
        Num::Blur.set(&mut f, 20);
        assert_eq!(f.shadow, Some(Shadow { blur: 20, ..SHADOW }));
        Pick::Outline.set(&mut f, [9, 8, 7]);
        assert_eq!(
            f.outline,
            Some(Outline {
                color: [9, 8, 7],
                ..OUTLINE
            })
        );
        assert_eq!(Pick::Text.get(&f), WHITE);
        assert_eq!(Num::Angle.step(0, false), 359);
        assert_eq!(Num::Angle.step(359, true), 0);
        assert_eq!(Num::OutlineSize.step(50, true), 50);
        assert_eq!(Num::OutlineSize.step(1, false), 1);
        for num in NUMS.into_iter().filter(|num| !num.of_element()) {
            let (lo, hi) = num.range();
            for v in [lo, hi] {
                let mut f = SlideFormat::default();
                num.set(&mut f, v);
                assert!(f.is_valid(), "{num:?} {v}");
            }
        }
    }

    #[test]
    fn palette_has_a_grey_ramp_over_a_hue_grid() {
        let rows = palette();
        assert_eq!(rows.len(), 6);
        assert!(rows.iter().all(|r| r.len() == 12));
        assert_eq!(rows[0][0], [255, 255, 255]);
        assert_eq!(rows[0][11], [0, 0, 0]);
        assert!(rows[0].iter().all(|c| c[0] == c[1] && c[1] == c[2]));
        let red = rows[3][0];
        assert!(red[0] > red[1] && red[1] == red[2], "{red:?}");
    }

    #[test]
    fn font_label_waits_for_the_scan() {
        let format = SlideFormat {
            font: Some("Arial".into()),
            ..Default::default()
        };
        assert_eq!(font_label(None, &format), ("Arial".into(), false));
        let catalog = sela::fonts::Catalog::scan_with(Vec::<PathBuf>::new(), 0);
        assert_eq!(font_label(Some(&catalog), &format), ("Arial".into(), true));
        assert_eq!(
            font_label(Some(&catalog), &SlideFormat::default()),
            ("DejaVu Sans".into(), true)
        );
    }
}
