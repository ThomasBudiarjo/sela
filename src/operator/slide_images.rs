//! Slide pictures for the Preview and Live tiles. The text of a tile is the
//! text of the cue the audience would get: same builder (`CueJob`), same
//! raster and same effects at the real output size, only then scaled down. So
//! font, size, line breaks, margins, copyright strip and the item's normalized
//! size are the output's, not an imitation.
//!
//! One slide at a time is drawn off the UI thread, those in view first. Until
//! one lands, or when its text cannot be drawn, the tile keeps plain text.
use super::preview_live::{copyright_footer, tile_picture};
use super::*;
use crate::audience::compositor;
use sela::light::{linear, srgb};
use sela::preparation::cue::CapCache;
use sela::scene::{PreparedCue, RendererCapabilities};
use sela::text;
use std::sync::{Mutex, atomic::AtomicBool};

/// Pictures kept per item: far more than any pane shows at once.
const KEPT: usize = 128;

/// Everything the pictures of one item depend on. Two panes with equal looks
/// share their pictures.
#[derive(Clone)]
pub(crate) struct Look {
    item: Version,
    slides: Arc<[Slide]>,
    resolved: Arc<[fonts::Resolved]>,
    strip: Option<Arc<str>>,
    options: slides::CopyrightOptions,
    pictures: Arc<sela::element::Pictures>,
    sizing: Sizing,
    /// The output, or the monitor it will open on.
    output: Extent,
    /// The picture, in physical pixels.
    size: Extent,
}

impl PartialEq for Look {
    fn eq(&self, other: &Self) -> bool {
        // Holding the `Arc`s keeps their addresses from being reused.
        Arc::ptr_eq(&self.slides, &other.slides)
            && Arc::ptr_eq(&self.resolved, &other.resolved)
            && (self.item, self.sizing, self.output, self.size)
                == (other.item, other.sizing, other.output, other.size)
            && self.strip == other.strip
            && self.options == other.options
    }
}

impl Look {
    fn job(&self, index: usize) -> Option<CueJob> {
        Some(CueJob {
            item: self.item,
            index,
            version: slides::slide_version(self.item, index)?,
            slides: self.slides.clone(),
            resolved: self.resolved.clone(),
            extent: self.output,
            caps: RendererCapabilities {
                max_texture_dimension: 8192,
            },
            sizing: self.sizing,
            // The tile draws the background itself, under this picture.
            background: slides::color_background(background::BLACK),
            footer: self.strip.clone(),
            footer_font: self.options.font.clone(),
            footer_shown: self.options.shown_on(index),
            pictures: self.pictures.clone(),
            play: Default::default(),
        })
    }
}

type Picture = Option<Arc<gpui::RenderImage>>;

#[derive(Default)]
struct Drawn {
    /// `None` when the slide cannot be drawn.
    picture: Picture,
    /// The first file on the slide that was left out.
    missing: Option<String>,
}

pub(crate) struct SlideImages {
    /// By look, at most Preview's and Live's.
    drawn: Vec<(Look, HashMap<usize, Drawn>)>,
    /// What the panes showed in the last frame, most urgent first per pane.
    wanted: Vec<(Look, Vec<usize>)>,
    task: Option<gpui::Task<()>>,
    /// Taken back by `forget_files`, to be dropped with the next frame.
    stale: Vec<Arc<gpui::RenderImage>>,
    cap: Arc<Mutex<CapCache>>,
    scale: f32,
    /// Off in tests that do not look at pictures: an unoptimized build takes
    /// long to draw a full-size slide.
    pub(crate) enabled: bool,
}

impl Default for SlideImages {
    fn default() -> Self {
        Self {
            drawn: Vec::new(),
            wanted: Vec::new(),
            task: None,
            stale: Vec::new(),
            cap: Default::default(),
            scale: 1.,
            enabled: !cfg!(test),
        }
    }
}

impl SlideImages {
    /// Starts a frame: `scale` is the window's physical pixels per point.
    pub(crate) fn begin(&mut self, scale: f32) {
        self.scale = scale;
        self.wanted.clear();
    }

    pub(crate) fn get(&self, look: Option<&Look>, index: usize) -> Picture {
        let (_, pictures) = self.drawn.iter().find(|(l, _)| Some(l) == look)?;
        pictures.get(&index)?.picture.clone()
    }

    /// The file a slide of this item was drawn without.
    pub(crate) fn missing(&self, item: Version, index: usize) -> Option<&str> {
        let looks = self.drawn.iter().filter(|(look, _)| look.item == item);
        looks
            .filter_map(|(_, pictures)| pictures.get(&index))
            .find_map(|drawn| drawn.missing.as_deref())
    }

    /// Asks for the slides `shown` of a look, `current` first.
    fn want(&mut self, look: Look, shown: Range<usize>, current: Option<usize>) {
        let mut order: Vec<usize> = current.into_iter().filter(|i| shown.contains(i)).collect();
        order.extend(shown.filter(|index| Some(*index) != current));
        self.wanted.push((look, order));
    }

    /// The most urgent slide not drawn yet.
    fn next(&self) -> Option<(Look, usize)> {
        self.wanted.iter().find_map(|(look, order)| {
            let done = self.drawn.iter().find(|(l, _)| l == look).map(|(_, p)| p);
            order
                .iter()
                .find(|index| done.is_none_or(|p| !p.contains_key(index)))
                .map(|index| (look.clone(), *index))
        })
    }

    /// Drops pictures no pane needs any more and returns them.
    fn prune(&mut self) -> Vec<Arc<gpui::RenderImage>> {
        let mut dropped = std::mem::take(&mut self.stale);
        let wanted = &self.wanted;
        self.drawn.retain_mut(|(look, pictures)| {
            let keep = wanted.iter().any(|(l, _)| l == look);
            if !keep {
                dropped.extend(pictures.drain().filter_map(|(_, drawn)| drawn.picture));
            } else if pictures.len() > KEPT {
                pictures.retain(|index, drawn| {
                    let shown = wanted.iter().any(|(l, o)| l == look && o.contains(index));
                    if !shown {
                        dropped.extend(drawn.picture.take());
                    }
                    shown
                });
            }
            keep
        });
        dropped
    }

    /// Slides with pictures on them are drawn again.
    fn forget_files(&mut self) {
        let stale = &mut self.stale;
        for (look, pictures) in &mut self.drawn {
            pictures.retain(|index, drawn| {
                let slide = look.slides.get(*index);
                let keep = slide.is_none_or(|s| s.elements.list.iter().all(|e| e.file().is_none()));
                if !keep {
                    stale.extend(drawn.picture.take());
                }
                keep
            });
        }
    }

    fn store(&mut self, look: Look, index: usize, drawn: Drawn) {
        match self.drawn.iter_mut().find(|(l, _)| *l == look) {
            Some((_, pictures)) => {
                pictures.insert(index, drawn);
            }
            None => self.drawn.push((look, HashMap::from([(index, drawn)]))),
        }
    }
}

/// Source pixels and weights of each target pixel along one axis.
fn spans(from: u32, to: u32) -> Vec<Vec<(usize, f32)>> {
    let step = from as f32 / to as f32;
    let span = |n: u32| {
        let (start, end) = (n as f32 * step, ((n + 1) as f32 * step).min(from as f32));
        let pixels = start as u32..end.ceil() as u32;
        let share = |p: u32| (end.min((p + 1) as f32) - start.max(p as f32)).max(0.);
        pixels
            .map(|p| (p as usize, share(p) / (end - start)))
            .collect()
    };
    (0..to).map(span).collect()
}

/// The same average of straight colors, in linear light.
fn shrink_colors(pixels: &[u8], from: Extent, to: Extent) -> Vec<u8> {
    let columns = spans(from.width, to.width);
    let mut out = Vec::with_capacity(to.width as usize * to.height as usize * 4);
    for rows in spans(from.height, to.height) {
        for column in &columns {
            let mut sum = [0f32; 4];
            for &(y, tall) in &rows {
                for &(x, wide) in column {
                    let at = (y * from.width as usize + x) * 4;
                    let alpha = f32::from(pixels[at + 3]) / 255. * tall * wide;
                    for (sum, value) in sum.iter_mut().zip(&pixels[at..at + 3]) {
                        *sum += linear(*value) * alpha;
                    }
                    sum[3] += alpha;
                }
            }
            let [a, b, c, alpha] = sum;
            out.extend([a, b, c].map(|value| srgb(value / alpha.max(f32::EPSILON))));
            out.push((alpha * 255.).round() as u8);
        }
    }
    out
}

/// Average of each `to` pixel's area; `coverage` holds four bytes per pixel. The
/// last names the part of the text (`text::Layers::parts`), which has no average:
/// the one with the most ink has the pixel.
fn shrink(coverage: &[u8], from: Extent, to: Extent) -> Vec<u8> {
    let columns = spans(from.width, to.width);
    let row_bytes = from.width as usize * 4;
    let mut out = Vec::with_capacity(to.width as usize * to.height as usize * 4);
    // Three layers, then the most ink of one source pixel and its part.
    let mut sums = vec![([0f32; 3], 0f32, 255u8); to.width as usize];
    for rows in spans(from.height, to.height) {
        sums.fill(([0.; 3], 0., 255));
        for (y, weight) in rows {
            let row = coverage[y * row_bytes..][..row_bytes].as_chunks::<4>().0;
            for (sum, column) in sums.iter_mut().zip(&columns) {
                for &(x, part) in column {
                    let [fill, outline, shadow, tag] = row[x];
                    for (sum, value) in sum.0.iter_mut().zip([fill, outline, shadow]) {
                        *sum += f32::from(value) * part * weight;
                    }
                    let ink = f32::from(fill) * part * weight;
                    if ink > sum.1 {
                        (sum.1, sum.2) = (ink, tag);
                    }
                }
            }
        }
        for (layers, _, tag) in &sums {
            let [fill, outline, shadow] = layers.map(|value| value.round() as u8);
            out.extend([fill, outline, shadow, *tag]);
        }
    }
    out
}

/// A slide's text and elements as they go to the output, `size` large on nothing.
fn draw(job: CueJob, cap: &Mutex<CapCache>, size: Extent) -> Drawn {
    let output = job.extent;
    let built = {
        let mut cap = cap.lock().unwrap_or_else(|e| e.into_inner());
        job.build(&mut cap, &AtomicBool::new(false))
    };
    let Ok(built) = built else {
        return Drawn::default();
    };
    Drawn {
        picture: picture(&built.cue, output, size),
        missing: built.missing.into_iter().next(),
    }
}

fn picture(cue: &PreparedCue, output: Extent, size: Extent) -> Picture {
    let coverage = text::layers(cue).ok()?.coverage();
    let blend = compositor::Blend::of(cue);
    let pixels = if cue.sheets().iter().any(Option::is_some) {
        let whole = compositor::blend_clear(&coverage, &blend, output.width);
        shrink_colors(&whole, output, size)
    } else {
        let coverage = shrink(&coverage, output, size);
        compositor::blend_clear(&coverage, &blend, size.width)
    };
    let buffer = image::RgbaImage::from_raw(size.width, size.height, pixels)?;
    Some(Arc::new(gpui::RenderImage::new([image::Frame::new(
        buffer,
    )])))
}

impl Operator {
    /// The surface slides are drawn for: the open output, else the monitor
    /// chosen for it.
    pub(crate) fn slide_extent(&self) -> Extent {
        self.import_extent()
    }

    /// The look of an item's tiles now; `None` until its fonts are resolved.
    pub(crate) fn look(&self, item: &Item) -> Option<Look> {
        self.look_sized(item, tile_picture(self.slide_extent()))
    }

    /// The same for a picture of another size, in points.
    pub(crate) fn look_sized(&self, item: &Item, size: (f32, f32)) -> Option<Look> {
        let options = &self.settings.current.copyright;
        self.look_with(item, options, self.sizing, size)
    }

    /// The look a slide went out with.
    pub(crate) fn look_given(&self, given: &views::Given, size: (f32, f32)) -> Option<Look> {
        self.look_with(&given.item, &given.options, given.sizing, size)
    }

    fn look_with(
        &self,
        item: &Item,
        options: &slides::CopyrightOptions,
        sizing: Sizing,
        (width, height): (f32, f32),
    ) -> Option<Look> {
        let pixels = |points: f32| (points * self.slide_images.scale).round().max(1.) as u32;
        Some(Look {
            item: item.version,
            slides: item.slides.clone(),
            resolved: item.resolved.clone()?,
            strip: copyright_footer(item, options),
            options: options.clone(),
            pictures: self.pictures.clone(),
            sizing,
            output: self.slide_extent(),
            size: Extent {
                width: pixels(width),
                height: pixels(height),
            },
        })
    }

    /// Asks for the pictures of a pane's tiles in view and returns their look.
    /// Files of the profile came, went or are others now: what is on slides is
    /// read again.
    pub(crate) fn forget_pictures(&mut self) {
        self.pictures.forget();
        self.slide_images.forget_files();
    }

    pub(crate) fn want_slide_images(
        &mut self,
        look: Option<Look>,
        shown: Range<usize>,
        current: Option<usize>,
    ) -> Option<Look> {
        if self.slide_images.enabled {
            self.slide_images.want(look.clone()?, shown, current);
        }
        look
    }

    /// Draws the next missing picture. Called once both panes were built, and
    /// again when one lands.
    pub(crate) fn draw_slide_images(&mut self, cx: &mut Context<Self>) {
        if self.slide_images.task.is_some() {
            return;
        }
        let Some((look, index)) = self.slide_images.next() else {
            return;
        };
        let cap = self.slide_images.cap.clone();
        let job = look.job(index);
        let size = look.size;
        let drawing = cx
            .background_executor()
            .spawn(async move { job.map(|job| draw(job, &cap, size)).unwrap_or_default() });
        self.slide_images.task = Some(cx.spawn(async move |this, cx| {
            let drawn = drawing.await;
            let _ = this.update(cx, |this, cx| {
                let images = &mut this.slide_images;
                images.task = None;
                images.store(look, index, drawn);
                // Outside any window update: `None` reaches every window.
                for old in this.slide_images.prune() {
                    cx.drop_image(old, None);
                }
                this.draw_slide_images(cx);
                cx.notify();
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_averages_areas() {
        let extent = |width, height| Extent { width, height };
        // The last byte names a part: the most ink has the pixel.
        let ink = |ink: u8, part| [ink, ink, ink, part];
        let row = [
            ink(0, 9),
            ink(200, 1),
            ink(120, 1),
            ink(80, 2),
            ink(40, 2),
            ink(0, 9),
        ];
        let two: Vec<u8> = row.iter().chain(&row).flatten().copied().collect();
        assert_eq!(
            shrink(&two, extent(6, 2), extent(3, 1)),
            [ink(100, 1), ink(100, 1), ink(20, 2)].as_flattened()
        );
        // A step of 1.5 pixels splits the middle ones.
        let four = shrink(&two, extent(6, 2), extent(4, 1));
        assert_eq!(four[0], 67);
        assert_eq!(four.len(), 16);
    }

    /// The pictures of slides have the colors of the output.
    #[test]
    fn numbers_and_the_reference_have_their_own_color() {
        let output = Extent {
            width: 1280,
            height: 720,
        };
        let mut job = job(1, output);
        let font = |color| slides::VerseFont {
            color: Some(color),
            percent: 100,
            ..Default::default()
        };
        let slide = Slide {
            text: "888 HHH".into(),
            verse: Some(slides::Verse {
                numbers: std::iter::once(0..3).collect(),
                number_font: font([255, 0, 0]),
                reference: Some(slides::Reference {
                    text: "HHH 8:8".into(),
                    before: false,
                    side: sela::scene::Side::Indented,
                    spaced: false,
                    only: false,
                    shown: true,
                }),
                reference_font: font([0, 255, 0]),
            }),
            ..job.slides[0].clone()
        };
        job.slides = [slide].into();
        let size = Extent {
            width: 640,
            height: 360,
        };
        let drawn = draw(job, &Mutex::default(), size).picture.unwrap();
        // BGRA: the most of each color that is not hidden.
        let pixels = drawn.as_bytes(0).unwrap().as_chunks::<4>().0;
        let count = |color: [u8; 4]| pixels.iter().filter(|p| **p == color).count();
        let [red, green, white] = [[0, 0, 255, 255], [0, 255, 0, 255], [255; 4]].map(count);
        assert!(
            red > 200 && green > 200 && white > 200,
            "{red} {green} {white}"
        );
    }

    #[test]
    fn elements_have_their_own_color() {
        use sela::element::{Element, Frame, Shape};
        let output = Extent {
            width: 1280,
            height: 720,
        };
        let frame = Frame {
            left: 0,
            top: 0,
            width: 960,
            height: 540,
        };
        let mut job = job(1, output);
        let mut slide = job.slides[0].clone();
        let shape = Element::shape(Shape::Rectangle, frame);
        slide.elements.list.push(shape);
        job.slides = [slide].into();
        let size = Extent {
            width: 320,
            height: 180,
        };
        let drawn = draw(job, &Mutex::default(), size).picture.unwrap();
        let pixels = drawn.as_bytes(0).unwrap().as_chunks::<4>().0;
        // Blue, green, red: a quarter of the slide.
        assert_eq!(pixels[20 * 320 + 20], [196, 114, 68, 255]);
        assert_eq!(pixels[20 * 320 + 200][3], 0);
    }

    fn job(lines: usize, output: Extent) -> CueJob {
        let slide = Slide {
            elements: Default::default(),
            verse: None,
            label: "Verse 1".into(),
            text: vec!["A heavy lyric line to draw"; lines].join("\n"),
            format: Default::default(),
            background: None,
        };
        let resolved = fonts::Resolved::bundled(&slide.format);
        CueJob {
            item: Version {
                id: sela::storage::Id([1; 16]),
                revision: 1,
            },
            index: 0,
            version: ContentVersion { id: 1, revision: 1 },
            slides: [slide].into(),
            resolved: [resolved].into(),
            extent: output,
            caps: RendererCapabilities {
                max_texture_dimension: 8192,
            },
            sizing: Sizing::PerSlide,
            background: slides::color_background(background::BLACK),
            footer: None,
            footer_font: Default::default(),
            footer_shown: false,
            pictures: Default::default(),
            play: Default::default(),
        }
    }

    #[test]
    fn another_copyright_font_is_another_picture() {
        let job = job(
            1,
            Extent {
                width: 640,
                height: 360,
            },
        );
        let look = |font: sela::format::SlideFormat| Look {
            item: job.item,
            slides: job.slides.clone(),
            resolved: job.resolved.clone(),
            strip: Some("Signal Hymn\n(c) 2020".into()),
            options: slides::CopyrightOptions {
                font,
                ..Default::default()
            },
            pictures: job.pictures.clone(),
            sizing: job.sizing,
            output: job.extent,
            size: job.extent,
        };
        let red = sela::format::SlideFormat {
            color: Some([200, 0, 0]),
            ..Default::default()
        };
        assert!(look(red.clone()) == look(red.clone()));
        assert!(look(red.clone()) != look(Default::default()));
        assert_eq!(look(red.clone()).job(0).unwrap().footer_font, red);
    }

    /// Edges of the ink, as shares of the frame.
    fn ink(alpha: impl Fn(u32, u32) -> u8, extent: Extent) -> [f32; 4] {
        let (mut left, mut top, mut right, mut bottom) = (extent.width, extent.height, 0, 0);
        for y in 0..extent.height {
            for x in 0..extent.width {
                if alpha(x, y) > 24 {
                    (left, top) = (left.min(x), top.min(y));
                    (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
                }
            }
        }
        let share = |edge: u32, whole: u32| edge as f32 / whole as f32;
        [
            share(left, extent.width),
            share(top, extent.height),
            share(right, extent.width),
            share(bottom, extent.height),
        ]
    }

    /// The point of the picture: text sits where the output has it, at the
    /// output's size, whatever the output's shape.
    #[test]
    fn a_picture_places_text_like_the_output() {
        for (width, height, lines) in [(640, 360, 2), (640, 480, 4), (1280, 800, 1)] {
            let output = Extent { width, height };
            let size = Extent {
                width: 200,
                height: 200 * height / width,
            };
            let cue = job(lines, output)
                .build(&mut CapCache::default(), &AtomicBool::new(false))
                .unwrap()
                .cue;
            let coverage = text::layers(&cue).unwrap().coverage();
            let shown = ink(|x, y| coverage[((y * width + x) * 4) as usize], output);
            let picture = draw(job(lines, output), &Default::default(), size);
            let picture = picture.picture.unwrap();
            let pixels = picture.as_bytes(0).unwrap();
            let drawn = ink(|x, y| pixels[((y * size.width + x) * 4 + 3) as usize], size);
            for (a, b) in shown.into_iter().zip(drawn) {
                assert!(
                    (a - b).abs() < 0.02,
                    "{width}x{height}: {shown:?} {drawn:?}"
                );
            }
        }
    }

    /// `cargo test --locked --release --bin sela slide_picture_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "measurement: run in a release build on an idle machine"]
    fn slide_picture_cost() {
        for (width, height) in [(1920, 1080), (2560, 1600), (3840, 2160)] {
            let output = Extent { width, height };
            let size = Extent {
                width: 195,
                height: 195 * height / width,
            };
            let mut costs: Vec<f64> = (0..20)
                .map(|_| {
                    let job = job(4, output);
                    let started = Instant::now();
                    assert!(draw(job, &Default::default(), size).picture.is_some());
                    started.elapsed().as_secs_f64() * 1000.
                })
                .collect();
            costs.sort_by(f64::total_cmp);
            println!(
                "{width}x{height}: p50 {:.1} ms, max {:.1} ms",
                costs[10], costs[19]
            );
        }
    }
}
