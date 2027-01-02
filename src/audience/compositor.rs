//! Opt-in synchronous offscreen diagnostic, never a live-frame API.
use sela::{
    light::{linear, srgb},
    scene::{Extent, Film, MAX_SCENE_BYTES, Part, PreparedCue, Sheet, TextStyle},
    transition::{Direction, Kind, Transition},
};
use std::{error::Error, time::Duration};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const NUMBER: u8 = Part::Number as u8;
const REFERENCE: u8 = Part::Reference as u8;
const STRIP: u8 = sela::text::STRIP;

#[derive(Clone, Copy, Debug)]
pub enum Fit {
    Contain,
    Cover,
}

/// One blended text layer: a linear-light color and an opacity (0..1).
#[derive(Clone, Copy)]
pub struct Layer {
    pub rgb: [f32; 3],
    pub opacity: f32,
}

impl Layer {
    /// Linear-light white at full opacity.
    pub const WHITE: Layer = Layer {
        rgb: [1., 1., 1.],
        opacity: 1.,
    };
    /// An inactive layer: nothing blends over the background.
    pub const OFF: Layer = Layer {
        rgb: [0., 0., 0.],
        opacity: 0.,
    };
}

/// Shadow, outline and fill blend parameters, back to front, and the elements of
/// the slide behind and in front of all three. The mask's coverage channels carry
/// no color; colors live only here.
#[derive(Clone)]
pub struct Blend {
    pub shadow: Layer,
    pub outline: Layer,
    pub fill: Layer,
    /// Linear colors of the fill of verse numbers and of the reference.
    pub number: [f32; 3],
    pub reference: [f32; 3],
    /// The copyright strip, which has an opacity of its own.
    pub strip: Layer,
    pub sheets: [Option<Sheet>; 2],
    /// The video between them. The CPU twin has none: what it draws is still.
    pub film: Option<Film>,
}

impl Blend {
    /// White text with no outline or shadow: the pre-style look.
    pub fn plain() -> Self {
        Self {
            shadow: Layer::OFF,
            outline: Layer::OFF,
            fill: Layer::WHITE,
            number: Layer::WHITE.rgb,
            reference: Layer::WHITE.rgb,
            strip: Layer::WHITE,
            sheets: [None, None],
            film: None,
        }
    }

    /// Linear-light colors and opacities from a cue style. Absent effects
    /// blend nothing even if a stale mask channel had coverage.
    pub fn from_style(style: &TextStyle) -> Self {
        let effect = |color: [u8; 3], opacity: u8| Layer {
            rgb: color.map(linear),
            opacity: f32::from(opacity) / 100.,
        };
        Self {
            shadow: style
                .shadow
                .map_or(Layer::OFF, |s| effect(s.color, s.opacity)),
            outline: style
                .outline
                .map_or(Layer::OFF, |o| effect(o.color, o.opacity)),
            fill: effect(style.color, style.opacity),
            number: style.color.map(linear),
            reference: style.color.map(linear),
            strip: effect(style.color, style.opacity),
            sheets: [None, None],
            film: None,
        }
    }

    /// `from_style` of a cue's text, with the colors of its marked parts, and the
    /// cue's elements.
    #[allow(dead_code)] // Cues; offscreen examples share this module.
    pub fn of(cue: &PreparedCue) -> Self {
        let (sheets, film) = (cue.sheets().clone(), cue.film().cloned());
        let strip = cue
            .footer()
            .map(|strip| Self::from_style(&strip.style()).fill);
        let Some(text) = cue.text() else {
            return Self {
                strip: strip.unwrap_or(Layer::WHITE),
                sheets,
                film,
                ..Self::plain()
            };
        };
        let mut plain = Self::from_style(&text.style());
        if cue.weighs_outline() {
            // Its opacity is in the mask.
            plain.outline.opacity = 1.;
        }
        let marks = text.marks();
        let own = |color: Option<[u8; 3]>| color.map(|color| color.map(linear));
        Self {
            number: own(marks.number_look.color).unwrap_or(plain.number),
            reference: own(marks.reference_look.color).unwrap_or(plain.reference),
            strip: strip.unwrap_or(plain.strip),
            sheets,
            film,
            ..plain
        }
    }

    /// The fill for a pixel of this part (`text::Layers::parts`).
    fn fill_of(&self, part: u8) -> Layer {
        let rgb = match part {
            NUMBER => self.number,
            REFERENCE => self.reference,
            STRIP => return self.strip,
            _ => self.fill.rgb,
        };
        Layer { rgb, ..self.fill }
    }
}

/// The color of a sheet at a pixel of the output, in linear light and weighed by
/// its alpha, which comes last. The shader's `sheet` is its twin.
fn sheet_at(sheet: &Sheet, x: u32, y: u32) -> [f32; 4] {
    let [left, top, width, height] = sheet.place;
    let inside = |at: u32, from: u32, size: u32| at >= from && at - from < size;
    if !inside(x, left, width) || !inside(y, top, height) {
        return [0.; 4];
    }
    let Extent {
        width: w,
        height: h,
    } = sheet.extent;
    let at = |x: u32, y: u32| {
        let start = (y as usize * w as usize + x as usize) * 4;
        let [r, g, b, a] = sheet.rgba[start..start + 4].try_into().expect("four bytes");
        let alpha = f32::from(a) / 255.;
        [
            linear(r) * alpha,
            linear(g) * alpha,
            linear(b) * alpha,
            alpha,
        ]
    };
    if (w, h) == (width, height) {
        return at(x - left, y - top);
    }
    let along = |at: u32, from: u32, size: u32, texels: u32| {
        let place = ((at - from) as f32 + 0.5) / size as f32 * texels as f32 - 0.5;
        let place = place.clamp(0., (texels - 1) as f32);
        let first = place as u32;
        (first, (first + 1).min(texels - 1), place.fract())
    };
    let (x0, x1, fx) = along(x, left, width, w);
    let (y0, y1, fy) = along(y, top, height, h);
    let mix = |a: [f32; 4], b: [f32; 4], t: f32| -> [f32; 4] {
        std::array::from_fn(|n| a[n] * (1. - t) + b[n] * t)
    };
    mix(
        mix(at(x0, y0), at(x1, y0), fx),
        mix(at(x0, y1), at(x1, y1), fx),
        fy,
    )
}

/// `below`, premultiplied, under `top`.
fn cover(below: [f32; 4], top: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|n| below[n] * (1. - top[3]) + top[n])
}

/// CPU twin of the shader's blend, for editor previews and thumbnails: the
/// same mask channels, colors, opacities, elements, order and linear-light
/// compositing, over one background color. `width` is the picture's. Returns BGRA
/// bytes in the GPUI `RenderImage` order.
pub fn blend_pixels(background: [u8; 4], coverage: &[u8], blend: &Blend, width: u32) -> Vec<u8> {
    let [r, g, b, _] = background.map(linear);
    blend_with(coverage, blend, width, |_| [r, g, b, 1.])
}

/// `blend_pixels` over a background image already fitted to the output size,
/// as the shader samples it 1:1: straight alpha composites over black. `None`
/// when the image and coverage sizes differ.
pub fn blend_over(
    background: &[u8],
    coverage: &[u8],
    blend: &Blend,
    width: u32,
) -> Option<Vec<u8>> {
    if background.len() != coverage.len() {
        return None;
    }
    let pixels = background.as_chunks::<4>().0;
    Some(blend_with(coverage, blend, width, |index| {
        let [r, g, b, a] = pixels[index];
        let alpha = f32::from(a) / 255.;
        [linear(r) * alpha, linear(g) * alpha, linear(b) * alpha, 1.]
    }))
}

/// The text and the elements alone, over nothing: straight alpha, BGRA like
/// `blend_pixels`, for a caller that draws the background itself.
#[allow(dead_code)] // Used by the operator; offscreen examples share this module.
pub fn blend_clear(coverage: &[u8], blend: &Blend, width: u32) -> Vec<u8> {
    blend_with(coverage, blend, width, |_| [0.; 4])
}

/// `base` is linear and premultiplied.
fn blend_with(
    coverage: &[u8],
    blend: &Blend,
    width: u32,
    base: impl Fn(usize) -> [f32; 4],
) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(coverage.len());
    let [behind, front] = &blend.sheets;
    for (index, pixel) in coverage.as_chunks::<4>().0.iter().enumerate() {
        let mut color = base(index);
        let (x, y) = (index as u32 % width, index as u32 / width);
        if let Some(sheet) = behind {
            color = cover(color, sheet_at(sheet, x, y));
        }
        for (mask, layer) in [
            (pixel[2], &blend.shadow),
            (pixel[1], &blend.outline),
            (pixel[0], &blend.fill_of(pixel[3])),
        ] {
            let alpha = f32::from(mask) / 255. * layer.opacity;
            let [r, g, b] = layer.rgb.map(|channel| channel * alpha);
            color = cover(color, [r, g, b, alpha]);
        }
        if let Some(sheet) = front {
            color = cover(color, sheet_at(sheet, x, y));
        }
        let [r, g, b, total] = color;
        let [r, g, b] = [r, g, b].map(|channel| srgb(channel / total.max(f32::EPSILON)));
        pixels.extend([b, g, r, (total * 255.).round() as u8]);
    }
    pixels
}

pub struct Image<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

/// Coverage of one overlay text, or a solid pixel, ready to draw.
#[allow(dead_code)] // The audience's alerts; offscreen examples share this module.
pub struct Tile {
    bindings: wgpu::BindGroup,
}

/// One overlay rectangle: `tile`'s coverage in `color`, blended over what is
/// below it. `rect` is x, y, width, height in surface pixels.
#[allow(dead_code)] // The audience's alerts; offscreen examples share this module.
pub struct Quad<'a> {
    pub tile: &'a Tile,
    pub rect: [f32; 4],
    pub color: [u8; 3],
    /// 0 to 1.
    pub opacity: f32,
}

/// Most quads one frame draws; the rest are left out.
const MAX_QUADS: usize = 128;
/// Clip-space corners, then linear color and opacity.
const QUAD_BYTES: usize = 32;
/// Widest overlay texture; longer lines become several.
#[allow(dead_code)] // The audience's alerts; offscreen examples share this module.
const MAX_TILE: u32 = 4096;

pub struct Compositor {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    /// The texts of a composition without its background.
    text: wgpu::RenderPipeline,
    change: wgpu::RenderPipeline,
    overlay: wgpu::RenderPipeline,
    inset: wgpu::RenderPipeline,
    format: wgpu::TextureFormat,
    /// The quads of the frame being drawn; only the event loop writes it.
    quads: wgpu::Buffer,
    smooth: wgpu::Sampler,
    info: wgpu::AdapterInfo,
}

/// Renderer-owned bindings uploaded on the preparation worker, not read back.
/// `background_only` shares the textures with text coverage off. A clone is
/// the same picture.
#[allow(dead_code)] // Used by native_cues; offscreen examples share this module.
#[derive(Clone, PartialEq)]
pub struct ReadyComposition {
    bindings: wgpu::BindGroup,
    background_only: wgpu::BindGroup,
}

/// What one presented frame shows: the full scene (no mask), its background
/// without text (Clear, or the logo), or plain black.
#[allow(dead_code)] // Used by native_cues; offscreen examples share this module.
#[derive(Clone, Copy)]
pub enum Draw<'a> {
    Scene(&'a ReadyComposition),
    Background(&'a ReadyComposition),
    Black,
}

/// A change on its way from one picture to another.
#[allow(dead_code)] // Used by the audience; offscreen examples share this module.
#[derive(Clone, Copy)]
pub struct Change<'a> {
    /// `None` is what [`Compositor::keep`] kept.
    pub from: Option<Draw<'a>>,
    pub transition: Transition,
    pub progress: f32,
    /// Both have the background of the new one, which stands still: only the
    /// texts change.
    pub lock: bool,
}

/// The pictures of a change, each drawn into a texture of its own before both
/// are mixed. Made once for an output size and used again.
#[allow(dead_code)] // Used by the audience; offscreen examples share this module.
pub struct Canvas {
    pub extent: Extent,
    /// The old picture, the new one, and the other old one: a change that is
    /// interrupted is kept there while the first two are read.
    layers: [wgpu::TextureView; 3],
    /// Reads the old picture from layer 0, and from layer 2.
    bindings: [wgpu::BindGroup; 2],
    change: wgpu::Buffer,
    /// Which of `bindings` holds the old picture.
    from: usize,
}

#[allow(dead_code)] // Used by the audience; offscreen examples share this module.
impl Canvas {
    fn old(&self) -> &wgpu::TextureView {
        &self.layers[self.from * 2]
    }
}

/// The picture of an output with margins (M1-16a): drawn in a texture of its own
/// size, then put in its place.
#[allow(dead_code)] // Used by the audience; offscreen examples share this module.
pub struct Inset {
    pub extent: Extent,
    pub view: wgpu::TextureView,
    bindings: wgpu::BindGroup,
}

fn byte_len(size: Extent, cap: u32) -> Result<usize> {
    if size.width == 0
        || size.height == 0
        || size.width > cap.min(8192)
        || size.height > cap.min(8192)
    {
        return Err("nonzero dimensions within device and 8192-edge limits required".into());
    }
    let bytes = u64::from(size.width) * u64::from(size.height) * 4;
    if bytes > MAX_SCENE_BYTES as u64 {
        return Err("RGBA payload exceeds 64MiB scene budget".into());
    }
    Ok(bytes as usize)
}

fn validate(size: Extent, image: &Image<'_>, coverage: &[u8], cap: u32) -> Result<usize> {
    let bytes = byte_len(size, cap)?;
    let image_bytes = byte_len(
        Extent {
            width: image.width,
            height: image.height,
        },
        cap,
    )?;
    // Coverage is RGBA: r=fill, g=outline, b=shadow, a=part of the text.
    if image.rgba.len() != image_bytes || coverage.len() != bytes {
        return Err("image RGBA or text coverage length mismatch".into());
    }
    Ok(bytes)
}

// Physical pixels, top-left origin. Rectangle can extend beyond output for cover.
fn rectangle(size: Extent, image: Extent, fit: Fit) -> [f32; 4] {
    let x = size.width as f32 / image.width as f32;
    let y = size.height as f32 / image.height as f32;
    let scale = match fit {
        Fit::Contain => x.min(y),
        Fit::Cover => x.max(y),
    };
    let w = image.width as f32 * scale;
    let h = image.height as f32 * scale;
    [
        (size.width as f32 - w) / 2.,
        (size.height as f32 - h) / 2.,
        w,
        h,
    ]
}

const SHADER: &str = r#"
@group(0) @binding(0) var background: texture_2d<f32>;
@group(0) @binding(1) var mask: texture_2d<f32>;
struct Placement {
    rect: vec4f, fill: vec4f, outline: vec4f, shadow: vec4f, number: vec4f, reference: vec4f,
    // Left, top, width and height of the elements; no width, none.
    behind: vec4f, front: vec4f,
    // The video among them: where it is seen, what is over it, and from the
    // output to its pixels (`Film::back`), with 1 behind the words, 2 in front.
    seen: vec4f, over: vec4f, back_x: vec4f, back_y: vec4f,
    strip: vec4f
}
@group(0) @binding(2) var<uniform> placement: Placement;
@group(0) @binding(3) var behind: texture_2d<f32>;
@group(0) @binding(4) var front: texture_2d<f32>;
@group(0) @binding(5) var film: texture_2d<f32>;
@group(0) @binding(6) var film_seen: texture_2d<f32>;
@group(0) @binding(7) var film_over: texture_2d<f32>;
fn weighed(source: texture_2d<f32>, at: vec2i) -> vec4f {
    let color = textureLoad(source, at, 0);
    return vec4f(color.rgb * color.a, color.a);
}
// The color between four texels, `at` counted from the middle of the first.
fn between(source: texture_2d<f32>, place: vec2f) -> vec4f {
    let last = vec2f(textureDimensions(source)) - 1;
    let at = clamp(place, vec2f(0), last);
    let first = vec2i(floor(at + 0.001));
    let next = min(first + 1, vec2i(last));
    let share = max(at - vec2f(first), vec2f(0));
    return mix(
        mix(weighed(source, first), weighed(source, vec2i(next.x, first.y)), share.x),
        mix(weighed(source, vec2i(first.x, next.y)), weighed(source, next), share.x),
        share.y);
}
// `sheet_at`: premultiplied, so what is empty has no color to give.
fn sheet(source: texture_2d<f32>, place: vec4f, p: vec2f) -> vec4f {
    let inside = p - place.xy;
    if any(inside < vec2f(0)) || any(inside >= place.zw) {
        return vec4f(0);
    }
    return between(source, inside / place.zw * vec2f(textureDimensions(source)) - 0.5);
}
fn cover(below: vec4f, top: vec4f) -> vec4f {
    return below * (1 - top.a) + top;
}
// The elements of one side, 1 or 2, over what is there.
fn elements(below: vec4f, source: texture_2d<f32>, place: vec4f, side: f32, p: vec2f) -> vec4f {
    var out = cover(below, sheet(source, place, p));
    if placement.back_x.w == side {
        let seen = sheet(film_seen, placement.seen, p).a;
        if seen > 0 {
            let at = vec2f(
                dot(placement.back_x.xyz, vec3f(p, 1)),
                dot(placement.back_y.xyz, vec3f(p, 1)));
            out = cover(out, between(film, at - 0.5) * seen);
        }
        out = cover(out, sheet(film_over, placement.over, p));
    }
    return out;
}
// The fill of a pixel by the part of the text it belongs to (`Blend::fill_of`).
fn fill_of(part: f32) -> vec4f {
    switch u32(round(part * 255)) {
        case 1u: { return placement.number; }
        case 2u: { return placement.reference; }
        case 3u: { return placement.strip; }
        default: { return placement.fill; }
    }
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    var p = array<vec2f, 3>(vec2f(-1,-1), vec2f(3,-1), vec2f(-1,3));
    return vec4f(p[i], 0, 1);
}
@fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let rect = placement.rect;
    let uv = (p.xy - rect.xy) / rect.zw;

    var rgb = vec3f(0);
    if all(uv >= vec2f(0)) && all(uv < vec2f(1)) {
        let dims = textureDimensions(background);
        let at = min(vec2u(uv * vec2f(dims)), dims - vec2u(1));
        let color = textureLoad(background, vec2i(at), 0);
        rgb = color.rgb * color.a;
    }
    rgb = elements(vec4f(rgb, 1), behind, placement.behind, 1, p.xy).rgb;
    // Coverage mask: r=fill, g=outline, b=shadow, a=part. Shadow blends under
    // outline under fill; each layer's own color and opacity apply here.
    let m = textureLoad(mask, vec2i(p.xy), 0);
    rgb = mix(rgb, placement.shadow.rgb, m.b * placement.shadow.a);
    rgb = mix(rgb, placement.outline.rgb, m.g * placement.outline.a);
    let fill = fill_of(m.a);
    rgb = mix(rgb, fill.rgb, m.r * fill.a);
    rgb = elements(vec4f(rgb, 1), front, placement.front, 2, p.xy).rgb;

    return vec4f(rgb, 1);
}
// The texts and elements alone, premultiplied, over nothing.
fn over(below: vec4f, layer: vec4f, covered: f32) -> vec4f {
    let a = covered * layer.a;
    return below * (1 - a) + vec4f(layer.rgb * a, a);
}
@fragment fn text(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let m = textureLoad(mask, vec2i(p.xy), 0);
    var out = elements(vec4f(0), behind, placement.behind, 1, p.xy);
    out = over(out, placement.shadow, m.b);
    out = over(out, placement.outline, m.g);
    out = over(out, fill_of(m.a), m.r);
    return elements(out, front, placement.front, 2, p.xy);
}
"#;

/// `Transition::shares` for every pixel, then both pictures by their share.
const CHANGE_SHADER: &str = r#"
struct Change { step: vec2f, size: vec2f, t: f32, arriving: f32, leaving: f32, kind: u32 }
@group(0) @binding(0) var old: texture_2d<f32>;
@group(0) @binding(1) var fresh: texture_2d<f32>;
@group(0) @binding(2) var between: sampler;
@group(0) @binding(3) var<uniform> change: Change;
const EDGE = 0.04;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    var p = array<vec2f, 3>(vec2f(-1,-1), vec2f(3,-1), vec2f(-1,3));
    return vec4f(p[i], 0, 1);
}
fn inside(at: vec2f) -> f32 {
    return select(0.0, 1.0, all(at >= vec2f(0)) && all(at < vec2f(1)));
}
fn edge(t: f32, along: f32) -> f32 {
    return clamp((t * (1 + EDGE) - along) / EDGE, 0.0, 1.0);
}
@fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f {
    let place = p.xy / change.size;
    let t = change.t;
    var old_at = place;
    var fresh_at = place;
    var old_share = 0.0;
    var fresh_share = 1.0;
    switch change.kind {
        case 1u: { // Blend
            old_share = 1 - t;
            fresh_share = t;
        }
        case 2u, 4u: { // Cover, Push
            fresh_at = place + change.step * (1 - t);
            fresh_share = inside(fresh_at) * change.arriving;
            if change.kind == 4u {
                old_at = place - change.step * t;
            }
            old_share = inside(old_at) * change.leaving * (1 - fresh_share);
        }
        case 5u: { // Reveal
            old_at = place - change.step * t;
            old_share = inside(old_at) * change.leaving;
            fresh_share = change.arriving * (1 - old_share);
        }
        case 6u: { // Wipe
            let reach = abs(change.step.x) + abs(change.step.y);
            fresh_share = edge(t, dot(place - 0.5, change.step) / reach + 0.5);
            old_share = 1 - fresh_share;
        }
        case 3u: { // Iris, opening
            let radius = length((place - 0.5) * change.size) / (0.5 * length(change.size));
            fresh_share = edge(t, radius);
            old_share = 1 - fresh_share;
        }
        case 7u: { // Iris, closing
            let radius = length((place - 0.5) * change.size) / (0.5 * length(change.size));
            old_share = edge(1 - t, radius);
            fresh_share = 1 - old_share;
        }
        default: {}
    }
    return textureSampleLevel(old, between, old_at, 0) * old_share
        + textureSampleLevel(fresh, between, fresh_at, 0) * fresh_share;
}
"#;
/// The kind of a closing Iris, behind the last of `Kind`.
const IRIS_CLOSING: u32 = 7;

/// A pass that starts from `clear`.
fn clear_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    clear: wgpu::Color,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

/// A pipeline layout of one group, seen by the fragment stage.
fn layout(device: &wgpu::Device, bindings: &[wgpu::BindingType]) -> wgpu::PipelineLayout {
    let entries: Vec<_> = (0..)
        .zip(bindings)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: *ty,
            count: None,
        })
        .collect();
    let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &entries,
    });
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&group)],
        immediate_size: 0,
    })
}

/// Every pixel of the picture on one of the viewport, which has its size.
const INSET_SHADER: &str = r#"
@group(0) @binding(0) var picture: texture_2d<f32>;
struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 0, 1), uv);
}
@fragment fn inset(in: Out) -> @location(0) vec4f {
    return textureLoad(picture, vec2i(in.uv * vec2f(textureDimensions(picture))), 0);
}
"#;

const OVERLAY_SHADER: &str = r#"
@group(0) @binding(0) var coverage: texture_2d<f32>;
@group(0) @binding(1) var smooth_edge: sampler;
struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
}
@vertex fn vs(
    @builtin(vertex_index) i: u32,
    @location(0) corners: vec4f,
    @location(1) color: vec4f,
) -> Out {
    let uv = vec2f(f32(i & 1u), f32(i >> 1u));
    var out: Out;
    out.position = vec4f(mix(corners.xy, corners.zw, uv), 0, 1);
    out.uv = uv;
    out.color = color;
    return out;
}
@fragment fn fs(in: Out) -> @location(0) vec4f {
    let covered = textureSample(coverage, smooth_edge, in.uv).r;
    return vec4f(in.color.rgb, in.color.a * covered);
}
"#;

impl Compositor {
    pub fn new(backends: wgpu::Backends) -> Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(),
            ..Default::default()
        }))?;
        let info = adapter.get_info();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
        Ok(Self::from_device(
            device,
            queue,
            info,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ))
    }

    /// One device for every test of a process. The Vulkan loader crashes when
    /// one test opens or closes its instance while another draws; the audience
    /// process opens a single one before anything is drawn.
    #[cfg(test)]
    pub fn shared() -> Result<std::sync::Arc<Self>> {
        static SHARED: std::sync::Mutex<Option<std::sync::Arc<Compositor>>> =
            std::sync::Mutex::new(None);
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        if shared.is_none() {
            *shared = Some(std::sync::Arc::new(Self::new(wgpu::Backends::all())?));
        }
        Ok(shared.clone().expect("just made"))
    }

    pub fn from_device(
        device: wgpu::Device,
        queue: wgpu::Queue,
        info: wgpu::AdapterInfo,
        format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("static composition"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let numbers = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        // One layout for both: a composition is drawn whole or as text alone.
        let elements = [picture; 5];
        let bindings = [&[picture, picture, numbers][..], &elements].concat();
        let layout = layout(&device, &bindings);
        let fullscreen = |shader: &wgpu::ShaderModule,
                          layout: &wgpu::PipelineLayout,
                          entry: &str,
                          blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = fullscreen(&shader, &layout, "fs", None);
        let text = fullscreen(&shader, &layout, "text", None);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("change"),
            source: wgpu::ShaderSource::Wgsl(CHANGE_SHADER.into()),
        });
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let change = fullscreen(
            &shader,
            &self::layout(&device, &[picture, picture, sampler, numbers]),
            "fs",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("inset"),
            source: wgpu::ShaderSource::Wgsl(INSET_SHADER.into()),
        });
        let inset = fullscreen(&shader, &self::layout(&device, &[picture]), "inset", None);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay"),
            source: wgpu::ShaderSource::Wgsl(OVERLAY_SHADER.into()),
        });
        let overlay = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: QUAD_BYTES as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let quads = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay quads"),
            size: (MAX_QUADS * QUAD_BYTES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            device,
            queue,
            pipeline,
            text,
            change,
            overlay,
            inset,
            format,
            quads,
            smooth,
            info,
        }
    }

    /// Uploads one-byte coverage as overlay tiles, each at most `MAX_TILE`
    /// wide, left to right. Worker only; `finish_tiles` bounds the staging.
    #[allow(dead_code)] // The audience's alerts; offscreen examples share this module.
    pub fn tiles(&self, width: u32, height: u32, coverage: &[u8]) -> Result<Vec<(u32, Tile)>> {
        if width == 0 || height == 0 || coverage.len() != width as usize * height as usize {
            return Err("overlay coverage does not match its size".into());
        }
        let most = MAX_TILE.min(self.device.limits().max_texture_dimension_2d);
        if height > most {
            return Err("overlay is too high".into());
        }
        let mut tiles = Vec::new();
        for left in (0..width).step_by(most as usize) {
            let slice = most.min(width - left);
            let texture = self.texture(
                Extent {
                    width: slice,
                    height,
                },
                wgpu::TextureFormat::R8Unorm,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            );
            self.queue.write_texture(
                texture.as_image_copy(),
                coverage,
                wgpu::TexelCopyBufferLayout {
                    offset: u64::from(left),
                    bytes_per_row: Some(width),
                    rows_per_image: Some(height),
                },
                texture.size(),
            );
            let view = texture.create_view(&Default::default());
            let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.overlay.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.smooth),
                    },
                ],
            });
            tiles.push((slice, Tile { bindings }));
        }
        Ok(tiles)
    }

    /// Flushes the staged tiles and waits for them, on the worker.
    #[allow(dead_code)] // The audience's alerts; offscreen examples share this module.
    pub fn finish_tiles(&self) -> Result<()> {
        let upload = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(upload),
            timeout: Some(Duration::from_secs(2)),
        })?;
        Ok(())
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.info
    }

    fn texture(
        &self,
        size: Extent,
        format: wgpu::TextureFormat,
        usage: wgpu::TextureUsages,
    ) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size.width,
                height: size.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    }

    fn upload(&self, texture: &wgpu::Texture, bytes: &[u8], stride: u32) {
        self.queue.write_texture(
            texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(texture.height()),
            },
            texture.size(),
        );
    }

    /// Validation/allocation/upload only; invoke on a bounded worker. No readback.
    /// `film` is what a playback writes the video of `blend` into.
    #[allow(dead_code)] // Native entry point, unused by offscreen examples.
    pub fn prepare_native(
        &self,
        size: Extent,
        background: Image<'_>,
        coverage: &[u8],
        blend: &Blend,
        film: Option<&wgpu::Texture>,
        fit: Fit,
    ) -> Result<ReadyComposition> {
        validate(
            size,
            &background,
            coverage,
            self.device.limits().max_texture_dimension_2d,
        )?;
        let image_size = Extent {
            width: background.width,
            height: background.height,
        };
        let image = self.texture(
            image_size,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let mask = self.texture(
            size,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        self.upload(&image, background.rgba, background.width * 4);
        self.upload(&mask, coverage, size.width * 4);
        let image_view = image.create_view(&Default::default());
        let mask_view = mask.create_view(&Default::default());
        let rect = rectangle(size, image_size, fit);

        let sheets = self.upload_sheets(blend, film)?;
        let bindings = self.bind(&image_view, &mask_view, rect, blend, &sheets, 1.0);

        // write_texture stages until submit. Flush and bound this worker's
        // in-flight upload staging before exposing readiness; NEVER in redraw.
        let upload = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(upload),
            timeout: Some(Duration::from_secs(2)),
        })?;
        let background_only = self.bind(&image_view, &mask_view, rect, blend, &sheets, 0.0);
        Ok(ReadyComposition {
            bindings,
            background_only,
        })
    }

    /// A background texture a video playback writes its frames into.
    #[allow(dead_code)] // Native entry point, unused by offscreen examples.
    pub fn video_texture(&self, size: Extent) -> wgpu::Texture {
        self.texture(
            size,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            // COPY_SRC: diagnostics read the presented frame back.
            wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
        )
    }

    /// Writes one tightly packed RGBA frame into `texture` and flushes the
    /// staging copy with an empty submit, so staged frames never pile up
    /// while no redraw submits. Worker threads only (a video playback);
    /// never the redraw.
    #[allow(dead_code)] // Native entry point, unused by offscreen examples.
    pub fn upload_frame(&self, texture: &wgpu::Texture, rgba: &[u8]) -> Result<()> {
        let expected = texture.width() as usize * texture.height() as usize * 4;
        if rgba.len() != expected {
            return Err("video frame length does not match its texture".into());
        }
        self.upload(texture, rgba, texture.width() * 4);
        self.queue.submit([]);
        // Frees finished staging without waiting.
        let _ = self.device.poll(wgpu::PollType::Poll);
        Ok(())
    }

    /// `prepare_native` for a video background: the text coverage is
    /// uploaded here and the background samples `video`, a texture of
    /// exactly `size` that a playback keeps writing. Worker only.
    #[allow(dead_code)] // Native entry point, unused by offscreen examples.
    pub fn prepare_native_video(
        &self,
        size: Extent,
        video: &wgpu::Texture,
        coverage: &[u8],
        blend: &Blend,
        film: Option<&wgpu::Texture>,
    ) -> Result<ReadyComposition> {
        let bytes = byte_len(size, self.device.limits().max_texture_dimension_2d)?;
        if coverage.len() != bytes || video.width() != size.width || video.height() != size.height {
            return Err("video texture or text coverage does not match the cue".into());
        }
        let mask = self.texture(
            size,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        self.upload(&mask, coverage, size.width * 4);
        let image_view = video.create_view(&Default::default());
        let mask_view = mask.create_view(&Default::default());
        let rect = rectangle(size, size, Fit::Contain);
        let sheets = self.upload_sheets(blend, film)?;
        let bindings = self.bind(&image_view, &mask_view, rect, blend, &sheets, 1.0);
        let upload = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(upload),
            timeout: Some(Duration::from_secs(2)),
        })?;
        let background_only = self.bind(&image_view, &mask_view, rect, blend, &sheets, 0.0);
        Ok(ReadyComposition {
            bindings,
            background_only,
        })
    }

    /// The elements on the GPU: behind the words, in front of them, the video,
    /// where it is seen and what is over it. An empty pixel for what is not there.
    fn upload_sheets(
        &self,
        blend: &Blend,
        film: Option<&wgpu::Texture>,
    ) -> Result<[wgpu::TextureView; 5]> {
        let extent = |texture: &wgpu::Texture| Extent {
            width: texture.width(),
            height: texture.height(),
        };
        if blend.film.as_ref().map(|film| film.extent) != film.map(extent) {
            return Err("video texture does not match the cue".into());
        }
        let upload = |sheet: Option<&Sheet>| {
            let one = Extent {
                width: 1,
                height: 1,
            };
            let (extent, rgba) = match sheet {
                Some(sheet) => (sheet.extent, &sheet.rgba[..]),
                None => (one, &[0; 4][..]),
            };
            let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
            let texture = self.texture(extent, wgpu::TextureFormat::Rgba8UnormSrgb, usage);
            self.upload(&texture, rgba, extent.width * 4);
            texture.create_view(&Default::default())
        };
        let own = blend.film.as_ref();
        Ok([
            upload(blend.sheets[0].as_ref()),
            upload(blend.sheets[1].as_ref()),
            match film {
                Some(texture) => texture.create_view(&Default::default()),
                None => upload(None),
            },
            upload(own.map(|film| &film.mask)),
            upload(own.and_then(|film| film.over.as_ref())),
        ])
    }

    fn bind(
        &self,
        image: &wgpu::TextureView,
        mask: &wgpu::TextureView,
        rect: [f32; 4],
        blend: &Blend,
        sheets: &[wgpu::TextureView; 5],
        master: f32,
    ) -> wgpu::BindGroup {
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 208,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: true,
        });
        {
            let mut data = uniform.get_mapped_range_mut(..);
            let mut write = |index: usize, value: f32| {
                data.slice(index * 4..index * 4 + 4)
                    .copy_from_slice(&value.to_ne_bytes());
            };
            for (index, value) in rect.into_iter().enumerate() {
                write(index, value);
            }
            // rect (vec4), then fill, outline, shadow and the fill of the
            // numbers and of the reference (rgb + opacity); that of the strip
            // is last.
            let parts = [NUMBER, REFERENCE, STRIP].map(|part| blend.fill_of(part));
            for (layer, base) in [blend.fill, blend.outline, blend.shadow]
                .into_iter()
                .chain(parts)
                .zip([4, 8, 12, 16, 20, 48])
            {
                for (offset, value) in layer
                    .rgb
                    .into_iter()
                    .chain([layer.opacity * master])
                    .enumerate()
                {
                    write(base + offset, value);
                }
            }
            let film = blend.film.as_ref().filter(|_| master > 0.);
            let sheets = blend.sheets.each_ref().map(Option::as_ref);
            let sheets = sheets.map(|sheet| sheet.filter(|_| master > 0.));
            let others = [
                film.map(|film| &film.mask),
                film.and_then(|film| film.over.as_ref()),
            ];
            for (sheet, base) in sheets.into_iter().chain(others).zip([24, 28, 32, 36]) {
                let place = sheet.map(|sheet| sheet.place);
                for (offset, value) in place.unwrap_or_default().into_iter().enumerate() {
                    write(base + offset, value as f32);
                }
            }
            let [a, b, c, d, e, f] = film.map_or([0.; 6], Film::back);
            let side = film.map_or(0., |film| if film.front { 2. } else { 1. });
            for (offset, value) in [a, b, c, side, d, e, f, 0.].into_iter().enumerate() {
                write(40 + offset, value);
            }
        }
        uniform.unmap();
        let resources = [
            wgpu::BindingResource::TextureView(image),
            wgpu::BindingResource::TextureView(mask),
            uniform.as_entire_binding(),
        ];
        let sheets = sheets.iter().map(wgpu::BindingResource::TextureView);
        let entries: Vec<_> = (0..)
            .zip(resources.into_iter().chain(sheets))
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        })
    }

    /// The texture for a picture of this size on an output with margins.
    #[allow(dead_code)] // The audience's; offscreen examples share this module.
    pub fn inset(&self, extent: Extent) -> Inset {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT;
        let view = self
            .texture(extent, self.format, usage)
            .create_view(&Default::default());
        let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.inset.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        Inset {
            extent,
            view,
            bindings,
        }
    }

    /// Puts the picture on the output with its left and top edge at `corner`, black
    /// around it. Nonblocking, like `submit_native`.
    #[allow(dead_code)] // The audience's; offscreen examples share this module.
    pub fn submit_inset(&self, output: &wgpu::TextureView, inset: &Inset, corner: [u32; 2]) {
        let [x, y] = corner;
        let Extent { width, height } = inset.extent;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = clear_pass(&mut encoder, output, wgpu::Color::BLACK);
            let [left, top, across, down] = [x, y, width, height].map(|n| n as f32);
            pass.set_viewport(left, top, across, down, 0., 1.);
            pass.set_scissor_rect(x, y, width, height);
            pass.set_pipeline(&self.inset);
            pass.set_bind_group(0, &inset.bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// The textures of a change on an output of this size.
    #[allow(dead_code)] // The audience's; offscreen examples share this module.
    pub fn canvas(&self, extent: Extent) -> Canvas {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT;
        let layers = [(); 3].map(|()| {
            self.texture(extent, self.format, usage)
                .create_view(&Default::default())
        });
        let change = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("change"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = [0, 2].map(|old: usize| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.change.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&layers[old]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&layers[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.smooth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: change.as_entire_binding(),
                    },
                ],
            })
        });
        Canvas {
            extent,
            layers,
            bindings,
            change,
            from: 0,
        }
    }

    /// Keeps the change as it was last drawn, as the old picture of another
    /// one. `background` is what stood still behind it (`Change::lock`) when
    /// it has to be part of the picture from now on.
    #[allow(dead_code)] // The audience's; offscreen examples share this module.
    pub fn keep(&self, canvas: &mut Canvas, background: Option<Draw<'_>>, lock: bool) {
        let clear = match lock && background.is_none() {
            true => wgpu::Color::TRANSPARENT,
            false => wgpu::Color::BLACK,
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let other = &canvas.layers[2 - canvas.from * 2];
            let mut pass = clear_pass(&mut encoder, other, clear);
            if let Some(background) = background {
                self.draw(&mut pass, background, &self.pipeline);
            }
            pass.set_pipeline(&self.change);
            pass.set_bind_group(0, &canvas.bindings[canvas.from], &[]);
            pass.draw(0..3, 0..1);
        }
        // Before the numbers of the next change are written.
        self.queue.submit([encoder.finish()]);
        canvas.from = 1 - canvas.from;
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        draw: Draw<'_>,
        pipeline: &wgpu::RenderPipeline,
    ) {
        let bindings = match draw {
            Draw::Scene(ready) => &ready.bindings,
            Draw::Background(ready) => &ready.background_only,
            Draw::Black => return,
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bindings, &[]);
        pass.draw(0..3, 0..1);
    }

    fn write_change(&self, canvas: &Canvas, change: &Change<'_>) {
        let Transition {
            kind,
            direction,
            fade_in,
            fade_out,
            ..
        } = change.transition;
        let t = change.progress;
        let [x, y] = direction.step();
        let numbers = [
            x,
            y,
            canvas.extent.width as f32,
            canvas.extent.height as f32,
            t,
            if fade_in { t } else { 1. },
            if fade_out { 1. - t } else { 1. },
        ];
        let kind = match (kind, direction) {
            (Kind::Iris, Direction::In) => IRIS_CLOSING,
            _ => kind as u32,
        };
        let mut bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_ne_bytes()).collect();
        bytes.extend(kind.to_ne_bytes());
        self.queue.write_buffer(&canvas.change, 0, &bytes);
    }

    /// Nonblocking encode/submit boundary. No texture upload, wait, map or
    /// readback; it only writes the overlay's quads, at most 4 KiB, and the
    /// numbers of a change.
    #[allow(dead_code)] // Native entry point, unused by offscreen examples.
    pub fn submit_native(
        &self,
        view: &wgpu::TextureView,
        surface: Extent,
        draw: Draw<'_>,
        change: Option<(&Canvas, Change<'_>)>,
        overlay: &[Quad<'_>],
    ) {
        let overlay = &overlay[..overlay.len().min(MAX_QUADS)];
        if !overlay.is_empty() {
            let mut bytes = Vec::with_capacity(overlay.len() * QUAD_BYTES);
            let (width, height) = (surface.width as f32, surface.height as f32);
            for quad in overlay {
                let [x, y, w, h] = quad.rect;
                let [r, g, b] = quad.color.map(linear);
                for value in [
                    x / width * 2. - 1.,
                    1. - y / height * 2.,
                    (x + w) / width * 2. - 1.,
                    1. - (y + h) / height * 2.,
                    r,
                    g,
                    b,
                    quad.opacity,
                ] {
                    bytes.extend_from_slice(&value.to_ne_bytes());
                }
            }
            self.queue.write_buffer(&self.quads, 0, &bytes);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if let Some((canvas, change)) = &change {
            self.write_change(canvas, change);
            let (clear, pipeline) = match change.lock {
                true => (wgpu::Color::TRANSPARENT, &self.text),
                false => (wgpu::Color::BLACK, &self.pipeline),
            };
            let old = change.from.map(|from| (canvas.old(), from));
            for (layer, picture) in old.into_iter().chain([(&canvas.layers[1], draw)]) {
                let mut pass = clear_pass(&mut encoder, layer, clear);
                self.draw(&mut pass, picture, pipeline);
            }
        }
        {
            let mut pass = clear_pass(&mut encoder, view, wgpu::Color::BLACK);
            match (&change, draw) {
                (Some((canvas, change)), draw) => {
                    if let (true, Draw::Scene(ready)) = (change.lock, draw) {
                        self.draw(&mut pass, Draw::Background(ready), &self.pipeline);
                    } else if change.lock {
                        self.draw(&mut pass, draw, &self.pipeline);
                    }
                    pass.set_pipeline(&self.change);
                    pass.set_bind_group(0, &canvas.bindings[canvas.from], &[]);
                    pass.draw(0..3, 0..1);
                }
                (None, draw) => self.draw(&mut pass, draw, &self.pipeline),
            }
            if !overlay.is_empty() {
                pass.set_pipeline(&self.overlay);
                pass.set_vertex_buffer(0, self.quads.slice(..));
                for (at, quad) in (0u32..).zip(overlay) {
                    pass.set_bind_group(0, &quad.tile.bindings, &[]);
                    pass.draw(0..4, at..at + 1);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Blocking copy of a video texture's RGBA, for diagnostics and tests on
    /// a worker only; never the redraw.
    #[allow(dead_code)] // Tests and diagnostics only.
    pub fn read_texture(&self, texture: &wgpu::Texture) -> Result<Vec<u8>> {
        let size = Extent {
            width: texture.width(),
            height: texture.height(),
        };
        let stride = (size.width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size.height),
                },
            },
            texture.size(),
        );
        let submission = self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        readback.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(10)),
        })?;
        rx.recv_timeout(Duration::from_secs(1))??;
        let mapped = readback.get_mapped_range(..);
        let mut rgba = Vec::with_capacity(size.width as usize * size.height as usize * 4);
        for row in mapped.chunks_exact(stride as usize) {
            rgba.extend_from_slice(&row[..size.width as usize * 4]);
        }
        drop(mapped);
        readback.unmap();
        Ok(rgba)
    }

    /// Blocking GPU completion/readback, for diagnostics on a worker only.
    /// One call owns its textures/buffer; no persistent unbounded cache/queue.
    pub fn render(
        &self,
        size: Extent,
        background: Image<'_>,
        coverage: &[u8],
        blend: &Blend,
        fit: Fit,
    ) -> Result<Vec<u8>> {
        let bytes = validate(
            size,
            &background,
            coverage,
            self.device.limits().max_texture_dimension_2d,
        )?;
        let stride = (size.width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let read_size = u64::from(stride) * u64::from(size.height);
        if read_size > self.device.limits().max_buffer_size {
            return Err("padded readback exceeds device buffer limit".into());
        }
        let image_size = Extent {
            width: background.width,
            height: background.height,
        };
        let image = self.texture(
            image_size,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let mask = self.texture(
            size,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let target = self.texture(
            size,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        self.upload(&image, background.rgba, background.width * 4);
        self.upload(&mask, coverage, size.width * 4);
        let image_view = image.create_view(&Default::default());
        let mask_view = mask.create_view(&Default::default());
        let rect = rectangle(size, image_size, fit);

        let target_view = target.create_view(&Default::default());
        let sheets = self.upload_sheets(blend, None)?;
        let bindings = self.bind(&image_view, &mask_view, rect, blend, &sheets, 1.0);

        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: read_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size.height),
                },
            },
            target.size(),
        );
        let submission = self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        readback.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = tx.send(result);
        });
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(10)),
        })?;
        rx.recv_timeout(Duration::from_secs(1))??;
        let mapped = readback.get_mapped_range(..);
        let mut rgba = Vec::with_capacity(bytes);
        for row in mapped.chunks_exact(stride as usize) {
            rgba.extend_from_slice(&row[..size.width as usize * 4]);
        }
        drop(mapped);
        readback.unmap();
        Ok(rgba)
    }

    /// Repeatable opt-in real GPU checks. Ordinary unit tests do not request an adapter.
    pub fn check_readback(&self) -> Result<()> {
        let size = Extent {
            width: 3,
            height: 2,
        };
        let source = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255, 0, 255, 255, 255,
            255, 0, 255, 255,
        ];
        let plain = Blend::plain();
        let rgba = self.render(
            size,
            Image {
                width: 3,
                height: 2,
                rgba: &source,
            },
            &[0; 24],
            &plain,
            Fit::Contain,
        )?;
        if rgba != source {
            return Err("asymmetric orientation/channel/row-padding check failed".into());
        }
        let midtone = [128, 64, 32, 255];
        let rgba = self.render(
            size,
            Image {
                width: 1,
                height: 1,
                rgba: &midtone,
            },
            // Fill coverage 0, 128 and 255 across the top row.
            &[
                0, 0, 0, 255, 128, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0,
                255,
            ],
            &plain,
            Fit::Cover,
        )?;
        for (pixel, expected) in [(0, midtone), (1, [205, 192, 189, 255])] {
            if rgba[pixel * 4..pixel * 4 + 4]
                .iter()
                .zip(expected)
                .any(|(a, b)| a.abs_diff(b) > 1)
            {
                return Err("sRGB decode/linear composite/encode check failed".into());
            }
        }
        let black = [0, 0, 0, 255];
        let rgba = self.render(
            size,
            Image {
                width: 1,
                height: 1,
                rgba: &black,
            },
            &[
                0, 0, 0, 255, 128, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0,
                255,
            ],
            &plain,
            Fit::Cover,
        )?;
        if rgba[..4] != black
            || rgba[8..12] != [255; 4]
            || !(187..=189).contains(&rgba[4])
            || rgba[4..7] != [rgba[4]; 3]
            || rgba[7] != 255
        {
            return Err("linear white coverage check failed".into());
        }
        // Colored layers blend in order, each with its own opacity: fill
        // blue over outline red over a half-opacity green shadow.
        let colored = Blend {
            fill: Layer {
                rgb: [0., 0., 1.],
                opacity: 1.,
            },
            outline: Layer {
                rgb: [1., 0., 0.],
                opacity: 1.,
            },
            shadow: Layer {
                rgb: [0., 1., 0.],
                opacity: 0.5,
            },
            number: [1., 1., 0.],
            reference: [0., 0.5, 0.5],
            strip: Layer {
                rgb: [0.5, 0., 0.5],
                opacity: 0.5,
            },
            sheets: [None, None],
            film: None,
        };
        let wide = Extent {
            width: 4,
            height: 1,
        };
        let coverage = [
            0, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let rgba = self.render(
            wide,
            Image {
                width: 1,
                height: 1,
                rgba: &black,
            },
            &coverage,
            &colored,
            Fit::Cover,
        )?;
        for (pixel, expected) in [
            (0, [0, 0, 0, 255]),
            (1, [255, 0, 0, 255]),
            (3, [0, 0, 255, 255]),
        ] {
            if rgba[pixel * 4..pixel * 4 + 4] != expected {
                return Err("colored layer blend order check failed".into());
            }
        }
        // Shadow at half opacity over black is half linear green.
        if rgba[8] != 0 || !(187..=189).contains(&rgba[9]) || rgba[10] != 0 || rgba[11] != 255 {
            return Err("colored layer opacity check failed".into());
        }
        // A slide background fitted to the output composites 1:1, and the
        // editor's CPU twin matches it: varied colors, straight alpha and
        // partial coverage of every layer.
        let fitted = [
            200, 30, 90, 255, 12, 180, 240, 128, 255, 255, 255, 255, 60, 60, 60, 255, 0, 120, 30,
            0, 250, 200, 10, 255,
        ];
        let coverage = [
            0, 0, 0, 255, 128, 0, 0, 1, 0, 200, 0, 2, 0, 0, 90, 255, 64, 64, 64, 2, 255, 0, 0, 3,
        ];
        let gpu = self.render(
            size,
            Image {
                width: 3,
                height: 2,
                rgba: &fitted,
            },
            &coverage,
            &colored,
            Fit::Contain,
        )?;
        let cpu = blend_over(&fitted, &coverage, &colored, wide.width).ok_or("blend_over sizes")?;
        // The CPU twin returns BGRA for GPUI images.
        for (gpu, cpu) in gpu.as_chunks::<4>().0.iter().zip(cpu.as_chunks::<4>().0) {
            let cpu = [cpu[2], cpu[1], cpu[0], cpu[3]];
            if gpu.iter().zip(cpu).any(|(a, b)| a.abs_diff(b) > 1) {
                return Err(format!("CPU blend over image {cpu:?} != GPU {gpu:?}").into());
            }
        }
        if gpu[20..] != [255, 255, 0, 255] {
            return Err("a verse number has not its own color".into());
        }
        let white = [255, 255, 255, 128];
        let rgba = self.render(
            size,
            Image {
                width: 1,
                height: 1,
                rgba: &white,
            },
            &[0; 24],
            &plain,
            Fit::Cover,
        )?;
        if rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| !(187..=189).contains(&p[0]) || p[..3] != [p[0]; 3] || p[3] != 255)
        {
            return Err("straight background alpha over black check failed".into());
        }
        let hidden = [255, 0, 255, 0];
        if self
            .render(
                size,
                Image {
                    width: 1,
                    height: 1,
                    rgba: &hidden,
                },
                &[0; 24],
                &plain,
                Fit::Cover,
            )?
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| *p != black)
        {
            return Err("transparent color leaked".into());
        }
        // Both image aspect axes: two center columns/rows are green, outer are red.
        let square = Extent {
            width: 4,
            height: 4,
        };
        for vertical in [false, true] {
            let (w, h) = if vertical { (2, 4) } else { (4, 2) };
            let mut pixels = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let axis = if vertical { y } else { x };
                    pixels.extend_from_slice(if axis == 0 || axis == 3 {
                        &[255, 0, 0, 255]
                    } else {
                        &[0, 255, 0, 255]
                    });
                }
            }
            for fit in [Fit::Contain, Fit::Cover] {
                let rgba = self.render(
                    square,
                    Image {
                        width: w,
                        height: h,
                        rgba: &pixels,
                    },
                    &[0; 64],
                    &plain,
                    fit,
                )?;
                for y in 0..4 {
                    for x in 0..4 {
                        let axis = if vertical { x } else { y };
                        let expected = match fit {
                            Fit::Cover => [0, 255, 0, 255],
                            Fit::Contain if axis == 0 || axis == 3 => black,
                            Fit::Contain => {
                                if (if vertical { y } else { x }) == 0
                                    || (if vertical { y } else { x }) == 3
                                {
                                    [255, 0, 0, 255]
                                } else {
                                    [0, 255, 0, 255]
                                }
                            }
                        };
                        let at = (y * 4 + x) * 4;
                        if rgba[at..at + 4] != expected {
                            return Err("contain/cover boundary check failed".into());
                        }
                    }
                }
            }
        }
        if self
            .render(
                size,
                Image {
                    width: 1,
                    height: 1,
                    rgba: &black,
                },
                &[],
                &plain,
                Fit::Cover,
            )
            .is_ok()
            || self
                .render(
                    size,
                    Image {
                        width: 0,
                        height: 1,
                        rgba: &[],
                    },
                    &[0; 24],
                    &plain,
                    Fit::Cover,
                )
                .is_ok()
            || self
                .render(
                    Extent {
                        width: 8193,
                        height: 1,
                    },
                    Image {
                        width: 1,
                        height: 1,
                        rgba: &black,
                    },
                    &[],
                    &plain,
                    Fit::Cover,
                )
                .is_ok()
        {
            return Err("render input rejection check failed".into());
        }
        // Failed validation must not poison the device for the next call.
        self.render(
            size,
            Image {
                width: 1,
                height: 1,
                rgba: &black,
            },
            &[0; 24],
            &plain,
            Fit::Cover,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_both_axes() {
        let wide = Extent {
            width: 8,
            height: 4,
        };
        let square = Extent {
            width: 4,
            height: 4,
        };
        assert_eq!(rectangle(square, wide, Fit::Contain), [0., 1., 4., 2.]);
        assert_eq!(rectangle(square, wide, Fit::Cover), [-2., 0., 8., 4.]);
        assert_eq!(rectangle(wide, square, Fit::Contain), [2., 0., 4., 4.]);
        assert_eq!(rectangle(wide, square, Fit::Cover), [0., -2., 8., 8.]);
    }
    #[test]
    fn rejection_without_gpu() {
        let one = Extent {
            width: 1,
            height: 1,
        };
        let good = Image {
            width: 1,
            height: 1,
            rgba: &[0; 4],
        };
        assert!(validate(one, &good, &[0; 4], 8192).is_ok());
        assert!(validate(one, &good, &[], 8192).is_err());
        assert!(
            validate(
                one,
                &Image {
                    rgba: &[0; 3],
                    ..good
                },
                &[0; 4],
                8192
            )
            .is_err()
        );
        for size in [
            Extent {
                width: 0,
                height: 1,
            },
            Extent {
                width: 8193,
                height: 1,
            },
            Extent {
                width: u32::MAX,
                height: u32::MAX,
            },
            Extent {
                width: 8192,
                height: 8192,
            },
        ] {
            assert!(byte_len(size, 8192).is_err());
        }
        assert!(
            byte_len(
                Extent {
                    width: 3,
                    height: 1
                },
                2
            )
            .is_err()
        );
        assert_eq!(
            byte_len(
                Extent {
                    width: 4096,
                    height: 4096
                },
                8192
            )
            .unwrap(),
            MAX_SCENE_BYTES
        );
    }

    #[test]
    fn blend_over_matches_a_uniform_color_and_composites_alpha_over_black() {
        let coverage = [0, 0, 0, 255, 128, 0, 0, 255, 255, 255, 255, 255];
        let plain = Blend::plain();
        let color = [128, 64, 32, 255];
        assert_eq!(
            blend_over(&color.repeat(3), &coverage, &plain, 3).unwrap(),
            blend_pixels(color, &coverage, &plain, 3)
        );
        let clear = [255, 255, 255, 0].repeat(3);
        let over = blend_over(&clear, &coverage, &plain, 3).unwrap();
        assert_eq!(over[..4], [0, 0, 0, 255]);
        let half = blend_over(&[255, 255, 255, 128], &[0; 4], &plain, 1).unwrap();
        assert!((187..=189).contains(&half[0]), "{half:?}");
        assert!(blend_over(&[0; 8], &coverage, &plain, 3).is_none());
    }

    #[test]
    fn style_blend_converts_to_linear_light_and_opacity() {
        use sela::scene::{OutlineStyle, ShadowStyle};
        let style = TextStyle {
            color: [255, 0, 0],
            outline: Some(OutlineStyle {
                color: [128, 128, 128],
                size: 7,
                opacity: 100,
                edge: Default::default(),
            }),
            shadow: Some(ShadowStyle {
                color: [10, 10, 10],
                angle: 315,
                offset: 18,
                blur: 9,
                opacity: 90,
            }),
            ..TextStyle::default()
        };
        let blend = Blend::from_style(&style);
        assert_eq!(blend.fill.rgb, [1., 0., 0.]);
        assert_eq!(blend.fill.opacity, 1.);
        // 128 is linear 0.2158, the same value the sRGB background decodes to.
        assert!((blend.outline.rgb[0] - 0.2158).abs() < 0.001);
        assert_eq!(blend.outline.opacity, 1.);
        assert!((blend.shadow.opacity - 0.9).abs() < 1e-6);
        let plain = Blend::plain();
        assert_eq!(plain.fill.rgb, [1., 1., 1.]);
        assert_eq!((plain.outline.opacity, plain.shadow.opacity), (0., 0.));
    }

    /// Blue letters with a red outline over green: what each opacity leaves.
    #[test]
    fn letters_and_outline_cover_each_other_by_their_opacity() {
        use sela::format::{LineEdge, LinePlace, Outline, SlideFormat};
        let seen = |place, letters: u8, line: u8| {
            let format = SlideFormat {
                color: Some([0, 0, 255]),
                opacity: Some(letters),
                outline: Some(Outline {
                    enabled: true,
                    color: [255, 0, 0],
                    size: 4,
                    opacity: line,
                    edge: LineEdge {
                        place,
                        ..LineEdge::OUTER
                    },
                }),
                size: Some(sela::format::Size::Fixed(130)),
                ..SlideFormat::default()
            };
            let slide = sela::slides::Slide {
                elements: Default::default(),
                verse: None,
                label: String::new(),
                text: "I".into(),
                format: format.clone(),
                background: None,
            };
            let extent = Extent {
                width: 640,
                height: 2160,
            };
            let cue = sela::slides::cue(
                sela::scene::ContentVersion { id: 1, revision: 1 },
                &slide,
                &sela::fonts::Resolved::bundled(&format),
                extent,
                sela::scene::RendererCapabilities {
                    max_texture_dimension: 4096,
                },
                None,
                sela::slides::color_background([0, 255, 0]),
            )
            .unwrap();
            let coverage = sela::text::layers(&cue).unwrap().coverage();
            let pixels = blend_pixels([0, 255, 0, 255], &coverage, &Blend::of(&cue), 640);
            // Along the middle of the letter, each color in linear light and once.
            let row = &pixels[1080 * 640 * 4..1081 * 640 * 4];
            let mut seen: Vec<[u8; 3]> = Vec::new();
            for pixel in row.as_chunks::<4>().0 {
                let share = |at: usize| (linear(pixel[at]) * 100.).round() as u8;
                seen.push([share(2), share(1), share(0)]);
            }
            // Red, green and blue in percent, without the blurred edges.
            let mut runs: Vec<([u8; 3], usize)> = Vec::new();
            for color in seen {
                match runs.last_mut() {
                    Some((last, count)) if *last == color => *count += 1,
                    _ => runs.push((color, 1)),
                }
            }
            runs.retain(|(_, count)| *count > 1);
            runs.into_iter().map(|(color, _)| color).collect::<Vec<_>>()
        };
        let green = [0, 100, 0];
        let (red, blue) = ([100, 0, 0], [0, 0, 100]);
        for place in LinePlace::ALL {
            let all = seen(place, 100, 100);
            assert_eq!(all, [green, red, blue, red, green], "{place:?}");
        }
        // Green is seen through the letters, and no red.
        let clear = [0, 60, 40];
        let outer = LinePlace::Outer;
        assert_eq!(seen(outer, 40, 100), [green, red, clear, red, green]);
        // An outline inside is over the letters, not over what is behind them.
        let half = [50, 0, 50];
        let inner = LinePlace::Inner;
        assert_eq!(seen(inner, 100, 50), [green, half, blue, half, green]);
        let both = seen(LinePlace::Center, 100, 50);
        assert_eq!(
            both,
            [green, [50, 50, 0], half, blue, half, [50, 50, 0], green]
        );
    }

    /// The copyright strip is as clear as its own font says, beside words that are
    /// not, and neither shows the outline behind it.
    #[test]
    fn a_strip_has_its_own_opacity() {
        use sela::format::{LineEdge, Outline, SlideFormat};
        let extent = Extent {
            width: 1920,
            height: 1080,
        };
        for (words, strip) in [(40, 100), (100, 40)] {
            let format = SlideFormat {
                color: Some([0, 0, 255]),
                opacity: Some(words),
                outline: Some(Outline {
                    enabled: true,
                    color: [255, 0, 0],
                    size: 3,
                    opacity: 100,
                    edge: LineEdge::OUTER,
                }),
                ..SlideFormat::default()
            };
            let slide = sela::slides::Slide {
                elements: Default::default(),
                verse: None,
                label: String::new(),
                text: "I".into(),
                format: format.clone(),
                background: None,
            };
            let footer = sela::slides::Footer {
                font: SlideFormat {
                    opacity: Some(strip),
                    size: Some(sela::format::Size::Fixed(72)),
                    ..SlideFormat::default()
                },
                ..sela::slides::Footer::plain("IIII\nIIII")
            };
            let cue = sela::slides::cue_with_footer(
                sela::scene::ContentVersion { id: 1, revision: 1 },
                &slide,
                Some(&footer),
                &sela::fonts::Resolved::bundled(&format),
                extent,
                sela::scene::RendererCapabilities {
                    max_texture_dimension: 4096,
                },
                None,
                sela::slides::color_background([0, 255, 0]),
            )
            .unwrap();
            let coverage = sela::text::layers(&cue).unwrap().coverage();
            let pixels = blend_pixels([0, 255, 0, 255], &coverage, &Blend::of(&cue), 1920);
            let count = |rows: std::ops::Range<usize>, opacity: u8| {
                let (green, blue) = (i32::from(100 - opacity), i32::from(opacity));
                let rows = &pixels[rows.start * 1920 * 4..rows.end * 1920 * 4];
                let near = |pixel: &&[u8; 4]| {
                    let share = |at: usize| (linear(pixel[at]) * 100.).round() as i32;
                    let wanted = [blue, green, 0];
                    (0..3).all(|at| (share(at) - wanted[at]).abs() <= 1)
                };
                rows.as_chunks::<4>().0.iter().filter(near).count()
            };
            assert!(count(300..800, words) > 500, "the words at {words}");
            assert!(count(850..1080, strip) > 500, "the strip at {strip}");
        }
    }

    /// A long alert is wider than one texture: its slices must meet without a
    /// gap or a doubled column, and each keep its own part of the text.
    #[test]
    fn a_line_wider_than_one_texture_is_drawn_without_a_seam() {
        let compositor = match Compositor::shared() {
            Ok(compositor) => compositor,
            Err(error) => {
                assert!(std::env::var_os("SELA_REQUIRE_GPU").is_none(), "{error}");
                eprintln!("no GPU adapter ({error})");
                return;
            }
        };
        // Lit but for the last column of the first slice and the third of the
        // second one.
        let (width, height) = (MAX_TILE + 6, 2);
        let mut row = vec![255; width as usize];
        row[MAX_TILE as usize - 1] = 0;
        row[MAX_TILE as usize + 2] = 0;
        let tiles = compositor.tiles(width, height, &row.repeat(2)).unwrap();
        compositor.finish_tiles().unwrap();
        let widths: Vec<u32> = tiles.iter().map(|(width, _)| *width).collect();
        assert_eq!(widths, [MAX_TILE, 6]);
        // The surface shows columns MAX_TILE - 4 to MAX_TILE + 3.
        let surface = Extent {
            width: 8,
            height: 2,
        };
        let mut x = 4. - MAX_TILE as f32;
        let mut quads = Vec::new();
        for (width, tile) in &tiles {
            quads.push(Quad {
                tile,
                rect: [x, 0., *width as f32, 2.],
                color: [255, 255, 255],
                opacity: 1.,
            });
            x += *width as f32;
        }
        let target = compositor.texture(
            surface,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let view = target.create_view(&Default::default());
        compositor.submit_native(&view, surface, Draw::Black, None, &quads);
        let pixels = compositor.read_texture(&target).unwrap();
        let first: Vec<u8> = pixels[..32].iter().step_by(4).copied().collect();
        assert_eq!(first, [255, 255, 255, 0, 255, 255, 0, 255]);
        assert_eq!(pixels[..32], pixels[32..], "both rows");
    }

    #[test]
    fn a_picture_with_margins_is_the_same_pixels_in_its_place_on_black() {
        let Some(compositor) = gpu() else {
            return;
        };
        let (_, ready) = scene(
            &compositor,
            |x, y| [x as u8 * 7 + 9, y as u8 * 13 + 9, 99],
            4..9,
        );
        let alone = drawn(&compositor, Draw::Scene(&ready), None);
        let (output, [left, top]) = (
            Extent {
                width: 40,
                height: 27,
            },
            [3, 7],
        );
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let target = compositor.texture(output, wgpu::TextureFormat::Rgba8UnormSrgb, usage);
        let inset = compositor.inset(SMALL);
        compositor.submit_native(&inset.view, SMALL, Draw::Scene(&ready), None, &[]);
        compositor.submit_inset(
            &target.create_view(&Default::default()),
            &inset,
            [left, top],
        );
        let pixels = compositor.read_texture(&target).unwrap();
        for y in 0..output.height {
            for x in 0..output.width {
                let inside = x.checked_sub(left).zip(y.checked_sub(top));
                let inside = inside.filter(|(x, y)| *x < SMALL.width && *y < SMALL.height);
                let wanted = inside.map_or([0, 0, 0, 255], |(x, y)| {
                    let at = ((y * SMALL.width + x) * 4) as usize;
                    alone[at..at + 4].try_into().unwrap()
                });
                let at = ((y * output.width + x) * 4) as usize;
                assert_eq!(pixels[at..at + 4], wanted, "{x}, {y}");
            }
        }
    }

    const SMALL: Extent = Extent {
        width: 32,
        height: 18,
    };

    fn gpu() -> Option<std::sync::Arc<Compositor>> {
        match Compositor::shared() {
            Ok(compositor) => Some(compositor),
            Err(error) => {
                assert!(std::env::var_os("SELA_REQUIRE_GPU").is_none(), "{error}");
                eprintln!("no GPU adapter ({error})");
                None
            }
        }
    }

    /// A picture in which every place has a color of its own, or one color,
    /// with white text on `rows`.
    fn scene(
        compositor: &Compositor,
        color: impl Fn(u32, u32) -> [u8; 3],
        rows: std::ops::Range<u32>,
    ) -> (Vec<u8>, ReadyComposition) {
        let places = (0..SMALL.height).flat_map(|y| (0..SMALL.width).map(move |x| (x, y)));
        let (mut rgba, mut coverage) = (Vec::new(), Vec::new());
        for (x, y) in places {
            let [r, g, b] = color(x, y);
            rgba.extend([r, g, b, 255]);
            let lit = if rows.contains(&y) { 255 } else { 0 };
            coverage.extend([lit, 0, 0, 255]);
        }
        let image = Image {
            width: SMALL.width,
            height: SMALL.height,
            rgba: &rgba,
        };
        let plain = Blend::plain();
        let ready = compositor
            .prepare_native(SMALL, image, &coverage, &plain, None, Fit::Contain)
            .unwrap();
        (rgba, ready)
    }

    fn drawn(
        compositor: &Compositor,
        draw: Draw<'_>,
        change: Option<(&Canvas, Change<'_>)>,
    ) -> Vec<u8> {
        drawn_on(compositor, SMALL, draw, change)
    }

    fn drawn_on(
        compositor: &Compositor,
        surface: Extent,
        draw: Draw<'_>,
        change: Option<(&Canvas, Change<'_>)>,
    ) -> Vec<u8> {
        let target = compositor.texture(
            surface,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let view = target.create_view(&Default::default());
        compositor.submit_native(&view, surface, draw, change, &[]);
        compositor.read_texture(&target).unwrap()
    }

    /// A video that plays looks like the picture of the same pixels which the
    /// previews draw: turned, mirrored, cut to a shape, under its border and
    /// between other elements, on either side of the words.
    #[test]
    fn a_video_among_the_elements_looks_as_its_still_does() {
        use sela::{
            background::{Aspect, Background, Fill, VideoRef},
            element::{Border, Element, Elements, Frame, Pictures, Shape, paint},
            fonts::Resolved,
            format::{Shadow, SlideFormat},
            scene::VideoSource,
        };
        let Some(compositor) = gpu() else { return };
        let dir = tempfile::tempdir().unwrap();
        let folder = sela::images::images_dir(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        let picture = image::RgbaImage::from_fn(60, 40, |x, y| {
            image::Rgba([(x * 4) as u8, (y * 6) as u8, ((x + y) * 2) as u8, 255])
        });
        picture.save(folder.join("still.png")).unwrap();
        let still = sela::images::image_ref(dir.path(), "still.png").unwrap();
        let pictures = Pictures::of(dir.path().into(), Vec::new());
        let output = Extent {
            width: 192,
            height: 108,
        };
        let source = std::sync::Arc::new(VideoSource {
            path: if cfg!(windows) {
                "C:\\film.mp4".into()
            } else {
                "/film.mp4".into()
            },
            aspect: Aspect::Maintain,
            repeat: false,
            clip: Default::default(),
        });
        let frame = |left, top, width, height| Frame {
            left,
            top,
            width,
            height,
        };
        let shape = |color, frame| {
            let mut shape = Element::shape(Shape::Ellipse, frame);
            shape.fill.as_mut().unwrap().with = Background::color(color);
            shape.opacity = 70;
            shape
        };
        let plain = Element::picture(still.clone(), frame(400, 300, 900, 500));
        let border = |opacity| {
            Some(Border {
                color: [250, 240, 0],
                size: 60,
                opacity,
            })
        };
        let mut framed = plain.clone();
        (framed.border, framed.opacity) = (border(80), 60);
        framed.fill.as_mut().unwrap().opacity = 70;
        framed.fill.as_mut().unwrap().with.aspect = Aspect::Zoom;
        framed.shadow = Some(Shadow {
            enabled: true,
            color: [0, 0, 200],
            angle: 315,
            offset: 40,
            blur: 10,
            opacity: 80,
        });
        let mut turned = plain.clone();
        (turned.shape, turned.rotate, turned.flip) = (Shape::Hexagon, 25, (true, false));
        turned.border = border(100);
        turned.words = "Words".into();
        // Neither fills whole pixels: a mask of one value would show too much.
        let mut tilted = plain.clone();
        tilted.rotate = 25;
        let mut uneven = plain.clone();
        uneven.frame = frame(403, 306, 905, 502);
        let places = output.width * output.height;
        let background: Vec<u8> = (0..places)
            .flat_map(|at| [(at % 251) as u8, (at * 7 % 256) as u8, 90, 255])
            .collect();
        let coverage: Vec<u8> = (0..places)
            .flat_map(|at| [if at % 9 == 0 { 255 } else { 0 }, 0, 0, 255])
            .collect();
        let faces = Resolved::bundled(&SlideFormat::default());
        let go = std::sync::atomic::AtomicBool::new(false);
        let draw = |elements: &Elements, play: &paint::Play| {
            assert!(elements.is_valid());
            paint::sheets(elements, &faces, &pictures, play, output, usize::MAX, &go)
        };
        for element in [plain, framed, turned, tilted, uneven] {
            for behind in [0, 3] {
                let around = |element| Elements {
                    kind: Default::default(),
                    list: vec![
                        shape([200, 0, 0], frame(300, 200, 500, 500)),
                        element,
                        shape([0, 200, 0], frame(900, 400, 600, 500)),
                    ],
                    behind,
                    alone: false,
                };
                let drawn = draw(&around(element.clone()), &paint::Play::Still);
                let blend = Blend {
                    sheets: drawn.sheets,
                    ..Blend::plain()
                };
                let mut twin = blend_over(&background, &coverage, &blend, output.width).unwrap();
                for pixel in twin.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                // The same with the picture as a video that shows it.
                let mut film = element.clone();
                let with = &mut film.fill.as_mut().unwrap().with;
                let aspect = with.aspect;
                with.fill = Fill::Video {
                    video: VideoRef {
                        name: "film.mp4".into(),
                        bytes: 1,
                        fingerprint: [1; 32],
                    },
                    repeat: false,
                    clip: Default::default(),
                };
                let drawn = draw(&around(film), &paint::Play::Film(source.clone()));
                let extent = drawn.film.as_ref().unwrap().extent;
                let texture = compositor.video_texture(extent);
                let shown = pictures.get(&still, aspect, extent).unwrap();
                compositor.upload_frame(&texture, &shown).unwrap();
                let blend = Blend {
                    sheets: drawn.sheets,
                    film: drawn.film,
                    ..Blend::plain()
                };
                let image = Image {
                    width: output.width,
                    height: output.height,
                    rgba: &background,
                };
                let ready = compositor
                    .prepare_native(
                        output,
                        image,
                        &coverage,
                        &blend,
                        Some(&texture),
                        Fit::Contain,
                    )
                    .unwrap();
                let shown = drawn_on(&compositor, output, Draw::Scene(&ready), None);
                let far = shown.iter().zip(&twin).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(far <= Some(3), "{far:?}, {:?} {behind}", element.shape);
                // Clear takes it away, and a locked change shows it with the words.
                let clear = drawn_on(&compositor, output, Draw::Background(&ready), None);
                assert_eq!(clear, background);
                let canvas = compositor.canvas(output);
                let change = Change {
                    from: Some(Draw::Background(&ready)),
                    transition: Transition::default().with_kind(Kind::Blend),
                    progress: 1.,
                    lock: true,
                };
                let locked = drawn_on(
                    &compositor,
                    output,
                    Draw::Scene(&ready),
                    Some((&canvas, change)),
                );
                let far = locked.iter().zip(&shown).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(far <= Some(2), "{far:?}");
            }
        }
    }

    /// The output and the previews mix elements, words and background alike, also
    /// a picture coarser than its place; Clear takes the elements with the words,
    /// and a locked change moves them with these.
    #[test]
    fn elements_look_as_in_the_previews_and_go_with_the_words() {
        let Some(compositor) = gpu() else { return };
        // Every pixel has its own color and transparency.
        let sheet = |place: [u32; 4], width: u32, height: u32| {
            let pixel = |at: u32| [at * 37 % 256, at * 91 % 256, at * 13 % 256, at * 59 % 256];
            let rgba: Vec<u8> = (0..width * height)
                .flat_map(|at| pixel(at + place[0]).map(|v| v as u8))
                .collect();
            Some(Sheet {
                place,
                extent: Extent { width, height },
                rgba: rgba.into(),
            })
        };
        let places = SMALL.width * SMALL.height;
        let background: Vec<u8> = (0..places)
            .flat_map(|at| [(at % 251) as u8, (at * 7 % 256) as u8, 90, 255])
            .collect();
        // Words in the upper half, half there on every other column.
        let coverage: Vec<u8> = (0..places)
            .flat_map(|at| match at < places / 2 {
                true => [if at % 2 == 0 { 255 } else { 128 }, 0, 0, 255],
                false => [0, 0, 0, 255],
            })
            .collect();
        let image = || Image {
            width: SMALL.width,
            height: SMALL.height,
            rgba: &background,
        };
        for sheets in [
            [
                sheet([2, 1, 20, 12], 20, 12),
                sheet([10, 6, 22, 12], 22, 12),
            ],
            [sheet([0, 0, 32, 18], 16, 9), sheet([4, 2, 24, 14], 6, 7)],
            [None, sheet([5, 5, 1, 1], 1, 1)],
        ] {
            let blend = Blend {
                sheets,
                ..Blend::plain()
            };
            let ready = compositor
                .prepare_native(SMALL, image(), &coverage, &blend, None, Fit::Contain)
                .unwrap();
            let shown = drawn(&compositor, Draw::Scene(&ready), None);
            let mut twin = blend_over(&background, &coverage, &blend, SMALL.width).unwrap();
            for pixel in twin.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            let far = shown.iter().zip(&twin).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(far <= Some(1), "{far:?}");
            assert_eq!(
                drawn(&compositor, Draw::Background(&ready), None),
                background
            );
            // At the end of a change that keeps the background still.
            let canvas = compositor.canvas(SMALL);
            let change = Change {
                from: Some(Draw::Scene(&ready)),
                transition: Transition {
                    kind: Kind::Blend,
                    ..Transition::default()
                },
                progress: 1.,
                lock: true,
            };
            let changed = drawn(&compositor, Draw::Scene(&ready), Some((&canvas, change)));
            let far = changed
                .iter()
                .zip(&shown)
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(far <= Some(2), "{far:?}");
        }
    }

    /// What `Transition::shares` says is seen, read off both pictures.
    fn expected(old: &[u8], new: &[u8], transition: &Transition, progress: f32) -> Vec<f32> {
        let size = [SMALL.width as f32, SMALL.height as f32];
        let read = |picture: &[u8], at: [f32; 2], channel: usize| {
            // Between four pixels, as the sampler does.
            let place = |axis: usize| (at[axis] * size[axis] - 0.5).clamp(0., size[axis] - 1.);
            let (x, y) = (place(0), place(1));
            let pixel = |x: f32, y: f32| {
                let x = x.min(size[0] - 1.) as usize;
                let y = y.min(size[1] - 1.) as usize;
                linear(picture[(y * SMALL.width as usize + x) * 4 + channel])
            };
            let (u, v) = (x.fract(), y.fract());
            let row = |y: f32| pixel(x.floor(), y) * (1. - u) + pixel(x.floor() + 1., y) * u;
            row(y.floor()) * (1. - v) + row(y.floor() + 1.) * v
        };
        let mut out = Vec::new();
        for y in 0..SMALL.height {
            for x in 0..SMALL.width {
                let place = [(x as f32 + 0.5) / size[0], (y as f32 + 0.5) / size[1]];
                let shares = transition.shares(progress, place, size);
                for channel in 0..3 {
                    let part = |picture: &[u8], (at, share): ([f32; 2], f32)| match share > 0. {
                        true => read(picture, at, channel) * share,
                        false => 0.,
                    };
                    out.push(part(old, shares.from) + part(new, shares.to));
                }
            }
        }
        out
    }

    #[test]
    fn every_transition_is_drawn_as_its_shares_say() {
        let Some(compositor) = gpu() else { return };
        // No two places alike, so a wrong direction or place cannot hide.
        let (old, from) = scene(&compositor, |x, y| [x as u8 * 8, y as u8 * 14, 0], 0..0);
        let (new, to) = scene(
            &compositor,
            |x, y| [0, 255 - x as u8 * 8, y as u8 * 14],
            0..0,
        );
        let canvas = compositor.canvas(SMALL);
        for kind in Kind::ALL.into_iter().skip(1) {
            for direction in kind.directions().iter().chain(&[Direction::Left]) {
                for (fades, progress) in [(false, 0.25), (true, 0.6)] {
                    let transition = Transition {
                        direction: *direction,
                        fade_in: fades,
                        fade_out: fades,
                        ..Transition::default().with_kind(kind)
                    };
                    if !transition.is_valid() {
                        continue;
                    }
                    let change = Change {
                        from: Some(Draw::Scene(&from)),
                        transition,
                        progress,
                        lock: false,
                    };
                    let seen = drawn(&compositor, Draw::Scene(&to), Some((&canvas, change)));
                    let wanted = expected(&old, &new, &transition, progress);
                    for (at, wanted) in wanted.into_iter().enumerate() {
                        let got = linear(seen[at / 3 * 4 + at % 3]);
                        assert!(
                            (got - wanted).abs() < 0.02,
                            "{transition:?} at {progress}, value {at}: {got} for {wanted}"
                        );
                    }
                }
            }
        }
    }

    /// Row `y` of what was drawn, one color for the whole row.
    fn row(pixels: &[u8], y: u32) -> [u8; 3] {
        let width = SMALL.width as usize * 4;
        let row = &pixels[y as usize * width..][..width];
        assert!(
            row.as_chunks::<4>().0.iter().all(|p| p[..3] == row[..3]),
            "row {y}"
        );
        [row[0], row[1], row[2]]
    }

    #[test]
    fn a_locked_background_stands_still_and_an_interrupted_change_goes_on_from_there() {
        let Some(compositor) = gpu() else { return };
        let blue = |_, _| [0, 0, 200];
        let (_, one) = scene(&compositor, blue, 2..4);
        let (_, two) = scene(&compositor, blue, 10..12);
        let (_, red) = scene(&compositor, |_, _| [200, 0, 0], 0..0);
        let mut canvas = compositor.canvas(SMALL);
        let change = |from, kind, direction, progress, lock| Change {
            from,
            transition: Transition {
                direction,
                ..Transition::default().with_kind(kind)
            },
            progress,
            lock,
        };
        // Half way down: the text of the first slide has moved from row 2 to
        // 11, that of the second one is at 1 on its way to 10.
        let push = change(
            Some(Draw::Scene(&one)),
            Kind::Push,
            Direction::Down,
            0.5,
            true,
        );
        let seen = drawn(&compositor, Draw::Scene(&two), Some((&canvas, push)));
        let (white, blue) = ([255; 3], [0, 0, 200]);
        for (y, color) in [
            (0, blue),
            (1, white),
            (3, blue),
            (8, blue),
            (11, white),
            (14, blue),
        ] {
            assert_eq!(row(&seen, y), color, "row {y}");
        }
        // Another change starts from exactly that, whether its background
        // goes on standing still or comes along.
        compositor.keep(&mut canvas, None, true);
        let start = change(None, Kind::Blend, Direction::Left, 0., true);
        let kept = drawn(&compositor, Draw::Scene(&one), Some((&canvas, start)));
        assert_eq!(kept, seen, "the texts");
        compositor.keep(&mut canvas, Some(Draw::Background(&one)), false);
        let start = change(None, Kind::Blend, Direction::Left, 0., false);
        let kept = drawn(&compositor, Draw::Scene(&red), Some((&canvas, start)));
        assert_eq!(kept, seen, "with the background");
        // And once more from a change that was whole.
        let half = change(None, Kind::Wipe, Direction::Down, 0.5, false);
        let seen = drawn(&compositor, Draw::Scene(&red), Some((&canvas, half)));
        assert_eq!((row(&seen, 1), row(&seen, 11)), ([200, 0, 0], white));
        compositor.keep(&mut canvas, None, false);
        let start = change(None, Kind::Cover, Direction::Left, 0., false);
        let kept = drawn(&compositor, Draw::Black, Some((&canvas, start)));
        assert_eq!(kept, seen, "whole");
        // To black and at its end nothing of it is left.
        let end = change(None, Kind::Blend, Direction::Left, 1., false);
        let black = drawn(&compositor, Draw::Black, Some((&canvas, end)));
        assert!(
            black
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [0, 0, 0, 255])
        );
    }
}
