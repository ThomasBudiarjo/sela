//! Explicit-font CPU text layers. Run only in preparation, never a UI/frame
//! callback. The three masks are coverage (1 byte/px) over the cue's extent:
//! fill (glyphs, underline, synthetic bold), outline and shadow. Colors and
//! opacities are applied where the masks are blended, not here.
use crate::{
    fonts,
    format::{Align as HAlign, SlideFormat, VAlign},
    scene::{Marks, Part, PartFace, PreparedCue, ShadowStyle, Side, TextStyle},
    slides::{self, REFERENCE_HEIGHT},
};
use cosmic_text::{
    Align, Attrs, AttrsList, Buffer, Color, Family, FeatureTag, FontSystem, Metrics, PhysicalGlyph,
    Renderer, Shaping, Style, SwashCache, UnderlineStyle, Wrap, render_decoration,
};

/// Scene's owned-text bound; the auto fit stays below 288 px.
pub const MAX_FONT_SIZE: f32 = 512.0;
/// Same bound as every other source the preparer accepts.
pub const MAX_FONT_FILE: usize = 8 * 1024 * 1024;
const MAX_LINES: usize = 32;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_SIDE: u32 = 4096;
const MAX_AREA: usize = 16 * 1024 * 1024;
/// Renderer text inset on each side without margins, matching the slide fit.
const INSET: u32 = slides::INSET;
const LINE_HEIGHT: f32 = 1.3;
/// Ink threshold that seeds dilation; antialiased edges grow from it.
const SEED: u8 = 128;
/// Chamfer distance units: 1/4 px, orthogonal 3, diagonal 4.
const INF: u16 = u16::MAX;
const ORTHO: u16 = 12;
const DIAG: u16 = 16;
/// A `Part` as the red of its color, which a coverage mask does not need, while
/// a text is laid out.
const NUMBER: u8 = Part::Number as u8;
const REFERENCE: u8 = Part::Reference as u8;
/// The copyright strip in `Layers::parts`, after every `Part`.
pub const STRIP: u8 = Part::ALL.len() as u8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextError {
    InvalidFont,
    MissingGlyph,
    Overflow,
    Bounds,
}

/// Fill, outline and shadow coverage over the cue's extent.
pub struct Layers {
    pub fill: Vec<u8>,
    pub outline: Vec<u8>,
    pub shadow: Vec<u8>,
    /// The `Part` each pixel of the fill belongs to; empty without marks.
    pub parts: Vec<u8>,
}

impl Layers {
    /// Interleave into one RGBA coverage texture (r=fill, g=outline, b=shadow,
    /// a=the part the fill belongs to).
    pub fn coverage(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.fill.len() * 4);
        for index in 0..self.fill.len() {
            out.extend([
                self.fill[index],
                self.outline[index],
                self.shadow[index],
                self.parts.get(index).copied().unwrap_or(255),
            ]);
        }
        out
    }
}

/// The cue's three masks. Alignment, underline and synthetic styles come from
/// the cue's own style; outline and shadow are scaled from reference-canvas
/// points by the cue's height and may extend into the inset, clipped only at
/// the canvas edge.
pub fn layers(cue: &PreparedCue) -> Result<Layers, TextError> {
    let extent = cue.extent();
    let (width, height) = (extent.width as usize, extent.height as usize);
    let len = width
        .checked_mul(height)
        .filter(|len| *len <= MAX_AREA)
        .ok_or(TextError::Bounds)?;
    let empty = || vec![0u8; len];
    let mut fill = empty();
    let mut parts = Vec::new();
    let mut outline = empty();
    let mut shadow = empty();
    let (area_width, area_height) = (
        extent
            .width
            .checked_sub(2 * INSET)
            .ok_or(TextError::Bounds)?,
        extent
            .height
            .checked_sub(2 * INSET)
            .ok_or(TextError::Bounds)?,
    );
    let (rows, row) = (area_height as usize, area_width as usize);
    if let Some(text) = cue.text() {
        // The same box the cue's size was fitted in (theme margins, M1-08).
        let footer = cue.footer().map_or(0, |strip| {
            slides::footer_height(strip.content().lines().count(), strip.font_size())
        });
        let lyrics = slides::lyrics_box(extent, cue.insets(), footer).ok_or(TextError::Bounds)?;
        let style = text.style();
        let size = f32::from(text.font_size());
        let (x, y0, w) = (lyrics.x as usize, lyrics.y as usize, lyrics.width as usize);
        let words = FaceRef {
            font: text.font(),
            index: text.face_index(),
            italic: style.italic,
        };
        let faces = text.faces();
        let of = |face| Option::as_ref(face).map(FaceRef::of);
        let areas = part_coverage(
            [Some(words), of(&faces.number), of(&faces.reference)],
            (text.content(), text.marks()),
            (lyrics.width, lyrics.height),
            size,
            &style,
        )?;
        if !text.marks().is_empty() {
            parts = empty();
        }
        for (mut area, part) in areas.into_iter().zip(Part::ALL) {
            if area.is_empty() {
                continue;
            }
            let own = match part {
                Part::Words => None,
                Part::Number => faces.number.as_ref(),
                Part::Reference => faces.reference.as_ref(),
            };
            if own.map_or(style.synth_bold, |face| face.synth_bold) {
                let radius = size * text.marks().scale(part) / 48.;
                dilate(&mut area, w, lyrics.height as usize, radius);
            }
            for y in 0..lyrics.height as usize {
                let start = (y + y0) * width + x;
                for (at, ink) in (start..).zip(&area[y * w..(y + 1) * w]) {
                    if *ink > fill[at] {
                        fill[at] = *ink;
                        if let Some(owner) = parts.get_mut(at) {
                            *owner = part as u8;
                        }
                    }
                }
            }
        }
    }
    if let Some(strip) = cue.footer() {
        // The strip shares the lyrics' fill mask, so it takes their effects; it is
        // laid out in the whole inset box, bottom aligned. A color of its own
        // needs its pixels told apart.
        let words = cue.text().map_or([255; 3], |text| text.style().color);
        if strip.style().color != words && parts.is_empty() {
            parts = empty();
        }
        let mut area = glyph_coverage(
            strip.font(),
            strip.face_index(),
            strip.content(),
            area_width,
            area_height,
            f32::from(strip.font_size()),
            &strip.style(),
        )?;
        if strip.style().synth_bold {
            dilate(&mut area, row, rows, f32::from(strip.font_size()) / 48.);
        }
        for y in 0..rows {
            let start = (y + INSET as usize) * width + INSET as usize;
            for (at, ink) in (start..).zip(&area[y * row..(y + 1) * row]) {
                if *ink > fill[at] {
                    fill[at] = *ink;
                    if let Some(owner) = parts.get_mut(at) {
                        *owner = STRIP;
                    }
                }
            }
        }
    }
    if let Some(text) = cue.text() {
        let style = text.style();
        if let Some(outline_style) = style.outline {
            let radius =
                f32::from(outline_style.size) * extent.height as f32 / REFERENCE_HEIGHT as f32;
            outline.copy_from_slice(&fill);
            dilate(&mut outline, width, height, radius);
        }
        if let Some(shadow_style) = style.shadow {
            let scale = extent.height as f32 / REFERENCE_HEIGHT as f32;
            shadow_of(
                &fill,
                &outline,
                &mut shadow,
                (width, height),
                shadow_reach(&shadow_style, scale),
            );
        }
    }
    Ok(Layers {
        fill,
        outline,
        shadow,
        parts,
    })
}

/// Top-left fill coverage at an exact size, with no inset or effects:
/// diagnostics only. Same rejection rules as `layers`.
pub fn fill(
    font: &[u8],
    face_index: u32,
    text: &str,
    width: u32,
    height: u32,
    font_size: f32,
) -> Result<Vec<u8>, TextError> {
    glyph_coverage(
        font,
        face_index,
        text,
        width,
        height,
        font_size,
        &TextStyle {
            align: HAlign::Left,
            valign: VAlign::Top,
            ..TextStyle::default()
        },
    )
}

/// The words of an element (M4-01a) in a box of their own, as large as its format
/// says or as fits, without outline or shadow. `None` when not even the smallest
/// letters fit. `scale` is output pixels per reference pixel.
pub fn boxed(
    text: &str,
    face: &fonts::Resolved,
    format: &SlideFormat,
    (width, height): (u32, u32),
    scale: f32,
) -> Option<Vec<u8>> {
    let words = crate::stage::covered(text, face.face().bytes(), face.face().index())?;
    let size = slides::box_size(&words, face, format, (width, height), scale)?;
    let (bytes, index) = (face.face().bytes(), face.face().index());
    let style = slides::style_of(format, face);
    // The fit measures letters one by one; shaped they can be a bit wider.
    let mut fitted = f32::from(size);
    while fitted >= 1. {
        match glyph_coverage(bytes, index, &words, width, height, fitted, &style) {
            Ok(mut ink) => {
                if style.synth_bold {
                    dilate(&mut ink, width as usize, height as usize, fitted / 48.);
                }
                return Some(ink);
            }
            Err(TextError::Overflow) => fitted = (fitted * 0.9).floor(),
            Err(_) => return None,
        }
    }
    None
}

/// One face of a font file.
#[derive(Clone, Copy)]
struct FaceRef<'a> {
    font: &'a [u8],
    index: u32,
    italic: bool,
}

impl<'a> FaceRef<'a> {
    fn of(face: &'a PartFace) -> Self {
        Self {
            font: &face.font,
            index: face.index,
            italic: face.italic,
        }
    }
}

/// A face as the font system knows it.
struct Loaded {
    id: cosmic_text::fontdb::ID,
    family: String,
    weight: cosmic_text::fontdb::Weight,
}

/// A font system that holds exactly the requested faces.
fn font_system(faces: &[FaceRef]) -> Result<(FontSystem, Vec<Loaded>), TextError> {
    let mut db = cosmic_text::fontdb::Database::new();
    let mut known = Vec::new();
    for (at, FaceRef { font, index, .. }) in faces.iter().copied().enumerate() {
        // Reject oversized collections BEFORE fontdb's per-face allocation.
        if font.get(..4) == Some(b"ttcf") && fonts::collection_faces(font).is_none() {
            return Err(TextError::InvalidFont);
        }
        if ttf_parser::Face::parse(font, index).is_err() {
            return Err(TextError::InvalidFont);
        }
        // Load the whole file once, then keep only the requested face.
        let mut loaded = cosmic_text::fontdb::Database::new();
        loaded.load_font_data(font.to_vec());
        let mut info = loaded
            .faces()
            .find(|face| face.index == index)
            .ok_or(TextError::InvalidFont)?
            .clone();
        // A name of its own: two faces of one family would be told apart by
        // their weight only.
        let family = format!("face {at}");
        info.families.truncate(1);
        info.families.first_mut().ok_or(TextError::InvalidFont)?.0 = family.clone();
        let weight = info.weight;
        let id = db.push_face_info(info);
        known.push(Loaded { id, family, weight });
    }
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), db);
    for face in &known {
        let found = fonts.get_font(face.id, face.weight);
        found.ok_or(TextError::InvalidFont)?;
    }
    Ok((fonts, known))
}

/// Alert text at its natural size: one coverage byte per pixel and layer.
pub struct Strip {
    /// The text's own box, without `pad`.
    pub width: u32,
    pub height: u32,
    /// Extra pixels on every side of the masks, for effects and overhang.
    pub pad: u32,
    pub layers: Layers,
}

/// How to raster one alert text.
pub struct StripSpec<'a> {
    pub font: &'a [u8],
    pub face_index: u32,
    pub font_size: f32,
    pub style: &'a TextStyle,
    /// Pixels of one reference pixel, for the effects.
    pub scale: f32,
    /// Breaks the line at this width; `None` keeps one line.
    pub wrap: Option<f32>,
    /// Digits of one width, where the font has them.
    pub tabular: bool,
}

/// Rasters one alert text (M3-04). A character the face lacks is drawn as a
/// stand-in (`stage::covered`).
pub fn strip(text: &str, spec: &StripSpec) -> Result<Strip, TextError> {
    let (size, style) = (spec.font_size, spec.style);
    let (mut fonts, faces) = font_system(&[FaceRef {
        font: spec.font,
        index: spec.face_index,
        italic: style.italic,
    }])?;
    let line_height = (size * LINE_HEIGHT).ceil();
    let text =
        crate::stage::covered(text, spec.font, spec.face_index).ok_or(TextError::InvalidFont)?;
    let mut attrs = attributes(&faces[0], style.italic, style);
    if spec.tabular {
        attrs.font_features.enable(FeatureTag::new(b"tnum"));
    }
    let mut buffer = Buffer::new_empty(Metrics::new(size, line_height));
    buffer.set_size(spec.wrap, None);
    buffer.set_wrap(if spec.wrap.is_some() {
        Wrap::WordOrGlyph
    } else {
        Wrap::None
    });
    buffer.set_text(&text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts, false);
    let mut widest = 0f32;
    let mut lines = 0;
    for run in buffer.layout_runs() {
        widest = widest.max(run.line_w);
        lines += 1;
    }
    let width = widest.ceil().max(1.) as u32;
    let height = line_height as u32 * lines.max(1);
    if lines > 1 {
        // The lines line up with each other in a box as wide as the widest.
        for line in &mut buffer.lines {
            line.set_align(Some(alignment(style.align)));
        }
        buffer.set_size(Some(width as f32 + 1.), None);
        buffer.shape_until_scroll(&mut fonts, false);
    }
    let outline = style.outline.map(|o| f32::from(o.size) * spec.scale);
    let shadow = style.shadow.map(|s| shadow_reach(&s, spec.scale));
    let reach = outline.map_or(0, |radius| radius.ceil() as i32 + 1)
        + shadow.map_or(0, |(dx, dy, blur)| dx.abs().max(dy.abs()) + 2 * blur);
    // A quarter of the size covers slanted and overhanging letters.
    let pad = (size / 4.).ceil() as u32 + reach as u32;
    let (full_w, full_h) = ((width + 2 * pad) as usize, (height + 2 * pad) as usize);
    let len = full_w
        .checked_mul(full_h)
        .filter(|len| *len <= MAX_AREA)
        .ok_or(TextError::Bounds)?;
    let mut fill = vec![0u8; len];
    let white = Color::rgb(255, 255, 255);
    let (right, bottom) = (full_w as i32, full_h as i32);
    buffer.draw(
        &mut fonts,
        &mut SwashCache::new(),
        white,
        |x, y, w, h, color| {
            let a = u32::from(color.a());
            let (x, y) = (x + pad as i32, y + pad as i32);
            for row in y.max(0)..(y + h as i32).min(bottom) {
                for col in x.max(0)..(x + w as i32).min(right) {
                    let dst = &mut fill[row as usize * full_w + col as usize];
                    *dst = (a + (u32::from(*dst) * (255 - a) + 127) / 255) as u8;
                }
            }
        },
    );
    if style.synth_bold {
        dilate(&mut fill, full_w, full_h, size / 48.);
    }
    let mut layers = Layers {
        outline: vec![0; len],
        shadow: vec![0; len],
        parts: Vec::new(),
        fill,
    };
    if let Some(radius) = outline {
        layers.outline.copy_from_slice(&layers.fill);
        dilate(&mut layers.outline, full_w, full_h, radius);
    }
    if let Some(reach) = shadow {
        shadow_of(
            &layers.fill,
            &layers.outline,
            &mut layers.shadow,
            (full_w, full_h),
            reach,
        );
    }
    Ok(Strip {
        width,
        height,
        pad,
        layers,
    })
}

/// Offset and blur of a shadow in pixels, for `shadow_of`.
pub(crate) fn shadow_reach(shadow: &ShadowStyle, scale: f32) -> (i32, i32, i32) {
    let distance = f32::from(shadow.offset) * scale;
    let theta = f32::from(shadow.angle).to_radians();
    (
        (distance * theta.cos()).round() as i32,
        (distance * -theta.sin()).round() as i32,
        (f32::from(shadow.blur) * scale).round() as i32,
    )
}

fn alignment(align: HAlign) -> Align {
    match align {
        HAlign::Left => Align::Left,
        HAlign::Center => Align::Center,
        HAlign::Right => Align::Right,
    }
}

fn attributes<'a>(face: &'a Loaded, italic: bool, style: &TextStyle) -> Attrs<'a> {
    let mut attrs = Attrs::new();
    attrs.family = Family::Name(&face.family);
    attrs.weight = face.weight;
    attrs.style = if italic { Style::Italic } else { Style::Normal };
    // An italic request on a non-italic face makes cosmic-text synthesize the
    // slant; underline spans come from the face's own metrics.
    attrs.text_decoration.underline = if style.underline {
        UnderlineStyle::Single
    } else {
        UnderlineStyle::None
    };
    attrs
}

/// Glyph and underline coverage in an exact box, aligned and vertically placed
/// by the style. Overflow rules are identical in every placement, so no
/// alignment can hide oversized text.
pub fn glyph_coverage(
    font: &[u8],
    face_index: u32,
    text: &str,
    width: u32,
    height: u32,
    font_size: f32,
    style: &TextStyle,
) -> Result<Vec<u8>, TextError> {
    let words = FaceRef {
        font,
        index: face_index,
        italic: style.italic,
    };
    let text = (text, &Marks::default());
    let [words, ..] = part_coverage(
        [Some(words), None, None],
        text,
        (width, height),
        font_size,
        style,
    )?;
    Ok(words)
}

/// Hands on ink with the red of the color its text was laid out in, which names
/// its `Part`. `Buffer::draw` gives a glyph of a color font in its own colors.
struct Ink<'a, F> {
    fonts: &'a mut FontSystem,
    cache: SwashCache,
    /// Part, place, size and alpha.
    put: F,
}

impl<F: FnMut(u8, (i32, i32), (u32, u32), u8)> Renderer for Ink<'_, F> {
    fn rectangle(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        (self.put)(color.r(), (x, y), (w, h), color.a());
    }

    fn glyph(&mut self, glyph: PhysicalGlyph, color: Color) {
        let put = &mut self.put;
        self.cache
            .with_pixels(self.fonts, glyph.cache_key, color, |x, y, pixel| {
                put(color.r(), (glyph.x + x, glyph.y + y), (1, 1), pixel.a());
            });
    }
}

/// `glyph_coverage` of the words, the numbers and the reference each, empty
/// where the text has none. A part without a face has the words'.
fn part_coverage(
    faces: [Option<FaceRef>; 3],
    (text, marks): (&str, &Marks),
    (width, height): (u32, u32),
    font_size: f32,
    style: &TextStyle,
) -> Result<[Vec<u8>; 3], TextError> {
    let given: Vec<FaceRef> = faces.into_iter().flatten().collect();
    if given.iter().any(|face| face.font.len() > MAX_FONT_FILE)
        || text.len() > MAX_TEXT_BYTES
        || text.split('\n').count() > MAX_LINES
        || !font_size.is_finite()
        || !(1.0..=MAX_FONT_SIZE).contains(&font_size)
        || width == 0
        || height == 0
        || width > MAX_SIDE
        || height > MAX_SIDE
    {
        return Err(TextError::Bounds);
    }
    let len = (width as usize)
        .checked_mul(height as usize)
        .filter(|len| *len <= MAX_AREA)
        .ok_or(TextError::Bounds)?;
    let (mut fonts, loaded) = font_system(&given)?;
    // The face of each part, and whether it is slanted.
    let mut own = loaded.iter().zip(&given);
    let faces = faces.map(|face| face.and_then(|_| own.next()));
    let words = faces[0].ok_or(TextError::InvalidFont)?;
    let faces = faces.map(|face| face.unwrap_or(words));
    let of = |part: Part| {
        let (face, given) = faces[part as usize];
        attributes(face, given.italic, style)
    };
    let line_height = font_size * LINE_HEIGHT;
    let mut buffer = Buffer::new_empty(Metrics::new(font_size, line_height));
    buffer.set_size(Some(width as f32), Some(height as f32));
    buffer.set_wrap(Wrap::None);
    let attrs = of(Part::Words);
    let scale = marks.scale(Part::Reference);
    let small = Metrics::new(font_size * scale, line_height * scale);
    if marks.is_empty() {
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
    } else {
        // cosmic-text neither raises a span nor insets one line. The color,
        // which a coverage mask does not need, tells the parts apart below.
        let pieces = marks.pieces(text).into_iter().map(|(piece, part)| {
            let mut own = of(part);
            let scale = marks.scale(part);
            match part {
                Part::Words => {}
                Part::Number => {
                    own.text_decoration.underline = UnderlineStyle::None;
                    own = own.metrics(Metrics::new(font_size * scale, line_height));
                }
                Part::Reference => {
                    if let Some(underline) = marks.reference_look.underline {
                        own.text_decoration.underline = match underline {
                            true => UnderlineStyle::Single,
                            false => UnderlineStyle::None,
                        };
                    }
                    own = own.metrics(small);
                }
            }
            (piece, own.color(Color::rgb(part as u8, 0, 0)))
        });
        buffer.set_rich_text(pieces, &attrs, Shaping::Advanced, None);
    }
    if buffer.lines.len() > MAX_LINES {
        return Err(TextError::Bounds);
    }
    let mut start = 0;
    for (line, content) in buffer.lines.iter_mut().zip(text.split('\n')) {
        let of_reference = marks.is_reference_line(start);
        if of_reference && content.is_empty() {
            // It has no glyph to take its height from.
            line.set_attrs_list(AttrsList::new(&of(Part::Reference).metrics(small)));
        }
        line.set_align(Some(match of_reference && marks.side != Side::Words {
            true => Align::Right,
            false => alignment(style.align),
        }));
        start += content.len() + 1;
    }
    let raise = (font_size * slides::number_raise(marks.scale(Part::Number))).round() as i32;
    let indent = if marks.side == Side::Indented {
        slides::reference_indent(width) as i32
    } else {
        0
    };
    buffer.shape_until_scroll(&mut fonts, false);
    // layout_runs is viewport-filtered; validate every logical line first.
    let mut top = 0.0;
    for index in 0..buffer.lines.len() {
        for line in buffer
            .line_layout(&mut fonts, index)
            .ok_or(TextError::InvalidFont)?
        {
            for glyph in &line.glyphs {
                let part = glyph.color_opt.map_or(0, |color| usize::from(color.r()));
                if glyph.glyph_id == 0 || glyph.font_id != faces[part].0.id {
                    return Err(TextError::MissingGlyph);
                }
            }
            let line_h = line.line_height_opt.unwrap_or(line_height);
            // A face may be taller than the line (Segoe UI is, and two faces on
            // one line can be): its lines are close, which hides no letter.
            if !line.w.is_finite() || line.w > width as f32 || top + line_h > height as f32 {
                return Err(TextError::Overflow);
            }
            top += line_h;
        }
    }
    let offset = match style.valign {
        VAlign::Top => 0.,
        VAlign::Middle => ((height as f32 - top) / 2.).floor().max(0.),
        VAlign::Bottom => (height as f32 - top).floor().max(0.),
    } as i32;
    let mut areas = Part::ALL.map(|part| match marks.has(part) {
        true => vec![0; len],
        false => Vec::new(),
    });
    let words = Color::rgb(Part::Words as u8, 0, 0);
    let mut ink = Ink {
        fonts: &mut fonts,
        cache: SwashCache::new(),
        put: |part: u8, (x, y): (i32, i32), (w, h): (u32, u32), a: u8| {
            if a == 0 {
                return;
            }
            let a = u32::from(a);
            let (x, y) = match part {
                NUMBER => (x, y - raise),
                REFERENCE => (x - indent, y),
                _ => (x, y),
            };
            let alpha = &mut areas[usize::from(part)];
            // The line box above is the overflow authority; the fake-italic
            // shear and antialias fringe may cross the area edge, and clip
            // there like any effect clips at the canvas edge.
            let y = y + offset;
            let (right, bottom) = (x + w as i32, y + h as i32);
            for row in y.max(0)..bottom.min(height as i32) {
                for col in x.max(0)..right.min(width as i32) {
                    let dst = &mut alpha[row as usize * width as usize + col as usize];
                    *dst = (a + (u32::from(*dst) * (255 - a) + 127) / 255) as u8;
                }
            }
        },
    };
    for run in buffer.layout_runs() {
        for glyph in run.glyphs {
            let place = glyph.physical((0., run.line_y), 1.);
            ink.glyph(place, glyph.color_opt.unwrap_or(words));
        }
        render_decoration(&mut ink, &run, words);
    }
    Ok(areas)
}

/// Box of ink at or above the seed threshold, as exclusive bounds.
fn ink_box(mask: &[u8], width: usize, height: usize) -> (usize, usize, usize, usize) {
    let mut box_ = (width, height, 0, 0);
    for y in 0..height {
        for x in 0..width {
            if mask[y * width + x] >= SEED {
                box_.0 = box_.0.min(x);
                box_.1 = box_.1.min(y);
                box_.2 = box_.2.max(x + 1);
                box_.3 = box_.3.max(y + 1);
            }
        }
    }
    box_
}

/// Grow ink outward by `radius` px with a chamfer distance transform, working
/// only inside the ink box expanded by the radius. Existing coverage is kept
/// where it is denser, so antialiased edges never lose ink.
pub(crate) fn dilate(mask: &mut [u8], width: usize, height: usize, radius: f32) {
    if !radius.is_finite() || radius < 0. {
        return;
    }
    let (left, top, right, bottom) = ink_box(mask, width, height);
    if left >= right || top >= bottom {
        return;
    }
    let reach = radius as i32 + 3;
    let (wx, wy) = (
        (left as i32 - reach).max(0) as usize,
        (top as i32 - reach).max(0) as usize,
    );
    let (hx, hy) = (
        (right as i32 + reach).min(width as i32) as usize,
        (bottom as i32 + reach).min(height as i32) as usize,
    );
    let (window_width, window_height) = (hx - wx, hy - wy);
    let at = |x: usize, y: usize| (y - wy) * window_width + (x - wx);
    let mut dist = vec![INF; window_width * window_height];
    for y in wy..hy {
        for x in wx..hx {
            if mask[y * width + x] >= SEED {
                dist[at(x, y)] = 0;
            }
        }
    }
    // `dist` is passed per call so each borrow ends before the pass writes.
    let neighbor = |dist: &[u16], x: usize, y: usize| -> u16 {
        if x >= wx && x < hx && y >= wy && y < hy {
            dist[at(x, y)]
        } else {
            INF
        }
    };
    for y in wy..hy {
        for x in wx..hx {
            if dist[at(x, y)] == 0 {
                continue;
            }
            let here = dist[at(x, y)];
            let candidates = [
                neighbor(&dist, x.wrapping_sub(1), y).saturating_add(ORTHO),
                neighbor(&dist, x, y.wrapping_sub(1)).saturating_add(ORTHO),
                neighbor(&dist, x.wrapping_sub(1), y.wrapping_sub(1)).saturating_add(DIAG),
                neighbor(&dist, x + 1, y.wrapping_sub(1)).saturating_add(DIAG),
            ];
            dist[at(x, y)] = candidates.iter().copied().fold(here, u16::min);
        }
    }
    for y in (wy..hy).rev() {
        for x in (wx..hx).rev() {
            if dist[at(x, y)] == 0 {
                continue;
            }
            let here = dist[at(x, y)];
            let candidates = [
                neighbor(&dist, x + 1, y).saturating_add(ORTHO),
                neighbor(&dist, x, y + 1).saturating_add(ORTHO),
                neighbor(&dist, x + 1, y + 1).saturating_add(DIAG),
                neighbor(&dist, x.wrapping_sub(1), y + 1).saturating_add(DIAG),
            ];
            dist[at(x, y)] = candidates.iter().copied().fold(here, u16::min);
        }
    }
    for y in wy..hy {
        for x in wx..hx {
            let distance = f32::from(dist[at(x, y)]);
            // Chamfer units are twelfths of a pixel (ORTHO per step).
            let coverage = if distance >= f32::from(INF) {
                0.
            } else {
                (radius + 0.5 - distance / 12.).clamp(0., 1.)
            };
            let alpha = (coverage * 255.).round() as u8;
            let dst = &mut mask[y * width + x];
            if alpha > *dst {
                *dst = alpha;
            }
        }
    }
}

/// Shift the union of fill and outline by the shadow offset and blur it with
/// three box passes, all inside a box expanded by the reach, clipped at the
/// canvas edges. Ink never escapes the box, so the edges read as zero.
pub(crate) fn shadow_of(
    fill: &[u8],
    outline: &[u8],
    out: &mut [u8],
    (width, height): (usize, usize),
    (dx, dy, blur): (i32, i32, i32),
) {
    let mut box_ = (width, height, 0, 0);
    let mut union = |mask: &[u8]| {
        for y in 0..height {
            let row = &mask[y * width..(y + 1) * width];
            let first = row.iter().position(|a| *a != 0);
            let last = row.iter().rposition(|a| *a != 0);
            if let (Some(first), Some(last)) = (first, last) {
                box_.0 = box_.0.min(first);
                box_.2 = box_.2.max(last + 1);
                if first <= last {
                    box_.1 = box_.1.min(y);
                    box_.3 = box_.3.max(y + 1);
                }
            }
        }
    };
    union(fill);
    union(outline);
    let (left, top, right, bottom) = box_;
    if left >= right || top >= bottom {
        return;
    }
    let reach = dx.unsigned_abs() as usize + blur.max(0) as usize + 2;
    let vertical = dy.unsigned_abs() as usize + blur.max(0) as usize + 2;
    let (wx, wy) = (left.saturating_sub(reach), top.saturating_sub(vertical));
    let (hx, hy) = ((right + reach).min(width), (bottom + vertical).min(height));
    let value = |x: i32, y: i32| -> u8 {
        if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
            return 0;
        }
        let at = y as usize * width + x as usize;
        fill[at].max(outline[at])
    };
    for y in wy..hy {
        for x in wx..hx {
            out[y * width + x] = value(x as i32 - dx, y as i32 - dy);
        }
    }
    let radius = blur.max(0) as usize;
    if radius > 0 {
        for _ in 0..3 {
            box_blur(out, width, (wx, wy, hx, hy), radius, true);
            box_blur(out, width, (wx, wy, hx, hy), radius, false);
        }
    }
}

/// One separable box pass over a window, reading values outside the window as
/// zero (the caller confines all ink inside it).
pub(crate) fn box_blur<T: Copy + Default + Into<u32> + TryFrom<u32>>(
    buf: &mut [T],
    width: usize,
    (wx, wy, hx, hy): (usize, usize, usize, usize),
    radius: usize,
    horizontal: bool,
) {
    let n = (2 * radius + 1) as u64;
    debug_assert!(n < 4096, "the rounded factor is exact up to here");
    // Rounded division by `n`, which this loop spends most of its time in.
    let factor = (1 << 32) / n + 1;
    let mean = |sum: u32| {
        let mean = ((u64::from(sum) + n / 2) * factor) >> 32;
        T::try_from(mean as u32).unwrap_or_default()
    };
    let (columns, rows) = (hx - wx, hy - wy);
    if horizontal {
        let mut line = vec![T::default(); columns];
        for row in buf.chunks_exact_mut(width).skip(wy).take(rows) {
            let row = &mut row[wx..hx];
            let mut sum: u32 = row.iter().take(radius).map(|v| (*v).into()).sum();
            for (x, slot) in line.iter_mut().enumerate() {
                sum += row.get(x + radius).map_or(0, |v| (*v).into());
                *slot = mean(sum);
                sum -= x.checked_sub(radius).map_or(0, |x| row[x].into());
            }
            row.copy_from_slice(&line);
        }
        return;
    }
    // All columns at once, row by row, as the bytes lie in memory.
    let mut sums = vec![0u32; columns];
    let mut out = vec![T::default(); columns * rows];
    let row = |y: usize| &buf[(wy + y) * width + wx..][..columns];
    let add = |sums: &mut [u32], y: usize| {
        for (sum, value) in sums.iter_mut().zip(row(y)) {
            *sum += (*value).into();
        }
    };
    for y in 0..radius.min(rows) {
        add(&mut sums, y);
    }
    for (y, line) in out.chunks_exact_mut(columns.max(1)).enumerate() {
        if y + radius < rows {
            add(&mut sums, y + radius);
        }
        for (slot, sum) in line.iter_mut().zip(&sums) {
            *slot = mean(*sum);
        }
        if y >= radius {
            for (sum, value) in sums.iter_mut().zip(row(y - radius)) {
                *sum -= (*value).into();
            }
        }
    }
    for (y, line) in out.chunks_exact(columns.max(1)).enumerate() {
        buf[(wy + y) * width + wx..][..columns].copy_from_slice(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        format::{Align as HAlign, Outline, Shadow, SlideFormat, VAlign},
        scene::{ContentVersion, Extent, OutlineStyle, OwnedText, PreparedBackground, ShadowStyle},
    };

    const FONT: &[u8] = include_bytes!("../tests/fixtures/DejaVuSans.ttf");
    const CAPS: crate::scene::RendererCapabilities = crate::scene::RendererCapabilities {
        max_texture_dimension: 4096,
    };

    #[test]
    fn a_blur_pass_is_the_mean_of_the_pixels_around() {
        let (width, height) = (23, 17);
        let window = (3, 2, 20, 16);
        let mut seed = 7u32;
        let mut pixels = vec![0u8; width * height];
        for y in window.1..window.3 {
            for x in window.0..window.2 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                pixels[y * width + x] = (seed >> 16) as u8 | if x > 9 { 0xf0 } else { 0 };
            }
        }
        for (radius, horizontal) in [1, 4, 13, 40]
            .into_iter()
            .flat_map(|r| [(r, true), (r, false)])
        {
            let mut blurred = pixels.clone();
            box_blur(&mut blurred, width, window, radius, horizontal);
            for (at, value) in blurred.iter().enumerate() {
                let (x, y) = (at % width, at / width);
                let inside = (window.0..window.2).contains(&x) && (window.1..window.3).contains(&y);
                let near = pixels.iter().enumerate().filter(|(other, _)| {
                    let (ox, oy) = (other % width, other / width);
                    match horizontal {
                        true => oy == y && ox.abs_diff(x) <= radius,
                        false => ox == x && oy.abs_diff(y) <= radius,
                    }
                });
                let sum: u32 = near.map(|(_, v)| u32::from(*v)).sum();
                let n = 2 * radius as u32 + 1;
                let mean = if inside { (sum + n / 2) / n } else { 0 };
                assert_eq!(u32::from(*value), mean, "{x} {y} {radius} {horizontal}");
            }
        }
    }

    /// Mirrors fonts::tests::collection: a valid two-face collection over the
    /// bundled regular font (not visible from this crate's tests).
    fn collection() -> Vec<u8> {
        const HEADER: usize = 20;
        let mut ttc = Vec::with_capacity(HEADER + FONT.len());
        ttc.extend_from_slice(b"ttcf");
        ttc.extend_from_slice(&[0, 1, 0, 0]);
        ttc.extend_from_slice(&2u32.to_be_bytes());
        ttc.extend_from_slice(&(HEADER as u32).to_be_bytes());
        ttc.extend_from_slice(&(HEADER as u32).to_be_bytes());
        ttc.extend_from_slice(FONT);
        let tables = u16::from_be_bytes([FONT[4], FONT[5]]);
        for record in 0..usize::from(tables) {
            let at = HEADER + 12 + record * 16 + 8;
            let offset = u32::from_be_bytes(ttc[at..at + 4].try_into().unwrap());
            ttc[at..at + 4].copy_from_slice(&(offset + HEADER as u32).to_be_bytes());
        }
        ttc
    }

    fn styled(text: &str, style: TextStyle, extent: Extent, size: u16) -> PreparedCue {
        crate::scene::PreparedCue::from_owned(
            ContentVersion { id: 1, revision: 1 },
            extent,
            PreparedBackground::Color([0, 0, 0, 255]),
            Some(OwnedText {
                marks: Default::default(),
                faces: Default::default(),
                content: text.into(),
                font_version: ContentVersion { id: 0, revision: 0 },
                font: std::sync::Arc::<[u8]>::from(FONT),
                face_index: 0,
                font_size: size,
                style,
            }),
            CAPS,
        )
        .unwrap()
    }

    /// Ink bounds of a mask as (left, top, right, bottom), exclusive.
    fn bbox(mask: &[u8], width: usize) -> Option<(usize, usize, usize, usize)> {
        let height = mask.len() / width;
        let mut bounds = (width, height, 0, 0);
        for y in 0..height {
            for x in 0..width {
                if mask[y * width + x] != 0 {
                    bounds.0 = bounds.0.min(x);
                    bounds.1 = bounds.1.min(y);
                    bounds.2 = bounds.2.max(x + 1);
                    bounds.3 = bounds.3.max(y + 1);
                }
            }
        }
        (bounds.0 < bounds.2).then_some(bounds)
    }

    #[test]
    fn theme_margins_keep_the_lyrics_inside_their_box() {
        let extent = Extent {
            width: 640,
            height: 360,
        };
        let top_left = TextStyle {
            align: HAlign::Left,
            valign: VAlign::Top,
            ..TextStyle::default()
        };
        let plain = layers(&styled("Margin", top_left, extent, 40)).unwrap();
        let (left, top, _, _) = bbox(&plain.fill, 640).unwrap();
        assert!(
            (32..40).contains(&left) && (32..48).contains(&top),
            "fixed inset"
        );
        let insets = crate::scene::Insets {
            left: 200,
            right: 20,
            top: 120,
            bottom: 20,
        };
        let boxed = styled("Margin", top_left, extent, 40)
            .with_insets(insets)
            .unwrap();
        let (left, top, right, bottom) = bbox(&layers(&boxed).unwrap().fill, 640).unwrap();
        assert!((200..208).contains(&left), "{left}");
        assert!((120..136).contains(&top), "{top}");
        assert!(right <= 640 - 20 && bottom <= 360 - 20);
        // The slide fit and the raster agree on the box.
        let room = slides::lyrics_box(extent, Some(insets), 0).unwrap();
        assert_eq!((room.x, room.y), (200, 120));
        assert_eq!((room.width, room.height), (420, 220));
    }

    #[test]
    fn the_footer_strip_is_drawn_centred_at_the_bottom_with_the_lyrics() {
        let extent = Extent {
            width: 640,
            height: 360,
        };
        let top = TextStyle {
            valign: VAlign::Top,
            ..TextStyle::default()
        };
        let without = styled("Lyric", top, extent, 40);
        let strip = OwnedText {
            marks: Default::default(),
            faces: Default::default(),
            content: "Title - Author\nCopyright text".into(),
            font_version: ContentVersion { id: 0, revision: 0 },
            font: std::sync::Arc::<[u8]>::from(FONT),
            face_index: 0,
            font_size: 12,
            style: TextStyle {
                valign: VAlign::Bottom,
                ..TextStyle::default()
            },
        };
        let with = styled("Lyric", top, extent, 40).with_footer(strip).unwrap();
        let (a, b) = (layers(&without).unwrap(), layers(&with).unwrap());
        let width = extent.width as usize;
        let (la, ta, ra, ba) = bbox(&b.fill, width).unwrap();
        let plain = bbox(&a.fill, width).unwrap();
        assert_eq!((la, ta), (plain.0, plain.1), "lyrics stay where they were");
        assert!(ba > plain.3 + 100, "the strip sits far below the lyrics");
        assert!(ba <= (extent.height - INSET) as usize, "inside the inset");
        assert!(ra >= plain.2);
        let rows = &b.fill[(ba - 20) * width..ba * width];
        let strip_box = bbox(rows, width).unwrap();
        let centre = (strip_box.0 + strip_box.2) / 2;
        assert!(centre.abs_diff(width / 2) <= 2, "strip centre {centre}");
    }

    /// Rows of `mask` with any ink.
    fn ink_rows(mask: &[u8], width: usize) -> Vec<usize> {
        (0..mask.len() / width)
            .filter(|y| mask[y * width..(y + 1) * width].iter().any(|a| *a != 0))
            .collect()
    }

    /// Whatever stands around the words, the size chosen for them is one the
    /// raster takes, numbers are small and high, and the reference is at the
    /// right on lines of its own.
    #[test]
    fn verses_have_raised_numbers_and_their_reference_beside_the_words() {
        let extent = Extent {
            width: 1280,
            height: 720,
        };
        let width = extent.width as usize;
        let ink = |text: &str, numbers: Vec<std::ops::Range<usize>>, reference| {
            let format = SlideFormat {
                align: Some(HAlign::Left),
                valign: Some(VAlign::Top),
                ..Default::default()
            };
            let slide = crate::slides::Slide {
                elements: Default::default(),
                verse: Some(slides::Verse {
                    numbers,
                    reference,
                    ..Default::default()
                }),
                label: String::new(),
                text: text.into(),
                format: format.clone(),
                background: None,
            };
            let cue = crate::slides::cue(
                ContentVersion { id: 9, revision: 1 },
                &slide,
                &crate::fonts::Resolved::bundled(&format),
                extent,
                CAPS,
                None,
                crate::slides::color_background([0, 0, 0]),
            )
            .unwrap();
            let size = usize::from(cue.text().unwrap().font_size());
            let drawn = layers(&cue);
            let marks = cue.text().unwrap().marks().clone();
            let drawn = drawn.unwrap_or_else(|e| panic!("{e:?} {size} {marks:?} {text:?}"));
            (drawn.fill, size)
        };
        let reference = |before, indent, spaced| slides::Reference {
            text: "Matthew 11:1-3\n(TEST)".into(),
            before,
            side: if indent { Side::Indented } else { Side::Right },
            spaced,
            only: false,
            shown: true,
        };
        let right = |mask: &[u8], rows: std::ops::Range<usize>| {
            let inked = rows.filter_map(|y| {
                mask[y * width..(y + 1) * width]
                    .iter()
                    .rposition(|a| *a != 0)
            });
            inked.max().unwrap()
        };
        for lines in 1..=12 {
            let words = vec!["11 HH HH"; lines].join("\n");
            let numbers: Vec<_> = (0..lines).map(|n| n * 9..n * 9 + 2).collect();
            let (plain, _) = ink(&words, numbers.clone(), None);
            for at in 0..8 {
                let [before, indent, spaced] = [1, 2, 4].map(|bit| at & bit != 0);
                let shown = reference(before, indent, spaced);
                let (mask, size) = ink(&words, numbers.clone(), Some(shown));
                let rows = ink_rows(&mask, width);
                // The words are at the left, the reference is not.
                let half =
                    |y: &&usize| mask[**y * width..**y * width + 200].iter().any(|a| *a != 0);
                let words: Vec<usize> = rows.iter().filter(half).copied().collect();
                let (first, last) = (words[0], words[words.len() - 1]);
                let apart = if before {
                    first - rows.iter().rfind(|y| **y < first).unwrap()
                } else {
                    rows.iter().find(|y| **y > last).unwrap() - last
                };
                let near = apart as f32 / (size as f32 * slides::LINE_HEIGHT);
                assert_eq!(near > 0.7, spaced, "{lines} {at}: {near}");
                let side = if before {
                    0..first
                } else {
                    last + 1..extent.height as usize
                };
                let edge = extent.width as usize - 32 - right(&mask, side);
                let inset = if indent {
                    slides::reference_indent(1216)
                } else {
                    0
                };
                assert!(
                    edge.abs_diff(inset as usize) <= size / 4 + 2,
                    "{lines} {at}: {edge}"
                );
            }
            assert!(!plain.is_empty());
        }

        // One line: the number ends well above the words and starts near
        // their top.
        let (mask, size) = ink("11 HH", std::iter::once(0..2).collect(), None);
        let column = |range: std::ops::Range<usize>| -> Vec<usize> {
            (0..extent.height as usize)
                .filter(|y| {
                    mask[y * width + range.start..y * width + range.end]
                        .iter()
                        .any(|a| *a != 0)
                })
                .collect()
        };
        let number = column(32..32 + size * 7 / 10);
        let word = column(32 + size * 11 / 10..width);
        let (number_h, word_h) = (number.len() as f32, word.len() as f32);
        assert!(
            (0.5..0.7).contains(&(number_h / word_h)),
            "{number_h} {word_h}"
        );
        assert!(number[0].abs_diff(word[0]) < size / 8);
        assert!(word[word.len() - 1] - number[number.len() - 1] > size / 5);
    }

    #[test]
    fn lyrics_and_the_copyright_strip_never_share_a_row() {
        let extent = Extent {
            width: 1280,
            height: 720,
        };
        let strip = "Signal Hymn - A. Writer\n(c) 2020 Some Owner";
        let lines = |count: usize| {
            (1..=count)
                .map(|n| format!("Signal line {n}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let cue = |text: &str, format: &SlideFormat| {
            let slide = crate::slides::Slide {
                elements: Default::default(),
                verse: None,
                label: "Verse".into(),
                text: text.into(),
                format: format.clone(),
                background: None,
            };
            crate::slides::cue_with_footer(
                ContentVersion { id: 9, revision: 1 },
                &slide,
                Some(&slides::Footer::plain(strip)),
                &crate::fonts::Resolved::bundled(format),
                extent,
                CAPS,
                None,
                crate::slides::color_background([0, 0, 0]),
            )
            .unwrap()
        };
        let valign = |valign| SlideFormat {
            valign: Some(valign),
            ..Default::default()
        };
        let cases = [
            ("Bottom", lines(2), valign(VAlign::Bottom)),
            ("Middle", lines(10), valign(VAlign::Middle)),
            (
                "tall Fixed",
                lines(11),
                SlideFormat {
                    size: Some(crate::format::Size::Fixed(60)),
                    ..valign(VAlign::Middle)
                },
            ),
        ];
        let width = extent.width as usize;
        let mut overlaps = Vec::new();
        for (name, text, format) in cases {
            let with_lyrics = cue(&text, &format);
            assert!(with_lyrics.footer().is_some(), "{name}: the strip is drawn");
            let both = layers(&with_lyrics).unwrap().fill;
            let strip_only = layers(&cue("", &format)).unwrap().fill;
            let strip_rows = ink_rows(&strip_only, width);
            let lyric_rows: Vec<usize> = (0..extent.height as usize)
                .filter(|y| {
                    both[y * width..(y + 1) * width] != strip_only[y * width..(y + 1) * width]
                })
                .collect();
            assert!(!strip_rows.is_empty() && !lyric_rows.is_empty(), "{name}");
            if lyric_rows.last() >= strip_rows.first() {
                overlaps.push(format!(
                    "{name}: lyrics end on row {:?}, the strip starts on row {:?}",
                    lyric_rows.last(),
                    strip_rows.first()
                ));
            }
        }
        assert!(overlaps.is_empty(), "{overlaps:#?}");
    }

    #[test]
    fn unicode_and_explicit_lines_have_distinct_coverage() {
        let plain = fill(FONT, 0, "Signal", 320, 100, 24.0).unwrap();
        let unicode = fill(FONT, 0, "Café a\u{301} سلام", 320, 100, 24.0).unwrap();
        assert_ne!(plain, unicode);
        assert!(unicode.iter().any(|a| *a > 0 && *a < 255));
        assert!(unicode[60 * 320..].iter().all(|a| *a == 0));
        let lines = fill(FONT, 0, "Signal\nBeacon", 320, 100, 24.0).unwrap();
        assert!(plain[32 * 320..].iter().all(|a| *a == 0));
        assert!(lines[32 * 320..64 * 320].iter().any(|a| *a != 0));
        assert_eq!(lines.len(), 32000);
    }

    /// `font` with other values in its tables: table, offset and value.
    fn patched(font: &[u8], values: &[(&[u8; 4], usize, u16)]) -> Vec<u8> {
        let mut font = font.to_vec();
        for (table, offset, value) in values {
            let mut records = (12..).step_by(16);
            let record = records.find(|at| font[*at..at + 4] == **table).unwrap();
            let start = u32::from_be_bytes(font[record + 8..record + 12].try_into().unwrap());
            let at = start as usize + offset;
            font[at..at + 2].copy_from_slice(&value.to_be_bytes());
        }
        font
    }

    /// `font` with `letters` in one color: a COLR and a CPAL table.
    fn colored(font: &[u8], letters: &str, [r, g, b]: [u8; 3]) -> Vec<u8> {
        let face = ttf_parser::Face::parse(font, 0).unwrap();
        let mut glyphs: Vec<u16> = letters
            .chars()
            .map(|c| face.glyph_index(c).unwrap().0)
            .collect();
        glyphs.sort_unstable();
        let count = glyphs.len() as u16;
        let mut colr = [0, count, 0, 14, 0, 14 + 6 * count, count].map(u16::to_be_bytes);
        let bases = glyphs.iter().zip(0..).map(|(glyph, at)| [*glyph, at, 1]);
        let bases = bases.flatten().flat_map(u16::to_be_bytes);
        let layers = glyphs.iter().flat_map(|glyph| [*glyph, 0]);
        let mut table = colr.as_flattened_mut().to_vec();
        table.extend(bases);
        table.extend(layers.flat_map(u16::to_be_bytes));
        let mut palette = [0u16, 1, 1, 1, 0, 14, 0]
            .map(u16::to_be_bytes)
            .as_flattened()
            .to_vec();
        palette.extend([b, g, r, 255]);

        let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let (records, body) = font[12..].split_at(tables * 16);
        let mut records: Vec<[u8; 16]> = records.as_chunks::<16>().0.to_vec();
        for record in &mut records {
            let offset = u32::from_be_bytes(record[8..12].try_into().unwrap()) + 32;
            record[8..12].copy_from_slice(&offset.to_be_bytes());
        }
        let mut body = body.to_vec();
        for (tag, table) in [(b"COLR", table), (b"CPAL", palette)] {
            body.resize(body.len().next_multiple_of(4), 0);
            let mut record = [0; 16];
            record[..4].copy_from_slice(tag);
            let offset = 12 + 16 * (tables + 2) + body.len();
            record[8..12].copy_from_slice(&(offset as u32).to_be_bytes());
            record[12..].copy_from_slice(&(table.len() as u32).to_be_bytes());
            records.push(record);
            body.extend(table);
        }
        records.sort_unstable();
        let mut out = font[..4].to_vec();
        out.extend((tables as u16 + 2).to_be_bytes());
        out.extend(&font[6..12]);
        out.extend(records.as_flattened());
        out.extend(body);
        out
    }

    /// Letters of a color font are silhouettes in the part they belong to,
    /// whatever their own color is.
    #[test]
    fn letters_of_a_color_font_stay_in_their_part() {
        let marks = Marks {
            numbers: std::iter::once(0..1).collect(),
            reference: Some(4..5),
            ..Default::default()
        };
        let drawn = |font: &[u8], text: &str, marks: &Marks| {
            let face = FaceRef {
                font,
                index: 0,
                italic: false,
            };
            let text = (text, marks);
            let style = TextStyle::default();
            part_coverage([Some(face), None, None], text, (320, 160), 48., &style).unwrap()
        };
        for red in [0, 1, 2, 115] {
            let font = colored(FONT, "8HR", [red, 0, 0]);
            let shapes = ttf_parser::Face::parse(&font, 0).unwrap();
            assert!(shapes.is_color_glyph(shapes.glyph_index('H').unwrap()));
            for (text, marks) in [("8 H\nR", &marks), ("8 HR", &Marks::default())] {
                let plain = drawn(FONT, text, marks);
                let color = drawn(&font, text, marks);
                for (color, plain) in color.iter().zip(&plain) {
                    assert_eq!(color.is_empty(), plain.is_empty());
                    let [color, plain] = [color, plain]
                        .map(|area| bbox(area, 320).map_or([0; 4], |(l, t, r, b)| [l, t, r, b]));
                    // Color glyphs are drawn on whole pixels.
                    let near = color.iter().zip(plain).all(|(c, p)| c.abs_diff(p) <= 1);
                    assert!(near, "{red} {text:?} {color:?} {plain:?}");
                }
            }
        }
    }

    #[test]
    fn a_label_stands_with_the_words_and_has_an_underline_of_its_own() {
        let extent = Extent {
            width: 1280,
            height: 720,
        };
        let width = extent.width as usize;
        let draw = |align, underline: Option<bool>| {
            let slide = slides::Slide {
                elements: Default::default(),
                verse: Some(slides::Verse {
                    reference: Some(slides::Reference {
                        text: "HH".into(),
                        before: true,
                        side: Side::Words,
                        spaced: false,
                        only: false,
                        shown: true,
                    }),
                    reference_font: slides::VerseFont {
                        underline,
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                label: "HH".into(),
                text: "HHHHHHHH".into(),
                format: SlideFormat {
                    align: Some(align),
                    ..Default::default()
                },
                background: None,
            };
            let version = ContentVersion { id: 1, revision: 1 };
            let caps = crate::scene::RendererCapabilities {
                max_texture_dimension: 8192,
            };
            let faces = slide.faces(fonts::Resolved::bundled);
            let black = slides::color_background([0; 3]);
            let cue = slides::cue(version, &slide, &faces, extent, caps, None, black).unwrap();
            let drawn = layers(&cue).unwrap();
            let only = |part: u8| -> Vec<u8> {
                let ink = drawn.fill.iter().zip(&drawn.parts);
                ink.map(|(ink, of)| if *of == part { *ink } else { 0 })
                    .collect()
            };
            (only(Part::Words as u8), only(REFERENCE))
        };
        let sides = |mask: &[u8]| {
            let (left, _, right, _) = bbox(mask, width).unwrap();
            (left, right)
        };
        let (words, label) = draw(HAlign::Left, None);
        assert!(sides(&label).0.abs_diff(sides(&words).0) < 8, "at the left");
        let (words, label) = draw(HAlign::Center, None);
        let middle = |(left, right): (usize, usize)| (left + right) / 2;
        assert!(middle(sides(&label)).abs_diff(middle(sides(&words))) < 4);
        // The line is the label's, in its color, and the words have none.
        let (under_words, under) = draw(HAlign::Center, Some(true));
        assert_eq!(under_words, words);
        let count = |mask: &[u8]| mask.iter().filter(|ink| **ink > 0).count();
        assert!(count(&under) > count(&label));
    }

    #[test]
    fn a_strip_in_another_color_is_told_apart_from_the_words() {
        let strip = |color| {
            let slide = slides::Slide {
                elements: Default::default(),
                verse: None,
                label: String::new(),
                text: "Words".into(),
                format: SlideFormat::default(),
                background: None,
            };
            let footer = slides::Footer {
                font: SlideFormat {
                    color,
                    ..Default::default()
                },
                ..slides::Footer::plain("Signal Hymn\n(c) 2020")
            };
            let cue = slides::cue_with_footer(
                ContentVersion { id: 1, revision: 1 },
                &slide,
                Some(&footer),
                &fonts::Resolved::bundled(&slide.format),
                Extent {
                    width: 1280,
                    height: 720,
                },
                CAPS,
                None,
                slides::color_background([0; 3]),
            );
            layers(&cue.unwrap()).unwrap()
        };
        assert!(strip(None).parts.is_empty(), "as before");
        let drawn = strip(Some([1, 2, 3]));
        let rows = |part: u8| {
            let ink = drawn.fill.iter().zip(&drawn.parts).enumerate();
            let of = ink.filter(|(_, (ink, of))| **ink > 0 && **of == part);
            let rows: Vec<_> = of.map(|(at, _)| at / 1280).collect();
            (rows[0], rows[rows.len() - 1])
        };
        assert!(rows(Part::Words as u8).1 < rows(STRIP).0);
    }

    /// The size a slide is fitted to is one the raster takes, however large the
    /// numbers and the reference are beside the words.
    #[test]
    fn parts_of_any_size_fit_the_slide() {
        let format = SlideFormat::default();
        let font = |percent| slides::VerseFont {
            percent,
            ..Default::default()
        };
        for (percent, lines) in [30, 60, 100]
            .into_iter()
            .flat_map(|p| [(p, 1), (p, 6), (p, 12)])
        {
            let slide = slides::Slide {
                elements: Default::default(),
                verse: Some(slides::Verse {
                    numbers: (0..lines).map(|n| n * 4..n * 4 + 1).collect(),
                    number_font: font(percent),
                    reference: Some(slides::Reference {
                        text: "Matthew 11:1-3\n(TEST)".into(),
                        before: false,
                        side: Side::Indented,
                        spaced: true,
                        only: false,
                        shown: true,
                    }),
                    reference_font: font(percent),
                }),
                label: String::new(),
                text: vec!["8 H"; lines].join("\n"),
                format: format.clone(),
                background: None,
            };
            let cue = slides::cue(
                ContentVersion { id: 9, revision: 1 },
                &slide,
                &crate::fonts::Resolved::bundled(&format),
                Extent {
                    width: 1280,
                    height: 720,
                },
                CAPS,
                None,
                slides::color_background([0, 0, 0]),
            );
            let drawn = layers(&cue.unwrap());
            assert!(drawn.is_ok(), "{percent} {lines} {:?}", drawn.err());
        }
    }

    /// Segoe UI is taller than the line; so are some faces beside another one.
    #[test]
    fn a_face_taller_than_the_line_is_drawn() {
        let ascent = 2400;
        let tall = [
            (b"hhea", 4, ascent),
            (b"OS/2", 68, ascent),
            (b"OS/2", 74, ascent),
        ];
        let tall = patched(FONT, &tall);
        let drawn = |font: &[u8]| {
            let mask = fill(font, 0, "Signal\nBeacon", 320, 100, 24.).unwrap();
            let (left, top, right, bottom) = bbox(&mask, 320).unwrap();
            (right - left, bottom - top)
        };
        assert_eq!(drawn(&tall), drawn(FONT));
    }

    /// Numbers and the reference are in their own face and size, also when it has
    /// the name and weight of the words'.
    #[test]
    fn parts_of_verses_are_drawn_in_their_own_face_and_size() {
        // The bold face, which calls itself regular.
        let bold = patched(crate::fonts::BUNDLED_BOLD, &[(b"OS/2", 4, 400)]);
        let extent = Extent {
            width: 640,
            height: 360,
        };
        let (width, size) = (extent.width as usize, 60);
        let draw = |percent, synth_bold| {
            let version = ContentVersion { id: 1, revision: 1 };
            let own = |font: &[u8], italic| {
                Some(PartFace {
                    version,
                    font: font.into(),
                    index: 0,
                    italic,
                    synth_bold,
                })
            };
            let look = |percent| crate::scene::PartLook {
                percent,
                color: None,
                ..Default::default()
            };
            let text = OwnedText {
                content: "88 HH\nHHH".into(),
                marks: Marks {
                    numbers: std::iter::once(0..2).collect(),
                    reference: Some(6..9),
                    number_look: look(percent),
                    reference_look: look(100),
                    ..Default::default()
                },
                faces: crate::scene::PartFaces {
                    number: own(&bold, false),
                    reference: own(FONT, true),
                },
                font_version: version,
                font: FONT.into(),
                face_index: 0,
                font_size: size,
                style: TextStyle {
                    align: HAlign::Left,
                    valign: VAlign::Top,
                    ..TextStyle::default()
                },
            };
            let black = PreparedBackground::Color([0, 0, 0, 255]);
            let cue = PreparedCue::from_owned(version, extent, black, Some(text), CAPS).unwrap();
            layers(&cue).unwrap()
        };
        let only = |drawn: &Layers, part: Part| -> Vec<u8> {
            let ink = drawn.fill.iter().zip(&drawn.parts);
            ink.map(|(ink, of)| if *of == part as u8 { *ink } else { 0 })
                .collect()
        };
        let alone = |font: &[u8], text: &str| {
            let area = fill(font, 0, text, 576, 296, f32::from(size)).unwrap();
            let mut whole = vec![0; width * extent.height as usize];
            for (y, row) in area.chunks(576).enumerate() {
                whole[(y + 32) * width + 32..][..576].copy_from_slice(row);
            }
            whole
        };
        let large = draw(100, false);
        assert!(only(&large, Part::Number) == alone(&bold, "88"));
        assert!(only(&large, Part::Number) != alone(FONT, "88"));
        // A slanted face is wider than the upright one.
        let across = |mask: &[u8]| {
            let (left, _, right, _) = bbox(mask, width).unwrap();
            right - left
        };
        let upright = across(&alone(FONT, "HHH"));
        assert!(across(&only(&large, Part::Reference)) > upright + 4);
        // Small ones are as high as the capitals.
        let (small, words) = (draw(40, false), only(&large, Part::Words));
        // Only the parts are made bold, not the words.
        let bolder = draw(100, true);
        assert!(only(&bolder, Part::Words) == words);
        assert!(across(&only(&bolder, Part::Number)) > across(&only(&large, Part::Number)));
        let (_, top, _, bottom) = bbox(&only(&small, Part::Number), width).unwrap();
        let (_, high, _, low) = bbox(&words, width).unwrap();
        assert!(top.abs_diff(high) <= 4, "{top} {high}");
        let share = (bottom - top) as f32 / (low - high) as f32;
        assert!((0.36..0.46).contains(&share), "{share}");
    }

    #[test]
    fn placement_follows_alignment_without_relaxing_overflow() {
        let cases = [
            (HAlign::Left, VAlign::Top),
            (HAlign::Center, VAlign::Middle),
            (HAlign::Right, VAlign::Bottom),
        ];
        for (align, valign) in cases {
            let style = TextStyle {
                align,
                valign,
                ..TextStyle::default()
            };
            let coverage = glyph_coverage(FONT, 0, "Signal", 320, 100, 24.0, &style).unwrap();
            let (width, height) = (320usize, 100usize);
            let (left, top, right, bottom) = bbox(&coverage, width).unwrap();
            match (align, valign) {
                // Top-aligned ink starts after the ascent-to-cap-height gap.
                (HAlign::Left, VAlign::Top) => assert!(left <= 2 && top <= 8, "{left} {top}"),
                (HAlign::Center, VAlign::Middle) => assert!(
                    left.abs_diff(width - 1 - (right - 1)) <= 3
                        && top.abs_diff(height - 1 - (bottom - 1)) <= 12,
                    "{left} {top}"
                ),
                (HAlign::Right, VAlign::Bottom) => {
                    assert!(
                        right >= width - 2 && bottom >= height - 8,
                        "{right} {bottom}"
                    )
                }
                _ => {}
            }
            if (align, valign) != (HAlign::Left, VAlign::Top) {
                assert_ne!(coverage, fill(FONT, 0, "Signal", 320, 100, 24.0).unwrap());
            }
        }
        // No placement hides overflow, and centering still gives "j" its
        // negative left bearing room.
        let centered = TextStyle::default();
        assert!(glyph_coverage(FONT, 0, "j", 320, 100, 48.0, &centered).is_ok());
        let mut overflow = centered;
        overflow.valign = VAlign::Top;
        assert_eq!(
            glyph_coverage(FONT, 0, "Signal\nBeacon", 320, 40, 24.0, &overflow),
            Err(TextError::Overflow)
        );
        assert_eq!(
            glyph_coverage(FONT, 0, "Signal", 10, 100, 24.0, &overflow),
            Err(TextError::Overflow)
        );
    }

    #[test]
    fn rejects_missing_glyph_and_all_overflow_directions() {
        assert_eq!(
            fill(FONT, 0, "\u{10ffff}", 320, 100, 24.0),
            Err(TextError::MissingGlyph)
        );
        assert_eq!(
            fill(FONT, 0, "Signal", 10, 100, 24.0),
            Err(TextError::Overflow)
        );
        assert_eq!(
            fill(FONT, 0, "Signal\nBeacon", 320, 40, 24.0),
            Err(TextError::Overflow)
        );
        // A negative left bearing clips at the area edge like the fake-italic
        // shear; the advance-fit authority above still rejects oversized text.
        assert!(fill(FONT, 0, "j", 320, 100, 48.0).is_ok());
    }

    #[test]
    fn rejects_input_bounds_and_bad_collections() {
        for (width, height, size) in [
            (0, 100, 24.0),
            (4097, 1, 24.0),
            (1, 1, f32::NAN),
            (1, 1, 513.0),
        ] {
            assert_eq!(
                fill(FONT, 0, "A", width, height, size),
                Err(TextError::Bounds)
            );
        }
        assert_eq!(
            fill(FONT, 0, &"A".repeat(4097), 320, 100, 24.0),
            Err(TextError::Bounds)
        );
        assert_eq!(
            fill(FONT, 0, &"\n".repeat(32), 320, 100, 1.0),
            Err(TextError::Bounds)
        );
        assert_eq!(
            fill(&vec![0; MAX_FONT_FILE + 1], 0, "A", 320, 100, 24.0),
            Err(TextError::Bounds)
        );
        assert_eq!(
            fill(b"ttcf\0\0\0\0\xff\xff\xff\xff", 0, "A", 320, 100, 24.0),
            Err(TextError::InvalidFont)
        );
        assert_eq!(
            fill(b"OTTOgarbage", 0, "A", 320, 100, 24.0),
            Err(TextError::InvalidFont)
        );
        // A face index the font does not have is refused, not wrapped around.
        assert_eq!(
            fill(FONT, 1, "A", 320, 100, 24.0),
            Err(TextError::InvalidFont)
        );
        // A bounded collection renders both faces, even with duplicate names.
        let ttc = collection();
        for index in 0..2 {
            assert!(
                fill(&ttc, index, "Signal", 320, 100, 24.0).is_ok(),
                "collection face {index}"
            );
        }
        assert_eq!(
            fill(&ttc, 2, "A", 320, 100, 24.0),
            Err(TextError::InvalidFont)
        );
        let mut too_many = ttc.clone();
        too_many[8..12].copy_from_slice(&65u32.to_be_bytes());
        assert_eq!(
            fill(&too_many, 0, "A", 320, 100, 24.0),
            Err(TextError::InvalidFont)
        );
    }

    #[test]
    fn layers_follow_the_cue_style_and_effect_geometry() {
        let extent = Extent {
            width: 1280,
            height: 720,
        };
        let plain = layers(&styled("Signal", TextStyle::default(), extent, 96)).unwrap();
        assert_eq!(plain.fill.len(), 1280 * 720);
        assert!(plain.outline.iter().all(|a| *a == 0));
        assert!(plain.shadow.iter().all(|a| *a == 0));
        let fill_box = bbox(&plain.fill, 1280).unwrap();
        // Default style centers inside the 32 px inset.
        assert!(fill_box.0.abs_diff(1280 - 1 - (fill_box.2 - 1)) <= 4);
        assert!(fill_box.1 > 32 && fill_box.3 < 720 - 32);

        // Outline: the dilated fill grows by the scaled radius, inward and out.
        let outlined = layers(&styled(
            "Signal",
            TextStyle {
                outline: Some(OutlineStyle {
                    color: [0, 0, 0],
                    size: 7,
                    opacity: 100,
                }),
                ..TextStyle::default()
            },
            extent,
            96,
        ))
        .unwrap();
        // 7 reference points at 720 lines: 4.67 px radius.
        let outline_box = bbox(&outlined.outline, 1280).unwrap();
        let growth = outline_box.2 - outline_box.0 - (fill_box.2 - fill_box.0);
        assert!((7..=11).contains(&growth), "outline grew {growth}");
        assert!(outline_box.0 < fill_box.0 && outline_box.2 > fill_box.2);
        assert!(outline_box.1 < fill_box.1 && outline_box.3 > fill_box.3);
        // Outline covers the fill and never exceeds the canvas.
        for index in 0..plain.fill.len() {
            assert!(outlined.fill[index] >= plain.fill[index]);
            assert!(outlined.outline[index] >= outlined.fill[index]);
        }

        // Shadow at 315 degrees offsets down-right, blurred.
        let shadowed = layers(&styled(
            "Signal",
            TextStyle {
                shadow: Some(ShadowStyle {
                    color: [0, 0, 0],
                    angle: 315,
                    offset: 18,
                    blur: 9,
                    opacity: 90,
                }),
                ..TextStyle::default()
            },
            extent,
            96,
        ))
        .unwrap();
        let shadow_box = bbox(&shadowed.shadow, 1280).unwrap();
        // 18 reference points at 720 lines: 12 px on both axes after cos/sin.
        let (dx, dy) = (
            shadow_box.0 as i64 - fill_box.0 as i64,
            shadow_box.1 as i64 - fill_box.1 as i64,
        );
        assert!((7..=14).contains(&dx.abs()), "dx {dx}");
        assert!((7..=14).contains(&dy.abs()), "dy {dy}");
        assert!(shadow_box.2 > fill_box.2 + 7, "spread right");
        assert!(shadow_box.3 > fill_box.3 + 7, "spread down");
        assert!(
            shadowed.shadow.iter().any(|a| *a > 0 && *a < 255),
            "blurred"
        );
        // Zero degrees shift right only; the vertical edges blur by reach.
        let flat = layers(&styled(
            "Signal",
            TextStyle {
                shadow: Some(ShadowStyle {
                    color: [0, 0, 0],
                    angle: 0,
                    offset: 18,
                    blur: 0,
                    opacity: 100,
                }),
                ..TextStyle::default()
            },
            extent,
            96,
        ))
        .unwrap();
        let flat_box = bbox(&flat.shadow, 1280).unwrap();
        assert!(
            (flat_box.1 as i64 - fill_box.1 as i64).abs() <= 1
                && (flat_box.3 as i64 - fill_box.3 as i64).abs() <= 1,
            "no vertical shift"
        );
        assert!(
            (12..=14).contains(&(flat_box.0 as i64 - fill_box.0 as i64).abs()),
            "horizontal shift"
        );

        // A shadow larger than the inset is clipped at the canvas edge.
        let mut clipped = TextStyle {
            align: HAlign::Left,
            valign: VAlign::Top,
            shadow: Some(ShadowStyle {
                color: [0, 0, 0],
                angle: 135,
                offset: 100,
                blur: 50,
                opacity: 80,
            }),
            ..TextStyle::default()
        };
        clipped.align = HAlign::Left;
        let near_edge = layers(&styled("Signal", clipped, extent, 40)).unwrap();
        assert_eq!(near_edge.shadow.len(), 1280 * 720);
        assert!(bbox(&near_edge.shadow, 1280).is_some());
    }

    #[test]
    fn synthetic_bold_italic_and_underline_change_the_fill() {
        let extent = Extent {
            width: 1280,
            height: 720,
        };
        let size = 96;
        let plain = layers(&styled("Signal Hero", TextStyle::default(), extent, size)).unwrap();
        let box_of = |layers: &Layers| bbox(&layers.fill, 1280).unwrap();
        let plain_box = box_of(&plain);

        let bold = layers(&styled(
            "Signal Hero",
            TextStyle {
                synth_bold: true,
                ..TextStyle::default()
            },
            extent,
            size,
        ))
        .unwrap();
        let bold_box = box_of(&bold);
        let radius = f32::from(size) / 48.;
        let grew = bold_box.2 - bold_box.0 - (plain_box.2 - plain_box.0);
        assert!(
            (grew as f32) >= radius && grew <= radius.ceil() as usize * 2 + 2,
            "bold grew {grew} at radius {radius}"
        );

        let italic = layers(&styled(
            "Signal Hero",
            TextStyle {
                italic: true,
                synth_italic: true,
                ..TextStyle::default()
            },
            extent,
            size,
        ))
        .unwrap();
        let italic_box = box_of(&italic);
        assert!(italic_box.2 > plain_box.2, "shear reaches right");
        assert!(
            italic_box.0 <= plain_box.0 + 2,
            "shear keeps the origin: {} vs {}",
            italic_box.0,
            plain_box.0
        );

        // A descender like "g" reaches below the underline bar, so the box
        // only grows for text without descenders.
        let plain_caps =
            box_of(&layers(&styled("BEACON", TextStyle::default(), extent, size)).unwrap());
        let underlined = layers(&styled(
            "BEACON",
            TextStyle {
                underline: true,
                ..TextStyle::default()
            },
            extent,
            size,
        ))
        .unwrap();
        let underline_box = box_of(&underlined);
        let added = underline_box.3 - plain_caps.3;
        assert!((1..=12).contains(&added), "underline added {added} rows");
        // The underline bar spans the line width, below the glyph ink.
        let bottom_row = &underlined.fill[(underline_box.3 - 1) * 1280..underline_box.3 * 1280];
        let bar = bottom_row.iter().filter(|a| **a > 0).count();
        assert!(bar >= (underline_box.2 - underline_box.0) * 9 / 10);
        assert!(underline_box.1 == plain_caps.1, "underline is below only");
    }

    #[test]
    fn an_alert_text_wraps_aligns_and_keeps_its_effects_inside_the_mask() {
        let draw = |style: &TextStyle, wrap| {
            let spec = StripSpec {
                font: fonts::BUNDLED_BOLD,
                face_index: 0,
                font_size: 48.,
                style,
                scale: 1.,
                wrap,
                tabular: false,
            };
            strip("Lunch is ready in the hall", &spec).unwrap()
        };
        let aligned = |align| TextStyle {
            align,
            ..TextStyle::default()
        };
        let line = draw(&TextStyle::default(), None);
        assert!(line.width > 500, "one line: {}", line.width);

        // Two lines, the second one shorter.
        let last_line = |strip: &Strip| {
            let full = (strip.width + 2 * strip.pad) as usize;
            let top = (strip.pad + strip.height - line.height) as usize * full;
            let (left, _, right, _) = bbox(&strip.layers.fill[top..], full).unwrap();
            let pad = strip.pad as usize;
            (left - pad, right - pad)
        };
        let left = draw(&aligned(HAlign::Left), Some(400.));
        assert!(left.width <= 400 && left.height == 2 * line.height);
        let (start, end) = last_line(&left);
        assert!(start < 10 && end + 40 < left.width as usize);
        let right = draw(&aligned(HAlign::Right), Some(400.));
        assert_eq!((right.width, right.height), (left.width, left.height));
        let (start, end) = last_line(&right);
        assert!(start > 40 && end + 10 > right.width as usize);

        for angle in [45, 135, 225, 315] {
            let styled = draw(
                &TextStyle {
                    italic: true,
                    outline: Some(OutlineStyle {
                        color: [0; 3],
                        size: 12,
                        opacity: 100,
                    }),
                    shadow: Some(ShadowStyle {
                        color: [0; 3],
                        angle,
                        offset: 30,
                        blur: 8,
                        opacity: 100,
                    }),
                    ..TextStyle::default()
                },
                None,
            );
            // Effects change neither the text's own box nor its place.
            assert_eq!(styled.height, line.height);
            let full = (styled.width + 2 * styled.pad) as usize;
            let rows = styled.layers.fill.len() / full;
            for (name, mask) in [
                ("outline", &styled.layers.outline),
                ("shadow", &styled.layers.shadow),
            ] {
                let (left, top, right, bottom) = bbox(mask, full).unwrap();
                assert!(
                    left > 0 && top > 0 && right < full && bottom < rows,
                    "{name} at {angle} degrees is cut: {left} {top} {right} {bottom}"
                );
            }
        }
    }

    #[test]
    fn a_slide_cue_renders_its_whole_resolved_format() {
        let format = SlideFormat {
            bold: Some(true),
            italic: Some(true),
            underline: Some(true),
            color: Some([255, 128, 0]),
            align: Some(HAlign::Right),
            valign: Some(VAlign::Bottom),
            outline: Some(Outline {
                enabled: true,
                color: [0, 0, 0],
                size: 7,
                opacity: 100,
            }),
            shadow: Some(Shadow {
                enabled: true,
                color: [0, 0, 0],
                angle: 315,
                offset: 18,
                blur: 9,
                opacity: 90,
            }),
            ..Default::default()
        };
        let slide = crate::slides::Slide {
            elements: Default::default(),
            verse: None,
            label: "Verse".into(),
            text: "Original refrain".into(),
            format: format.clone(),
            background: None,
        };
        let resolved = crate::fonts::Resolved::bundled(&format);
        let extent = Extent {
            width: 1920,
            height: 1080,
        };
        let version = ContentVersion { id: 9, revision: 1 };
        let cue = crate::slides::cue(
            version,
            &slide,
            &resolved,
            extent,
            CAPS,
            None,
            crate::slides::color_background([0, 0, 0]),
        )
        .unwrap();
        let layers = layers(&cue).unwrap();
        let text = cue.text().unwrap();
        assert_eq!(text.style().color, [255, 128, 0]);
        assert_eq!(text.style().align, HAlign::Right);
        assert!(text.style().underline && text.style().synth_italic);
        // Right/bottom placement plus outline and shadow toward the inset;
        // the bottom keeps the inset plus the descent gap below the ink.
        let fill_box = bbox(&layers.fill, 1920).unwrap();
        let outline_box = bbox(&layers.outline, 1920).unwrap();
        let shadow_box = bbox(&layers.shadow, 1920).unwrap();
        assert!(fill_box.2 > 1920 - 40, "right aligned: {fill_box:?}");
        assert!(fill_box.3 > 1080 - 60, "bottom aligned: {fill_box:?}");
        assert!(outline_box.0 < fill_box.0 && outline_box.3 > fill_box.3);
        assert!(shadow_box.3 > outline_box.3 && shadow_box.2 > outline_box.2);
    }
}
