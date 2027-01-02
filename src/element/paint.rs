//! Draws the elements of a slide into at most two pictures: what is behind the
//! slide's words and what is in front of them. A video that plays divides that of
//! its side; the renderer puts its pictures between the two. The output, Preview, the tiles and
//! the editor all show these, so they cannot differ. Preparation workers only.
use super::{Element, Elements, INSET, Pictures, Shape};
use crate::{
    background::Fill,
    fonts::Resolved,
    format::{Join, LinePlace, MAX_OPACITY, Margins},
    light::{linear, srgb},
    scene::{Extent, Film, ShadowStyle, Sheet, VideoSource},
    slides, text,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tiny_skia::{FillRule, Mask, Path, Stroke, Transform};

/// How canvas pixels become output pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pub scale: f32,
    pub left: f32,
    pub top: f32,
}

impl Canvas {
    pub fn on(output: Extent) -> Self {
        let (width, height) = (output.width as f32, output.height as f32);
        let (cw, ch) = (super::CANVAS.0 as f32, super::CANVAS.1 as f32);
        let scale = (width / cw).min(height / ch);
        Self {
            scale,
            left: (width - cw * scale) / 2.,
            top: (height - ch * scale) / 2.,
        }
    }

    /// From an element's own box, its corner at the origin, to the output.
    fn place(&self, element: &Element) -> Transform {
        let frame = element.frame;
        let (width, height) = self.size(element);
        let flip = |on| if on { -1. } else { 1. };
        Transform::from_translate(-width / 2., -height / 2.)
            .post_scale(flip(element.flip.0), flip(element.flip.1))
            .post_rotate(f32::from(element.rotate))
            .post_translate(
                self.left + (frame.left as f32 * self.scale) + width / 2.,
                self.top + (frame.top as f32 * self.scale) + height / 2.,
            )
    }

    fn size(&self, element: &Element) -> (f32, f32) {
        let frame = element.frame;
        (
            (frame.width as f32 * self.scale).max(1.),
            (frame.height as f32 * self.scale).max(1.),
        )
    }
}

impl Canvas {
    fn words(&self, element: &Element) -> Option<Room> {
        let (width, height) = self.size(element);
        let room = element.shape.room();
        let inset = element.format.margins.unwrap_or(Margins {
            left: INSET,
            right: INSET,
            top: INSET,
            bottom: INSET,
        });
        let side =
            |share: f32, whole: f32, inset: u16| share * whole + f32::from(inset) * self.scale;
        let (left, top) = (
            side(room[0], width, inset.left),
            side(room[1], height, inset.top),
        );
        let right = side(room[2], width, inset.right);
        let bottom = side(room[3], height, inset.bottom);
        let (width, height) = (width - left - right, height - top - bottom);
        let smaller = (width.max(height) / super::MAX_SIDE as f32).max(1.);
        let size = |side: f32| (side >= 1.).then_some((side / smaller).max(1.) as u32);
        Some(Room {
            left,
            top,
            size: (size(width)?, size(height)?),
            smaller,
        })
    }
}

/// Where the words of an element are in its box.
struct Room {
    left: f32,
    top: f32,
    size: (u32, u32),
    /// So much smaller than on the output they are laid out, where that is more
    /// than a text may be large.
    smaller: f32,
}

/// The words without what a face has no letters for but a text may hold.
fn lines(element: &Element) -> String {
    let words = element.words.replace("\r\n", "\n");
    words.replace(['\r', '\t'], " ")
}

/// The size of the words of each element, in canvas pixels.
pub fn sizes(elements: &Elements, faces: &Resolved) -> Vec<Option<u16>> {
    let canvas = Canvas {
        scale: 1.,
        left: 0.,
        top: 0.,
    };
    let size = |(element, face): (&Element, &Resolved)| {
        let room = canvas.words(element)?;
        let words = lines(element);
        let words = crate::stage::covered(&words, face.face().bytes(), face.face().index())?;
        let fitted = slides::box_words(&words, face, &element.format, room.size, 1.);
        fitted.map(|(_, size)| size)
    };
    elements.list.iter().zip(faces.boxes()).map(size).collect()
}

/// Pixels one element may be drawn on, which takes about 18 bytes for each. A
/// 4K output with its shadows and mirror images fits.
const MAX_AREA: usize = 16 * 1024 * 1024;

/// Pixels a picture is fitted to; a larger box shows it that much coarser.
const MAX_PICTURE: f32 = 8. * 1024. * 1024.;

/// Files that could not be shown, by name. Their elements are drawn without.
pub type Missing = Vec<String>;

/// What becomes of the video among the elements.
#[derive(Clone, Default)]
pub enum Play {
    /// Its first picture, for tiles and the editor.
    #[default]
    Still,
    /// The renderer plays it.
    Film(Arc<VideoSource>),
    /// It cannot be played.
    Gone,
}

pub struct Drawn {
    /// Behind the words and in front of them.
    pub sheets: [Option<Sheet>; 2],
    pub film: Option<Film>,
    pub missing: Missing,
}

/// What a picture or a video in the box of `element` is fitted to.
fn decoded(canvas: Canvas, element: &Element) -> Extent {
    let (width, height) = canvas.size(element);
    let smaller = (width * height / MAX_PICTURE).sqrt().max(1.);
    let side = |side: f32| {
        let most = crate::media::decode::MAX_DIMENSION as f32;
        (side / smaller).round().clamp(1., most) as u32
    };
    Extent {
        width: side(width),
        height: side(height),
    }
}

/// Whole output pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Area {
    /// On an output `coarse` times as large.
    fn place(&self, coarse: u32) -> [u32; 4] {
        let sides = [
            self.left as u32,
            self.top as u32,
            self.width() as u32,
            self.height() as u32,
        ];
        sides.map(|side| side * coarse)
    }
    fn width(&self) -> usize {
        (self.right - self.left) as usize
    }
    fn height(&self) -> usize {
        (self.bottom - self.top) as usize
    }
    fn is_empty(&self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }
    fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
    fn shared(self, other: Self) -> Option<Self> {
        let both = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (!both.is_empty()).then_some(both)
    }
}

/// An element ready to be drawn.
struct Placed<'a> {
    element: &'a Element,
    face: Option<&'a Resolved>,
    /// The outline on the output.
    path: Path,
    /// Every pixel it may touch, on the output and as far beside it as what is
    /// there still has a shadow or a mirror image on it.
    area: Area,
    /// The part of it on the output.
    seen: Area,
    /// The lower edge its reflection hangs from.
    foot: f32,
    height: f32,
}

fn place<'a>(
    element: &'a Element,
    face: Option<&'a Resolved>,
    canvas: Canvas,
    output: Extent,
) -> Option<Placed<'a>> {
    let (width, height) = canvas.size(element);
    let to = canvas.place(element);
    let path = element.shape.path(element.adjust, width, height)?;
    let path = path.transform(to)?;
    // Words may stand where the shape has no ink.
    let frame = Shape::Rectangle.path(0, width, height)?.transform(to)?;
    let (a, b) = (path.bounds(), frame.bounds());
    let scale = canvas.scale;
    let shadows = [
        element.shadow.filter(|s| s.enabled),
        element.format.shadow.filter(|s| s.enabled),
    ];
    let shadows = shadows.into_iter().flatten();
    let (mut shadow, mut far) = (
        0_f32,
        element.reflection.map_or(0., |r| f32::from(r.blur)) * 3.,
    );
    for s in shadows {
        shadow = shadow.max(f32::from(s.offset) + f32::from(s.blur));
        // Blurred three times over.
        far = far.max(f32::from(s.offset) + f32::from(s.blur) * 3.);
    }
    let outline = element.format.outline.filter(|o| o.enabled);
    let edge = element.border.map_or(0., |b| f32::from(b.size) / 2.)
        + outline.map_or(0., |o| match o.edge.join {
            // As far as the points of a stroke go.
            Join::Miter => f32::from(o.size) * 4.,
            _ => f32::from(o.size),
        });
    let reach = (shadow + edge) * scale + 3.;
    let foot =
        a.bottom().max(b.bottom()) + element.border.map_or(0., |b| f32::from(b.size) / 2.) * scale;
    let top = a.top().min(b.top());
    let hanging = element.reflection.map_or(0., |r| {
        (foot - top) * f32::from(r.size) / 100. + f32::from(r.distance + r.blur) * scale + 3.
    });
    let far = if far > 0. {
        (far + edge) * scale + 3.
    } else {
        0.
    };
    let (wide, high) = (output.width as f32, output.height as f32);
    // The last row of the output mirrors this one.
    let mirrored = match element.reflection {
        Some(_) => (2. * foot - high).clamp(-high, 0.),
        None => 0.,
    };
    let near = |value: f32, least: f32, most: f32| value.clamp(least - far, most + far) as i32;
    let area = Area {
        left: near((a.left().min(b.left()) - reach).floor(), 0., wide),
        top: near((top - reach).floor(), mirrored, high),
        right: near((a.right().max(b.right()) + reach).ceil(), 0., wide),
        bottom: near((foot + reach.max(hanging)).ceil(), 0., high),
    };
    let whole = Area {
        left: 0,
        top: 0,
        right: output.width as i32,
        bottom: output.height as i32,
    };
    Some(Placed {
        element,
        face,
        path,
        area,
        seen: area.shared(whole)?,
        foot,
        height: foot - top,
    })
}

/// Straight sRGB pixels of an area, mixed in linear light.
struct Picture {
    area: Area,
    rgba: Vec<u8>,
}

impl Picture {
    fn new(area: Area) -> Self {
        Self {
            area,
            rgba: vec![0; area.width() * area.height() * 4],
        }
    }

    /// `color` where `mask`, of this picture's size, has ink.
    fn paint(&mut self, mask: &[u8], color: [u8; 3], opacity: f32) {
        for (pixel, ink) in self.rgba.as_chunks_mut::<4>().0.iter_mut().zip(mask) {
            over(pixel, color, f32::from(*ink) / 255. * opacity);
        }
    }

    /// `shown`, `size` large and brought here by `to`, where `mask` has ink.
    /// Returns the ink it left.
    fn show(
        &mut self,
        mask: &[u8],
        shown: &[u8],
        size: Extent,
        to: Transform,
        opacity: f32,
    ) -> Vec<u8> {
        let mut ink = vec![0; mask.len()];
        let Some(back) = to.invert() else {
            return ink;
        };
        let pixels = shown.as_chunks::<4>().0;
        let (right, bottom) = (size.width as i32 - 1, size.height as i32 - 1);
        // Beyond its edge a picture goes on as it ends; the mask ends it.
        let at = |x: i32, y: i32| {
            let (x, y) = (x.clamp(0, right) as usize, y.clamp(0, bottom) as usize);
            pixels[y * size.width as usize + x]
        };
        let width = self.area.width();
        let own = self.rgba.as_chunks_mut::<4>().0;
        for (n, (pixel, (mask, ink))) in own.iter_mut().zip(mask.iter().zip(&mut ink)).enumerate() {
            if *mask == 0 {
                continue;
            }
            let (x, y) = ((n % width) as f32, (n / width) as f32);
            let mut point = tiny_skia::Point::from_xy(x + 0.5, y + 0.5);
            back.map_point(&mut point);
            let (px, py) = (point.x - 0.5, point.y - 0.5);
            let (fx, fy) = (px - px.floor(), py - py.floor());
            let (x, y) = (px.floor() as i32, py.floor() as i32);
            let mut sum = [0_f32; 4];
            for (x, y, part) in [
                (x, y, (1. - fx) * (1. - fy)),
                (x + 1, y, fx * (1. - fy)),
                (x, y + 1, (1. - fx) * fy),
                (x + 1, y + 1, fx * fy),
            ] {
                if part <= 0. {
                    continue;
                }
                let [r, g, b, a] = at(x, y);
                let alpha = f32::from(a) / 255. * part;
                for (sum, color) in sum.iter_mut().zip([r, g, b]) {
                    *sum += f32::from(color) * alpha;
                }
                sum[3] += alpha;
            }
            let [r, g, b, alpha] = sum;
            if alpha <= 0. {
                continue;
            }
            let color = [r, g, b].map(|color| (color / alpha).round() as u8);
            let seen = alpha.min(1.) * f32::from(*mask) / 255.;
            *ink = (seen * 255.).round() as u8;
            over(pixel, color, seen * opacity);
        }
        ink
    }

    /// The pixels of `area`, which is inside this one's, in its row `y`.
    fn row(&self, area: Area, y: i32) -> std::ops::Range<usize> {
        let row = (y - self.area.top) as usize * self.area.width();
        let start = row + (area.left - self.area.left) as usize;
        start * 4..(start + area.width()) * 4
    }

    /// What of `other` is in this one's area.
    fn add(&mut self, other: &Picture, opacity: f32) {
        let Some(both) = self.area.shared(other.area) else {
            return;
        };
        for y in both.top..both.bottom {
            let (to, from) = (self.row(both, y), other.row(both, y));
            let below = self.rgba[to].as_chunks_mut::<4>().0;
            let row = other.rgba[from].as_chunks::<4>().0;
            for (pixel, [r, g, b, a]) in below.iter_mut().zip(row) {
                over(pixel, [*r, *g, *b], f32::from(*a) / 255. * opacity);
            }
        }
    }
}

/// One color over a straight sRGB pixel, in linear light.
fn over(pixel: &mut [u8; 4], color: [u8; 3], alpha: f32) {
    if alpha <= 0. {
        return;
    }
    let below = f32::from(pixel[3]) / 255.;
    let kept = below * (1. - alpha);
    let total = alpha + kept;
    if kept <= 0. {
        pixel[..3].copy_from_slice(&color);
    } else {
        for (under, color) in pixel.iter_mut().zip(color) {
            if *under != color {
                *under = srgb((linear(color) * alpha + linear(*under) * kept) / total);
            }
        }
    }
    pixel[3] = (total * 255.).round() as u8;
}

fn share(percent: u8) -> f32 {
    f32::from(percent) / 100.
}

impl Placed<'_> {
    fn ink(&self, path: &Path) -> Vec<u8> {
        let (width, height) = (self.area.width() as u32, self.area.height() as u32);
        let Some(mut mask) = Mask::new(width, height) else {
            return vec![0; width as usize * height as usize];
        };
        let to = Transform::from_translate(-self.area.left as f32, -self.area.top as f32);
        mask.fill_path(path, FillRule::EvenOdd, true, to);
        mask.data().to_vec()
    }

    /// The outline drawn with a pen this wide.
    fn line(&self, width: f32) -> Option<Vec<u8>> {
        let stroke = Stroke {
            width,
            ..Stroke::default()
        };
        let path = self.path.stroke(&stroke, 1.)?;
        let (w, h) = (self.area.width() as u32, self.area.height() as u32);
        let mut mask = Mask::new(w, h)?;
        let to = Transform::from_translate(-self.area.left as f32, -self.area.top as f32);
        // Its pieces overlap: each point inside any of them is on the line.
        mask.fill_path(&path, FillRule::Winding, true, to);
        Some(mask.data().to_vec())
    }

    /// The words, turned with the box but never mirrored, and for `text::outlined`
    /// their edges.
    fn words(&self, canvas: Canvas) -> Option<text::Boxed> {
        let element = self.element;
        if element.words.trim().is_empty() {
            return None;
        }
        let bundled = || Resolved::bundled(&element.format);
        let face = self.face.cloned().unwrap_or_else(bundled);
        let (width, height) = canvas.size(element);
        let Room {
            left,
            top,
            size,
            smaller,
        } = canvas.words(element)?;
        let scale = canvas.scale / smaller;
        let text::Boxed { ink, path, bolder } =
            text::boxed(&lines(element), &face, &element.format, size, scale)?;
        let on_output = |ink, to| text::Boxed {
            ink,
            path: path.and_then(|path| path.transform(to)),
            bolder: bolder * smaller,
        };
        // From the text's own box to the output.
        let turn = Transform::from_scale(smaller, smaller)
            .post_translate(left - width / 2., top - height / 2.)
            .post_rotate(f32::from(element.rotate))
            .post_translate(
                canvas.left + element.frame.left as f32 * canvas.scale + width / 2.
                    - self.area.left as f32,
                canvas.top + element.frame.top as f32 * canvas.scale + height / 2.
                    - self.area.top as f32,
            );
        let (w, h) = (size.0 as i32, size.1 as i32);
        let mut out = vec![0; self.area.width() * self.area.height()];
        if element.rotate == 0 && smaller == 1. {
            // Letters stay as sharp as the slide's own.
            let (x0, y0) = (turn.tx.round() as i32, turn.ty.round() as i32);
            for (y, row) in out.chunks_exact_mut(self.area.width()).enumerate() {
                let from = y as i32 - y0;
                if !(0..h).contains(&from) {
                    continue;
                }
                for (x, ink_here) in row.iter_mut().enumerate() {
                    let at = x as i32 - x0;
                    if (0..w).contains(&at) {
                        *ink_here = ink[(from * w + at) as usize];
                    }
                }
            }
            return Some(on_output(
                out,
                Transform::from_translate(x0 as f32, y0 as f32),
            ));
        }
        let back = turn.invert()?;
        let at = |x: i32, y: i32| match (0..w).contains(&x) && (0..h).contains(&y) {
            true => f32::from(ink[(y * w + x) as usize]),
            false => 0.,
        };
        for (y, row) in out.chunks_exact_mut(self.area.width()).enumerate() {
            for (x, ink_here) in row.iter_mut().enumerate() {
                let mut point = tiny_skia::Point::from_xy(x as f32 + 0.5, y as f32 + 0.5);
                back.map_point(&mut point);
                let (px, py) = (point.x - 0.5, point.y - 0.5);
                if px < -1. || py < -1. || px > w as f32 || py > h as f32 {
                    continue;
                }
                let (fx, fy) = (px - px.floor(), py - py.floor());
                let (x, y) = (px.floor() as i32, py.floor() as i32);
                let above = at(x, y) * (1. - fx) + at(x + 1, y) * fx;
                let below = at(x, y + 1) * (1. - fx) + at(x + 1, y + 1) * fx;
                *ink_here = (above * (1. - fy) + below * fy).round() as u8;
            }
        }
        Some(on_output(out, turn))
    }

    fn shadow(&self, ink: &[u8], shadow: &ShadowStyle, scale: f32) -> Vec<u8> {
        let size = (self.area.width(), self.area.height());
        let mut out = vec![0; ink.len()];
        text::shadow_of(ink, ink, &mut out, size, text::shadow_reach(shadow, scale));
        out
    }

    /// From a picture `size` large that fills the box to this one's area.
    fn hang(&self, canvas: Canvas, size: Extent) -> Transform {
        let (width, height) = canvas.size(self.element);
        let to = Transform::from_scale(width / size.width as f32, height / size.height as f32)
            .post_concat(canvas.place(self.element))
            .post_translate(-self.area.left as f32, -self.area.top as f32);
        match self.element.rotate {
            // On whole pixels it stays as sharp as it was fitted.
            0 => Transform {
                tx: to.tx.round(),
                ty: to.ty.round(),
                ..to
            },
            _ => to,
        }
    }

    /// What fills it, onto `own`. Returns the ink it left.
    fn fill(
        &self,
        canvas: Canvas,
        pictures: &Pictures,
        play: &Play,
        missing: &mut Missing,
        own: &mut Picture,
    ) -> Vec<u8> {
        let element = self.element;
        let mut body = vec![0; self.area.width() * self.area.height()];
        if let Some(fill) = &element.fill {
            let size = decoded(canvas, element);
            let mut show = |shown: &[u8]| {
                let (ink, to) = (self.ink(&self.path), self.hang(canvas, size));
                own.show(&ink, shown, size, to, share(fill.opacity))
            };
            match &fill.with.fill {
                Fill::Color(color) => {
                    body = self.ink(&self.path);
                    own.paint(&body, *color, share(fill.opacity));
                }
                Fill::Media(Some(image)) => match pictures.get(image, fill.with.aspect, size) {
                    Ok(shown) => body = show(&shown),
                    Err(_) => missing.push(image.name.clone()),
                },
                Fill::Video { video, clip, .. } => {
                    let still = match play {
                        Play::Still => {
                            let still = pictures.still(video, clip.start(), fill.with.aspect, size);
                            still.ok()
                        }
                        Play::Film(_) | Play::Gone => None,
                    };
                    match still {
                        Some(shown) => {
                            show(&shown);
                            // Its shadow is that of its shape, as in `part`.
                            body = self.ink(&self.path);
                        }
                        None => missing.push(video.name.clone()),
                    }
                }
                Fill::None | Fill::Media(None) => {}
            }
        }
        body
    }

    /// Its border and its words, onto `own`, and the border's ink onto `body`.
    fn trim(&self, canvas: Canvas, own: &mut Picture, body: &mut [u8]) {
        let element = self.element;
        let size = (self.area.width(), self.area.height());
        if let Some(border) = &element.border
            && let Some(line) = self.line(f32::from(border.size) * canvas.scale)
        {
            own.paint(&line, border.color, share(border.opacity));
            for (all, line) in body.iter_mut().zip(line) {
                *all = (*all).max(line);
            }
        }
        if let Some(words) = self.words(canvas) {
            let mut fill = words.ink;
            let path = words.path.map(|path| (path, words.bolder));
            let format = &element.format;
            let opacity = format.opacity.unwrap_or(MAX_OPACITY);
            let (mut outline, mut core) = (Vec::new(), None);
            if let Some(style) = format.outline.filter(|o| o.enabled) {
                let line = f32::from(style.size) * canvas.scale;
                (outline, core) = text::outlined(&fill, size, style.edge, line, path.as_slice());
            }
            if let Some(style) = format.shadow.filter(|s| s.enabled) {
                let ink = if outline.is_empty() { &fill } else { &outline };
                let shadow = self.shadow(ink, &slides::shadow_style(&style), canvas.scale);
                own.paint(&shadow, style.color, share(style.opacity));
            }
            if let Some(style) = format.outline.filter(|o| o.enabled) {
                let mut over = style.opacity;
                // As on a slide's own words (`PreparedCue::weighs_outline`).
                if style.edge.place != LinePlace::Outer || opacity < MAX_OPACITY {
                    text::weigh(&mut fill, core.as_deref(), &mut outline, over, |_| opacity);
                    over = MAX_OPACITY;
                }
                own.paint(&outline, style.color, share(over));
            }
            own.paint(&fill, format.color.unwrap_or([255; 3]), share(opacity));
        }
    }

    /// The shadow of `body`.
    fn cast(&self, canvas: Canvas, body: &[u8], onto: &mut Picture) {
        if let Some(style) = self.element.shadow.filter(|s| s.enabled) {
            let mut below = Picture::new(self.area);
            let shadow = self.shadow(body, &slides::shadow_style(&style), canvas.scale);
            below.paint(&shadow, style.color, share(style.opacity));
            onto.add(&below, share(self.element.opacity));
        }
    }

    fn draw(
        &self,
        canvas: Canvas,
        pictures: &Pictures,
        play: &Play,
        missing: &mut Missing,
        onto: &mut Picture,
    ) {
        let mut own = Picture::new(self.area);
        let mut body = self.fill(canvas, pictures, play, missing, &mut own);
        self.trim(canvas, &mut own, &mut body);
        self.cast(canvas, &body, onto);
        let opacity = share(self.element.opacity);
        if let Some(mirrored) = self.reflection(&own, canvas.scale) {
            onto.add(&mirrored, opacity);
        }
        onto.add(&own, opacity);
    }

    /// From the output, `coarse` times as large as `canvas`, to a picture `size`
    /// large that fills the box.
    fn back(&self, canvas: Canvas, size: Extent, coarse: u32) -> Option<[f32; 6]> {
        let coarse = coarse as f32;
        let back = self
            .hang(canvas, size)
            .post_translate(self.area.left as f32, self.area.top as f32)
            .post_scale(coarse, coarse)
            .invert()?;
        Some([back.sx, back.kx, back.tx, back.ky, back.sy, back.ty])
    }

    fn has_shadow(&self) -> bool {
        self.element.shadow.is_some_and(|s| s.enabled)
    }

    fn has_trim(&self) -> bool {
        self.element.border.is_some() || !self.element.words.trim().is_empty()
    }

    /// The pixels it fills when it fills each of them whole: a mask of those is
    /// a single value.
    fn whole(&self) -> Option<Area> {
        let element = self.element;
        if element.shape != Shape::Rectangle
            || !element.rotate.is_multiple_of(90)
            || self.has_trim()
        {
            return None;
        }
        let b = self.path.bounds();
        let sides = [b.left(), b.top(), b.right(), b.bottom()];
        if sides.iter().any(|side| (side - side.round()).abs() > 0.01) {
            return None;
        }
        let [left, top, right, bottom] = sides.map(|side| side.round() as i32);
        let area = Area {
            left,
            top,
            right,
            bottom,
        };
        area.shared(self.seen)
    }

    /// The parts of one whose video the renderer plays: its shadow goes onto
    /// `below`, its border and words onto `over`, and the sheet says how much of
    /// the video is seen where.
    fn part(
        &self,
        canvas: Canvas,
        below: Option<&mut Picture>,
        over: Option<&mut Picture>,
        coarse: u32,
    ) -> Sheet {
        let element = self.element;
        let filled = element.fill.as_ref().map_or(0., |fill| share(fill.opacity));
        let opacity = share(element.opacity);
        let alone = |alpha: f32| [255, 255, 255, (alpha * 255.).round() as u8];
        if let Some(area) = self.whole()
            && !self.has_shadow()
        {
            return Sheet {
                place: area.place(coarse),
                extent: Extent {
                    width: 1,
                    height: 1,
                },
                rgba: alone(filled * opacity).into(),
            };
        }
        let mut body = self.ink(&self.path);
        let mut mask = Picture::new(self.area);
        let mut own = Picture::new(self.area);
        let ink = body.clone();
        self.trim(canvas, &mut own, &mut body);
        let pixels = mask.rgba.as_chunks_mut::<4>().0.iter_mut();
        for ((pixel, ink), trim) in pixels.zip(ink).zip(own.rgba.as_chunks::<4>().0) {
            // As if the trim was laid over it before both were made less opaque.
            let trim = f32::from(trim[3]) / 255.;
            let left = 1. - trim * opacity;
            let seen = f32::from(ink) / 255. * filled * opacity * (1. - trim);
            *pixel = alone(if left > 0. { seen / left } else { 0. });
        }
        if let Some(below) = below {
            self.cast(canvas, &body, below);
        }
        if let Some(over) = over {
            over.add(&own, opacity);
        }
        let mut seen = Picture::new(self.seen);
        for y in self.seen.top..self.seen.bottom {
            let from = mask.row(self.seen, y);
            let to = seen.row(self.seen, y);
            seen.rgba[to].copy_from_slice(&mask.rgba[from]);
        }
        seen.sheet(coarse)
    }

    /// The lower part of `own` upside down below it, fading out downwards.
    fn reflection(&self, own: &Picture, scale: f32) -> Option<Picture> {
        let style = self.element.reflection?;
        let (width, height) = (self.area.width(), self.area.height());
        let mut out = Picture::new(self.area);
        let start = self.foot + f32::from(style.distance) * scale;
        let reach = self.height * share(style.size);
        for y in 0..height {
            let below = y as f32 + self.area.top as f32 + 0.5 - start;
            let from = (self.foot - below - self.area.top as f32).floor();
            if below < 0. || below >= reach || from < 0. || from >= height as f32 {
                continue;
            }
            let fade = share(style.opacity) * (1. - below / reach);
            let from = from as usize * width * 4;
            let row = &own.rgba[from..from + width * 4];
            let to = &mut out.rgba[y * width * 4..(y + 1) * width * 4];
            to.copy_from_slice(row);
            for pixel in to.as_chunks_mut::<4>().0 {
                pixel[3] = (f32::from(pixel[3]) * fade).round() as u8;
            }
        }
        let radius = (f32::from(style.blur) * scale).round() as usize;
        if radius > 0 {
            out.blur(radius);
        }
        Some(out)
    }
}

impl Picture {
    fn sheet(self, coarse: u32) -> Sheet {
        Sheet {
            place: self.area.place(coarse),
            extent: Extent {
                width: self.area.width() as u32,
                height: self.area.height() as u32,
            },
            rgba: self.rgba.into(),
        }
    }

    fn blur(&mut self, radius: usize) {
        let (width, height) = (self.area.width(), self.area.height());
        let pixels = self.rgba.as_chunks::<4>().0;
        // Linear light weighed by how much of it is there, or nothing would bleed in.
        let mut planes: [Vec<u16>; 4] = std::array::from_fn(|channel| {
            let weighed = |p: &[u8; 4]| match channel {
                3 => u16::from(p[3]) * 257,
                _ => (linear(p[channel]) * f32::from(p[3]) * 257.).round() as u16,
            };
            pixels.iter().map(weighed).collect()
        });
        for plane in &mut planes {
            for horizontal in [true, false, true, false] {
                text::box_blur(plane, width, (0, 0, width, height), radius, horizontal);
            }
        }
        for (at, pixel) in self.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let alpha = f32::from(planes[3][at]);
            for (channel, value) in pixel[..3].iter_mut().enumerate() {
                *value = srgb(f32::from(planes[channel][at]) / alpha.max(1.));
            }
            pixel[3] = (alpha / 257.).round() as u8;
        }
    }
}

/// What of one side of the words becomes a sheet of its own.
struct Parts {
    /// Without a video that plays, all of it.
    below: Option<Area>,
    /// Where that is seen; none when its mask is a single value.
    mask: Option<Area>,
    over: Option<Area>,
}

impl Parts {
    fn of(side: &[Placed], film: Option<usize>) -> Self {
        let whole = |side: &[Placed]| side.iter().map(|p| p.seen).reduce(Area::union);
        let Some(at) = film else {
            return Self {
                below: whole(side),
                mask: None,
                over: None,
            };
        };
        let own = &side[at];
        let single = own.whole().is_some() && !own.has_shadow();
        Self {
            below: whole(&side[..at + usize::from(own.has_shadow())]),
            mask: (!single).then_some(own.seen),
            over: whole(&side[at + usize::from(!own.has_trim())..]),
        }
    }
}

/// The elements of a slide on `output`, their pictures together at most `room`
/// bytes: where they do not fit, or an element is larger than `MAX_AREA` with
/// what is beside the output, they are drawn coarser. Once `cancel` is set the
/// rest is left out.
pub fn sheets(
    elements: &Elements,
    faces: &Resolved,
    pictures: &Pictures,
    play: &Play,
    output: Extent,
    room: usize,
    cancel: &AtomicBool,
) -> Drawn {
    let mut coarse = 1;
    loop {
        let drawn = Extent {
            width: output.width.div_ceil(coarse),
            height: output.height.div_ceil(coarse),
        };
        let canvas = Canvas::on(drawn);
        let mut faces = faces.boxes().iter();
        let sides = elements.sides().map(|side| {
            let placed = side
                .iter()
                .filter_map(|e| place(e, faces.next(), canvas, drawn));
            placed.collect::<Vec<Placed>>()
        });
        let films = sides.each_ref().map(|side| match play {
            Play::Film(_) => side.iter().position(|p| p.element.video().is_some()),
            Play::Still | Play::Gone => None,
        });
        let parts = [0, 1].map(|n| Parts::of(&sides[n], films[n]));
        let areas = parts.iter().flat_map(|p| [p.below, p.mask, p.over]);
        let bytes = |area: Area| area.width() * area.height() * 4;
        let large = |p: &Placed| p.area.width() * p.area.height() > MAX_AREA;
        let much = areas.flatten().map(bytes).sum::<usize>() > room;
        if (much || sides.iter().flatten().any(large)) && coarse < 16 {
            coarse *= 2;
            continue;
        }
        let mut missing = Missing::new();
        let sides = [0, 1].map(|n| {
            let [mut below, mut over] =
                [parts[n].below, parts[n].over].map(|a| a.map(Picture::new));
            let mut film = None;
            for (at, placed) in sides[n].iter().enumerate() {
                if cancel.load(Ordering::Acquire) {
                    break;
                }
                if let (true, Play::Film(source)) = (films[n] == Some(at), play) {
                    let mask = placed.part(canvas, below.as_mut(), over.as_mut(), coarse);
                    let extent = decoded(Canvas::on(output), placed.element);
                    film = placed
                        .back(canvas, extent, coarse)
                        .map(|back| (source.clone(), extent, back, mask));
                    continue;
                }
                let after = films[n].is_some_and(|film| at > film);
                if let Some(onto) = if after { &mut over } else { &mut below } {
                    placed.draw(canvas, pictures, play, &mut missing, onto);
                }
            }
            let [below, over] = [below, over].map(|part| part.map(|p| p.sheet(coarse)));
            let film = film.map(|(source, extent, back, mask)| {
                Film::new(source, n == 1, extent, back, mask, over)
            });
            (below, film)
        });
        let [(behind, one), (front, other)] = sides;
        return Drawn {
            sheets: [behind, front],
            film: one.or(other),
            missing,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        background::Background,
        element::{Border, CANVAS, Filling, Frame, Reflection},
        format::{LineEdge, Outline, Script, Shadow, Size, SlideFormat},
    };

    const OUTPUT: Extent = Extent {
        width: 1280,
        height: 720,
    };
    const RED: [u8; 3] = [255, 0, 0];

    fn boxed(shape: Shape, frame: [i32; 4]) -> Element {
        let [left, top, width, height] = frame;
        let mut element = Element::shape(
            shape,
            Frame {
                left,
                top,
                width: width as u32,
                height: height as u32,
            },
        );
        element.fill = Some(Filling {
            with: Background::color(RED),
            opacity: 100,
        });
        element
    }

    fn drawn(list: Vec<Element>, behind: usize, output: Extent) -> [Option<Sheet>; 2] {
        let elements = Elements {
            kind: Default::default(),
            list,
            behind,
            alone: false,
        };
        assert!(elements.is_valid());
        let boxes = elements.list.iter().map(|e| Resolved::bundled(&e.format));
        drawn_in(&elements, boxes.collect(), output)
    }

    fn drawn_in(elements: &Elements, boxes: Vec<Resolved>, output: Extent) -> [Option<Sheet>; 2] {
        let faces = Resolved::bundled(&SlideFormat::default()).with_boxes(boxes);
        let go = AtomicBool::new(false);
        let Drawn {
            sheets, missing, ..
        } = sheets(
            elements,
            &faces,
            &Pictures::default(),
            &Play::Still,
            output,
            usize::MAX,
            &go,
        );
        assert!(missing.is_empty());
        sheets
    }

    /// The pixel a sheet has at a place of the output.
    fn at(sheet: &Option<Sheet>, x: u32, y: u32) -> [u8; 4] {
        let Some(sheet) = sheet else { return [0; 4] };
        let [left, top, width, height] = sheet.place;
        if x < left || y < top || x >= left + width || y >= top + height {
            return [0; 4];
        }
        assert_eq!((width, height), (sheet.extent.width, sheet.extent.height));
        let start = ((y - top) * width + x - left) as usize * 4;
        sheet.rgba[start..start + 4].try_into().unwrap()
    }

    fn solid([r, g, b]: [u8; 3]) -> [u8; 4] {
        [r, g, b, 255]
    }

    /// A text box with `words` on a canvas of its own size.
    fn lettered(words: &str, format: SlideFormat) -> Element {
        let mut element = Element::text(Frame {
            left: 300,
            top: 150,
            width: 1200,
            height: 600,
        });
        element.words = words.into();
        element.format = SlideFormat {
            size: Some(Size::Fixed(288)),
            ..format
        };
        element
    }

    const CANVAS_SIZE: Extent = Extent {
        width: CANVAS.0,
        height: CANVAS.1,
    };
    const BLUE: [u8; 3] = [0, 0, 255];

    fn lined(edge: LineEdge, opacity: u8) -> SlideFormat {
        SlideFormat {
            color: Some(RED),
            opacity: Some(opacity),
            outline: Some(Outline {
                enabled: true,
                color: BLUE,
                size: 12,
                opacity: 100,
                edge,
            }),
            ..SlideFormat::default()
        }
    }

    /// The box of the pixels of a sheet that `is` true of, as on the output.
    fn bounds(sheet: &Option<Sheet>, is: impl Fn([u8; 4]) -> bool) -> [u32; 4] {
        let sheet = sheet.as_ref().unwrap();
        let [left, top, width, _] = sheet.place;
        let mut all = [u32::MAX, u32::MAX, 0, 0];
        for (at, pixel) in sheet.rgba.as_chunks::<4>().0.iter().enumerate() {
            if is(*pixel) {
                let (x, y) = (left + at as u32 % width, top + at as u32 / width);
                all = [all[0].min(x), all[1].min(y), all[2].max(x), all[3].max(y)];
            }
        }
        all
    }

    fn lettering(element: Element) -> Option<Sheet> {
        let [_, front] = drawn(vec![element], 0, CANVAS_SIZE);
        front
    }

    #[test]
    fn letters_of_a_box_have_an_opacity_and_an_outline_that_covers_none_of_them() {
        let clear = lettering(lettered(
            "I",
            SlideFormat {
                color: Some(RED),
                opacity: Some(40),
                ..SlideFormat::default()
            },
        ));
        let plain = bounds(&clear, |p| p == [255, 0, 0, 102]);
        assert!(plain[2] > plain[0] + 15 && plain[3] > plain[1] + 150);
        let most = clear
            .unwrap()
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .max();
        assert_eq!(most, Some(102));
        let close = |a: u32, b: u32| a.abs_diff(b) <= 1;
        for (place, out, inside) in [
            (LinePlace::Outer, 12, 0),
            (LinePlace::Center, 6, 6),
            (LinePlace::Inner, 0, 12),
        ] {
            let edge = LineEdge {
                place,
                join: Join::Round,
            };
            let shown = lettering(lettered("I", lined(edge, 40)));
            let line = bounds(&shown, |p| p == [0, 0, 255, 255]);
            assert!(close(line[0] + out, plain[0]) && close(line[3], plain[3] + out));
            let letters = bounds(&shown, |p| p == [255, 0, 0, 102]);
            assert!(
                close(letters[0], plain[0] + inside) && close(letters[3] + inside, plain[3]),
                "{place:?}: {letters:?} in {plain:?}"
            );
        }
    }

    #[test]
    fn an_outline_of_a_box_is_seen_as_much_as_it_says() {
        for (place, letters) in [
            (LinePlace::Outer, 100),
            (LinePlace::Outer, 40),
            (LinePlace::Center, 100),
            (LinePlace::Inner, 100),
        ] {
            let mut format = lined(
                LineEdge {
                    place,
                    join: Join::Round,
                },
                letters,
            );
            format.outline.as_mut().unwrap().opacity = 50;
            let shown = lettering(lettered("I", format)).unwrap();
            let pixels = shown.rgba.as_chunks::<4>().0;
            let half = |p: &&[u8; 4]| p[2] > 0 && p[0] == 0 && p[3].abs_diff(128) <= 1;
            // Inside of the letters it is half over them.
            let mixed = |p: &&[u8; 4]| p[2] > 100 && p[0] > 100 && p[3] == 255;
            let count = (
                pixels.iter().filter(half).count() > 500,
                pixels.iter().filter(mixed).count() > 500,
            );
            let wanted = (place != LinePlace::Inner, place != LinePlace::Outer);
            assert_eq!(count, wanted, "{place:?} {letters}");
        }
    }

    /// Bold letters that are drawn smaller and made larger afterwards.
    #[test]
    fn a_sharp_outline_is_as_wide_around_bold_letters_on_a_large_output() {
        let output = Extent {
            width: 2 * CANVAS.0,
            height: 2 * CANVAS.1,
        };
        let shown = |join, line: bool| {
            let place = LinePlace::Outer;
            let mut element = lettered("I", lined(LineEdge { place, join }, 100));
            element.frame = Frame {
                left: -1040,
                top: 0,
                width: 4000,
                height: CANVAS.1,
            };
            if !line {
                element.format.outline = None;
            }
            let face = Resolved::bundled(&element.format).with_synth_bold();
            let elements = Elements {
                list: vec![element],
                ..Elements::default()
            };
            let [_, front] = drawn_in(&elements, vec![face], output);
            bounds(&front, |p| p[3] >= 128)
        };
        let letter = shown(Join::Bevel, false);
        for join in [Join::Round, Join::Bevel] {
            let line = shown(join, true);
            let out = [letter[0] - line[0], line[2] - letter[2]];
            assert!(
                out.iter().all(|out| out.abs_diff(24) <= 2),
                "{join:?}: {out:?}"
            );
        }
    }

    /// Sharp corners are where round ones are, also in a box that is turned.
    #[test]
    fn the_outline_of_a_box_has_its_corners() {
        for (rotate, flat) in [(0, true), (90, true), (30, false)] {
            let of = |join| {
                let place = LinePlace::Outer;
                let mut element = lettered("H", lined(LineEdge { place, join }, 100));
                element.rotate = rotate;
                let shown = lettering(element);
                let line = bounds(&shown, |p| p[3] >= 128);
                let ink = shown.unwrap();
                let ink = ink.rgba.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128);
                (line, ink.count())
            };
            let [bevel, round, miter] = [Join::Bevel, Join::Round, Join::Miter].map(of);
            assert!(
                bevel.1 + 200 < miter.1 && round.1 < miter.1,
                "{rotate}: {bevel:?} {round:?} {miter:?}"
            );
            for (a, b) in round.0.into_iter().zip(miter.0) {
                assert!(!flat || a.abs_diff(b) <= 1, "{rotate}: {round:?} {miter:?}");
            }
        }
    }

    /// A point of a stroke goes far beyond its width.
    #[test]
    fn a_sharp_outline_is_not_cut_off_at_the_edge_of_its_box() {
        let edge = LineEdge {
            place: LinePlace::Outer,
            join: Join::Miter,
        };
        let mut format = lined(edge, 100);
        format.outline.as_mut().unwrap().size = 50;
        let mut element = lettered("\u{25b2}", format);
        element.format.size = Some(Size::Fixed(200));
        let wide = |element: &Element| {
            let [left, _, right, _] = bounds(&lettering(element.clone()), |p| p[3] > 0);
            right - left
        };
        let free = wide(&element);
        // Hardly wider than the letter.
        element.frame.width = 200;
        element.frame.left = 800;
        assert_eq!(wide(&element), free);
        element.format.outline = None;
        let letter = wide(&element);
        assert!(free > letter + 150, "{free} {letter}");
    }

    #[test]
    fn a_box_breaks_long_lines_when_its_format_says_so() {
        let words = "Many original words that go on and on in one line";
        let of = |wrap, size| {
            let mut element = lettered(words, SlideFormat::default());
            element.format.size = size;
            element.format.wrap = wrap;
            let faces = Resolved::bundled(&element.format);
            let elements = Elements {
                list: vec![element.clone()],
                ..Elements::default()
            };
            let size = sizes(&elements, &faces.clone().with_boxes(vec![faces]))[0].unwrap();
            let ink = bounds(&lettering(element), |p| p[3] >= 128);
            (size, ink[3] - ink[1])
        };
        let whole = of(None, None);
        assert_eq!(of(Some(false), None), whole);
        let broken = of(Some(true), None);
        assert!(broken.0 > 2 * whole.0, "{broken:?} {whole:?}");
        assert!(broken.1 > 300 && broken.1 < 600, "{broken:?} high");
        // A size of its own is kept as long as it fits.
        let small = whole.0 * 2;
        let fixed = of(Some(true), Some(Size::Fixed(small)));
        assert_eq!(fixed.0, small);
        assert!(fixed.1 > 2 * u32::from(small));
        assert_eq!(of(Some(true), Some(Size::Fixed(288))).0, broken.0);
    }

    #[test]
    fn the_shadow_of_a_box_is_that_of_its_outline() {
        let edge = LineEdge {
            place: LinePlace::Outer,
            join: Join::Round,
        };
        let mut element = lettered("I", lined(edge, 100));
        let line = bounds(&lettering(element.clone()), |p| p[3] >= 128);
        element.format.shadow = Some(Shadow {
            enabled: true,
            color: RED,
            angle: 0,
            offset: 60,
            blur: 0,
            opacity: 100,
        });
        let all = bounds(&lettering(element), |p| p[3] >= 128);
        let far = line.into_iter().zip(all).map(|(a, b)| a.abs_diff(b)).max();
        assert!(far.is_some_and(|far| far.abs_diff(60) <= 1), "{far:?}");
    }

    /// A synthetic bold is as strong as the letters are large.
    #[test]
    fn raised_words_of_a_box_are_as_bold_as_they_are_large() {
        let wide = |script, bold| {
            let element = lettered("I", SlideFormat::default());
            let format = SlideFormat {
                script: Some(script),
                ..element.format
            };
            let mut face = Resolved::bundled(&format);
            if bold {
                face = face.with_synth_bold();
            }
            let ink = text::boxed("I", &face, &format, (1200, 600), 1.)
                .unwrap()
                .ink;
            let columns = ink.iter().enumerate().filter(|(_, ink)| **ink >= 128);
            let columns: Vec<_> = columns.map(|(at, _)| at % 1200).collect();
            columns.iter().max().unwrap() - columns.iter().min().unwrap()
        };
        let bolder = |script| wide(script, true) - wide(script, false);
        let (plain, small) = (bolder(Script::Normal), bolder(Script::Super));
        assert!(small + 2 < plain && small > 4, "{small} {plain}");
    }

    #[test]
    fn a_box_covers_exactly_its_place_on_every_output() {
        let frame = [300, 150, 600, 300];
        for (width, height, inside, outside) in [
            // Two thirds of the canvas.
            (
                1280,
                720,
                [(201, 101), (598, 298)],
                [(198, 200), (602, 200), (400, 98), (400, 302)],
            ),
            // 4:3: the canvas is as wide as the output and centered in height.
            (
                1024,
                768,
                [(162, 178), (478, 334)],
                [(157, 250), (483, 250), (300, 169), (300, 341)],
            ),
        ] {
            let output = Extent { width, height };
            let [behind, front] = drawn(vec![boxed(Shape::Rectangle, frame)], 1, output);
            assert_eq!(front, None);
            for (x, y) in inside {
                assert_eq!(at(&behind, x, y), solid(RED), "{width} {x},{y}");
            }
            for (x, y) in outside {
                assert_eq!(at(&behind, x, y)[3], 0, "{width} {x},{y}");
            }
        }
    }

    #[test]
    fn order_sides_and_opacity_decide_what_is_seen() {
        let mut blue = boxed(Shape::Rectangle, [0, 0, 600, 600]);
        blue.fill.as_mut().unwrap().with = Background::color([0, 0, 255]);
        let red = boxed(Shape::Rectangle, [300, 0, 600, 600]);
        let sides = drawn(vec![blue.clone(), red.clone()], 1, OUTPUT);
        assert_eq!(at(&sides[0], 300, 100), solid([0, 0, 255]));
        assert_eq!(at(&sides[1], 300, 100), solid(RED));
        // On one side the later one is in front.
        let [_, front] = drawn(vec![red.clone(), blue.clone()], 0, OUTPUT);
        assert_eq!(at(&front, 300, 100), solid([0, 0, 255]));
        assert_eq!(at(&front, 500, 100), solid(RED));
        // Half of white over black is lighter than half in sRGB bytes.
        let mut white = red;
        white.fill.as_mut().unwrap().with = Background::color([255; 3]);
        white.opacity = 50;
        let mut black = blue;
        black.fill.as_mut().unwrap().with = Background::color([0; 3]);
        let [_, front] = drawn(vec![black, white], 0, OUTPUT);
        assert_eq!(at(&front, 300, 100), [188, 188, 188, 255]);
        assert_eq!(at(&front, 500, 100), [255, 255, 255, 128]);
    }

    #[test]
    fn turning_and_mirroring_move_the_ink() {
        // A flat box on its side: a quarter turn makes it upright.
        let mut flat = boxed(Shape::Rectangle, [660, 440, 600, 200]);
        flat.rotate = 90;
        let [_, front] = drawn(vec![flat], 0, OUTPUT);
        let (x, y) = (CANVAS.0 / 3, CANVAS.1 / 3);
        assert_eq!(at(&front, x, y - 190), solid(RED));
        assert_eq!(at(&front, x - 190, y)[3], 0);
        // A right triangle has its corner at the bottom left, and turned
        // clockwise by a quarter at the top left.
        let sides = |change: fn(&mut Element)| {
            let mut element = boxed(Shape::RightTriangle, [750, 330, 420, 420]);
            change(&mut element);
            let [_, front] = drawn(vec![element], 0, OUTPUT);
            [(-120, 0), (0, 120), (120, 0), (0, -120)]
                .map(|(dx, dy)| at(&front, (640 + dx) as u32, (360 + dy) as u32)[3] == 255)
        };
        // The middles of the left, lower, right and upper side.
        assert_eq!(sides(|_| ()), [true, true, false, false]);
        assert_eq!(sides(|e| e.rotate = 90), [true, false, false, true]);
        assert_eq!(sides(|e| e.flip.0 = true), [false, true, true, false]);
        assert_eq!(sides(|e| e.flip.1 = true), [true, false, false, true]);
        // Mirrored first, then turned.
        let both = sides(|e| (e.flip.0, e.rotate) = (true, 90));
        assert_eq!(both, [true, true, false, false]);
    }

    #[test]
    fn border_shadow_and_reflection_are_where_they_belong() {
        let mut element = boxed(Shape::Rectangle, [600, 300, 600, 300]);
        element.border = Some(Border {
            color: [0, 255, 0],
            size: 30,
            opacity: 100,
        });
        element.shadow = Some(Shadow {
            enabled: true,
            color: [0, 0, 255],
            // Down and to the right.
            angle: 315,
            offset: 90,
            blur: 0,
            opacity: 100,
        });
        let [_, front] = drawn(vec![element.clone()], 0, OUTPUT);
        // The line is half inside and half outside.
        assert_eq!(at(&front, 393, 300), solid([0, 255, 0]));
        assert_eq!(at(&front, 407, 300), solid([0, 255, 0]));
        assert_eq!(at(&front, 413, 300), solid(RED));
        assert_eq!(at(&front, 387, 300)[3], 0);
        assert_eq!(at(&front, 840, 440), solid([0, 0, 255]));
        assert_eq!(at(&front, 380, 440)[3], 0);
        (element.border, element.shadow) = (None, None);
        element.reflection = Some(Reflection {
            size: 50,
            distance: 30,
            blur: 0,
            opacity: 100,
        });
        let [_, front] = drawn(vec![element.clone()], 0, OUTPUT);
        // It ends at 400, 20 of nothing, then 100 of image, ever fainter.
        assert_eq!(at(&front, 600, 410)[3], 0);
        let faint = [422, 470, 516].map(|y| at(&front, 600, y));
        assert!(faint.iter().all(|p| p[..3] == RED), "{faint:?}");
        assert!(faint[0][3] > 240 && (110..145).contains(&faint[1][3]) && faint[2][3] < 20);
        assert_eq!(at(&front, 600, 524)[3], 0);
        // Blurred, it has ink above its upper edge too.
        element.reflection.as_mut().unwrap().blur = 15;
        let [_, front] = drawn(vec![element], 0, OUTPUT);
        assert!(at(&front, 600, 416)[3] > 0);
    }

    /// Edges of the ink of one color.
    fn ink(sheet: &Option<Sheet>, color: [u8; 3]) -> [u32; 4] {
        let sheet = sheet.as_ref().unwrap();
        let mut edges = [u32::MAX, u32::MAX, 0, 0];
        for (n, pixel) in sheet.rgba.as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] > 128 && pixel[..3] == color {
                let x = sheet.place[0] + n as u32 % sheet.extent.width;
                let y = sheet.place[1] + n as u32 / sheet.extent.width;
                edges = [
                    edges[0].min(x),
                    edges[1].min(y),
                    edges[2].max(x),
                    edges[3].max(y),
                ];
            }
        }
        edges
    }

    #[test]
    fn words_fill_their_box_and_turn_with_it_but_are_not_mirrored() {
        let mut element = boxed(Shape::Rectangle, [300, 300, 900, 150]);
        element.words = "HHHHHHHH I".into();
        let white = [255; 3];
        let [_, front] = drawn(vec![element.clone()], 0, OUTPUT);
        let [left, top, right, bottom] = ink(&front, white);
        assert!(left >= 208 && right <= 792 && top >= 208 && bottom <= 292);
        assert!(right - left > 250, "{left} {right}: as large as fits");
        // A size of its own, on this output two thirds of it.
        element.format.size = Some(Size::Fixed(30));
        let [_, small] = drawn(vec![element.clone()], 0, OUTPUT);
        let small = ink(&small, white);
        assert!((12..18).contains(&(small[3] - small[1])), "{small:?}");
        // One that does not fit is drawn as large as does.
        element.format.size = Some(Size::Fixed(288));
        let [_, large] = drawn(vec![element.clone()], 0, OUTPUT);
        assert_eq!(ink(&large, white), [left, top, right, bottom]);
        element.format.size = None;
        element.flip = (true, true);
        let [_, flipped] = drawn(vec![element.clone()], 0, OUTPUT);
        assert_eq!(flipped, front);
        element.rotate = 90;
        let [_, turned] = drawn(vec![element.clone()], 0, OUTPUT);
        let [l, t, r, b] = ink(&turned, white);
        assert!(b - t > 250 && r - l < 80, "{l} {t} {r} {b}");
        // Letters the font lacks have a stand-in, and none leave no ink.
        element.words = "\u{1f600}".into();
        assert_ne!(
            ink(&drawn(vec![element.clone()], 0, OUTPUT)[1], white)[2],
            0
        );
        element.words = " \n".into();
        assert_eq!(ink(&drawn(vec![element], 0, OUTPUT)[1], white)[2], 0);
    }

    #[test]
    fn little_room_makes_the_pictures_coarser_and_nothing_else() {
        let whole = [0, 0, CANVAS.0 as i32, CANVAS.1 as i32];
        let elements = Elements {
            kind: Default::default(),
            list: vec![boxed(Shape::Rectangle, whole), boxed(Shape::Ellipse, whole)],
            behind: 1,
            alone: false,
        };
        let faces = Resolved::bundled(&SlideFormat::default());
        let output = Extent {
            width: 3840,
            height: 2160,
        };
        let room = 40 * 1024 * 1024;
        let go = AtomicBool::new(false);
        let none = Pictures::default();
        let still = Play::Still;
        let drawn = sheets(&elements, &faces, &none, &still, output, room, &go);
        let sheets = drawn.sheets.map(Option::unwrap);
        assert!(sheets.iter().map(|s| s.rgba.len()).sum::<usize>() <= room);
        for sheet in &sheets {
            assert_eq!(sheet.place, [0, 0, 3840, 2160]);
            assert_eq!(sheet.extent.width, 1920);
        }
        // So does an element that is large with what is beside the output.
        let mut huge = boxed(Shape::Rectangle, [-1000, -900, 4000, 3000]);
        huge.border = Some(Border {
            color: RED,
            size: 100,
            opacity: 100,
        });
        huge.shadow = Some(Shadow {
            enabled: true,
            color: RED,
            angle: 0,
            offset: 100,
            blur: 50,
            opacity: 100,
        });
        let [_, front] = self::drawn(vec![huge], 0, output);
        assert_eq!(front.unwrap().extent.width, 1920);
        // Far outside there is nothing to draw.
        let away = Elements {
            kind: Default::default(),
            list: vec![boxed(Shape::Star5, [3000, 0, 100, 100])],
            behind: 0,
            alone: false,
        };
        assert_eq!(
            super::sheets(&away, &faces, &none, &still, output, room, &go).sheets,
            [None, None]
        );
    }

    #[test]
    fn wide_boxes_have_their_words_in_the_middle_on_large_outputs_too() {
        let mut element = boxed(Shape::Rectangle, [-540, 400, 3000, 200]);
        element.words = "HH\r\nHH".into();
        let large = Extent {
            width: 3840,
            height: 2160,
        };
        for (output, slack) in [(OUTPUT, 2), (large, 5)] {
            let [_, front] = drawn(vec![element.clone()], 0, output);
            let [left, _, right, _] = ink(&front, [255; 3]);
            assert!(right > left && (left + right).abs_diff(output.width) <= slack * 2);
            assert_eq!(front.unwrap().extent.width, output.width);
        }
        // Line ends of Windows are no letters, and a tab is a space.
        let windows = drawn(vec![element.clone()], 0, OUTPUT);
        element.words = "HH\nHH".into();
        assert_eq!(drawn(vec![element.clone()], 0, OUTPUT), windows);
        element.words = "H\tH".into();
        let tab = drawn(vec![element.clone()], 0, OUTPUT);
        element.words = "H H".into();
        assert_eq!(drawn(vec![element], 0, OUTPUT), tab);
    }

    #[test]
    fn what_is_beside_the_slide_still_has_a_shadow_and_a_mirror_image_on_it() {
        let shadow = |blur| Shadow {
            enabled: true,
            color: [0, 0, 255],
            angle: 315,
            offset: 60,
            blur,
            opacity: 100,
        };
        // Over both sides of the slide: the shadow is as deep at its edge.
        let mut bar = boxed(Shape::Rectangle, [-300, 300, 2520, 200]);
        bar.shadow = Some(shadow(30));
        let [_, front] = drawn(vec![bar], 0, OUTPUT);
        assert_eq!(at(&front, 0, 350), at(&front, 640, 350));
        assert!(at(&front, 0, 350)[3] > 100);
        // Wholly beside it, with only its shadow on it.
        let mut away = boxed(Shape::Rectangle, [-240, 300, 210, 210]);
        assert_eq!(drawn(vec![away.clone()], 0, OUTPUT), [None, None]);
        away.shadow = Some(shadow(0));
        let [_, front] = drawn(vec![away], 0, OUTPUT);
        assert_eq!(at(&front, 4, 300), solid([0, 0, 255]));
        // The lower end of the mirror image is the upper end of the element.
        let mut tall = boxed(Shape::Rectangle, [600, -450, 300, 900]);
        tall.reflection = Some(Reflection {
            size: 100,
            distance: 0,
            blur: 0,
            opacity: 100,
        });
        let [_, front] = drawn(vec![tall], 0, OUTPUT);
        assert!(at(&front, 500, 700)[3] > 0);
    }

    #[test]
    fn a_blurred_mirror_image_mixes_light_and_not_bytes() {
        let area = Area {
            left: 0,
            top: 0,
            right: 40,
            bottom: 40,
        };
        let mut picture = Picture::new(area);
        for (at, pixel) in picture.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *pixel = if at % 40 < 20 {
                [255, 0, 0, 255]
            } else {
                [0, 255, 0, 255]
            };
        }
        picture.blur(4);
        let [red, green, blue, alpha] = picture.rgba.as_chunks::<4>().0[20 * 40 + 20];
        // Half of the light of each is 188, not 128.
        assert!(
            (175..200).contains(&red) && (175..200).contains(&green),
            "{red} {green}"
        );
        assert_eq!((blue, alpha), (0, 255));
        assert_eq!(
            picture.rgba.as_chunks::<4>().0[20 * 40 + 11],
            [255, 0, 0, 255]
        );
    }

    #[test]
    fn words_have_their_own_color_outline_and_shadow() {
        let mut element = boxed(Shape::Rectangle, [300, 300, 900, 300]);
        element.fill = None;
        element.words = "HHHH".into();
        element.format = SlideFormat {
            color: Some([250, 200, 0]),
            outline: Some(crate::format::Outline {
                enabled: true,
                color: [0, 200, 0],
                size: 12,
                opacity: 100,
                edge: Default::default(),
            }),
            shadow: Some(Shadow {
                enabled: true,
                color: [0, 0, 255],
                angle: 0,
                offset: 60,
                blur: 0,
                opacity: 100,
            }),
            ..SlideFormat::default()
        };
        let [_, front] = drawn(vec![element], 0, OUTPUT);
        let [words, outline, shadow] =
            [[250, 200, 0], [0, 200, 0], [0, 0, 255]].map(|color| ink(&front, color));
        assert!(words[0] < words[2], "no words of this color");
        assert!(outline[0] < words[0] && outline[2] > words[2] && outline[1] < words[1]);
        assert!(shadow[2] > outline[2] + 30 && shadow[1] >= outline[1]);
    }

    /// A profile with a picture of four colors, 40 by 20, its lower right corner
    /// clear, and what draws one element that shows it.
    fn colors() -> (
        tempfile::TempDir,
        impl Fn(&Element) -> (Option<Sheet>, Missing),
    ) {
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::images::images_dir(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        let picture = image::RgbaImage::from_fn(40, 20, |x, y| {
            image::Rgba(match (x < 20, y < 10) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 255, 0, 255],
                (true, false) => [0, 0, 255, 255],
                (false, false) => [0, 0, 0, 0],
            })
        });
        picture.save(folder.join("four.png")).unwrap();
        let pictures = Pictures::of(dir.path().into(), Vec::new());
        let draw = move |element: &Element| {
            let elements = Elements {
                kind: Default::default(),
                list: vec![element.clone()],
                behind: 0,
                alone: false,
            };
            assert!(elements.is_valid());
            let faces = Resolved::bundled(&SlideFormat::default());
            let go = AtomicBool::new(false);
            let still = Play::Still;
            let drawn = sheets(
                &elements,
                &faces,
                &pictures,
                &still,
                OUTPUT,
                usize::MAX,
                &go,
            );
            let [_, front] = drawn.sheets;
            (front, drawn.missing)
        };
        (dir, draw)
    }

    #[test]
    fn a_picture_fills_its_frame_turns_with_it_and_keeps_its_clear_parts() {
        use crate::background::Aspect;
        let (dir, draw) = colors();
        let image = crate::images::image_ref(dir.path(), "four.png").unwrap();
        // On the output 400 by 200, its corner at 200, 200.
        let frame = Frame {
            left: 300,
            top: 300,
            width: 600,
            height: 300,
        };
        let mut element = Element::picture(image, frame);
        let green = [0, 255, 0];
        let blue = [0, 0, 255];
        // The middles of its quarters, from the upper left by rows.
        let quarters = |element: &Element, (dx, dy): (u32, u32)| {
            let (front, missing) = draw(element);
            assert!(missing.is_empty());
            [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(x, y): (i32, i32)| {
                let x = 400 + x * dx as i32;
                at(&front, x as u32, (300 + y * dy as i32) as u32)
            })
        };
        let whole = [solid(RED), solid(green), solid(blue), [0; 4]];
        assert_eq!(quarters(&element, (100, 50)), whole);
        assert_eq!(quarters(&element, (195, 95)), whole, "to its edges");
        element.flip.0 = true;
        let [a, b, c, d] = whole;
        assert_eq!(quarters(&element, (100, 50)), [b, a, d, c]);
        element.flip = (false, true);
        assert_eq!(quarters(&element, (100, 50)), [c, d, a, b]);
        element.flip = (false, false);
        element.rotate = 90;
        assert_eq!(quarters(&element, (50, 100)), [c, a, d, b]);
        element.rotate = 0;

        // Whole in a square frame it leaves bars, through which one sees.
        element.frame.height = 600;
        element.frame.top = 150;
        assert_eq!(at(&draw(&element).0, 400, 120)[3], 0);
        element.fill.as_mut().unwrap().with.aspect = Aspect::Stretch;
        assert_eq!(at(&draw(&element).0, 250, 120), solid(RED));
        element.fill.as_mut().unwrap().with.aspect = Aspect::Zoom;
        assert_eq!(quarters(&element, (195, 195)), whole);
        element.fill.as_mut().unwrap().opacity = 50;
        assert_eq!(at(&draw(&element).0, 250, 120), [255, 0, 0, 128]);
        element.fill.as_mut().unwrap().opacity = 100;
        // Another shape cuts it off.
        element.shape = Shape::Ellipse;
        assert_eq!(quarters(&element, (195, 195)), [[0; 4]; 4]);
        assert_eq!(quarters(&element, (60, 60)), whole);
    }

    #[test]
    fn a_picture_casts_the_shadow_of_what_is_seen_of_it() {
        let (dir, draw) = colors();
        let image = crate::images::image_ref(dir.path(), "four.png").unwrap();
        let frame = Frame {
            left: 300,
            top: 300,
            width: 600,
            height: 300,
        };
        let mut element = Element::picture(image, frame);
        element.shadow = Some(Shadow {
            enabled: true,
            color: [9, 9, 9],
            // To the right.
            angle: 0,
            offset: 60,
            blur: 0,
            opacity: 100,
        });
        let (front, _) = draw(&element);
        assert_eq!(at(&front, 620, 250), solid([9, 9, 9]));
        assert_eq!(
            at(&front, 420, 350),
            solid([9, 9, 9]),
            "under the clear part"
        );
        assert_eq!(at(&front, 620, 350)[3], 0, "it has no shadow itself");
    }

    #[test]
    fn a_picture_that_is_gone_is_named_and_the_rest_is_drawn() {
        let (dir, draw) = colors();
        let image = crate::images::image_ref(dir.path(), "four.png").unwrap();
        std::fs::remove_file(crate::images::images_dir(dir.path()).join("four.png")).unwrap();
        let frame = Frame {
            left: 300,
            top: 300,
            width: 600,
            height: 300,
        };
        let mut element = Element::picture(image, frame);
        element.border = Some(Border {
            color: RED,
            size: 30,
            opacity: 100,
        });
        let (front, missing) = draw(&element);
        assert_eq!(missing, ["four.png"]);
        assert_eq!(at(&front, 200, 300), solid(RED));
        assert_eq!(at(&front, 400, 300)[3], 0);
    }

    fn source() -> Arc<VideoSource> {
        Arc::new(VideoSource {
            path: "/media/waves.mp4".into(),
            aspect: crate::background::Aspect::Maintain,
            repeat: false,
            clip: Default::default(),
        })
    }

    /// The same list with its video played, not played, and standing still in a
    /// profile that has no files.
    fn played(list: Vec<Element>, behind: usize, output: Extent, room: usize) -> [Drawn; 3] {
        let elements = Elements {
            kind: Default::default(),
            list,
            behind,
            alone: false,
        };
        assert!(elements.is_valid());
        let faces = Resolved::bundled(&SlideFormat::default());
        let (none, go) = (Pictures::default(), AtomicBool::new(false));
        [Play::Film(source()), Play::Gone, Play::Still]
            .map(|play| sheets(&elements, &faces, &none, &play, output, room, &go))
    }

    #[test]
    fn a_video_divides_its_side_and_one_that_is_gone_is_named() {
        let mut film = crate::element::tests::film("Waves.mp4");
        film.frame = Frame {
            left: 300,
            top: 300,
            width: 600,
            height: 300,
        };
        let below = boxed(Shape::Rectangle, [0, 0, 1920, 1080]);
        let above = boxed(Shape::Rectangle, [600, 300, 300, 300]);
        let other = boxed(Shape::Rectangle, [0, 0, 150, 150]);
        let list = vec![below, film.clone(), above, other];
        let [on, gone, still] = played(list, 3, OUTPUT, usize::MAX);
        assert!(on.missing.is_empty());
        let shown = on.film.unwrap();
        assert!(!shown.front);
        // A whole rectangle needs one value, however large it is.
        assert_eq!(shown.mask.place, [200, 200, 400, 200]);
        assert_eq!(&shown.mask.rgba[..], [255; 4]);
        assert_eq!((shown.extent.width, shown.extent.height), (400, 200));
        assert_eq!(shown.back(), [1., 0., -200., 0., 1., -200.]);
        assert_eq!(at(&shown.over, 500, 300), solid(RED));
        assert_eq!(at(&shown.over, 300, 300)[3], 0, "only what is over it");
        assert_eq!(at(&on.sheets[0], 300, 300), solid(RED));
        assert_eq!(at(&on.sheets[1], 50, 50), solid(RED), "of the other side");
        for drawn in [gone, still] {
            assert!(drawn.film.is_none());
            assert_eq!(drawn.missing, ["Waves.mp4"]);
            assert_eq!(at(&drawn.sheets[0], 300, 300), solid(RED));
        }
        // Alone it has no sheet, and beside the slide nothing is played.
        let [on, ..] = played(vec![film.clone()], 0, OUTPUT, usize::MAX);
        assert_eq!(on.sheets, [None, None]);
        assert!(
            on.film
                .is_some_and(|film| film.front && film.over.is_none())
        );
        film.frame.left = 1950;
        let [on, ..] = played(vec![film], 0, OUTPUT, usize::MAX);
        assert!(on.film.is_none());
    }

    #[test]
    fn a_cue_refuses_a_video_that_cannot_be_drawn() {
        use crate::scene::{ContentVersion, PreparedCue, RendererCapabilities};
        let [on, ..] = played(
            vec![crate::element::tests::film("Waves.mp4")],
            0,
            OUTPUT,
            usize::MAX,
        );
        let film = on.film.unwrap();
        let taken = |change: &dyn Fn(&mut Film)| {
            let caps = RendererCapabilities {
                max_texture_dimension: 8192,
            };
            let version = ContentVersion { id: 1, revision: 1 };
            let cue = PreparedCue::diagnostic_color(version, OUTPUT, [0, 0, 0, 255], caps);
            let mut film = film.clone();
            change(&mut film);
            cue.unwrap().with_sheets([None, None], Some(film)).is_ok()
        };
        assert!(taken(&|_| ()));
        let size = |width, height| Extent { width, height };
        for extent in [
            size(0, 90),
            size(160, 0),
            size(100_000, 1),
            size(16_000, 16_000),
        ] {
            assert!(!taken(&|film| film.extent = extent), "{extent:?}");
        }
        assert!(!taken(&|film| film.mask.rgba = Arc::from([255; 3])));
        assert!(!taken(&|film| {
            let mut over = film.mask.clone();
            over.extent = size(0, 0);
            film.over = Some(over);
        }));
        assert!(!taken(&|film| {
            film.source = Arc::new(VideoSource {
                path: "waves.mp4".into(),
                ..(*film.source).clone()
            });
        }));
        assert!(!taken(&|film| {
            let [a, b, _, d, e, f] = film.back();
            let (source, mask) = (film.source.clone(), film.mask.clone());
            let back = [a, b, f32::NAN, d, e, f];
            *film = Film::new(source, film.front, film.extent, back, mask, None);
        }));
    }

    #[test]
    fn a_video_and_its_still_have_the_same_shadow_beside_clear_bars() {
        let name = "a_video_and_its_still_have_the_same_shadow_beside_clear_bars";
        let Some(tools) = crate::videos::tests::tools(name) else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let folder = crate::videos::videos_dir(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        crate::videos::tests::clip(&tools, &folder.join("Waves.mp4"), "320x90", "1");
        let video = crate::videos::video_ref(dir.path(), "Waves.mp4").unwrap();
        let frame = Frame {
            left: 300,
            top: 300,
            width: 600,
            height: 600,
        };
        let mut film = Element::film(video, frame);
        film.shadow = Some(Shadow {
            enabled: true,
            color: [0, 0, 255],
            angle: 315,
            offset: 90,
            blur: 0,
            opacity: 100,
        });
        let elements = Elements {
            kind: Default::default(),
            list: vec![film],
            behind: 0,
            alone: false,
        };
        let faces = Resolved::bundled(&SlideFormat::default());
        let pictures = Pictures::of(dir.path().into(), Vec::new());
        let go = AtomicBool::new(false);
        let drawn = [Play::Still, Play::Film(source())].map(|play| {
            let drawn = sheets(&elements, &faces, &pictures, &play, OUTPUT, usize::MAX, &go);
            assert!(drawn.missing.is_empty());
            // Right of the box beside a bar, and on the lower bar itself.
            let side = &drawn.sheets[1];
            [(610, 300), (500, 580)].map(|(x, y)| at(side, x, y))
        });
        assert_eq!(drawn, [[solid([0, 0, 255]); 2]; 2]);
    }

    #[test]
    fn a_video_is_decoded_at_full_size_where_the_rest_is_drawn_coarser() {
        let mut film = crate::element::tests::film("Waves.mp4");
        film.frame = Frame {
            left: 0,
            top: 0,
            width: 960,
            height: 540,
        };
        film.shape = Shape::Ellipse;
        let output = Extent {
            width: 3840,
            height: 2160,
        };
        let list = vec![boxed(Shape::Rectangle, [0, 0, 1920, 1080]), film];
        let [on, ..] = played(list, 0, output, 36 * 1024 * 1024);
        let shown = on.film.unwrap();
        assert_eq!((shown.extent.width, shown.extent.height), (1920, 1080));
        assert_eq!(on.sheets[1].as_ref().unwrap().extent.width, 1920);
        let [_, _, width, height] = shown.mask.place;
        assert_eq!(shown.mask.extent.width * 2, width);
        assert!(width >= 1920 && height >= 1080);
        let [sx, _, tx, _, sy, ty] = shown.back();
        assert!((sx - 1.).abs() < 1e-4 && (sy - 1.).abs() < 1e-4);
        assert!(tx.abs() < 1e-3 && ty.abs() < 1e-3);
    }

    #[test]
    fn a_cancelled_slide_is_not_drawn() {
        let slide = slides::Slide {
            elements: crate::element::tests::rich(),
            verse: None,
            label: String::new(),
            text: String::new(),
            format: SlideFormat::default(),
            background: None,
        };
        let faces = slide.faces(Resolved::bundled);
        let caps = crate::scene::RendererCapabilities {
            max_texture_dimension: 8192,
        };
        let version = crate::scene::ContentVersion { id: 1, revision: 1 };
        let with = |cancel| {
            let black = slides::color_background([0; 3]);
            let bare =
                slides::cue_with_footer(version, &slide, None, &faces, OUTPUT, caps, None, black);
            let none = Pictures::default();
            let still = Play::Still;
            slides::with_elements(bare.unwrap(), &slide, &faces, &none, &still, &cancel)
                .map(|(cue, _)| cue)
        };
        assert!(with(AtomicBool::new(false)).unwrap().sheets()[0].is_some());
        assert_eq!(
            with(AtomicBool::new(true)).err(),
            Some(crate::scene::PrepareError::Cancelled)
        );
    }
}
