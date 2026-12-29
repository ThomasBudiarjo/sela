//! Opt-in synchronous offscreen diagnostic, never a live-frame API.
use sela::scene::{Extent, MAX_SCENE_BYTES, TextStyle};
use std::{error::Error, time::Duration};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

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

/// Shadow, outline and fill blend parameters, back to front. The mask's
/// coverage channels carry no color; colors live only here.
#[derive(Clone, Copy)]
pub struct Blend {
    pub shadow: Layer,
    pub outline: Layer,
    pub fill: Layer,
}

impl Blend {
    /// White text with no outline or shadow: the pre-style look.
    pub fn plain() -> Self {
        Self {
            shadow: Layer::OFF,
            outline: Layer::OFF,
            fill: Layer::WHITE,
        }
    }

    /// Linear-light colors and opacities from a cue style. Absent effects
    /// blend nothing even if a stale mask channel had coverage.
    pub fn from_style(style: &TextStyle) -> Self {
        let effect = |color: [u8; 3], opacity: u8| Layer {
            rgb: [linear(color[0]), linear(color[1]), linear(color[2])],
            opacity: f32::from(opacity) / 100.,
        };
        Self {
            shadow: style
                .shadow
                .map_or(Layer::OFF, |s| effect(s.color, s.opacity)),
            outline: style
                .outline
                .map_or(Layer::OFF, |o| effect(o.color, o.opacity)),
            fill: effect(style.color, 100),
        }
    }
}

/// sRGB byte to linear light, matching how the sRGB background texture decodes.
fn linear(value: u8) -> f32 {
    let c = f32::from(value) / 255.;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
/// Linear light to an sRGB byte, matching how the target texture encodes.
fn srgb(light: f32) -> u8 {
    let c = if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    };
    (c.clamp(0., 1.) * 255.).round() as u8
}
/// CPU twin of the shader's blend, for editor previews and thumbnails: the
/// same three mask channels, colors, opacities, shadow-outline-fill order and
/// linear-light compositing, over one background color. Returns BGRA bytes
/// in the GPUI `RenderImage` order.
pub fn blend_pixels(background: [u8; 4], coverage: &[u8], blend: &Blend) -> Vec<u8> {
    let base = [
        linear(background[0]),
        linear(background[1]),
        linear(background[2]),
    ];
    blend_with(coverage, blend, |_| base)
}

/// `blend_pixels` over a background image already fitted to the output size,
/// as the shader samples it 1:1: straight alpha composites over black. `None`
/// when the image and coverage sizes differ.
pub fn blend_over(background: &[u8], coverage: &[u8], blend: &Blend) -> Option<Vec<u8>> {
    if background.len() != coverage.len() {
        return None;
    }
    let lut: [f32; 256] = std::array::from_fn(|value| linear(value as u8));
    let pixels = background.as_chunks::<4>().0;
    Some(blend_with(coverage, blend, |index| {
        let [r, g, b, a] = pixels[index];
        let alpha = f32::from(a) / 255.;
        [
            lut[usize::from(r)] * alpha,
            lut[usize::from(g)] * alpha,
            lut[usize::from(b)] * alpha,
        ]
    }))
}

fn blend_with(coverage: &[u8], blend: &Blend, base: impl Fn(usize) -> [f32; 3]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(coverage.len());
    for (index, pixel) in coverage.as_chunks::<4>().0.iter().enumerate() {
        let mut rgb = base(index);
        for (mask, layer) in [
            (pixel[2], &blend.shadow),
            (pixel[1], &blend.outline),
            (pixel[0], &blend.fill),
        ] {
            let alpha = f32::from(mask) / 255. * layer.opacity;
            for (channel, color) in rgb.iter_mut().zip(layer.rgb) {
                *channel = *channel * (1. - alpha) + color * alpha;
            }
        }
        pixels.extend([srgb(rgb[2]), srgb(rgb[1]), srgb(rgb[0]), 255]);
    }
    pixels
}

/// The text layers alone, over nothing: straight alpha, BGRA like
/// `blend_pixels`, for a caller that draws the background itself.
#[allow(dead_code)] // Used by the operator; offscreen examples share this module.
pub fn blend_clear(coverage: &[u8], blend: &Blend) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(coverage.len());
    for pixel in coverage.as_chunks::<4>().0 {
        let (mut rgb, mut total) = ([0f32; 3], 0f32);
        for (mask, layer) in [
            (pixel[2], &blend.shadow),
            (pixel[1], &blend.outline),
            (pixel[0], &blend.fill),
        ] {
            let alpha = f32::from(mask) / 255. * layer.opacity;
            for (channel, color) in rgb.iter_mut().zip(layer.rgb) {
                *channel = *channel * (1. - alpha) + color * alpha;
            }
            total = total * (1. - alpha) + alpha;
        }
        let [r, g, b] = rgb.map(|channel| srgb(channel / total.max(f32::EPSILON)));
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
    overlay: wgpu::RenderPipeline,
    /// The quads of the frame being drawn; only the event loop writes it.
    quads: wgpu::Buffer,
    smooth: wgpu::Sampler,
    info: wgpu::AdapterInfo,
}

/// Renderer-owned bindings uploaded on the preparation worker, not read back.
/// `background_only` shares the textures with text coverage off.
#[allow(dead_code)] // Used by native_cues; offscreen examples share this module.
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
    // Coverage is RGBA: r=fill, g=outline, b=shadow, a unused.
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
struct Placement { rect: vec4f, fill: vec4f, outline: vec4f, shadow: vec4f }
@group(0) @binding(2) var<uniform> placement: Placement;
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
    // Coverage mask: r=fill, g=outline, b=shadow. Shadow blends under
    // outline under fill; each layer's own color and opacity apply here.
    let m = textureLoad(mask, vec2i(p.xy), 0);
    rgb = mix(rgb, placement.shadow.rgb, m.b * placement.shadow.a);
    rgb = mix(rgb, placement.outline.rgb, m.g * placement.outline.a);
    rgb = mix(rgb, placement.fill.rgb, m.r * placement.fill.a);

    return vec4f(rgb, 1);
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
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("static composition"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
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
            overlay,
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
    #[allow(dead_code)] // Native entry point, unused by offscreen examples.
    pub fn prepare_native(
        &self,
        size: Extent,
        background: Image<'_>,
        coverage: &[u8],
        blend: &Blend,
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

        let bindings = self.bind(&image_view, &mask_view, rect, blend, 1.0);

        // write_texture stages until submit. Flush and bound this worker's
        // in-flight upload staging before exposing readiness; NEVER in redraw.
        let upload = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(upload),
            timeout: Some(Duration::from_secs(2)),
        })?;
        let background_only = self.bind(&image_view, &mask_view, rect, blend, 0.0);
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
        let bindings = self.bind(&image_view, &mask_view, rect, blend, 1.0);
        let upload = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(upload),
            timeout: Some(Duration::from_secs(2)),
        })?;
        let background_only = self.bind(&image_view, &mask_view, rect, blend, 0.0);
        Ok(ReadyComposition {
            bindings,
            background_only,
        })
    }

    fn bind(
        &self,
        image: &wgpu::TextureView,
        mask: &wgpu::TextureView,
        rect: [f32; 4],
        blend: &Blend,
        master: f32,
    ) -> wgpu::BindGroup {
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 64,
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
            // rect (vec4), then fill, outline and shadow (rgb + opacity).
            for (layer, base) in [blend.fill, blend.outline, blend.shadow]
                .into_iter()
                .zip([4, 8, 12])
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
        }
        uniform.unmap();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(image),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(mask),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
            ],
        })
    }

    /// Nonblocking encode/submit boundary. No texture upload, wait, map or
    /// readback; the only write is the overlay's quads, at most 4 KiB.
    #[allow(dead_code)] // Native entry point, unused by offscreen examples.
    pub fn submit_native(
        &self,
        view: &wgpu::TextureView,
        surface: Extent,
        draw: Draw<'_>,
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
        let bindings = match draw {
            Draw::Scene(ready) => Some(&ready.bindings),
            Draw::Background(ready) => Some(&ready.background_only),
            Draw::Black => None,
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some(bindings) = bindings {
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, bindings, &[]);
                pass.draw(0..3, 0..1);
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
        let bindings = self.bind(&image_view, &mask_view, rect, blend, 1.0);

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
            0, 0, 0, 255, 128, 0, 0, 255, 0, 200, 0, 255, 0, 0, 90, 255, 64, 64, 64, 255, 255, 0,
            0, 255,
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
        let cpu = blend_over(&fitted, &coverage, &colored).ok_or("blend_over sizes")?;
        // The CPU twin returns BGRA for GPUI images.
        for (gpu, cpu) in gpu.as_chunks::<4>().0.iter().zip(cpu.as_chunks::<4>().0) {
            let cpu = [cpu[2], cpu[1], cpu[0], cpu[3]];
            if gpu.iter().zip(cpu).any(|(a, b)| a.abs_diff(b) > 1) {
                return Err(format!("CPU blend over image {cpu:?} != GPU {gpu:?}").into());
            }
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
            blend_over(&color.repeat(3), &coverage, &plain).unwrap(),
            blend_pixels(color, &coverage, &plain)
        );
        let clear = [255, 255, 255, 0].repeat(3);
        let over = blend_over(&clear, &coverage, &plain).unwrap();
        assert_eq!(over[..4], [0, 0, 0, 255]);
        let half = blend_over(&[255, 255, 255, 128], &[0; 4], &plain).unwrap();
        assert!((187..=189).contains(&half[0]), "{half:?}");
        assert!(blend_over(&[0; 8], &coverage, &plain).is_none());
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
        compositor.submit_native(&view, surface, Draw::Black, &quads);
        let pixels = compositor.read_texture(&target).unwrap();
        let first: Vec<u8> = pixels[..32].iter().step_by(4).copied().collect();
        assert_eq!(first, [255, 255, 255, 0, 255, 255, 0, 255]);
        assert_eq!(pixels[..32], pixels[32..], "both rows");
    }
}
