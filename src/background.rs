//! Slide backgrounds (EW8-OBS-037..043). No GPUI types.
//!
//! A slide's background is an override: `None` on a section follows the
//! song's master, and a song without a master renders black. EasyWorship's
//! master is its theme's Master layout; until themes exist (M1-08) the song
//! master stands in for it.
use crate::{images, playback::Clip, scene::Extent, videos};
use image::{GenericImage, GenericImageView, ImageBuffer, Rgba, RgbaImage, imageops};

/// Encoded size bound, checked by storage before decoding.
pub const MAX_ENCODED: usize = 320;

const CODEC: u8 = 1;

/// EW Aspect Ratio list order (EW8-OBS-040).
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum Aspect {
    /// The whole image, letterboxed in black.
    Maintain,
    /// The image distorted to the output.
    Stretch,
    /// The output covered, edges cropped. The owner's default for a new
    /// image (EW shows Auto + Stretch).
    #[default]
    Zoom,
}

/// A profile image by file name, pinned to the bytes chosen in the editor so
/// a later replacement is detected instead of silently shown.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct ImageRef {
    pub name: String,
    pub sha256: [u8; 32],
}

/// A profile video by file name, pinned to a fingerprint of the bytes chosen
/// in the editor (`videos::fingerprint`: the length plus the first and last
/// MiB), so a replaced file is detected without hashing gigabytes.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct VideoRef {
    pub name: String,
    pub bytes: u64,
    pub fingerprint: [u8; 32],
}

/// EW fill list None, Color Fill, Media Fill (EW8-OBS-038); Gradient Fill is
/// not supported yet.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Fill {
    /// No fill: black.
    None,
    Color([u8; 3]),
    /// Media Fill; black until an image is chosen (EW8-OBS-038).
    Media(Option<ImageRef>),
    /// Media Fill with a video from Select Media… › Videos (EW8-OBS-032,
    /// EW8-OBS-039). `repeat` is the slide pane's Repeating: on, the video
    /// loops until something else goes live (SRC-10); off, it plays once and
    /// holds its last frame. New video fills repeat (UNOBSERVED best guess
    /// for EW's "Auto" on a background). `clip` is only ever set for a video
    /// shown on its own, and its volume for one that is an element of a slide.
    Video {
        video: VideoRef,
        repeat: bool,
        clip: Clip,
    },
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Background {
    pub fill: Fill,
    /// Used by Media fills only, kept across fill changes.
    pub aspect: Aspect,
}

impl Background {
    pub fn color(rgb: [u8; 3]) -> Self {
        Self {
            fill: Fill::Color(rgb),
            aspect: Aspect::default(),
        }
    }

    pub fn image(image: ImageRef) -> Self {
        Self {
            fill: Fill::Media(Some(image)),
            aspect: Aspect::default(),
        }
    }

    pub fn is_valid(&self) -> bool {
        match &self.fill {
            Fill::Media(Some(image)) => images::valid_name(&image.name),
            Fill::Video { video, clip, .. } => videos::valid_name(&video.name) && clip.is_valid(),
            _ => true,
        }
    }

    pub fn video(video: VideoRef) -> Self {
        Self {
            fill: Fill::Video {
                video,
                repeat: true,
                clip: Clip::default(),
            },
            aspect: Aspect::default(),
        }
    }

    /// The video this background plays, if any.
    pub fn video_ref(&self) -> Option<&VideoRef> {
        match &self.fill {
            Fill::Video { video, .. } => Some(video),
            _ => None,
        }
    }

    /// The image this background needs prepared, if any.
    pub fn image_ref(&self) -> Option<&ImageRef> {
        match &self.fill {
            Fill::Media(Some(image)) => Some(image),
            _ => None,
        }
    }

    /// Canonical bytes: codec, fill tag and payload, aspect.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![CODEC];
        match &self.fill {
            Fill::None => out.push(0),
            Fill::Color(rgb) => {
                out.push(1);
                out.extend_from_slice(rgb);
            }
            Fill::Media(None) => out.push(2),
            Fill::Media(Some(image)) => {
                out.push(3);
                out.push(image.name.len() as u8);
                out.extend_from_slice(image.name.as_bytes());
                out.extend_from_slice(&image.sha256);
            }
            // Tag 5 adds the clip; without one the bytes stay what they were.
            Fill::Video {
                video,
                repeat,
                clip,
            } => {
                let clip = Some(clip).filter(|clip| **clip != Clip::default());
                out.push(if clip.is_some() { 5 } else { 4 });
                out.push(video.name.len() as u8);
                out.extend_from_slice(video.name.as_bytes());
                out.extend_from_slice(&video.bytes.to_le_bytes());
                out.extend_from_slice(&video.fingerprint);
                out.push(u8::from(*repeat));
                out.extend(clip.into_iter().flat_map(|clip| clip.to_bytes()));
            }
        }
        out.push(self.aspect as u8);
        out
    }

    /// Strict inverse of `encode`: unknown codec, tags or aspect, trailing
    /// bytes and unusable image names are rejected.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_ENCODED {
            return None;
        }
        let mut r = Reader(bytes);
        if r.u8()? != CODEC {
            return None;
        }
        let fill = match r.u8()? {
            0 => Fill::None,
            1 => Fill::Color(r.take(3)?.try_into().ok()?),
            2 => Fill::Media(None),
            3 => {
                let len = usize::from(r.u8()?);
                let name = std::str::from_utf8(r.take(len)?).ok()?.to_owned();
                let sha256 = r.take(32)?.try_into().ok()?;
                Fill::Media(Some(ImageRef { name, sha256 }))
            }
            tag @ (4 | 5) => {
                let len = usize::from(r.u8()?);
                let name = std::str::from_utf8(r.take(len)?).ok()?.to_owned();
                let bytes = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
                let fingerprint = r.take(32)?.try_into().ok()?;
                let repeat = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return None,
                };
                let clip = match tag {
                    4 => Clip::default(),
                    _ => Clip::from_bytes(r.take(Clip::BYTES)?)
                        .filter(|clip| *clip != Clip::default())?,
                };
                Fill::Video {
                    video: VideoRef {
                        name,
                        bytes,
                        fingerprint,
                    },
                    repeat,
                    clip,
                }
            }
            _ => return None,
        };
        let aspect = match r.u8()? {
            0 => Aspect::Maintain,
            1 => Aspect::Stretch,
            2 => Aspect::Zoom,
            _ => return None,
        };
        let background = Self { fill, aspect };
        (r.0.is_empty() && background.is_valid()).then_some(background)
    }
}

/// The background a slide shows: its own, else the master, else black.
pub fn resolve<'a>(
    slide: Option<&'a Background>,
    master: Option<&'a Background>,
) -> Option<&'a Background> {
    slide.or(master)
}

pub const BLACK: [u8; 3] = [0, 0, 0];

/// What a resolved background needs before it can become cue pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan<'a> {
    Color([u8; 3]),
    /// A profile image, decoded and fitted off the UI thread.
    Image(&'a ImageRef, Aspect),
    /// A profile video, decoded and played by the renderer (M2-02).
    Video(&'a VideoRef, Aspect, bool, Clip),
}

/// No background, no fill and an empty Media Fill are all black.
pub fn plan(background: Option<&Background>) -> Plan<'_> {
    match background {
        Some(Background {
            fill: Fill::Color(rgb),
            ..
        }) => Plan::Color(*rgb),
        Some(Background {
            fill: Fill::Media(Some(image)),
            aspect,
        }) => Plan::Image(image, *aspect),
        Some(Background {
            fill:
                Fill::Video {
                    video,
                    repeat,
                    clip,
                },
            aspect,
        }) => Plan::Video(video, *aspect, *repeat, *clip),
        _ => Plan::Color(BLACK),
    }
}

/// Straight RGBA `src` of `from` pixels fitted to exactly `to` pixels, so the
/// renderer composites it 1:1. Zoom covers `to` and crops the overflow evenly;
/// Stretch scales each axis independently; Maintain shows the whole image
/// centered on opaque black bars. `None` for empty extents or a length that
/// does not match `from`.
pub fn fit(src: &[u8], from: Extent, to: Extent, aspect: Aspect) -> Option<Vec<u8>> {
    fit_on(src, from, to, aspect, Rgba([0, 0, 0, 255]))
}

/// The same on nothing: for a picture that is itself an element of a slide.
/// Clear pixels have no color that could bleed into their neighbours.
pub fn fit_clear(mut src: Vec<u8>, from: Extent, to: Extent, aspect: Aspect) -> Option<Vec<u8>> {
    let clear = Rgba([0; 4]);
    if src.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255) {
        return fit_on(&src, from, to, aspect, clear);
    }
    for [r, g, b, a] in src.as_chunks_mut::<4>().0 {
        for color in [r, g, b] {
            *color = ((u16::from(*color) * u16::from(*a) + 127) / 255) as u8;
        }
    }
    let mut out = fit_on(&src, from, to, aspect, clear)?;
    for [r, g, b, a] in out.as_chunks_mut::<4>().0 {
        let whole = u16::from(*a).max(1);
        for color in [r, g, b] {
            *color = ((u16::from(*color) * 255 + whole / 2) / whole).min(255) as u8;
        }
    }
    Some(out)
}

fn fit_on(src: &[u8], from: Extent, to: Extent, aspect: Aspect, bars: Rgba<u8>) -> Option<Vec<u8>> {
    if [from.width, from.height, to.width, to.height].contains(&0)
        || src.len() as u64 != u64::from(from.width) * u64::from(from.height) * 4
    {
        return None;
    }
    let source = ImageBuffer::<Rgba<u8>, &[u8]>::from_raw(from.width, from.height, src)?;
    let (fw, fh) = (f64::from(from.width), f64::from(from.height));
    let (tw, th) = (f64::from(to.width), f64::from(to.height));
    let fitted = match aspect {
        Aspect::Stretch => scaled(&source, to.width, to.height),
        Aspect::Zoom => {
            let scale = (tw / fw).max(th / fh);
            let w = ((tw / scale).round() as u32).clamp(1, from.width);
            let h = ((th / scale).round() as u32).clamp(1, from.height);
            let crop =
                imageops::crop_imm(&source, (from.width - w) / 2, (from.height - h) / 2, w, h);
            scaled(&*crop, to.width, to.height)
        }
        Aspect::Maintain => {
            let scale = (tw / fw).min(th / fh);
            let w = ((fw * scale).round() as u32).clamp(1, to.width);
            let h = ((fh * scale).round() as u32).clamp(1, to.height);
            let inner = scaled(&source, w, h);
            let mut out = RgbaImage::from_pixel(to.width, to.height, bars);
            imageops::replace(
                &mut out,
                &inner,
                i64::from((to.width - w) / 2),
                i64::from((to.height - h) / 2),
            );
            out
        }
    };
    Some(fitted.into_raw())
}

/// A filtered resize, or an exact copy at the same size.
fn scaled<I: GenericImageView<Pixel = Rgba<u8>>>(view: &I, width: u32, height: u32) -> RgbaImage {
    if view.dimensions() == (width, height) {
        let mut out = RgbaImage::new(width, height);
        out.copy_from(view, 0, 0)
            .expect("same-size copy is in bounds");
        out
    } else {
        imageops::resize(view, width, height, imageops::FilterType::Triangle)
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, len: usize) -> Option<&[u8]> {
        let (head, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn video(name: &str, repeat: bool) -> Background {
        Background {
            fill: Fill::Video {
                video: VideoRef {
                    name: name.into(),
                    bytes: 1 << 40,
                    fingerprint: [9; 32],
                },
                repeat,
                clip: Clip::default(),
            },
            aspect: Aspect::Stretch,
        }
    }

    pub(crate) fn image(name: &str) -> Background {
        Background {
            fill: Fill::Media(Some(ImageRef {
                name: name.into(),
                sha256: [7; 32],
            })),
            aspect: Aspect::Maintain,
        }
    }

    #[test]
    fn every_fill_and_aspect_round_trips() {
        let mut all = vec![
            Background {
                fill: Fill::None,
                aspect: Aspect::Stretch,
            },
            Background::color([1, 2, 3]),
            Background {
                fill: Fill::Media(None),
                aspect: Aspect::Zoom,
            },
            image("Sunrise (2).jpg"),
            image("思源 Ünïcode.png"),
        ];
        let longest = format!("{}.png", "a".repeat(251));
        all.push(image(&longest));
        all.push(video("Waves.mp4", true));
        let longest = video(&format!("{}.webm", "v".repeat(250)), false);
        all.push(longest.clone());
        let mut part = longest;
        if let Fill::Video { clip, .. } = &mut part.fill {
            clip.start = 1_500;
            clip.level.percent = 30;
        }
        all.push(part);
        for background in all {
            let bytes = background.encode();
            assert!(bytes.len() <= MAX_ENCODED);
            assert_eq!(Background::decode(&bytes), Some(background));
        }
        assert_eq!(Aspect::default(), Aspect::Zoom);
    }

    #[test]
    fn decode_rejects_unknown_truncated_trailing_and_unsafe_names() {
        let bytes = image("a.png").encode();
        assert_eq!(Background::decode(&[]), None);
        let mut codec = bytes.clone();
        codec[0] = 2;
        assert_eq!(Background::decode(&codec), None);
        for len in 0..bytes.len() {
            assert_eq!(Background::decode(&bytes[..len]), None, "{len}");
        }
        let mut trailing = bytes.clone();
        trailing.push(0);
        assert_eq!(Background::decode(&trailing), None);
        assert_eq!(Background::decode(&[1, 4, 0]), None);
        assert_eq!(Background::decode(&[1, 0, 3]), None);
        assert_eq!(Background::decode(&vec![1; MAX_ENCODED + 1]), None);
        for name in ["../a.png", "a.gif", ".a.png", "a\\b.png", " a.png", ""] {
            let bad = image(name);
            assert!(!bad.is_valid(), "{name}");
            assert_eq!(Background::decode(&bad.encode()), None, "{name}");
        }
    }

    const R: [u8; 4] = [255, 0, 0, 255];
    const G: [u8; 4] = [0, 255, 0, 255];
    const B: [u8; 4] = [0, 0, 255, 255];
    const K: [u8; 4] = [0, 0, 0, 255];

    fn extent(width: u32, height: u32) -> Extent {
        Extent { width, height }
    }

    fn raster(rows: &[&[[u8; 4]]]) -> Vec<u8> {
        rows.iter().flat_map(|row| row.concat()).collect()
    }

    fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * width + x) * 4) as usize;
        rgba[at..at + 4].try_into().unwrap()
    }

    #[test]
    fn a_picture_on_nothing_has_clear_bars_and_no_dark_edges() {
        const CLEAR: [u8; 4] = [0; 4];
        // A clear pixel that says black beside a red one.
        let half = raster(&[&[R, CLEAR]]);
        let wide = fit_clear(half, extent(2, 1), extent(8, 8), Aspect::Maintain).unwrap();
        assert_eq!(pixel(&wide, 8, 0, 0), CLEAR, "a bar");
        assert_eq!(pixel(&wide, 8, 0, 4), R);
        let seen = wide.as_chunks::<4>().0.iter().filter(|p| p[3] > 8);
        for [r, g, b, a] in seen {
            assert!(*r > 240 && (*g, *b) == (0, 0), "{r} {g} {b} {a}");
        }
        // What is solid is fitted as a background is, but for the bars.
        let solid = raster(&[&[R, G], &[B, R]]);
        for aspect in [Aspect::Stretch, Aspect::Zoom] {
            let (from, to) = (extent(2, 2), extent(5, 3));
            assert_eq!(
                fit_clear(solid.clone(), from, to, aspect),
                fit(&solid, from, to, aspect)
            );
        }
    }

    #[test]
    fn zoom_crops_the_center_evenly_on_either_axis() {
        let wide = raster(&[&[R, G, G, B], &[R, G, G, B]]);
        assert_eq!(
            fit(&wide, extent(4, 2), extent(2, 2), Aspect::Zoom).unwrap(),
            raster(&[&[G, G], &[G, G]])
        );
        // Tall source, square output: the outer rows are cropped and the
        // uniform center scales up without bleeding.
        let tall = raster(&[&[R, R], &[G, G], &[G, G], &[B, B]]);
        let zoom = fit(&tall, extent(2, 4), extent(4, 4), Aspect::Zoom).unwrap();
        assert!(zoom.as_chunks::<4>().0.iter().all(|p| *p == G));
    }

    #[test]
    fn stretch_fills_the_output_and_distorts() {
        let half = [R, R, R, R, B, B, B, B];
        let src = raster(&[&half, &half]);
        let out = fit(&src, extent(8, 2), extent(16, 8), Aspect::Stretch).unwrap();
        assert_eq!(out.len(), 16 * 8 * 4);
        for y in [0, 7] {
            for x in [0, 1] {
                assert_eq!(pixel(&out, 16, x, y), R, "{x},{y}");
                assert_eq!(pixel(&out, 16, 15 - x, y), B, "{x},{y}");
            }
        }
    }

    #[test]
    fn maintain_shows_the_whole_image_between_black_bars() {
        let wide = raster(&[&[R, G, G, B], &[R, G, G, B]]);
        assert_eq!(
            fit(&wide, extent(4, 2), extent(4, 4), Aspect::Maintain).unwrap(),
            raster(&[&[K; 4], &[R, G, G, B], &[R, G, G, B], &[K; 4]])
        );
        let tall = raster(&[&[R, B], &[R, B], &[R, B], &[R, B]]);
        let row = [K, K, K, R, B, K, K, K];
        assert_eq!(
            fit(&tall, extent(2, 4), extent(8, 4), Aspect::Maintain).unwrap(),
            raster(&[&row, &row, &row, &row])
        );
        // Straight alpha passes through; the renderer composites it over black.
        let clear = [9, 9, 9, 0];
        assert_eq!(
            fit(&clear, extent(1, 1), extent(1, 1), Aspect::Maintain).unwrap(),
            clear
        );
    }

    #[test]
    fn fit_rejects_empty_extents_and_wrong_lengths() {
        assert_eq!(fit(&[], extent(0, 1), extent(1, 1), Aspect::Zoom), None);
        assert_eq!(fit(&R, extent(1, 1), extent(1, 0), Aspect::Zoom), None);
        assert_eq!(fit(&R, extent(2, 1), extent(1, 1), Aspect::Stretch), None);
        assert_eq!(
            fit(&[R, R].concat(), extent(1, 1), extent(1, 1), Aspect::Zoom),
            None
        );
    }

    #[test]
    fn plan_maps_absent_and_empty_fills_to_black() {
        let image = image("a.png");
        assert_eq!(plan(None), Plan::Color(BLACK));
        assert_eq!(
            plan(Some(&Background::color([1, 2, 3]))),
            Plan::Color([1, 2, 3])
        );
        for fill in [Fill::None, Fill::Media(None)] {
            let background = Background {
                fill,
                aspect: Aspect::Zoom,
            };
            assert_eq!(plan(Some(&background)), Plan::Color(BLACK));
        }
        assert_eq!(
            plan(Some(&image)),
            Plan::Image(image.image_ref().unwrap(), Aspect::Maintain)
        );
        let clip = video("a.mp4", false);
        assert_eq!(
            plan(Some(&clip)),
            Plan::Video(
                clip.video_ref().unwrap(),
                Aspect::Stretch,
                false,
                Clip::default()
            )
        );
        assert!(
            Background::video(clip.video_ref().unwrap().clone()).fill
                == Fill::Video {
                    video: clip.video_ref().unwrap().clone(),
                    repeat: true,
                    clip: Clip::default(),
                }
        );
    }

    #[test]
    fn video_fills_reject_bad_names_repeat_bytes_and_truncation() {
        let bytes = video("clip.mp4", true).encode();
        for len in 0..bytes.len() {
            assert_eq!(Background::decode(&bytes[..len]), None, "{len}");
        }
        // The repeat flag is the byte before the aspect.
        let mut repeat = bytes.clone();
        let at = repeat.len() - 2;
        repeat[at] = 2;
        assert_eq!(Background::decode(&repeat), None);
        // A clip that says nothing has no bytes of its own.
        let mut idle = bytes.clone();
        idle[1] = 5;
        idle.splice(at + 1..at + 1, Clip::default().to_bytes());
        assert_eq!(Background::decode(&idle), None);
        idle[at + 1..at + 5].copy_from_slice(&1_500u32.to_le_bytes());
        assert!(Background::decode(&idle).is_some());
        for name in ["../a.mp4", "a.png", ".a.mp4", "a\\b.mp4", "a.exe", ""] {
            let bad = video(name, true);
            assert!(!bad.is_valid(), "{name}");
            assert_eq!(Background::decode(&bad.encode()), None, "{name}");
        }
    }

    #[test]
    fn slide_overrides_master_and_none_falls_back() {
        let master = Background::color([0, 0, 255]);
        let slide = image("a.png");
        assert_eq!(resolve(Some(&slide), Some(&master)), Some(&slide));
        assert_eq!(resolve(None, Some(&master)), Some(&master));
        assert_eq!(resolve(None, None), None);
        let none = Background {
            fill: Fill::None,
            aspect: Aspect::Zoom,
        };
        assert_eq!(resolve(Some(&none), Some(&master)), Some(&none));
    }
}
