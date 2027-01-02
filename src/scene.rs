//! Owned editable inputs and immutable, resolved scene snapshots. No GPUI types.
use crate::background::{self, Aspect};
use crate::format::{
    Align, LineEdge, LinePlace, MAX_OPACITY, MAX_OUTLINE_SIZE, MAX_SHADOW_BLUR, MAX_SHADOW_OFFSET,
    Script, VAlign,
};
use sha2::{Digest, Sha256};
use std::ops::Range;
use std::{
    fs::File,
    io::{Cursor, Read},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_SCENE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContentVersion {
    pub id: u128,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RendererCapabilities {
    pub max_texture_dimension: u32,
}

#[derive(Clone)]
pub struct ResourceRef {
    pub version: ContentVersion,
    pub path: PathBuf,
    pub sha256: [u8; 32],
}

#[derive(Clone)]
pub enum BackgroundSpec {
    Color([u8; 4]),
    /// An image that fills the output: scaled evenly, the overflow cropped.
    Image(ResourceRef),
}

#[derive(Clone)]
pub struct TextSpec {
    pub content: String,
    pub font: ResourceRef,
    pub font_size: u16,
}

/// Resolved per-slide text style (M1-05g2). Values are Sela's units on the
/// 1080-line reference canvas, not observed EasyWorship ranges; the raster
/// scales them to its own extent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextStyle {
    pub color: [u8; 3],
    /// Of the letters, in percent.
    pub opacity: u8,
    pub script: Script,
    pub align: Align,
    pub valign: VAlign,
    pub underline: bool,
    /// The format wants italic; `synth_italic` means no italic face exists,
    /// so the slant is synthesized at raster time.
    pub italic: bool,
    pub synth_bold: bool,
    pub synth_italic: bool,
    pub outline: Option<OutlineStyle>,
    pub shadow: Option<ShadowStyle>,
}

impl Default for TextStyle {
    /// Today's look: white, centered both ways, no decoration or effects.
    fn default() -> Self {
        Self {
            color: [255, 255, 255],
            opacity: MAX_OPACITY,
            script: Script::Normal,
            align: Align::Center,
            valign: VAlign::Middle,
            underline: false,
            italic: false,
            synth_bold: false,
            synth_italic: false,
            outline: None,
            shadow: None,
        }
    }
}

impl TextStyle {
    /// Same bounds as `format::SlideFormat`, so a valid format resolves to a
    /// valid style and the wire never widens them.
    pub fn is_valid(&self) -> bool {
        self.opacity <= MAX_OPACITY
            && self.outline.is_none_or(|o| {
                (1..=MAX_OUTLINE_SIZE).contains(&o.size) && o.opacity <= MAX_OPACITY
            })
            && self.shadow.is_none_or(|s| {
                s.angle < 360
                    && s.offset <= MAX_SHADOW_OFFSET
                    && s.blur <= MAX_SHADOW_BLUR
                    && s.opacity <= MAX_OPACITY
            })
    }
}

/// EW outline type None/Outer/Center/Inner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutlineStyle {
    pub color: [u8; 3],
    /// Reference-canvas points: its width at 1080 lines.
    pub size: u8,
    pub opacity: u8,
    pub edge: LineEdge,
}

/// EW shadow with the observed dial convention (315 = down-right).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShadowStyle {
    pub color: [u8; 3],
    pub angle: u16,
    pub offset: u8,
    pub blur: u8,
    pub opacity: u8,
}

/// The lyrics text box's distance from each canvas edge, in output pixels
/// (theme or slide margins, M1-08). A cue without insets uses the renderer's
/// fixed inset (`slides::INSET`) on every side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Insets {
    pub left: u32,
    pub right: u32,
    pub top: u32,
    pub bottom: u32,
}

impl Insets {
    pub const fn uniform(side: u32) -> Self {
        Self {
            left: side,
            right: side,
            top: side,
            bottom: side,
        }
    }
}

/// Parts of a slide of Bible verses that are drawn otherwise than its words,
/// as byte ranges of the content (M4-04a).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// Verse numbers: small and raised.
    pub numbers: Vec<Range<usize>>,
    /// Whole lines with the reference, or with the label of a song's slide:
    /// mostly smaller, at a side of their own.
    pub reference: Option<Range<usize>>,
    pub side: Side,
    pub number_look: PartLook,
    pub reference_look: PartLook,
}

/// Where the lines of the reference are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// As the words: the label of a slide.
    Words,
    #[default]
    Right,
    /// Off the right edge.
    Indented,
}

impl Side {
    pub const ALL: [Self; 3] = [Self::Words, Self::Right, Self::Indented];
}

/// Size and color of the numbers or the reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartLook {
    /// Of the words' size, up to 100.
    pub percent: u8,
    /// `None` is the words' color.
    pub color: Option<[u8; 3]>,
    /// Of the reference; `None` is as the words are. Numbers never are.
    pub underline: Option<bool>,
}

impl PartLook {
    /// Measured in the picture of EasyWorship's manual, Main Scripture.
    pub const PERCENT: u8 = 60;
}

impl Default for PartLook {
    fn default() -> Self {
        Self {
            percent: Self::PERCENT,
            color: None,
            underline: None,
        }
    }
}

/// How a piece of a marked text is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Words,
    Number,
    Reference,
}

impl Part {
    pub const ALL: [Self; 3] = [Self::Words, Self::Number, Self::Reference];
}

pub const MAX_MARKED_NUMBERS: usize = 512;

impl Marks {
    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty() && self.reference.is_none()
    }

    /// In order, apart from each other, on characters, and the reference on
    /// lines of its own.
    pub fn is_valid(&self, content: &str) -> bool {
        let mut at = 0;
        let apart = self.numbers.iter().all(|range| {
            let after = range.start >= at && range.start < range.end;
            at = range.end;
            after
                && content
                    .get(range.clone())
                    .is_some_and(|n| !n.contains('\n'))
        });
        let lines = self.reference.as_ref().is_none_or(|range| {
            let whole = range.start < range.end
                && content.get(range.clone()).is_some()
                && (range.start == 0 || content.as_bytes()[range.start - 1] == b'\n')
                && content
                    .as_bytes()
                    .get(range.end)
                    .is_none_or(|b| *b == b'\n');
            let clear = |n: &Range<usize>| n.end <= range.start || n.start >= range.end;
            whole && self.numbers.iter().all(clear)
        });
        let sizes = [self.number_look, self.reference_look];
        let sized = sizes.iter().all(|look| (1..=100).contains(&look.percent));
        apart && lines && sized && self.numbers.len() <= MAX_MARKED_NUMBERS
    }

    /// Whether a text with these marks may have `part`.
    pub fn has(&self, part: Part) -> bool {
        match part {
            Part::Words => true,
            Part::Number => !self.numbers.is_empty(),
            Part::Reference => self.reference.is_some(),
        }
    }

    /// Size of a part beside the words'.
    pub fn scale(&self, part: Part) -> f32 {
        f32::from(match part {
            Part::Words => 100,
            Part::Number => self.number_look.percent,
            Part::Reference => self.reference_look.percent,
        }) / 100.
    }

    pub fn part(&self, at: usize) -> Part {
        if self.reference.as_ref().is_some_and(|r| r.contains(&at)) {
            Part::Reference
        } else if self.numbers.iter().any(|r| r.contains(&at)) {
            Part::Number
        } else {
            Part::Words
        }
    }

    /// Whether the line that begins here is the reference's, also an empty one
    /// between it and the words.
    pub fn is_reference_line(&self, start: usize) -> bool {
        let range = self.reference.as_ref();
        range.is_some_and(|range| (range.start..=range.end).contains(&start))
    }

    /// The whole content in pieces of one part each.
    pub fn pieces<'a>(&self, content: &'a str) -> Vec<(&'a str, Part)> {
        let mut special: Vec<(Range<usize>, Part)> = self
            .numbers
            .iter()
            .map(|range| (range.clone(), Part::Number))
            .chain(self.reference.clone().map(|range| (range, Part::Reference)))
            .collect();
        special.sort_by_key(|(range, _)| range.start);
        let mut out = Vec::new();
        let mut at = 0;
        for (range, part) in special {
            out.push((&content[at..range.start], Part::Words));
            out.push((&content[range.clone()], part));
            at = range.end;
        }
        out.push((&content[at..], Part::Words));
        out.retain(|(text, _)| !text.is_empty());
        out
    }
}

/// The face of the numbers or the reference, when it is not the words'.
#[derive(Clone)]
pub struct PartFace {
    pub version: ContentVersion,
    pub font: Arc<[u8]>,
    pub index: u32,
    pub italic: bool,
    pub synth_bold: bool,
}

#[derive(Clone, Default)]
pub struct PartFaces {
    pub number: Option<PartFace>,
    pub reference: Option<PartFace>,
}

/// Owned text as the cue carries it: content, face, pixel size and style.
#[derive(Clone)]
pub struct OwnedText {
    pub content: String,
    pub marks: Marks,
    pub faces: PartFaces,
    pub font_version: ContentVersion,
    pub font: Arc<[u8]>,
    /// Face within a collection; validated by parsing, not a wire range.
    pub face_index: u32,
    pub font_size: u16,
    pub style: TextStyle,
}

/// Editing/selection owns this value. Submit a clone to freeze that revision.
#[derive(Clone)]
pub struct SceneSpec {
    pub version: ContentVersion,
    pub extent: Extent,
    pub background: BackgroundSpec,
    pub text: Option<TextSpec>,
}

// Payloads deliberately lack Debug: ordinary diagnostics must not print lyrics,
// font bytes, pixels or filesystem paths. Public access is read-only.
pub enum PreparedBackground {
    Color([u8; 4]),
    /// Shared so a cached, fitted slide background is not copied per cue.
    Image {
        version: ContentVersion,
        extent: Extent,
        rgba: Arc<[u8]>,
    },
    /// A video the renderer decodes and plays itself, fitted to the cue's
    /// extent (M2-02). The renderer starts its own supervised FFmpeg child
    /// for `source.path` and admits the cue only once the first frame is
    /// uploaded; it never opens the file in-process.
    Video {
        version: ContentVersion,
        source: Arc<VideoSource>,
    },
}

/// Longest video path carried by a cue, in UTF-8 bytes.
pub const MAX_VIDEO_PATH: usize = 4096;

/// What the renderer plays for a video background. The path is absolute
/// and local (`media::ffmpeg::input_args` rules); the operator checked the
/// file's pin before sending it (preflight), the renderer checks the path
/// rules again.
#[derive(Clone, PartialEq, Eq)]
pub struct VideoSource {
    pub path: PathBuf,
    pub aspect: crate::background::Aspect,
    /// Loop (Repeating on) or play once and hold the last frame.
    pub repeat: bool,
    pub clip: crate::playback::Clip,
}

impl VideoSource {
    /// Usable by a renderer: an absolute local path within the size bound.
    pub fn is_valid(&self) -> bool {
        self.path
            .to_str()
            .is_some_and(|path| !path.is_empty() && path.len() <= MAX_VIDEO_PATH)
            && crate::media::ffmpeg::input_args(&self.path).is_ok()
            && self.clip.is_valid()
    }
}

pub struct PreparedText {
    content: String,
    marks: Marks,
    faces: PartFaces,
    font_version: ContentVersion,
    font: Arc<[u8]>,
    face_index: u32,
    font_size: u16,
    style: TextStyle,
}

impl PreparedText {
    pub fn content(&self) -> &str {
        &self.content
    }
    pub fn marks(&self) -> &Marks {
        &self.marks
    }
    pub fn faces(&self) -> &PartFaces {
        &self.faces
    }
    pub fn font(&self) -> &[u8] {
        &self.font
    }
    pub fn font_version(&self) -> ContentVersion {
        self.font_version
    }
    pub fn face_index(&self) -> u32 {
        self.face_index
    }
    pub fn font_size(&self) -> u16 {
        self.font_size
    }
    pub fn style(&self) -> TextStyle {
        self.style
    }
}

/// The elements of a slide behind its words, or in front of them, as one picture
/// (M4-01a, `element::paint`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// Left, top, width and height on the output. It may reach over the edge.
    pub place: [u32; 4],
    /// Of the picture, which can be smaller than its place.
    pub extent: Extent,
    /// Straight sRGB.
    pub rgba: Arc<[u8]>,
}

impl Sheet {
    fn is_valid(&self, output: Extent) -> bool {
        let [left, top, width, height] = self.place;
        let Extent {
            width: w,
            height: h,
        } = self.extent;
        left < output.width
            && top < output.height
            && (1..=width).contains(&w)
            && (1..=height).contains(&h)
            && w <= output.width
            && h <= output.height
            && width <= 2 * output.width + 32
            && height <= 2 * output.height + 32
            && self.rgba.len() as u64 == u64::from(w) * u64::from(h) * 4
    }
}

/// The video among a slide's elements, which the renderer plays between its
/// sheets (M4-01a, `element::paint`): in front of the sheet of its side, under
/// `over`.
#[derive(Clone, PartialEq, Eq)]
pub struct Film {
    pub source: Arc<VideoSource>,
    /// In front of the words, or behind them.
    pub front: bool,
    /// It is decoded to.
    pub extent: Extent,
    /// Where it is seen and how much of it there, as alpha.
    pub mask: Sheet,
    /// Its border and what is in front of it on its side.
    pub over: Option<Sheet>,
    /// From a point of the output to one of the film, both in pixels: x is
    /// `[0] * x + [1] * y + [2]`, y the same with the last three. As bits, to be
    /// comparable.
    back: [u32; 6],
}

impl Film {
    pub fn new(
        source: Arc<VideoSource>,
        front: bool,
        extent: Extent,
        back: [f32; 6],
        mask: Sheet,
        over: Option<Sheet>,
    ) -> Self {
        Self {
            source,
            front,
            extent,
            mask,
            over,
            back: back.map(f32::to_bits),
        }
    }

    pub fn back(&self) -> [f32; 6] {
        self.back.map(f32::from_bits)
    }

    fn is_valid(&self, output: Extent) -> bool {
        let side = 1..=crate::media::decode::MAX_DIMENSION;
        self.source.is_valid()
            && side.contains(&self.extent.width)
            && side.contains(&self.extent.height)
            && u64::from(self.extent.width) * u64::from(self.extent.height)
                <= (MAX_SCENE_BYTES / 4) as u64
            && self.back().iter().all(|n| n.is_finite())
            && self.mask.is_valid(output)
            && self.over.as_ref().is_none_or(|over| over.is_valid(output))
    }

    fn bytes(&self) -> usize {
        let over = self.over.as_ref().map_or(0, |over| over.rgba.len());
        self.source.path.as_os_str().len() + self.mask.rgba.len() + over
    }
}

pub struct PreparedCue {
    version: ContentVersion,
    extent: Extent,
    background: PreparedBackground,
    text: Option<PreparedText>,
    footer: Option<PreparedText>,
    insets: Option<Insets>,
    /// Behind the words and in front of them.
    sheets: [Option<Sheet>; 2],
    film: Option<Film>,
    /// Stage-only content (M3-02); only a stage renderer accepts such a cue.
    stage: Option<PreparedStage>,
    bytes: usize,
}

/// A stage panel with the face it is drawn in. The renderer fits and places
/// every field itself (`stage::layout`, `stage::fit`).
pub struct PreparedStage {
    panel: crate::stage::StagePanel,
    font_version: ContentVersion,
    font: Arc<[u8]>,
    face_index: u32,
}

impl PreparedStage {
    pub fn panel(&self) -> &crate::stage::StagePanel {
        &self.panel
    }
    pub fn font(&self) -> &[u8] {
        &self.font
    }
    pub fn font_version(&self) -> ContentVersion {
        self.font_version
    }
    pub fn face_index(&self) -> u32 {
        self.face_index
    }
}

fn prepare_text(text: OwnedText, bytes: &mut usize) -> Result<PreparedText, PrepareError> {
    if text.content.is_empty()
        || text.font_size == 0
        || text.font_size > 512
        || !text.style.is_valid()
        || !text.marks.is_valid(&text.content)
    {
        return Err(PrepareError::InvalidScene);
    }
    if text.content.len() > MAX_TEXT_BYTES || text.font.len() > MAX_SOURCE_BYTES {
        return Err(PrepareError::TooLarge);
    }
    // Also validates the face index against the collection.
    ttf_parser::Face::parse(&text.font, text.face_index).map_err(|_| PrepareError::InvalidFont)?;
    *bytes += text.content.len() + text.font.len();
    for face in [&text.faces.number, &text.faces.reference]
        .into_iter()
        .flatten()
    {
        if face.font.len() > MAX_SOURCE_BYTES {
            return Err(PrepareError::TooLarge);
        }
        ttf_parser::Face::parse(&face.font, face.index).map_err(|_| PrepareError::InvalidFont)?;
        *bytes += face.font.len();
    }
    Ok(PreparedText {
        content: text.content,
        marks: text.marks,
        faces: text.faces,
        font_version: text.font_version,
        font: text.font,
        face_index: text.face_index,
        font_size: text.font_size,
        style: text.style,
    })
}

impl PreparedCue {
    /// Revalidate an owned transport snapshot on a worker. No paths, decoding,
    /// system font lookup or renderer readiness is implied by this constructor.
    pub fn from_owned(
        version: ContentVersion,
        extent: Extent,
        background: PreparedBackground,
        text: Option<OwnedText>,
        caps: RendererCapabilities,
    ) -> Result<Self, PrepareError> {
        check_extent(extent, caps)?;
        let mut bytes = 0usize;
        match &background {
            PreparedBackground::Color(color) if color[3] != 255 => {
                return Err(PrepareError::InvalidScene);
            }
            PreparedBackground::Image { extent, rgba, .. } => {
                check_extent(*extent, caps)?;
                let expected = extent.width as usize * extent.height as usize * 4;
                if rgba.len() != expected {
                    return Err(PrepareError::InvalidImage);
                }
                bytes = expected;
            }
            PreparedBackground::Video { source, .. } => {
                if !source.is_valid() {
                    return Err(PrepareError::InvalidScene);
                }
                bytes = source.path.as_os_str().len();
            }
            PreparedBackground::Color(_) => {}
        }
        let text = text
            .map(|text| prepare_text(text, &mut bytes))
            .transpose()?;
        if bytes > MAX_SCENE_BYTES {
            return Err(PrepareError::TooLarge);
        }
        Ok(Self {
            version,
            extent,
            background,
            text,
            footer: None,
            insets: None,
            sheets: [None, None],
            film: None,
            stage: None,
            bytes,
        })
    }

    /// A stage-output cue: an opaque color background plus a stage panel in
    /// one explicit face. No audience text; the audience renderer refuses
    /// it. Validates sizes, the face and the stage surface minimum.
    pub fn for_stage(
        version: ContentVersion,
        extent: Extent,
        background: [u8; 3],
        panel: crate::stage::StagePanel,
        font: (ContentVersion, Arc<[u8]>, u32),
        caps: RendererCapabilities,
    ) -> Result<Self, PrepareError> {
        check_extent(extent, caps)?;
        if extent.width < crate::stage::MIN_EXTENT.width
            || extent.height < crate::stage::MIN_EXTENT.height
        {
            return Err(PrepareError::InvalidScene);
        }
        if !panel.is_valid() {
            return Err(PrepareError::TooLarge);
        }
        let (font_version, font, face_index) = font;
        if font.len() > MAX_SOURCE_BYTES {
            return Err(PrepareError::TooLarge);
        }
        ttf_parser::Face::parse(&font, face_index).map_err(|_| PrepareError::InvalidFont)?;
        let bytes = font.len()
            + panel.current_label.len()
            + panel.current.len()
            + panel.next_label.len()
            + panel.next.len()
            + panel.message.len();
        Ok(Self {
            version,
            extent,
            background: PreparedBackground::Color([
                background[0],
                background[1],
                background[2],
                255,
            ]),
            text: None,
            footer: None,
            stage: Some(PreparedStage {
                panel,
                font_version,
                font,
                face_index,
            }),
            insets: None,
            sheets: [None, None],
            film: None,
            bytes,
        })
    }

    /// Lays the lyrics out in this box instead of the fixed renderer inset.
    /// Refused when the box leaves no room inside the extent.
    pub fn with_insets(mut self, insets: Insets) -> Result<Self, PrepareError> {
        let fits = |a: u32, b: u32, side: u32| a.checked_add(b).is_some_and(|sum| sum < side);
        if !fits(insets.left, insets.right, self.extent.width)
            || !fits(insets.top, insets.bottom, self.extent.height)
        {
            return Err(PrepareError::InvalidScene);
        }
        self.insets = Some(insets);
        Ok(self)
    }

    /// The elements of its slide.
    pub fn with_sheets(
        mut self,
        sheets: [Option<Sheet>; 2],
        film: Option<Film>,
    ) -> Result<Self, PrepareError> {
        if let Some(film) = &film {
            if !film.is_valid(self.extent) {
                return Err(PrepareError::InvalidScene);
            }
            self.bytes += film.bytes();
        }
        for sheet in sheets.iter().flatten() {
            if !sheet.is_valid(self.extent) {
                return Err(PrepareError::InvalidScene);
            }
            self.bytes += sheet.rgba.len();
        }
        if self.bytes > MAX_SCENE_BYTES {
            return Err(PrepareError::TooLarge);
        }
        self.sheets = sheets;
        self.film = film;
        Ok(self)
    }

    /// Adds the copyright strip: a second text drawn over the bottom of the
    /// cue's text area (see `slides::cue`, which reserves its height).
    pub fn with_footer(mut self, footer: OwnedText) -> Result<Self, PrepareError> {
        let mut bytes = self.bytes;
        self.footer = Some(prepare_text(footer, &mut bytes)?);
        if bytes > MAX_SCENE_BYTES {
            return Err(PrepareError::TooLarge);
        }
        self.bytes = bytes;
        Ok(self)
    }

    /// Resource-free diagnostic snapshot. No file work or renderer readiness is
    /// implied; opaque color is the only native transport capability in M0-06b.
    pub fn diagnostic_color(
        version: ContentVersion,
        extent: Extent,
        color: [u8; 4],
        caps: RendererCapabilities,
    ) -> Result<Self, PrepareError> {
        check_extent(extent, caps)?;
        if color[3] != 255 {
            return Err(PrepareError::InvalidScene);
        }
        Ok(Self {
            version,
            extent,
            background: PreparedBackground::Color(color),
            text: None,
            footer: None,
            insets: None,
            sheets: [None, None],
            film: None,
            stage: None,
            bytes: 0,
        })
    }

    pub fn version(&self) -> ContentVersion {
        self.version
    }
    pub fn extent(&self) -> Extent {
        self.extent
    }
    pub fn background(&self) -> &PreparedBackground {
        &self.background
    }
    pub fn text(&self) -> Option<&PreparedText> {
        self.text.as_ref()
    }
    /// The copyright strip, if the slide shows one.
    pub fn footer(&self) -> Option<&PreparedText> {
        self.footer.as_ref()
    }
    /// `text::layers` weighs the outline itself, by its opacity and by what the
    /// letters leave of it: one that reaches into the letters, or that would be
    /// seen through them.
    pub fn weighs_outline(&self) -> bool {
        let clear = |text: &PreparedText| text.style.opacity < MAX_OPACITY;
        self.text.as_ref().is_some_and(|text| {
            text.style.outline.is_some_and(|outline| {
                outline.edge.place != LinePlace::Outer
                    || clear(text)
                    || self.footer.as_ref().is_some_and(clear)
            })
        })
    }
    /// The lyrics box, when margins replace the fixed renderer inset.
    pub fn insets(&self) -> Option<Insets> {
        self.insets
    }

    pub fn sheets(&self) -> &[Option<Sheet>; 2] {
        &self.sheets
    }

    pub fn film(&self) -> Option<&Film> {
        self.film.as_ref()
    }

    /// Stage-only content; `Some` only for a stage-output cue.
    pub fn stage(&self) -> Option<&PreparedStage> {
        self.stage.as_ref()
    }
    pub fn resource_bytes(&self) -> usize {
        self.bytes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareError {
    InvalidScene,
    TooLarge,
    MissingResource(ContentVersion),
    ResourceIo(ContentVersion, std::io::ErrorKind),
    ChangedResource(ContentVersion),
    UnsupportedImage,
    InvalidImage,
    InvalidFont,
    Cancelled,
    TimedOut,
    Busy,
    Disconnected,
}

impl std::fmt::Display for PrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidScene => "Invalid scene size, text or font size; correct it and retry",
            Self::TooLarge => "Resource exceeds the preparation budget; reduce its size",
            Self::MissingResource(_) => "Referenced resource is missing; locate it before retrying",
            Self::ResourceIo(_, _) => "Resource cannot be read; check its type and permissions",
            Self::ChangedResource(_) => "Resource bytes changed; explicitly refresh the snapshot",
            Self::UnsupportedImage => {
                "Only static PNG and JPEG images are supported by this preparer"
            }
            Self::InvalidImage => "Image cannot be decoded; replace the corrupt resource",
            Self::InvalidFont => "Font face 0 cannot be parsed; choose a valid font file",
            Self::Cancelled => "Preparation was cancelled",
            Self::TimedOut => "Preparation deadline elapsed; current output is unchanged",
            Self::Busy => "Preparation queue is full; retry after polling completion",
            Self::Disconnected => "Preparation worker disconnected; recreate it before retrying",
        };
        f.write_str(message)
    }
}
impl std::error::Error for PrepareError {}

fn check_extent(extent: Extent, caps: RendererCapabilities) -> Result<(), PrepareError> {
    if extent.width == 0 || extent.height == 0 {
        return Err(PrepareError::InvalidScene);
    }
    if extent.width > caps.max_texture_dimension
        || extent.height > caps.max_texture_dimension
        || u64::from(extent.width) * u64::from(extent.height) > (MAX_SCENE_BYTES / 4) as u64
    {
        return Err(PrepareError::TooLarge);
    }
    Ok(())
}

pub(crate) fn validate(spec: &SceneSpec, caps: RendererCapabilities) -> Result<(), PrepareError> {
    check_extent(spec.extent, caps)?;
    if let Some(text) = &spec.text {
        if text.font_size == 0 || text.font_size > 512 || text.content.is_empty() {
            return Err(PrepareError::InvalidScene);
        }
        if text.content.len() > MAX_TEXT_BYTES || text.font.path.as_os_str().len() > 4096 {
            return Err(PrepareError::TooLarge);
        }
    }
    if let BackgroundSpec::Image(resource) = &spec.background
        && resource.path.as_os_str().len() > 4096
    {
        return Err(PrepareError::TooLarge);
    }
    Ok(())
}

fn cancelled(flag: &AtomicBool) -> Result<(), PrepareError> {
    if flag.load(Ordering::Acquire) {
        Err(PrepareError::Cancelled)
    } else {
        Ok(())
    }
}

fn read_resource(resource: &ResourceRef, cancel: &AtomicBool) -> Result<Vec<u8>, PrepareError> {
    cancelled(cancel)?;
    let io_error = |error: std::io::Error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            PrepareError::MissingResource(resource.version)
        } else {
            PrepareError::ResourceIo(resource.version, error.kind())
        }
    };
    // Reject known non-regular inputs before open (e.g. FIFO). OS path races or
    // stalled filesystem calls still require process-level isolation to interrupt.
    let metadata = std::fs::metadata(&resource.path).map_err(io_error)?;
    if !metadata.is_file() {
        return Err(PrepareError::ResourceIo(
            resource.version,
            std::io::ErrorKind::InvalidInput,
        ));
    }
    if metadata.len() > MAX_SOURCE_BYTES as u64 {
        return Err(PrepareError::TooLarge);
    }
    let file = File::open(&resource.path).map_err(io_error)?;
    let mut bytes = Vec::new();
    file.take(MAX_SOURCE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    cancelled(cancel)?;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(PrepareError::TooLarge);
    }
    if <[u8; 32]>::from(Sha256::digest(&bytes)) != resource.sha256 {
        return Err(PrepareError::ChangedResource(resource.version));
    }
    Ok(bytes)
}

/// Bounded static PNG/JPEG decode to straight RGBA: dimensions are checked
/// against `caps` and the decoded bytes against `budget` before decoding.
/// The Exif orientation (JPEG APP1, PNG eXIf) is applied, so the returned
/// extent is the displayed one. Embedded ICC profiles are ignored and the
/// samples are taken as sRGB (see `docs/images.md`).
pub(crate) fn decode_image(
    source: &[u8],
    caps: RendererCapabilities,
    budget: usize,
    cancel: &AtomicBool,
) -> Result<(Extent, Vec<u8>), PrepareError> {
    use image::ImageDecoder as _;
    let format = image::guess_format(source).map_err(|_| PrepareError::UnsupportedImage)?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
        return Err(PrepareError::UnsupportedImage);
    }
    let (width, height) = image::ImageReader::with_format(Cursor::new(source), format)
        .into_dimensions()
        .map_err(|_| PrepareError::InvalidImage)?;
    let extent = Extent { width, height };
    check_extent(extent, caps)?;
    if width as usize * height as usize * 4 > budget {
        return Err(PrepareError::TooLarge);
    }
    cancelled(cancel)?;
    let mut reader = image::ImageReader::with_format(Cursor::new(source), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(caps.max_texture_dimension);
    limits.max_image_height = Some(caps.max_texture_dimension);
    limits.max_alloc = Some(MAX_SCENE_BYTES as u64);
    if format == image::ImageFormat::Png {
        let png = image::codecs::png::PngDecoder::with_limits(Cursor::new(source), limits.clone())
            .map_err(|_| PrepareError::InvalidImage)?;
        if png.is_apng().map_err(|_| PrepareError::InvalidImage)? {
            return Err(PrepareError::UnsupportedImage);
        }
    }
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| PrepareError::InvalidImage)?;
    // `ImageReader::decode` reserves this before allocating; `into_decoder`
    // does not, so the intermediate (e.g. 16-bit PNG) buffer is bounded here.
    if decoder.total_bytes() > MAX_SCENE_BYTES as u64 {
        return Err(PrepareError::TooLarge);
    }
    let orientation = decoder
        .orientation()
        .map_err(|_| PrepareError::InvalidImage)?;
    let mut decoded =
        image::DynamicImage::from_decoder(decoder).map_err(|_| PrepareError::InvalidImage)?;
    cancelled(cancel)?;
    decoded.apply_orientation(orientation);
    let rgba = decoded.into_rgba8();
    let extent = Extent {
        width: rgba.width(),
        height: rgba.height(),
    };
    Ok((extent, rgba.into_raw()))
}

pub(crate) fn prepare(
    spec: SceneSpec,
    caps: RendererCapabilities,
    cancel: &AtomicBool,
) -> Result<PreparedCue, PrepareError> {
    validate(&spec, caps)?;
    cancelled(cancel)?;
    let text = spec
        .text
        .map(|text| {
            let font = read_resource(&text.font, cancel)?;
            ttf_parser::Face::parse(&font, 0).map_err(|_| PrepareError::InvalidFont)?;
            Ok(OwnedText {
                marks: Default::default(),
                faces: Default::default(),
                content: text.content,
                font_version: text.font.version,
                font: font.into(),
                face_index: 0,
                font_size: text.font_size,
                // The spec path resolves the default look; styled cues are
                // built by `slides::cue` with a resolved face.
                style: TextStyle::default(),
            })
        })
        .transpose()?;
    let bytes = text.as_ref().map_or(0, |t| t.content.len() + t.font.len());
    let background = match spec.background {
        BackgroundSpec::Color(color) => PreparedBackground::Color(color),
        BackgroundSpec::Image(resource) => {
            let source = read_resource(&resource, cancel)?;
            let (extent, rgba) =
                decode_image(&source, caps, MAX_SCENE_BYTES.saturating_sub(bytes), cancel)?;
            cancelled(cancel)?;
            let rgba = background::fit(&rgba, extent, spec.extent, Aspect::Zoom)
                .ok_or(PrepareError::InvalidImage)?;
            PreparedBackground::Image {
                version: resource.version,
                extent: spec.extent,
                rgba: rgba.into(),
            }
        }
    };
    cancelled(cancel)?;
    // Same revalidation an owned transport snapshot gets on a worker.
    PreparedCue::from_owned(spec.version, spec.extent, background, text, caps)
}
