//! Audience renderer process; stdin/stdout are binary protocol, never logs.
//! Bounded worker preparation and native submission. No operator/mask policy.
#[path = "audience/audio.rs"]
pub mod audio;
#[path = "audience/change.rs"]
mod change;
// Offscreen readback helpers are shared with the diagnostic examples.
#[allow(dead_code)]
#[path = "audience/compositor.rs"]
pub mod compositor;
#[path = "audience/front.rs"]
mod front;
#[path = "audience/stage.rs"]
pub mod stage;
#[path = "audience/timing.rs"]
mod timing;
#[path = "audience/video.rs"]
pub mod video;
use change::{Applied, Backdrop, Changes, Picture};
use sela::{
    alerts,
    clocks::Now,
    delivery::{Command, DeliveryError, Epoch, Lane, Outcome, Payload, RendererSession, Stamp},
    format::Margins,
    masks::Layer,
    output_place::{self, OutputPlace},
    playback::{MediaAction, MediaStatus, PlayState},
    scene::{
        ContentVersion, Extent, PreparedBackground, PreparedCue, RendererCapabilities, TextStyle,
        VideoSource,
    },
    stage::{StagePanel, Times},
    text,
    transition::Transitions,
    transport::{Frame, PipeWorkers},
};
use std::{
    collections::VecDeque,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Monitor {
    Index(usize),
    /// A device name such as `\\.\DISPLAY6`. A name that is no longer
    /// connected behaves like `FirstSecondary`, so an unplugged saved monitor
    /// never lands the audience on the operator's primary monitor.
    Named(String),
    /// First monitor that is not the primary one; never falls back to primary.
    FirstSecondary,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placement {
    Window {
        width: u32,
        height: u32,
    },
    Fullscreen(Monitor),
    /// Options › Main Output › Custom Position (M1-16a).
    At(OutputPlace),
}

pub struct Config {
    pub epoch: Epoch,
    pub backend: wgpu::Backends,
    pub title: &'static str,
    pub placement: Placement,
    /// Diagnostic self-deadline plus a hard process-exit watchdog one second later.
    pub lifetime: Option<Duration>,
    /// Send `Frame::surface` after Ready and whenever the surface extent changes.
    pub report_surface: bool,
    /// Keep presenting the applied scene after the controller's pipes fail.
    /// New commands are never admitted or presented once detached.
    pub retain_on_disconnect: bool,
    /// Stage (confidence) renderer: accepts only stage cues and draws its own
    /// clock. An audience renderer (false) refuses every stage cue, so stage
    /// content can never reach the audience (M3-02).
    pub stage: bool,
}

pub fn parse_backend(name: &str) -> Option<wgpu::Backends> {
    Some(match name {
        "gl" => wgpu::Backends::GL,
        "vulkan" => wgpu::Backends::VULKAN,
        "dx12" => wgpu::Backends::DX12,
        "metal" => wgpu::Backends::METAL,
        _ => return None,
    })
}

pub fn default_backend() -> &'static str {
    if cfg!(target_os = "windows") {
        "dx12"
    } else if cfg!(target_os = "macos") {
        "metal"
    } else {
        "vulkan"
    }
}

/// The only monitor is the operator's: an audience meant for another one takes
/// turns with the operator window. An index or a window is a developer's choice.
fn shares_monitor(stage: bool, placement: &Placement, monitors: usize) -> bool {
    let other = matches!(
        placement,
        Placement::Fullscreen(Monitor::Named(_) | Monitor::FirstSecondary)
    );
    !stage && other && monitors == 1
}

/// Position and size of a window on the desktop.
type Spot = (PhysicalPosition<i32>, PhysicalSize<u32>);

/// Operator keeps keyboard focus. winit's set_fullscreen activates the window on
/// Windows, so the output is a non-activated borderless window instead.
fn borderless(
    attributes: winit::window::WindowAttributes,
    (position, size): Spot,
) -> winit::window::WindowAttributes {
    attributes
        .with_position(position)
        .with_inner_size(size)
        .with_decorations(false)
        .with_resizable(false)
        .with_active(false)
}

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    config: wgpu::SurfaceConfiguration,
    /// Around the picture (M1-16a), and where it is drawn while there are any.
    margins: Margins,
    inset: Option<compositor::Inset>,
}
impl Gpu {
    // No readback, device wait, file work, decoding, rasterization or logging.
    /// Left and top edge and size of the picture.
    fn inside(&self) -> ([u32; 2], Extent) {
        let output = Extent {
            width: self.config.width,
            height: self.config.height,
        };
        output_place::inside(self.margins, output)
    }
    /// What slides are prepared for.
    fn extent(&self) -> Extent {
        self.inside().1
    }
    /// Draws on the output, within its margins.
    fn paint(
        &mut self,
        compositor: &compositor::Compositor,
        output: &wgpu::TextureView,
        draw: impl FnOnce(&wgpu::TextureView),
    ) {
        if self.margins == Margins::default() {
            self.inset = None;
            return draw(output);
        }
        let (corner, extent) = self.inside();
        let inset = self.inset.take().filter(|inset| inset.extent == extent);
        let inset = inset.unwrap_or_else(|| compositor.inset(extent));
        draw(&inset.view);
        compositor.submit_inset(output, &inset, corner);
        self.inset = Some(inset);
    }
}
struct Audience {
    config: Config,
    gpu: Option<Gpu>,
    pipes: PipeWorkers,
    session: RendererSession,
    start: Instant,
    /// Earliest instant the next redraw may be requested.
    next: Instant,
    /// Idle heartbeat: a static scene is re-presented only this often.
    refresh_at: Instant,
    /// Something changed that a fresh present must show; idle frames are not
    /// redrawn, so the GPU and compositor stay quiet between cues.
    redraw_wanted: bool,
    /// Wakes the event loop from the pipe and preparation threads.
    wake: EventLoopProxy<()>,
    compositor: Option<Arc<compositor::Compositor>>,
    preparation: Option<SyncSender<Frame>>,
    waiting: Option<Frame>,
    completions: Option<Receiver<Completion>>,
    caps: RendererCapabilities,
    /// Accepted commands in session order; masks carry no composition. A
    /// scene also carries its primed videos.
    ready: VecDeque<(Stamp, Option<compositor::ReadyComposition>, Videos)>,
    applied_ready: Option<Applied>,
    /// The applied scene's videos; dropping one (a scene without that video
    /// applied) stops its decoder.
    applied_videos: Videos,
    /// Set by a playback thread after it wrote a new frame.
    video_dirty: Arc<AtomicBool>,
    /// How loud videos play (M2-04); every audio output reads it.
    gain: audio::Gain,
    /// Last video report offered to the operator, and when.
    reported_media: Option<(MediaStatus, Instant)>,
    /// Stage only: accepted stage frames by stamp, the applied one, and the
    /// clock worker's slot and results.
    stage_ready: VecDeque<(Stamp, Arc<StageFrame>)>,
    stage_applied: Option<Arc<StageFrame>>,
    clock_slot: Arc<Mutex<Option<Arc<StageFrame>>>>,
    clock_results: Option<Receiver<ClockResult>>,
    logo_ready: Option<Applied>,
    /// How the picture on the output becomes the next one.
    changes: Changes,
    /// Alerts over the scene (M3-04): their worker, the drawn list waiting
    /// for its command's turn, and the one that is up.
    alert_jobs: Option<SyncSender<Frame>>,
    alert_results: Option<Receiver<AlertDrawn>>,
    /// The applied list, for the worker to keep its clocks going.
    alert_slot: Arc<Mutex<Option<Arc<alerts::AlertList>>>>,
    alerts_ready: Option<(Stamp, DrawnAlerts)>,
    alerts: Alerts,
    detached: bool,
    /// On the operator's own monitor (M1-03c): in front of its window or
    /// aside. `None` with a monitor of its own.
    front: Option<bool>,
    reported: Option<Extent>,
    resized_at: Instant,
    timing: timing::Timing,
    failure: Option<String>,
}
const SURFACE_SETTLE: Duration = Duration::from_millis(250);
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);
const IDLE_REFRESH: Duration = Duration::from_secs(1);
/// How soon the alert worker looks again for the list it has just drawn.
const ALERT_RETRY: Duration = Duration::from_millis(100);
struct Completion {
    stamp: Stamp,
    lane: Lane,
    took: Duration,
    result: Result<Prepared, PreparationFailure>,
}
/// What the alert worker has drawn.
enum AlertDrawn {
    /// The answer to one list.
    List(Stamp, Result<(Command, DrawnAlerts), PreparationFailure>),
    /// The applied list with this revision again, with the time of now.
    Tick(u64, Result<DrawnAlerts, PreparationFailure>),
}
/// One alert text on the GPU.
struct DrawnText {
    /// The text's own box; its layers reach `pad` pixels further.
    size: (u32, u32),
    pad: u32,
    layers: Vec<DrawnLayer>,
}
struct DrawnLayer {
    /// Color and percent of an effect; `None` takes the color of the text.
    paint: Option<([u8; 3], u8)>,
    /// Width and coverage, left to right.
    tiles: Vec<(u32, compositor::Tile)>,
}
/// Every text of one alert list, in list order. A text that did not change
/// is shared with the list before it.
struct DrawnAlerts {
    solid: Arc<DrawnText>,
    separator: Arc<DrawnText>,
    nursery: Vec<Arc<DrawnText>>,
    messages: Vec<Arc<DrawnText>>,
    /// Bit per message: its timer has ended.
    over: u8,
}
impl DrawnAlerts {
    fn sizes(&self) -> alerts::Sizes {
        alerts::Sizes {
            nursery: self.nursery.iter().map(|t| t.size).collect(),
            separator: self.separator.size,
            messages: self.messages.iter().map(|t| t.size).collect(),
            over: self.over,
        }
    }
}
/// The alerts of this session and how far they are.
#[derive(Default)]
struct Alerts {
    player: alerts::Player,
    drawn: Option<DrawnAlerts>,
    /// When their time last moved on.
    at: Option<Instant>,
    reported: Option<alerts::Report>,
}
impl Alerts {
    fn apply(&mut self, list: Arc<alerts::AlertList>, drawn: DrawnAlerts) {
        self.player.apply(list, drawn.sizes());
        self.drawn = Some(drawn);
    }
    /// Swaps in the texts of the list that is up, drawn again. False when
    /// another list took its place meanwhile.
    fn redrawn(&mut self, revision: u64, drawn: DrawnAlerts) -> bool {
        if self.player.list().is_none_or(|l| l.revision != revision) {
            return false;
        }
        self.player.redrawn(drawn.sizes());
        self.drawn = Some(drawn);
        true
    }
    /// Black covers alerts too, and a list drawn for another surface size
    /// waits for the operator's next one.
    fn visible(&self, layer: Layer, surface: Extent) -> bool {
        layer != Layer::Black && self.player.list().is_some_and(|l| l.extent == surface)
    }
    fn quads(&self) -> Vec<compositor::Quad<'_>> {
        let Some(drawn) = &self.drawn else {
            return Vec::new();
        };
        let mut quads = Vec::new();
        for placed in self.player.place() {
            let text = match placed.tile {
                alerts::Tile::Solid => &drawn.solid,
                alerts::Tile::Separator => &drawn.separator,
                alerts::Tile::Nursery(at) => &drawn.nursery[at],
                alerts::Tile::Message(at) => &drawn.messages[at],
            };
            let pad = text.pad as f32;
            let [left, y, width, height] = placed.rect;
            for layer in &text.layers {
                let (color, opacity) = layer.paint.unwrap_or((placed.color, placed.opacity));
                let mut x = left - pad;
                for (slice, tile) in &layer.tiles {
                    // The solid pixel is stretched over its box.
                    let share = *slice as f32 / (text.size.0 + 2 * text.pad) as f32;
                    let slice = (width + 2. * pad) * share;
                    quads.push(compositor::Quad {
                        tile,
                        rect: [x, y - pad, slice, height + 2. * pad],
                        color,
                        opacity: f32::from(opacity) / 100.,
                    });
                    x += slice;
                }
            }
        }
        quads
    }
}
type Prepared = (
    Command,
    compositor::ReadyComposition,
    Option<Arc<StageFrame>>,
    Videos,
);
/// The videos of a scene.
#[derive(Default)]
struct Videos {
    background: Option<Arc<video::Playback>>,
    /// The one among its elements.
    film: Option<Arc<video::Playback>>,
}
impl Videos {
    fn all(&self) -> impl Iterator<Item = &Arc<video::Playback>> {
        self.background.iter().chain(&self.film)
    }
    /// The one the operator's transport is for.
    fn controlled(&self) -> Option<&Arc<video::Playback>> {
        self.all().next()
    }
    /// Whether one plays, and the frames they skipped since the last call.
    fn pace(&self) -> Option<(bool, u32)> {
        let both = self.all().map(|video| video.pace());
        both.reduce(|(a, n), (b, m)| (a || b, n + m))
    }
}
/// Video report cadence while a video plays (and at once on a change).
const MEDIA_STATUS_INTERVAL: Duration = Duration::from_millis(250);
/// What a video cue's preparation needs besides the compositor.
#[derive(Clone)]
struct VideoContext {
    tools: Arc<video::ToolsCell>,
    registry: Arc<video::Registry>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// The audio output of a video with sound (M2-04).
    speaker: video::Speaker,
}
/// A stage cue's static coverage, kept so the clock worker can redraw only
/// the times on top of it.
struct StageFrame {
    cue: Arc<PreparedCue>,
    base: stage::Base,
}
/// The applied stage frame with a newer clock, prepared on the clock worker.
struct ClockFrame<R = compositor::ReadyComposition> {
    frame: Arc<StageFrame>,
    ready: R,
}
/// What the clock worker hands the event loop.
enum ClockResult<R = compositor::ReadyComposition> {
    Redraw(ClockFrame<R>),
    /// A clock upload failed: GPU state is uncertain, so the stage process
    /// ends like on any other stage upload failure (the operator reports the
    /// stage lost and Live › Show Stage Output restarts it). Never a silently
    /// frozen clock.
    Failed,
}
/// One clock worker step's outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClockStep {
    /// Nothing to redraw (no frame, no times, or these already drawn).
    Idle,
    Sent,
    /// The result slot still holds an undrained redraw; retried next tick.
    Full,
    /// The worker ends (upload failure reported, or the event loop is gone).
    Stop,
}
/// How often the clock worker checks the time; a text changes per second at
/// most.
const CLOCK_TICK: Duration = Duration::from_millis(250);
enum PreparationFailure {
    Resource,
    Upload,
}
enum Forward {
    Idle,
    Queued,
    /// Masks have nothing to prepare; the caller admits them directly.
    Mask(Frame),
    /// Alerts have their own worker.
    Alerts(Frame),
    /// Moves the window only.
    Front(Frame),
    /// Around the picture.
    Margins(Frame),
}
// One bounded backpressure slot; never admit/reject a later stamp ahead of
// already queued preparation. Retaining Frame also retains its original deadline.
// A mask can overtake the worker only on the Safety lane, which a well-behaved
// controller never shares with a scene in flight; a misbehaving one gets Stale.
// Transport commands overtake it on their own lane, which never carries a
// scene. A lane byte the frame's kind may not use is a protocol loss.
fn forward_preparation(
    jobs: &SyncSender<Frame>,
    waiting: &mut Option<Frame>,
    mut poll: impl FnMut() -> io::Result<Option<Frame>>,
) -> io::Result<Forward> {
    let frame = match waiting.take() {
        Some(frame) => frame,
        None => match poll()? {
            Some(frame) => frame,
            None => return Ok(Forward::Idle),
        },
    };
    if frame.is_front() {
        return Ok(Forward::Front(frame));
    }
    if frame.is_margins() {
        return Ok(Forward::Margins(frame));
    }
    frame.command_stamp()?;
    frame.command_lane()?;
    if frame.is_mask() {
        return Ok(Forward::Mask(frame));
    }
    if frame.is_alerts() {
        return Ok(Forward::Alerts(frame));
    }
    match jobs.try_send(frame) {
        Ok(()) => Ok(Forward::Queued),
        Err(mpsc::TrySendError::Full(frame)) => {
            *waiting = Some(frame);
            Ok(Forward::Idle)
        }
        Err(mpsc::TrySendError::Disconnected(_)) => Err(io::ErrorKind::BrokenPipe.into()),
    }
}

/// What the audience sees for a mask layer. `Some(fits)` is a prepared
/// composition and whether it matches the surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    Scene,
    SceneBackground,
    Logo,
    Black,
    /// Leave the last presented frame: never sample a wrong-extent text mask.
    Keep,
}
fn shown(layer: Layer, scene: Option<bool>, logo: Option<bool>) -> Shown {
    match (layer, scene) {
        (Layer::Black, _) => Shown::Black,
        // A Logo mask is only admitted with a logo; after a later resize the output
        // keeps it until the controller supplies one at the new extent.
        (Layer::Logo, _) => match logo {
            Some(true) => Shown::Logo,
            Some(false) => Shown::Keep,
            None => Shown::Black,
        },
        (_, None) => Shown::Black,
        (_, Some(false)) => Shown::Keep,
        (Layer::None, Some(true)) => Shown::Scene,
        (Layer::Clear, Some(true)) => Shown::SceneBackground,
    }
}
/// What is seen under `layer`; `None` keeps the last presented frame.
fn picture(
    layer: Layer,
    scene: &Option<Applied>,
    logo: &Option<Applied>,
    surface: Extent,
) -> Option<Picture> {
    let shown = shown(layer, fits(scene, surface), fits(logo, surface));
    Picture::of(layer, shown, scene.as_ref(), logo.as_ref())
}
fn fits(ready: &Option<Applied>, surface: Extent) -> Option<bool> {
    ready.as_ref().map(|applied| applied.extent == surface)
}
/// Another one once the file was written again.
fn file_version(path: &std::path::Path) -> ContentVersion {
    let file = std::fs::metadata(path).ok();
    let written = file.as_ref().and_then(|file| file.modified().ok());
    let since = written.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
    ContentVersion {
        id: since.map_or(0, |since| since.as_nanos()),
        revision: file.map_or(0, |file| file.len()),
    }
}
/// One cue's fill, outline and shadow coverage layers, prepared on this
/// worker. The 32 px inset, explicit font, alignment and no-wrap policy come
/// from the cue itself; the song editor preview shares the same layers so
/// authoring shows the audience layout. Preparation only, never a redraw.
fn prepare_frame(
    frame: Frame,
    caps: RendererCapabilities,
    compositor: &Arc<compositor::Compositor>,
    stage_role: bool,
    videos: &VideoContext,
) -> Result<Prepared, PreparationFailure> {
    let command = frame
        .into_command(Instant::now(), caps)
        .map_err(|_| PreparationFailure::Resource)?;
    let cue = command.cue().ok_or(PreparationFailure::Resource)?;
    if !admits(cue, stage_role) {
        return Err(PreparationFailure::Resource);
    }
    if stage_role {
        let cue = cue.clone();
        let (ready, frame) = prepare_stage(cue, compositor)?;
        return Ok((command, ready, Some(frame), Videos::default()));
    }
    let size = cue.extent();
    let coverage = text::layers(cue)
        .map_err(|_| PreparationFailure::Resource)?
        .coverage();
    let blend = compositor::Blend::of(cue);
    // The first frame must be on the texture before the cue can be accepted; a
    // failure rejects it and the live scene stays.
    let prime = |source: &VideoSource, extent, element, version| {
        let key = video::Key {
            source: source.clone(),
            extent,
            output: size,
            element,
            version,
        };
        video::prime(
            &videos.tools,
            &videos.registry,
            compositor,
            key,
            command.deadline(),
            videos.wake.clone(),
            &videos.speaker,
        )
        .map_err(|failure| {
            // Startup-style diagnostic on stderr; stdout stays binary.
            sela::diagnostics::stderr_line(&format!(
                "audience: video cue rejected: {}",
                failure.describe()
            ));
            PreparationFailure::Resource
        })
    };
    // One that repeats goes on over the next slide that has it, as one of a theme
    // does, unless the file was replaced meanwhile. Any other begins again on every
    // slide: the version is the slide's.
    let film = cue
        .film()
        .map(|film| {
            let version = match film.source.repeat {
                true => file_version(&film.source.path),
                false => cue.version(),
            };
            prime(&film.source, film.extent, true, version)
        })
        .transpose()?;
    let shown = film.as_ref().map(|film| film.texture());
    if let PreparedBackground::Video { version, source } = cue.background() {
        let background = prime(source, size, false, *version)?;
        let ready = compositor
            .prepare_native_video(size, background.texture(), &coverage, &blend, shown)
            .map_err(|_| PreparationFailure::Upload)?;
        let videos = Videos {
            background: Some(background),
            film,
        };
        return Ok((command, ready, None, videos));
    }
    let background = match cue.background() {
        PreparedBackground::Video { .. } => unreachable!("handled above"),
        PreparedBackground::Color(rgba) => compositor::Image {
            width: 1,
            height: 1,
            rgba,
        },
        PreparedBackground::Image { extent, rgba, .. } => compositor::Image {
            width: extent.width,
            height: extent.height,
            rgba,
        },
    };
    let ready = compositor
        .prepare_native(
            size,
            background,
            &coverage,
            &blend,
            shown,
            match cue.background() {
                PreparedBackground::Color(_) => compositor::Fit::Cover,
                PreparedBackground::Image { .. } | PreparedBackground::Video { .. } => {
                    compositor::Fit::Contain
                }
            },
        )
        .map_err(|_| PreparationFailure::Upload)?;
    let videos = Videos {
        background: None,
        film,
    };
    Ok((command, ready, None, videos))
}
/// Draws the texts of alert lists. Keeps the texts of the last list, so a
/// change of one alert draws only that one.
struct AlertPainter {
    compositor: Arc<compositor::Compositor>,
    solid: Option<Arc<DrawnText>>,
    /// Bounded by one list plus its separator.
    drawn: Vec<(AlertText, Arc<DrawnText>)>,
}
/// When the messages with timers were put up: their first list decides, so
/// sending a list again does not start a countdown over.
#[derive(Default)]
struct PutUp(Vec<(u32, Instant)>);
impl PutUp {
    /// What each message says now.
    fn read(&mut self, list: &alerts::AlertList, now: Instant, clock: Now) -> Vec<alerts::Reading> {
        let read = |message: &alerts::Message| {
            let known = self.0.iter().find(|(id, _)| *id == message.id);
            let since = known.map_or(now, |(_, since)| *since);
            if known.is_none() {
                self.0.push((message.id, now));
            }
            message.read(clock, now.saturating_duration_since(since))
        };
        list.messages.iter().map(read).collect()
    }
    /// Forgets every message that is in none of `lists`.
    fn keep(&mut self, lists: [Option<&Arc<alerts::AlertList>>; 2]) {
        let mut messages = Vec::new();
        for list in lists.into_iter().flatten() {
            messages.extend(list.messages.iter().map(|m| m.id));
        }
        self.0.retain(|(id, _)| messages.contains(id));
    }
}
/// Everything that decides the pixels of one alert text but its color.
#[derive(Clone, PartialEq)]
struct AlertText {
    text: String,
    font_size: f32,
    style: TextStyle,
    face: Option<sela::fonts::Face>,
    /// A static message: broken into lines, at most half the screen high.
    still: bool,
    /// Holds a clock: digits of one width, so the rest stays in its place.
    timed: bool,
}
impl AlertPainter {
    /// `readings`: the text of each message, in list order.
    fn paint(
        &mut self,
        list: &alerts::AlertList,
        readings: &[alerts::Reading],
    ) -> Result<DrawnAlerts, PreparationFailure> {
        const SEPARATOR: &str = ", ";
        let call = |text: &str| AlertText {
            text: text.to_owned(),
            font_size: alerts::nursery_size(list.extent),
            style: TextStyle::default(),
            face: None,
            still: false,
            timed: false,
        };
        let wanted: Vec<AlertText> = std::iter::once(call(SEPARATOR))
            .chain(list.nursery.iter().map(|n| call(&n.text)))
            .chain(
                list.messages
                    .iter()
                    .zip(readings)
                    .map(|(m, now)| AlertText {
                        text: now.text.clone(),
                        font_size: alerts::message_size(list.extent),
                        style: TextStyle {
                            color: TextStyle::default().color,
                            ..m.style
                        },
                        face: m.face.clone(),
                        still: m.display == alerts::Display::Static,
                        timed: !m.timers.is_empty(),
                    }),
            )
            .collect();
        let solid = match &self.solid {
            Some(solid) => solid.clone(),
            None => {
                let tiles = self.tiles(1, 1, &[255])?;
                let pixel = DrawnText {
                    size: (1, 1),
                    pad: 0,
                    layers: vec![DrawnLayer { paint: None, tiles }],
                };
                self.solid.insert(Arc::new(pixel)).clone()
            }
        };
        let mut texts = Vec::with_capacity(wanted.len());
        for text in &wanted {
            let known = self.drawn.iter().find(|(t, _)| t == text);
            let drawn = match known {
                Some((_, drawn)) => drawn.clone(),
                None => {
                    let drawn = Arc::new(self.draw(text, list.extent)?);
                    self.drawn.push((text.clone(), drawn.clone()));
                    drawn
                }
            };
            texts.push(drawn);
        }
        self.compositor
            .finish_tiles()
            .map_err(|_| PreparationFailure::Upload)?;
        self.drawn.retain(|(text, _)| wanted.contains(text));
        let messages = texts.split_off(1 + list.nursery.len());
        let nursery = texts.split_off(1);
        Ok(DrawnAlerts {
            solid,
            separator: texts.remove(0),
            nursery,
            messages,
            over: readings
                .iter()
                .enumerate()
                .fold(0, |bits, (at, now)| bits | u8::from(now.over) << at),
        })
    }
    fn draw(&self, text: &AlertText, extent: Extent) -> Result<DrawnText, PreparationFailure> {
        let mut spec = text::StripSpec {
            font: text
                .face
                .as_ref()
                .map_or(sela::fonts::BUNDLED_BOLD, |face| face.bytes()),
            face_index: text.face.as_ref().map_or(0, |face| face.index()),
            font_size: text.font_size,
            style: &text.style,
            scale: extent.height as f32 / sela::slides::REFERENCE_HEIGHT as f32,
            wrap: text.still.then(|| alerts::still_width(extent)),
            tabular: text.timed,
        };
        let strip = loop {
            let strip = text::strip(&text.text, &spec).map_err(|_| PreparationFailure::Resource)?;
            if !text.still || strip.height <= extent.height / 2 || spec.font_size < 10. {
                break strip;
            }
            spec.font_size *= 0.85;
        };
        let (width, height) = (strip.width + 2 * strip.pad, strip.height + 2 * strip.pad);
        let effects = [
            (
                text.style.shadow.map(|s| (s.color, s.opacity)),
                &strip.layers.shadow,
            ),
            (
                text.style.outline.map(|o| (o.color, o.opacity)),
                &strip.layers.outline,
            ),
        ];
        let mut layers = Vec::new();
        for (paint, coverage) in effects {
            if paint.is_some() {
                let tiles = self.tiles(width, height, coverage)?;
                layers.push(DrawnLayer { paint, tiles });
            }
        }
        let tiles = self.tiles(width, height, &strip.layers.fill)?;
        layers.push(DrawnLayer { paint: None, tiles });
        Ok(DrawnText {
            size: (strip.width, strip.height),
            pad: strip.pad,
            layers,
        })
    }
    fn tiles(
        &self,
        width: u32,
        height: u32,
        coverage: &[u8],
    ) -> Result<Vec<(u32, compositor::Tile)>, PreparationFailure> {
        self.compositor
            .tiles(width, height, coverage)
            .map_err(|_| PreparationFailure::Resource)
    }
}
/// Draws alert lists apart from slides, so neither waits for the other, and
/// draws the applied one again whenever one of its clocks or countdowns reads
/// differently. It runs on without the operator.
fn alert_worker(
    jobs: Receiver<Frame>,
    applied: Arc<Mutex<Option<Arc<alerts::AlertList>>>>,
    caps: RendererCapabilities,
    compositor: Arc<compositor::Compositor>,
    results: SyncSender<AlertDrawn>,
    wake: EventLoopProxy<()>,
) {
    let mut painter = AlertPainter {
        compositor,
        solid: None,
        drawn: Vec::new(),
    };
    let mut put_up = PutUp::default();
    // The list drawn last. It is applied a moment later, or never.
    let mut drawn: Option<Arc<alerts::AlertList>> = None;
    let mut said: (u64, Vec<alerts::Reading>) = Default::default();
    // Until a text may read differently; `None`: there are no timers.
    let mut due: Option<Duration> = None;
    let next = |readings: &[alerts::Reading]| readings.iter().filter_map(|r| r.next).min();
    loop {
        let job = match due {
            None => jobs.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(wait) => jobs.recv_timeout(wait),
        };
        let Ok(up) = applied.lock().map(|list| list.clone()) else {
            break;
        };
        let answer = match job {
            Ok(frame) => {
                let Ok(stamp) = frame.command_stamp() else {
                    break;
                };
                let command = frame.into_command(Instant::now(), caps);
                let result =
                    command
                        .map_err(|_| PreparationFailure::Resource)
                        .and_then(|command| {
                            let Payload::Alerts(list) = command.payload() else {
                                return Err(PreparationFailure::Resource);
                            };
                            let readings = put_up.read(list, Instant::now(), Now::local());
                            due = next(&readings).or(due);
                            let texts = painter.paint(list, &readings)?;
                            drawn = Some(list.clone());
                            said = (list.revision, readings);
                            Ok((command, texts))
                        });
                AlertDrawn::List(stamp, result)
            }
            Err(RecvTimeoutError::Timeout) => {
                let pending = drawn.as_ref().map(|l| l.revision) != up.as_ref().map(|l| l.revision);
                let Some(list) = &up else {
                    due = Some(ALERT_RETRY);
                    continue;
                };
                let readings = put_up.read(list, Instant::now(), Now::local());
                due = next(&readings).or(pending.then_some(ALERT_RETRY));
                let same = said.1.iter().map(|r| (&r.text, r.over));
                if said.0 == list.revision && same.eq(readings.iter().map(|r| (&r.text, r.over))) {
                    continue;
                }
                let result = painter.paint(list, &readings);
                said = (list.revision, readings);
                AlertDrawn::Tick(list.revision, result)
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        put_up.keep([drawn.as_ref(), up.as_ref()]);
        let fatal = matches!(
            &answer,
            AlertDrawn::List(_, Err(PreparationFailure::Upload))
                | AlertDrawn::Tick(_, Err(PreparationFailure::Upload))
        );
        if results.send(answer).is_err() {
            break;
        }
        let _ = wake.send_event(());
        if fatal {
            break;
        }
    }
}
/// Routing guard (M3-02): stage content never reaches an audience renderer,
/// and a stage renderer never shows an audience slide or logo in place of
/// the stage view. A refused cue is RenderFailed and the scene stays.
fn admits(cue: &PreparedCue, stage_role: bool) -> bool {
    cue.stage().is_some() == stage_role
}
/// Stage composition: static fields once, then the times over them.
fn prepare_stage(
    cue: Arc<PreparedCue>,
    compositor: &compositor::Compositor,
) -> Result<(compositor::ReadyComposition, Arc<StageFrame>), PreparationFailure> {
    let panel = cue.stage().ok_or(PreparationFailure::Resource)?;
    let base = stage::base(panel, cue.extent()).map_err(|_| PreparationFailure::Resource)?;
    let times = stage::local_times(panel.panel());
    let frame = Arc::new(StageFrame { cue, base });
    let ready = upload_stage(&frame, compositor, &times)?;
    Ok((ready, frame))
}
fn upload_stage(
    frame: &StageFrame,
    compositor: &compositor::Compositor,
    times: &Times,
) -> Result<compositor::ReadyComposition, PreparationFailure> {
    let panel = frame.cue.stage().ok_or(PreparationFailure::Resource)?;
    let coverage = stage::with_times(&frame.base, panel, times);
    let PreparedBackground::Color(rgba) = frame.cue.background() else {
        return Err(PreparationFailure::Resource);
    };
    compositor
        .prepare_native(
            frame.cue.extent(),
            compositor::Image {
                width: 1,
                height: 1,
                rgba,
            },
            &coverage,
            &stage::blend(),
            None,
            compositor::Fit::Cover,
        )
        .map_err(|_| PreparationFailure::Upload)
}
/// Stage only: redraws the applied stage frame when a time reads differently, off
/// the event loop. Holds one frame and sends at most one result ahead; a full
/// result slot just retries on the next tick. Ends with the event loop, or
/// after reporting an upload failure (the event loop then ends the process).
fn clock_worker(
    slot: Arc<Mutex<Option<Arc<StageFrame>>>>,
    compositor: Arc<compositor::Compositor>,
    results: SyncSender<ClockResult>,
    wake: EventLoopProxy<()>,
) {
    let mut drawn = None;
    loop {
        std::thread::sleep(CLOCK_TICK);
        let step = clock_step(
            &slot,
            &mut drawn,
            &stage::local_times,
            |frame, times| upload_stage(frame, &compositor, times),
            &results,
        );
        match step {
            ClockStep::Sent => {
                let _ = wake.send_event(());
            }
            ClockStep::Stop => {
                let _ = wake.send_event(());
                return;
            }
            ClockStep::Idle | ClockStep::Full => {}
        }
    }
}
/// One clock worker tick, apart from the thread, the GPU and the wall clock
/// (tests drive it with a fake clock and upload). `drawn` is the frame and
/// times last handed over; a `Weak` keeps a freed frame's address from
/// being mistaken for a new frame's. The clock is read only when a frame
/// with a time on it is applied.
fn clock_step<R>(
    slot: &Mutex<Option<Arc<StageFrame>>>,
    drawn: &mut Option<(std::sync::Weak<StageFrame>, Times)>,
    read: &dyn Fn(&StagePanel) -> Times,
    upload: impl FnOnce(&StageFrame, &Times) -> Result<R, PreparationFailure>,
    results: &SyncSender<ClockResult<R>>,
) -> ClockStep {
    let Some(frame) = slot.lock().ok().and_then(|slot| slot.clone()) else {
        return ClockStep::Idle;
    };
    let panel = frame.cue.stage().map(|stage| stage.panel());
    let Some(panel) = panel.filter(|panel| panel.ticks()) else {
        return ClockStep::Idle;
    };
    let times = read(panel);
    if drawn
        .as_ref()
        .is_some_and(|(weak, at)| weak.as_ptr() == Arc::as_ptr(&frame) && *at == times)
    {
        return ClockStep::Idle;
    }
    let Ok(ready) = upload(&frame, &times) else {
        // Blocks only until the event loop drains the slot; a gone event
        // loop drops the receiver and ends the send.
        let _ = results.send(ClockResult::Failed);
        return ClockStep::Stop;
    };
    let weak = Arc::downgrade(&frame);
    match results.try_send(ClockResult::Redraw(ClockFrame { frame, ready })) {
        Ok(()) => {
            *drawn = Some((weak, times));
            ClockStep::Sent
        }
        Err(mpsc::TrySendError::Full(_)) => ClockStep::Full,
        Err(mpsc::TrySendError::Disconnected(_)) => ClockStep::Stop,
    }
}
/// A clock redraw replaces the shown composition only while its frame is
/// still the applied one at the same extent; a redraw of an older frame (a
/// newer cue applied meanwhile) is dropped.
fn redraw_applies(
    applied: Option<&Arc<StageFrame>>,
    shown: Extent,
    redraw: &Arc<StageFrame>,
) -> bool {
    applied.is_some_and(|frame| Arc::ptr_eq(frame, redraw)) && shown == redraw.cue.extent()
}
/// What the event loop does with the clock worker's next result.
enum ClockPoll<R> {
    /// Nothing new this turn.
    Idle,
    /// A redraw to swap in when it still applies (`redraw_applies`).
    Swap(ClockFrame<R>),
    /// The clock can no longer advance: end the stage process with this
    /// message (the operator then shows the stage lost). A worker that
    /// reported a failed upload, or that is gone, never leaves a silently
    /// frozen clock.
    End(&'static str),
}
fn next_clock<R>(results: &Receiver<ClockResult<R>>) -> ClockPoll<R> {
    match results.try_recv() {
        Ok(ClockResult::Redraw(clock)) => ClockPoll::Swap(clock),
        Ok(ClockResult::Failed) => ClockPoll::End("stage clock upload failed"),
        Err(mpsc::TryRecvError::Empty) => ClockPoll::Idle,
        Err(mpsc::TryRecvError::Disconnected) => ClockPoll::End("stage clock worker ended"),
    }
}
impl Audience {
    fn fail(&mut self, el: &ActiveEventLoop, message: String) {
        self.failure = Some(message);
        el.exit();
    }
    /// Lost controller: exit, or (if configured) keep the applied scene and
    /// stop admitting anything, including already accepted pending commands.
    fn lose_controller(&mut self, el: &ActiveEventLoop) {
        // On the operator's own monitor nobody could take it away again.
        if self.config.retain_on_disconnect && self.front.is_none() {
            self.detached = true;
            self.ready.clear();
            self.alerts_ready = None;
            self.waiting = None;
        } else {
            el.exit();
        }
    }
    fn send(&mut self, el: &ActiveEventLoop, frame: Frame) {
        if !self.detached && self.pipes.try_send(frame).is_err() {
            self.lose_controller(el);
        }
    }
    /// Reports only a settled extent: entering fullscreen emits transient
    /// resizes on Windows, and a cue built for one would be RenderFailed.
    fn report_surface(&mut self, el: &ActiveEventLoop) {
        let Some(extent) = self.gpu.as_ref().map(Gpu::extent) else {
            return;
        };
        if self.config.report_surface
            && self.reported != Some(extent)
            && self.resized_at.elapsed() >= SURFACE_SETTLE
        {
            self.reported = Some(extent);
            self.send(el, Frame::surface(self.config.epoch, extent));
        }
    }
    fn window_attributes(
        &self,
        el: &ActiveEventLoop,
    ) -> Result<(winit::window::WindowAttributes, Option<Spot>), String> {
        let attributes = Window::default_attributes().with_title(self.config.title);
        Ok(match &self.config.placement {
            Placement::Window { width, height } => (
                attributes.with_inner_size(PhysicalSize::new(*width, *height)),
                None,
            ),
            Placement::At(place) => {
                let monitors: Vec<_> = el.available_monitors().filter_map(monitor_info).collect();
                if place.monitor(&monitors).is_none() {
                    return Err(format!("no monitor at {}", place.render()));
                }
                let spot = (
                    PhysicalPosition::new(place.x, place.y),
                    PhysicalSize::new(place.width, place.height),
                );
                (borderless(attributes, spot), Some(spot))
            }
            Placement::Fullscreen(monitor) => {
                let monitors: Vec<_> = el.available_monitors().collect();
                let primary = el.primary_monitor();
                let first_secondary = || {
                    monitors
                        .iter()
                        .find(|m| primary.as_ref() != Some(*m))
                        .cloned()
                };
                let target = match monitor {
                    _ if self.front.is_some() => monitors.first().cloned(),
                    Monitor::Index(index) => monitors.get(*index).cloned(),
                    Monitor::Named(name) => monitors
                        .iter()
                        .find(|m| m.name().as_deref() == Some(name.as_str()))
                        .cloned()
                        .or_else(first_secondary),
                    Monitor::FirstSecondary => first_secondary(),
                }
                .ok_or_else(|| match monitor {
                    Monitor::Index(index) => {
                        format!(
                            "audience monitor {index} not found ({} available)",
                            monitors.len()
                        )
                    }
                    Monitor::Named(_) | Monitor::FirstSecondary => {
                        "no secondary audience monitor".into()
                    }
                })?;
                // Startup-only provenance on stderr; stdout stays binary.
                sela::diagnostics::stderr_line(&format!(
                    "audience monitor {:?} {}x{} at {},{}",
                    target.name(),
                    target.size().width,
                    target.size().height,
                    target.position().x,
                    target.position().y
                ));
                let spot = (target.position(), target.size());
                let attributes = borderless(attributes, spot);
                let attributes = match self.front {
                    Some(_) => front::attributes(attributes),
                    None => attributes,
                };
                (attributes, Some(spot))
            }
        })
    }
}
impl ApplicationHandler for Audience {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gpu.is_some() || self.failure.is_some() {
            return;
        }
        // X11 lists a duplicated projector as a monitor in the same place.
        let mut places: Vec<(i32, i32)> = el
            .available_monitors()
            .map(|monitor| monitor.position().into())
            .collect();
        places.sort_unstable();
        places.dedup();
        let shared = front::possible(el)
            && shares_monitor(self.config.stage, &self.config.placement, places.len());
        self.front = shared.then_some(false);
        let (attributes, target) = match self.window_attributes(el) {
            Ok(attributes) => attributes,
            Err(message) => return self.fail(el, message),
        };
        let window = match el.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => return self.fail(el, format!("cannot create audience window: {error}")),
        };
        // winit sizes the window before moving it, so a target monitor with a
        // different scale factor rescales it on arrival; size it again there.
        if let Some((position, size)) = target {
            window.set_outer_position(position);
            let _ = window.request_inner_size(size);
        }
        if self.front.is_some() {
            front::quiet(&window);
        }
        // Blocking adapter/device initialization is confined to startup, before
        // Ready or any cue can enter the live session. Supervisor bounds startup.
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: self.config.backend,
            ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(el.owned_display_handle()))
        });
        let surface = match instance.create_surface(window.clone()) {
            Ok(surface) => surface,
            Err(error) => return self.fail(el, format!("cannot create surface: {error}")),
        };
        let adapter =
            match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(),
                compatible_surface: Some(&surface),
                ..Default::default()
            })) {
                Ok(adapter) => adapter,
                Err(error) => return self.fail(el, format!("no compatible adapter: {error}")),
            };
        // Startup-only provenance, before Ready/live frames; stdout stays binary.
        sela::diagnostics::stderr_line(&format!("audience adapter {:?}", adapter.get_info()));
        let (device, queue) =
            match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())) {
                Ok(pair) => pair,
                Err(error) => return self.fail(el, format!("cannot create device: {error}")),
            };
        let size = window.inner_size();
        let Some(mut config) =
            surface.get_default_config(&adapter, size.width.max(1), size.height.max(1))
        else {
            return self.fail(el, "surface unsupported by adapter".into());
        };
        let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(wgpu::TextureFormat::is_srgb)
        else {
            return self.fail(el, "native composition requires an sRGB surface".into());
        };
        config.format = format;
        surface.configure(&device, &config);
        let max = device.limits().max_texture_dimension_2d.min(8192);
        let compositor = Arc::new(compositor::Compositor::from_device(
            device.clone(),
            queue.clone(),
            adapter.get_info(),
            config.format,
        ));
        let (jobs, work) = mpsc::sync_channel::<Frame>(1);
        let (results, completions) = mpsc::sync_channel(1);
        let worker = compositor.clone();
        let wake = self.wake.clone();
        let stage_role = self.config.stage;
        let videos = {
            let (proxy, dirty) = (self.wake.clone(), self.video_dirty.clone());
            VideoContext {
                // A stage renderer never plays video: no FFmpeg lookup.
                tools: if stage_role {
                    video::ToolsCell::none()
                } else {
                    video::ToolsCell::locate_in_background()
                },
                registry: Arc::default(),
                wake: Arc::new(move || {
                    dirty.store(true, Ordering::Release);
                    let _ = proxy.send_event(());
                }),
                speaker: video::Speaker {
                    open: audio::Output::open,
                    gain: self.gain.clone(),
                },
            }
        };
        if stage_role {
            let (clock_tx, clock_rx) = mpsc::sync_channel(1);
            let (slot, painter, wake) = (
                self.clock_slot.clone(),
                compositor.clone(),
                self.wake.clone(),
            );
            if std::thread::Builder::new()
                .name("stage-clock".into())
                .spawn(move || clock_worker(slot, painter, clock_tx, wake))
                .is_err()
            {
                return self.fail(el, "cannot start stage clock worker".into());
            }
            self.clock_results = Some(clock_rx);
        }
        let spawned = std::thread::Builder::new()
            .name("audience-prepare".into())
            .spawn(move || {
                while let Ok(frame) = work.recv() {
                    let (Ok(stamp), Ok(lane)) = (frame.command_stamp(), frame.command_lane())
                    else {
                        break;
                    };
                    let started = Instant::now();
                    let result = prepare_frame(
                        frame,
                        RendererCapabilities {
                            max_texture_dimension: max,
                        },
                        &worker,
                        stage_role,
                        &videos,
                    );
                    let fatal = matches!(result, Err(PreparationFailure::Upload));
                    if results
                        .send(Completion {
                            stamp,
                            lane,
                            took: started.elapsed(),
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                    let _ = wake.send_event(());
                    if fatal {
                        break;
                    } // Never accumulate uploads after a failed GPU wait.
                }
            });
        if spawned.is_err() {
            return self.fail(el, "cannot start preparation worker".into());
        }
        // A stage renderer has no alert worker, so it refuses every list.
        if !stage_role {
            let (jobs, work) = mpsc::sync_channel::<Frame>(1);
            let (results, completions) = mpsc::sync_channel(1);
            let (painter, wake) = (compositor.clone(), self.wake.clone());
            let applied = self.alert_slot.clone();
            let caps = RendererCapabilities {
                max_texture_dimension: max,
            };
            if std::thread::Builder::new()
                .name("audience-alerts".into())
                .spawn(move || alert_worker(work, applied, caps, painter, results, wake))
                .is_err()
            {
                return self.fail(el, "cannot start alert worker".into());
            }
            self.alert_jobs = Some(jobs);
            self.alert_results = Some(completions);
        }
        self.compositor = Some(compositor);
        self.caps = RendererCapabilities {
            max_texture_dimension: max,
        };
        self.preparation = Some(jobs);
        self.completions = Some(completions);
        self.gpu = Some(Gpu {
            window,
            surface,
            device,
            config,
            margins: Margins::default(),
            inset: None,
        });
        self.resized_at = Instant::now();
        self.send(el, Frame::ready(self.config.epoch, max));
        if let Some(front) = self.front {
            self.send(el, Frame::front(self.config.epoch, front));
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(g) = self.gpu.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                g.config.width = s.width;
                g.config.height = s.height;
                g.surface.configure(&g.device, &g.config);
                self.resized_at = Instant::now();
                self.redraw_wanted = true;
            }
            WindowEvent::Occluded(false) | WindowEvent::ScaleFactorChanged { .. } => {
                self.redraw_wanted = true;
            }
            WindowEvent::RedrawRequested => self.redraw(el),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self
            .config
            .lifetime
            .is_some_and(|lifetime| self.start.elapsed() >= lifetime)
        {
            el.exit();
            return;
        }
        if self.gpu.is_none() {
            return;
        }
        if !self.detached && self.poll_session(el).is_err() {
            return;
        }
        // The stage clock keeps running even after the operator is gone.
        if self.poll_clock(el).is_err() {
            return;
        }
        self.report_surface(el);
        if self.video_dirty.swap(false, Ordering::AcqRel)
            && self.applied_videos.controlled().is_some()
        {
            self.redraw_wanted = true;
            self.timing.video_frame();
        }
        self.changes.rest(Instant::now());
        self.redraw_wanted |= self.changes.running();
        self.report_media();
        let now = Instant::now();
        let alerts_due = self.run_alerts(now);
        let settling =
            self.config.report_surface && self.gpu.as_ref().map(Gpu::extent) != self.reported;
        if self.redraw_wanted || self.session.pending().is_some() {
            self.timing.want(now);
        }
        self.timing.report(now);
        if now >= self.refresh_at {
            self.redraw_wanted = true;
        }
        let wanted = self.redraw_wanted || self.session.pending().is_some();
        if wanted && now >= self.next {
            if self.aside() {
                // Windows never paints a hidden window.
                self.redraw(el);
            } else if let Some(g) = &self.gpu {
                g.window.request_redraw();
            }
            self.next = now + FRAME_INTERVAL;
            self.refresh_at = now + IDLE_REFRESH;
        }
        let mut wake_at = if wanted {
            self.next
        } else if settling {
            now + SURFACE_SETTLE / 5
        } else {
            self.refresh_at
        };
        if let Some(due) = alerts_due {
            wake_at = wake_at.min(due.max(self.next));
        }
        if let Some(lifetime) = self.config.lifetime {
            wake_at = wake_at.min(self.start + lifetime);
        }
        el.set_control_flow(ControlFlow::WaitUntil(wake_at));
    }
    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        // A frame or a prepared cue arrived; about_to_wait polls it next.
        self.next = Instant::now();
    }
}
impl Audience {
    /// Applies the next command and draws. Aside (M1-03c) nothing is drawn:
    /// what is applied there shows when the output comes in front.
    fn redraw(&mut self, el: &ActiveEventLoop) {
        let aside = self.aside();
        let Some(g) = self.gpu.as_mut() else {
            return;
        };
        let size = g.window.inner_size();
        if size.width == 0 || size.height == 0 {
            self.timing.no_surface();
            return;
        }
        // Nothing to draw until a slide of this size comes. Vulkan never gets back
        // a frame that is taken and not presented: soon none would be left.
        let pending = !self.detached && self.session.pending().is_some();
        let (layer, surface) = (self.session.layer(), g.extent());
        let idle = picture(layer, &self.applied_ready, &self.logo_ready, surface);
        if !pending && idle.is_none() {
            self.redraw_wanted = false;
            self.changes.give_up();
            self.timing.not_shown();
            return;
        }
        let (frame, mut reconfigure) = if aside {
            self.timing.unseen();
            (None, false)
        } else {
            match g.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) => (Some(t), false),
                wgpu::CurrentSurfaceTexture::Suboptimal(t) => (Some(t), true),
                wgpu::CurrentSurfaceTexture::Outdated => {
                    self.timing.no_surface();
                    g.surface.configure(&g.device, &g.config);
                    return;
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    self.timing.no_surface();
                    return;
                }
                _ => {
                    el.exit();
                    return;
                }
            }
        };
        self.redraw_wanted = reconfigure;
        if pending {
            let stamp = self.session.pending().unwrap().stamp();
            // A mask can be presented ahead of transport commands
            // accepted before it, so take its entry by stamp.
            let Some((_, ready, videos)) = self
                .ready
                .iter()
                .position(|(s, _, _)| *s == stamp)
                .and_then(|at| self.ready.remove(at))
            else {
                el.exit();
                return;
            };
            let compositor = self.compositor.as_ref().unwrap();
            let now = Instant::now();
            let mut sent = false;
            let mut applied = None;
            let (scene, logo) = (&mut self.applied_ready, &mut self.logo_ready);
            let (alerts, changes) = (&mut self.alerts, &mut self.changes);
            let (video, gain) = (self.applied_videos.controlled(), &self.gain);
            let alerts_ready = &mut self.alerts_ready;
            let alert_slot = &self.alert_slot;
            let taken = frame.is_some();
            if let Some(ack) = self.session.present(now, |payload| {
                let mut next_layer = layer;
                match payload {
                    Payload::Scene(cue) | Payload::Logo(cue) => {
                        if cue.extent() != surface {
                            return Err(DeliveryError::RenderFailed);
                        }
                        let new = Applied {
                            extent: cue.extent(),
                            ready: ready.ok_or(DeliveryError::RenderFailed)?,
                            version: cue.version(),
                            words: change::words(cue),
                            backdrop: Backdrop::of(cue.background(), videos.background.as_ref()),
                            film: videos.film.clone().map(Backdrop::Video),
                        };
                        let is_logo = matches!(payload, Payload::Logo(_));
                        *(if is_logo { &mut *logo } else { &mut *scene }) = Some(new);
                        applied = Some(is_logo);
                    }
                    // Only the applied scene's video can be controlled;
                    // the scene itself is redrawn unchanged.
                    Payload::Media(action) => {
                        if !video.is_some_and(|video| video.command(*action)) {
                            return Err(DeliveryError::RenderFailed);
                        }
                    }
                    Payload::Level(level) => {
                        gain.store(level.gain().to_bits(), Ordering::Relaxed);
                    }
                    // Counts from the next change on.
                    Payload::Transitions(rows) => changes.rows = *rows,
                    Payload::Alerts(list) => {
                        // Refused lists leave the alerts before
                        // them up; the scene is redrawn unchanged.
                        let drawn = alerts_ready
                            .take_if(|(s, _)| *s == stamp)
                            .filter(|_| list.extent == surface);
                        let Some((_, drawn)) = drawn else {
                            return Err(DeliveryError::RenderFailed);
                        };
                        alerts.apply(list.clone(), drawn);
                        if let Ok(mut slot) = alert_slot.lock() {
                            *slot = Some(list.clone());
                        }
                    }
                    Payload::Mask(next) => {
                        if *next == Layer::Logo && fits(logo, surface) != Some(true) {
                            return Err(DeliveryError::RenderFailed);
                        }
                        next_layer = *next;
                    }
                }
                let Some(picture) = picture(next_layer, scene, logo, surface) else {
                    changes.give_up();
                    return Ok(());
                };
                let Some(frame) = frame else {
                    changes.follow(picture);
                    return Ok(());
                };
                let overlay = if alerts.visible(next_layer, surface) {
                    alerts.quads()
                } else {
                    Vec::new()
                };
                let output = frame.texture.create_view(&Default::default());
                g.paint(compositor, &output, |view| {
                    changes.submit(compositor, view, surface, picture, &overlay, now);
                });
                g.window.pre_present_notify();
                frame.present();
                sent = true;
                Ok(())
            }) {
                if sent {
                    let video = self.applied_videos.pace();
                    self.timing.shown(Instant::now(), video);
                } else {
                    self.timing.not_shown();
                }
                if ack.outcome == Outcome::Applied && applied == Some(false) {
                    // The videos start with their scene; those replaced
                    // end unless this scene shares them.
                    videos.all().for_each(|video| video.start());
                    for before in self.applied_videos.all() {
                        if !videos.all().any(|video| Arc::ptr_eq(video, before)) {
                            before.leave();
                            videos.all().for_each(|video| video.follow(before));
                        }
                    }
                    // Paused on the slide before, where it had the
                    // controls: here they are for the background. One
                    // that plays once would begin again by this.
                    if let (Some(_), Some(film)) = (&videos.background, &videos.film)
                        && film.key.source.repeat
                    {
                        film.command(MediaAction::Play);
                    }
                    self.applied_videos = videos;
                    self.reported_media = None;
                    self.apply_stage(ack.stamp);
                }
                self.send(el, Frame::acknowledgment(ack));
                // The frame was not presented, see above.
                reconfigure |= taken && !sent;
                if reconfigure && let Some(g) = &self.gpu {
                    g.surface.configure(&g.device, &g.config);
                }
                return;
            }
        } else if let Some(picture) = idle {
            let overlay = if self.alerts.visible(layer, surface) {
                self.alerts.quads()
            } else {
                Vec::new()
            };
            if let Some(frame) = frame {
                let output = frame.texture.create_view(&Default::default());
                let (compositor, changes) = (self.compositor.as_ref().unwrap(), &mut self.changes);
                g.paint(compositor, &output, |view| {
                    changes.submit(compositor, view, surface, picture, &overlay, Instant::now());
                });
                g.window.pre_present_notify();
                frame.present();
                let video = self.applied_videos.pace();
                self.timing.shown(Instant::now(), video);
            } else {
                // Aside.
                self.changes.follow(picture);
                self.timing.not_shown();
            }
        }
        if reconfigure {
            g.surface.configure(&g.device, &g.config);
        }
    }
    fn aside(&self) -> bool {
        self.front == Some(false)
    }
    /// In front of the operator window, or aside again. The newest picture is
    /// drawn before the window shows, so an older one does not flash.
    fn step(&mut self, el: &ActiveEventLoop, to_front: bool) {
        if self.front == Some(!to_front) {
            self.front = Some(to_front);
            if to_front {
                self.redraw(el);
            }
            if let Some(g) = &self.gpu {
                front::show(&g.window, to_front);
            }
            self.redraw_wanted = true;
            self.next = Instant::now();
        }
        self.send(el, Frame::front(self.config.epoch, to_front));
    }
    /// A picture of the size before stays until the operator sends one that fits.
    fn set_margins(&mut self, margins: Margins) {
        if let Some(g) = &mut self.gpu {
            g.margins = margins;
            self.redraw_wanted = true;
        }
    }
    /// Offers the applied video's state to the operator: at once when it
    /// changed state, else every `MEDIA_STATUS_INTERVAL` while it plays.
    /// Best effort through the pipe's status slot; never a receipt.
    fn report_media(&mut self) {
        if self.detached {
            return;
        }
        let (Some(video), Some(scene)) = (self.applied_videos.controlled(), self.session.applied())
        else {
            return;
        };
        let status = video.status(scene.version());
        let now = Instant::now();
        let due = match self.reported_media {
            None => true,
            Some((last, at)) => {
                last.state != status.state
                    || last.scene != status.scene
                    || (status.state == PlayState::Playing
                        && now.saturating_duration_since(at) >= MEDIA_STATUS_INTERVAL)
                    || (status.state != PlayState::Playing && last.position != status.position)
            }
        };
        if due {
            self.pipes
                .offer_status(Frame::status(self.config.epoch, status));
            self.reported_media = Some((status, now));
        }
    }
    /// Moves the alerts' time on while they can be seen, asks for a redraw
    /// when they changed and tells the operator. Runs on without one.
    /// Returns when the next change is due.
    fn run_alerts(&mut self, now: Instant) -> Option<Instant> {
        let surface = self.gpu.as_ref()?.extent();
        let last = self.alerts.at.replace(now);
        if !self.alerts.visible(self.session.layer(), surface) {
            return None;
        }
        let player = &mut self.alerts.player;
        let changed =
            player.advance(last.map_or(Duration::ZERO, |at| now.saturating_duration_since(at)));
        let moving = player.moving();
        self.redraw_wanted |= changed || moving;
        let due = if moving {
            Some(self.next)
        } else {
            player.next_change().map(|left| now + left)
        };
        let report = player.report();
        if !self.detached && self.alerts.reported != Some(report) {
            self.alerts.reported = Some(report);
            self.pipes
                .offer_status(Frame::alert_report(self.config.epoch, report));
        }
        due
    }
    /// Stage only: the scene applied with `stamp` becomes the clock's base.
    fn apply_stage(&mut self, stamp: Stamp) {
        let Some(at) = self.stage_ready.iter().position(|(s, _)| *s == stamp) else {
            return;
        };
        let frame = self.stage_ready.remove(at).map(|(_, frame)| frame);
        self.stage_ready
            .retain(|(s, _)| s.sequence > stamp.sequence);
        self.stage_applied = frame.clone();
        if let Ok(mut slot) = self.clock_slot.lock() {
            *slot = frame;
        }
    }
    /// Stage only: swaps in a clock redraw of the frame still applied
    /// (`redraw_applies`). A clock upload failure ends the process.
    fn poll_clock(&mut self, el: &ActiveEventLoop) -> Result<(), ()> {
        let Some(results) = &self.clock_results else {
            return Ok(());
        };
        let clock = match next_clock(results) {
            ClockPoll::Swap(clock) => clock,
            ClockPoll::Idle => return Ok(()),
            ClockPoll::End(message) => {
                self.fail(el, message.into());
                return Err(());
            }
        };
        let applied = self.stage_applied.as_ref();
        if let Some(scene) = &mut self.applied_ready
            && redraw_applies(applied, scene.extent, &clock.frame)
        {
            scene.ready = clock.ready;
            self.redraw_wanted = true;
        }
        Ok(())
    }
    fn accept_mask(&mut self, frame: Frame) -> sela::delivery::Acknowledgment {
        // forward_preparation already validated the stamp.
        let stamp = frame.command_stamp().unwrap();
        let Ok(lane) = frame.command_lane() else {
            return self.session.reject_preparation(stamp, Lane::Safety);
        };
        match frame.into_command(Instant::now(), self.caps) {
            Ok(command) => {
                let ack = self.session.accept(command, Instant::now());
                if ack.outcome == Outcome::Accepted
                    && !self.ready.iter().any(|(s, _, _)| *s == ack.stamp)
                {
                    self.ready.push_back((ack.stamp, None, Videos::default()));
                }
                ack
            }
            Err(_) => self.session.reject_preparation(stamp, lane),
        }
    }
    /// Hands an alert list to its worker, or refuses it: a stage renderer has
    /// none, and a controller that sends a second one early gets Busy.
    fn forward_alerts(&mut self, frame: Frame) -> Option<sela::delivery::Acknowledgment> {
        // forward_preparation already validated the stamp and lane.
        let stamp = frame.command_stamp().unwrap();
        let Some(jobs) = &self.alert_jobs else {
            return Some(self.session.reject_preparation(stamp, Lane::Alerts));
        };
        jobs.try_send(frame)
            .is_err()
            .then(|| self.session.reject_overload(stamp, Lane::Alerts))
    }
    /// Err means the event loop is exiting.
    fn poll_alerts(&mut self, el: &ActiveEventLoop) -> Result<(), ()> {
        let Some(results) = &self.alert_results else {
            return Ok(());
        };
        let Ok(drawn) = results.try_recv() else {
            return Ok(());
        };
        let (stamp, result) = match drawn {
            AlertDrawn::List(stamp, result) => (stamp, result),
            AlertDrawn::Tick(revision, Ok(drawn)) => {
                self.redraw_wanted |= self.alerts.redrawn(revision, drawn);
                return Ok(());
            }
            // The text before it stays; a new list may draw again.
            AlertDrawn::Tick(_, Err(PreparationFailure::Resource)) => return Ok(()),
            AlertDrawn::Tick(_, Err(PreparationFailure::Upload)) => {
                el.exit();
                return Err(());
            }
        };
        let ack = match result {
            Ok((command, drawn)) => {
                let ack = self.session.accept(command, Instant::now());
                if ack.outcome == Outcome::Accepted
                    && !self.ready.iter().any(|(s, _, _)| *s == ack.stamp)
                {
                    self.ready.push_back((ack.stamp, None, Videos::default()));
                    self.alerts_ready = Some((ack.stamp, drawn));
                }
                ack
            }
            Err(PreparationFailure::Resource) => {
                self.session.reject_preparation(stamp, Lane::Alerts)
            }
            Err(PreparationFailure::Upload) => {
                el.exit();
                return Err(()); // GPU uncertainty retires the session, as for slides.
            }
        };
        self.send(el, Frame::acknowledgment(ack));
        Ok(())
    }
    /// Err means the event loop is exiting.
    fn poll_session(&mut self, el: &ActiveEventLoop) -> Result<(), ()> {
        // Only completed uploads cross into the native session; failures never
        // supply a replacement. Worker FIFO plus session ordering filters stale.
        for _ in 0..2 {
            match self.completions.as_ref().unwrap().try_recv() {
                Ok(completion) => {
                    self.timing.prepared(completion.took);
                    let ack = match completion.result {
                        Ok((command, ready, frame, videos)) => {
                            let ack = self.session.accept(command, Instant::now());
                            if ack.outcome == Outcome::Accepted
                                && !self.ready.iter().any(|(s, _, _)| *s == ack.stamp)
                            {
                                self.ready.push_back((ack.stamp, Some(ready), videos));
                                if let Some(frame) = frame {
                                    // Bounded like `ready`: one per accepted command.
                                    let ready = &self.ready;
                                    self.stage_ready
                                        .retain(|(s, _)| ready.iter().any(|(r, _, _)| r == s));
                                    self.stage_ready.push_back((ack.stamp, frame));
                                }
                            }
                            ack
                        }
                        Err(PreparationFailure::Resource) => self
                            .session
                            .reject_preparation(completion.stamp, completion.lane),
                        Err(PreparationFailure::Upload) => {
                            el.exit();
                            return Err(()); // GPU uncertainty retires session, no inferred Applied.
                        }
                    };
                    self.send(el, Frame::acknowledgment(ack));
                    if self.detached {
                        return Ok(());
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    el.exit();
                    return Err(());
                }
            }
        }
        self.poll_alerts(el)?;
        if self.detached {
            return Ok(());
        }
        // Hard per-tick work limit; pipe flood cannot monopolize frame scheduling.
        for _ in 0..2 {
            match forward_preparation(
                self.preparation.as_ref().unwrap(),
                &mut self.waiting,
                || self.pipes.poll(),
            ) {
                Ok(Forward::Queued) => {}
                Ok(Forward::Idle) => break,
                Ok(Forward::Mask(frame)) => {
                    let ack = self.accept_mask(frame);
                    self.send(el, Frame::acknowledgment(ack));
                    if self.detached {
                        return Ok(());
                    }
                }
                Ok(Forward::Alerts(frame)) => {
                    if let Some(ack) = self.forward_alerts(frame) {
                        self.send(el, Frame::acknowledgment(ack));
                        if self.detached {
                            return Ok(());
                        }
                    }
                }
                Ok(Forward::Front(frame)) => {
                    if let Ok((epoch, to_front)) = frame.into_front()
                        && epoch == self.config.epoch
                    {
                        self.step(el, to_front);
                    }
                }
                Ok(Forward::Margins(frame)) => {
                    if let Ok((epoch, margins)) = frame.into_margins()
                        && epoch == self.config.epoch
                    {
                        self.set_margins(margins);
                    }
                }
                Err(_) => {
                    self.lose_controller(el);
                    return if self.detached { Ok(()) } else { Err(()) };
                }
            }
        }
        Ok(())
    }
}

/// One that has a name; whether it is the primary one is not said.
fn monitor_info(monitor: winit::monitor::MonitorHandle) -> Option<sela::settings::MonitorInfo> {
    Some(sela::settings::MonitorInfo {
        name: monitor.name()?,
        width: monitor.size().width,
        height: monitor.size().height,
        x: monitor.position().x,
        y: monitor.position().y,
        primary: false,
    })
}

struct Lister(Vec<sela::settings::MonitorInfo>);

impl ApplicationHandler for Lister {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let primary = el.primary_monitor();
        self.0 = el
            .available_monitors()
            .filter_map(|m| {
                let primary = primary.as_ref() == Some(&m);
                Some(sela::settings::MonitorInfo {
                    primary,
                    ..monitor_info(m)?
                })
            })
            .collect();
        el.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

/// Connected monitors, for `sela --list-monitors`.
pub fn list_monitors() -> Result<Vec<sela::settings::MonitorInfo>, Box<dyn std::error::Error>> {
    let mut lister = Lister(Vec::new());
    EventLoop::new()?.run_app(&mut lister)?;
    Ok(lister.0)
}

pub fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    if config.epoch.0 == 0 {
        return Err("epoch must be nonzero and never reused".into());
    }
    let start = Instant::now();
    if let Some(lifetime) = config.lifetime {
        // Hard independent diagnostic lifetime, including stuck startup/device calls.
        // No logging or graceful GPU teardown on this watchdog path. Supervisor must
        // mark any pending delivery unknown and reap; never automatically replay.
        std::thread::Builder::new()
            .name("audience-lifetime".into())
            .spawn(move || {
                std::thread::sleep(lifetime + Duration::from_secs(1));
                std::process::exit(124);
            })?;
    }
    let event_loop = EventLoop::new()?;
    let wake = event_loop.create_proxy();
    let reader_wake = wake.clone();
    let pipes = PipeWorkers::with_wake(io::stdin(), io::stdout(), move || {
        let _ = reader_wake.send_event(());
    })?;
    // The event loop only queues a timing line; this thread writes it.
    let (lines, written) = mpsc::sync_channel::<String>(1);
    std::thread::Builder::new()
        .name("audience-log".into())
        .spawn(move || {
            for line in written {
                sela::diagnostics::stderr_line(&line);
            }
        })?;
    let name = if config.stage { "stage" } else { "audience" };
    // The stage follows at once; EW has no transition for Foldback.
    let changes = Changes::new(match config.stage {
        true => Transitions::NONE,
        false => Transitions::default(),
    });
    let mut app = Audience {
        timing: timing::Timing::new(name, start, lines),
        session: RendererSession::new(config.epoch),
        config,
        gpu: None,
        pipes,
        start,
        next: start,
        refresh_at: start,
        redraw_wanted: true,
        wake,
        compositor: None,
        preparation: None,
        waiting: None,
        completions: None,
        caps: RendererCapabilities {
            max_texture_dimension: 0,
        },
        ready: VecDeque::with_capacity(4),
        applied_ready: None,
        applied_videos: Videos::default(),
        video_dirty: Arc::default(),
        gain: audio::gain(1.),
        reported_media: None,
        stage_ready: VecDeque::with_capacity(2),
        stage_applied: None,
        clock_slot: Arc::default(),
        clock_results: None,
        logo_ready: None,
        changes,
        alert_jobs: None,
        alert_results: None,
        alerts_ready: None,
        alerts: Alerts::default(),
        alert_slot: Arc::default(),
        detached: false,
        front: None,
        reported: None,
        resized_at: start,
        failure: None,
    };
    event_loop.run_app(&mut app)?;
    if let Some(line) = app.timing.line(Instant::now()) {
        sela::diagnostics::stderr_line(&line);
    }
    match app.failure {
        Some(message) => Err(message.into()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sela::{
        delivery::{Delivery, Lane},
        scene::PreparedCue,
    };

    fn frame(delivery: &mut Delivery, lane: Lane, revision: u64) -> Frame {
        let now = Instant::now();
        let cue = PreparedCue::diagnostic_color(
            ContentVersion { id: 17, revision },
            Extent {
                width: 641,
                height: 360,
            },
            [37, 59, 83, 255],
            RendererCapabilities {
                max_texture_dimension: 4096,
            },
        )
        .unwrap();
        delivery
            .submit(Arc::new(cue), lane, now, now + Duration::from_secs(3))
            .unwrap();
        let mut wire = Vec::new();
        Frame::command(&delivery.take_next().unwrap(), now)
            .unwrap()
            .write(&mut wire)
            .unwrap();
        Frame::read(wire.as_slice()).unwrap()
    }

    fn mask_frame(delivery: &mut Delivery, layer: Layer) -> Frame {
        let now = Instant::now();
        delivery
            .submit_mask(layer, now, now + Duration::from_secs(3))
            .unwrap();
        let mut wire = Vec::new();
        Frame::command(&delivery.take_next().unwrap(), now)
            .unwrap()
            .write(&mut wire)
            .unwrap();
        Frame::read(wire.as_slice()).unwrap()
    }

    fn queued(result: io::Result<Forward>) -> bool {
        matches!(result.unwrap(), Forward::Queued)
    }

    #[test]
    fn a_file_written_again_is_another_video() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Loop.mp4");
        std::fs::write(&path, b"one").unwrap();
        let first = file_version(&path);
        assert_eq!(file_version(&path), first);
        std::fs::write(&path, b"another").unwrap();
        assert_ne!(file_version(&path), first);
    }

    #[test]
    fn mask_overtakes_a_cue_waiting_for_preparation() {
        let mut delivery = Delivery::new(Epoch(83));
        let mut source = VecDeque::from([
            frame(&mut delivery, Lane::Cue, 7),
            mask_frame(&mut delivery, Layer::Black),
        ]);
        let (jobs, worker) = mpsc::sync_channel(1);
        let mut waiting = None;
        assert!(queued(forward_preparation(&jobs, &mut waiting, || Ok(
            source.pop_front()
        ))));
        let Forward::Mask(mask) =
            forward_preparation(&jobs, &mut waiting, || Ok(source.pop_front())).unwrap()
        else {
            panic!("mask must not enter the preparation queue");
        };
        assert!(waiting.is_none());
        let caps = RendererCapabilities {
            max_texture_dimension: 4096,
        };
        let mut renderer = RendererSession::new(Epoch(83));
        let mask = renderer.accept(
            mask.into_command(Instant::now(), caps).unwrap(),
            Instant::now(),
        );
        assert_eq!(mask.outcome, Outcome::Accepted);
        let applied = renderer
            .present(Instant::now(), |payload| {
                assert!(matches!(payload, Payload::Mask(Layer::Black)));
                Ok(())
            })
            .unwrap();
        assert_eq!(applied.outcome, Outcome::Applied);
        assert_eq!(renderer.layer(), Layer::Black);
        // The earlier cue is not stale: lanes are ordered independently.
        let cue = worker
            .try_recv()
            .unwrap()
            .into_command(Instant::now(), caps)
            .unwrap();
        assert_eq!(
            renderer.accept(cue, Instant::now()).outcome,
            Outcome::Accepted
        );
    }

    #[test]
    fn transport_bypasses_preparation_on_its_own_lane_and_a_wrong_lane_is_a_loss() {
        let now = Instant::now();
        let mut delivery = Delivery::new(Epoch(83));
        delivery
            .submit_media(MediaAction::Pause, now, now + Duration::from_secs(3))
            .unwrap();
        let mut wire = Vec::new();
        Frame::command(&delivery.take_next().unwrap(), now)
            .unwrap()
            .write(&mut wire)
            .unwrap();
        let mut source = VecDeque::from([
            Frame::read(wire.as_slice()).unwrap(),
            mask_frame(&mut delivery, Layer::Black),
        ]);
        let (jobs, worker) = mpsc::sync_channel(1);
        let mut waiting = None;
        let caps = RendererCapabilities {
            max_texture_dimension: 4096,
        };
        let mut renderer = RendererSession::new(Epoch(83));
        for _ in 0..2 {
            let Forward::Mask(frame) =
                forward_preparation(&jobs, &mut waiting, || Ok(source.pop_front())).unwrap()
            else {
                panic!("transport and masks never enter the preparation queue");
            };
            let ack = renderer.accept(frame.into_command(now, caps).unwrap(), now);
            assert_eq!(ack.outcome, Outcome::Accepted, "one slot per lane");
        }
        // The Pause was accepted first; Black is presented ahead of it.
        let first = renderer.present(now, |_| Ok(())).unwrap();
        assert_eq!((first.stamp.sequence, first.outcome), (2, Outcome::Applied));
        assert_eq!(renderer.layer(), Layer::Black);
        // MEDIA with the previous revision's Safety byte, or an unknown
        // byte, retires the controller pipe before anything is admitted.
        for lane in [1, 3] {
            let mut old = wire.clone();
            old[8 + 24] = lane;
            let mut frame = Some(Frame::read(old.as_slice()).unwrap());
            assert!(
                forward_preparation(&jobs, &mut waiting, || Ok(frame.take())).is_err(),
                "lane byte {lane}"
            );
        }
        assert!(waiting.is_none());
        assert!(worker.try_recv().is_err());
    }

    #[test]
    fn only_an_audience_without_another_monitor_shares_the_operators() {
        let on = |monitor| Placement::Fullscreen(monitor);
        for placement in [
            on(Monitor::FirstSecondary),
            on(Monitor::Named("gone".into())),
        ] {
            assert!(shares_monitor(false, &placement, 1));
            assert!(!shares_monitor(false, &placement, 2));
            assert!(!shares_monitor(true, &placement, 1), "the stage");
        }
        assert!(!shares_monitor(false, &on(Monitor::Index(0)), 1));
        let place = OutputPlace::parse("0,0,1280,720").unwrap();
        assert!(!shares_monitor(false, &Placement::At(place), 1));
    }

    #[test]
    fn front_passes_a_slide_that_waits_for_preparation() {
        let mut delivery = Delivery::new(Epoch(83));
        let (jobs, _worker) = mpsc::sync_channel(1);
        let mut waiting = None;
        let mut source = VecDeque::from([
            frame(&mut delivery, Lane::Cue, 1),
            Frame::front(Epoch(83), true),
        ]);
        let mut next = || forward_preparation(&jobs, &mut waiting, || Ok(source.pop_front()));
        assert!(matches!(next(), Ok(Forward::Queued)));
        assert!(matches!(next(), Ok(Forward::Front(_))));
    }

    #[test]
    fn layers_never_show_text_under_a_mask_or_a_wrong_extent() {
        use Shown::*;
        let all = [Layer::None, Layer::Clear, Layer::Black, Layer::Logo];
        for scene in [None, Some(false), Some(true)] {
            for logo in [None, Some(false), Some(true)] {
                for layer in all {
                    let got = shown(layer, scene, logo);
                    assert!(got != Scene || (layer == Layer::None && scene == Some(true)));
                    assert!(got != Logo || (layer == Layer::Logo && logo == Some(true)));
                    assert!(got != Keep || layer != Layer::Black);
                    if layer == Layer::Black {
                        assert_eq!(got, Black);
                    }
                }
            }
        }
        assert_eq!(shown(Layer::Clear, Some(true), None), SceneBackground);
        assert_eq!(shown(Layer::Clear, None, None), Black);
        assert_eq!(shown(Layer::Clear, Some(false), Some(true)), Keep);
        assert_eq!(shown(Layer::Logo, Some(true), Some(false)), Keep);
        assert_eq!(shown(Layer::Logo, Some(true), None), Black);
    }

    #[test]
    fn operator_slide_cues_fit_the_audience_text_preparer() {
        let caps = RendererCapabilities {
            max_texture_dimension: 8192,
        };
        let texts = [
            "One".to_string(),
            "First original line\nSecond original line".to_string(),
            "W".repeat(48),
            "WWWW MMMM\n".repeat(31) + "WWWW MMMM",
            "Café a\u{301} déjà vu — \u{201c}quoted\u{201d}".to_string(),
        ];
        let mut formats = Vec::new();
        for bold in [None, Some(false), Some(true)] {
            for italic in [None, Some(false), Some(true)] {
                formats.push(sela::format::SlideFormat {
                    bold,
                    italic,
                    underline: Some(bold == Some(true)),
                    ..sela::format::SlideFormat::default()
                });
            }
        }
        formats.push(sela::format::SlideFormat {
            bold: Some(true),
            italic: Some(true),
            underline: Some(true),
            color: Some([255, 255, 0]),
            outline: Some(sela::format::Outline {
                enabled: true,
                color: [0, 0, 0],
                size: 4,
                opacity: 100,
                edge: Default::default(),
            }),
            shadow: Some(sela::format::Shadow {
                enabled: true,
                color: [0, 0, 0],
                angle: 315,
                offset: 12,
                blur: 8,
                opacity: 100,
            }),
            ..sela::format::SlideFormat::default()
        });
        for (width, height) in [
            (640, 360),
            (1280, 720),
            (1920, 1080),
            (2560, 1600),
            (4160, 2160),
        ] {
            let extent = Extent { width, height };
            for text in &texts {
                for format in &formats {
                    let slide = sela::slides::Slide {
                        elements: Default::default(),
                        verse: None,
                        label: String::new(),
                        text: text.clone(),
                        format: format.clone(),
                        background: None,
                    };
                    let version = ContentVersion { id: 1, revision: 1 };
                    let resolved = sela::fonts::Resolved::bundled(&slide.format);
                    let cue = sela::slides::cue(
                        version,
                        &slide,
                        &resolved,
                        extent,
                        caps,
                        None,
                        sela::slides::color_background([0, 0, 0]),
                    )
                    .unwrap();
                    text::layers(&cue)
                        .unwrap_or_else(|e| panic!("{width}x{height} {text:?}: {e:?}"));
                }
            }
        }
    }

    /// Text preparation cost at the raised size limit. Run with
    /// `cargo test --release --bin sela large_text_preparation_time -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing measurement, not a pass/fail check"]
    fn large_text_preparation_time() {
        let caps = RendererCapabilities {
            max_texture_dimension: 8192,
        };
        let texts = [
            "Amen",
            "First original line\nSecond original line",
            "One original line\ntwo original lines\nthree original lines\nfour original lines",
        ];
        for (width, height) in [(2560, 1600), (3840, 2160)] {
            let extent = Extent { width, height };
            for text in texts {
                let slide = sela::slides::Slide {
                    elements: Default::default(),
                    verse: None,
                    label: String::new(),
                    text: text.into(),
                    format: sela::format::SlideFormat::default(),
                    background: None,
                };
                let version = ContentVersion { id: 1, revision: 1 };
                let resolved = sela::fonts::Resolved::bundled(&slide.format);
                let cue = sela::slides::cue(
                    version,
                    &slide,
                    &resolved,
                    extent,
                    caps,
                    None,
                    sela::slides::color_background([0, 0, 0]),
                )
                .unwrap();
                let mut runs: Vec<Duration> = (0..20)
                    .map(|_| {
                        let start = Instant::now();
                        text::layers(&cue).unwrap();
                        start.elapsed()
                    })
                    .collect();
                runs.sort();
                println!(
                    "{width}x{height} {} lines {}px: p50 {:.1} ms, max {:.1} ms",
                    text.lines().count(),
                    cue.text().unwrap().font_size(),
                    runs[10].as_secs_f64() * 1e3,
                    runs[19].as_secs_f64() * 1e3,
                );
            }
        }
    }

    #[test]
    fn each_renderer_admits_only_its_own_cue_kind() {
        let caps = RendererCapabilities {
            max_texture_dimension: 4096,
        };
        let extent = Extent {
            width: 640,
            height: 360,
        };
        let slide = PreparedCue::diagnostic_color(
            ContentVersion { id: 1, revision: 1 },
            extent,
            [0, 0, 0, 255],
            caps,
        )
        .unwrap();
        let stage = PreparedCue::for_stage(
            ContentVersion { id: 2, revision: 1 },
            extent,
            sela::stage::BACKGROUND,
            sela::stage::StagePanel {
                message: "Private note".into(),
                ..Default::default()
            },
            (
                ContentVersion { id: 3, revision: 1 },
                Arc::from(sela::fonts::BUNDLED),
                0,
            ),
            caps,
        )
        .unwrap();
        assert!(admits(&slide, false) && !admits(&slide, true));
        assert!(admits(&stage, true) && !admits(&stage, false));
    }

    #[test]
    fn the_longest_message_is_drawn_and_unchanged_texts_are_reused() {
        let compositor = match compositor::Compositor::shared() {
            Ok(compositor) => compositor,
            Err(error) => {
                assert!(std::env::var_os("SELA_REQUIRE_GPU").is_none(), "{error}");
                eprintln!("no GPU adapter ({error})");
                return;
            }
        };
        let mut painter = AlertPainter {
            compositor,
            solid: None,
            drawn: Vec::new(),
        };
        let clock = Now {
            unix_ms: 0,
            second: 0,
        };
        let read = |list: &alerts::AlertList| PutUp::default().read(list, Instant::now(), clock);
        let extent = Extent {
            width: 3840,
            height: 2160,
        };
        let message = |id, text: String| alerts::Message::simple(id, text, [255; 3]);
        let long = "W".repeat(alerts::MAX_MESSAGE_CHARS);
        let mut list = alerts::AlertList {
            revision: 1,
            extent,
            look: Default::default(),
            nursery: Vec::new(),
            messages: vec![message(1, long)],
            hidden: false,
            jump: None,
        };
        assert!(list.is_valid());
        let first = painter.paint(&list, &read(&list)).ok().expect("drawn");
        let text = &first.messages[0];
        // 200 wide letters of 119 pixels.
        assert!((20_000..30_000).contains(&text.size.0), "{:?}", text.size);
        let sum: u32 = text.layers[0].tiles.iter().map(|(width, _)| *width).sum();
        assert_eq!(sum, text.size.0 + 2 * text.pad);

        // One more message in front: only the new text is drawn.
        list.messages.insert(0, message(2, "New".into()));
        let second = painter.paint(&list, &read(&list)).ok().expect("drawn");
        assert!(Arc::ptr_eq(&second.messages[1], &first.messages[0]));
        list.messages.pop();
        painter.paint(&list, &read(&list)).ok().expect("drawn");
        assert_eq!(painter.drawn.len(), 2, "the separator and one message");

        // Standing still, the same text is broken and made smaller to fit.
        list.messages[0].display = alerts::Display::Static;
        list.messages[0].text = "W".repeat(alerts::MAX_MESSAGE_CHARS);
        let still = painter.paint(&list, &read(&list)).ok().expect("drawn");
        let (width, height) = still.messages[0].size;
        assert!(width as f32 <= alerts::still_width(extent), "{width}");
        assert!(height > 200 && height <= extent.height / 2, "{height}");
    }

    #[test]
    fn a_countdown_runs_on_when_its_list_is_sent_again() {
        use sela::clocks::{Format, Target, Timer};
        let message = |id| alerts::Message {
            passes: None,
            timers: vec![Timer::Countdown {
                target: Target::After(60),
                format: Format::MinutesSeconds,
                overrun: false,
            }],
            until: Some(0),
            ..alerts::Message::simple(id, alerts::MARK.into(), [255; 3])
        };
        let list = |ids: &[u32]| {
            Arc::new(alerts::AlertList {
                revision: 1,
                extent: Extent {
                    width: 640,
                    height: 360,
                },
                look: Default::default(),
                nursery: Vec::new(),
                messages: ids.iter().map(|id| message(*id)).collect(),
                hidden: false,
                jump: None,
            })
        };
        let clock = Now {
            unix_ms: 0,
            second: 0,
        };
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut put_up = PutUp::default();
        let mut says = |list: &alerts::AlertList, seconds| -> Vec<String> {
            let readings = put_up.read(list, after(seconds), clock);
            readings.into_iter().map(|r| r.text).collect()
        };
        assert_eq!(says(&list(&[1]), 0), ["01:00"]);
        // Another message in front starts its own; the first goes on.
        assert_eq!(says(&list(&[2, 1]), 10), ["01:00", "00:50"]);
        assert_eq!(says(&list(&[2, 1]), 15), ["00:55", "00:45"]);
        // One that is drawn but not up yet is not forgotten either.
        put_up.keep([Some(&list(&[2])), Some(&list(&[1]))]);
        assert_eq!(put_up.0.len(), 2);
        put_up.keep([Some(&list(&[2])), None]);
        let readings = put_up.read(&list(&[2]), after(70), clock);
        assert_eq!(
            (readings[0].text.as_str(), readings[0].over),
            ("00:00", true)
        );
        assert_eq!(put_up.0.len(), 1);
    }

    #[test]
    fn backend_names_are_explicit() {
        assert_eq!(parse_backend("dx12"), Some(wgpu::Backends::DX12));
        assert_eq!(parse_backend("vulkan"), Some(wgpu::Backends::VULKAN));
        assert_eq!(parse_backend("auto"), None);
        assert!(parse_backend(default_backend()).is_some());
    }

    #[test]
    fn backpressured_preparation_keeps_earlier_cue_and_safety_in_order() {
        for lanes in [[Lane::Cue, Lane::Safety], [Lane::Safety, Lane::Cue]] {
            let mut delivery = Delivery::new(Epoch(83));
            let mut source = VecDeque::from([
                frame(&mut delivery, lanes[0], 7),
                frame(&mut delivery, lanes[1], 29),
            ]);
            let mut renderer = RendererSession::new(Epoch(83));
            let (jobs, worker) = mpsc::sync_channel(1);
            let mut waiting = None;
            // Deliberately withhold the worker receive: second legal lane must
            // backpressure, not advance consumed past the queued first stamp.
            assert!(queued(forward_preparation(&jobs, &mut waiting, || Ok(
                source.pop_front()
            ))));
            assert!(!queued(forward_preparation(&jobs, &mut waiting, || Ok(
                source.pop_front()
            ))));
            assert_eq!(
                waiting.as_ref().unwrap().command_stamp().unwrap().sequence,
                2
            );
            for _ in 0..10 {
                assert!(!queued(forward_preparation(&jobs, &mut waiting, || {
                    panic!("must not drain pipe while full")
                })));
            }
            for revision in [7, 29] {
                let command = worker
                    .try_recv()
                    .unwrap()
                    .into_command(
                        Instant::now(),
                        RendererCapabilities {
                            max_texture_dimension: 4096,
                        },
                    )
                    .unwrap();
                let accepted = renderer.accept(command, Instant::now());
                assert_eq!(accepted.outcome, Outcome::Accepted);
                assert!(delivery.acknowledge(accepted, Instant::now()));
                let applied = renderer
                    .present(Instant::now(), |payload| {
                        assert_eq!(payload.cue().unwrap().version().revision, revision);
                        Ok(())
                    })
                    .unwrap();
                assert!(delivery.acknowledge(applied, Instant::now()));
                if revision == 7 {
                    assert!(queued(forward_preparation(&jobs, &mut waiting, || {
                        panic!("retained frame comes first")
                    })));
                }
            }
            assert!(waiting.is_none());
            assert_eq!(renderer.applied().unwrap().version().revision, 29);
            assert_eq!(
                delivery.live(),
                sela::delivery::LiveState::Confirmed(ContentVersion {
                    id: 17,
                    revision: 29
                })
            );
        }
    }

    #[test]
    fn retained_preparation_keeps_deadline_and_worker_disconnect_is_fatal() {
        let mut delivery = Delivery::new(Epoch(83));
        let first = frame(&mut delivery, Lane::Cue, 7);
        let second = frame(&mut delivery, Lane::Safety, 29);
        let (jobs, worker) = mpsc::sync_channel(1);
        jobs.try_send(first).ok().unwrap();
        let mut waiting = Some(second);
        assert!(!queued(forward_preparation(&jobs, &mut waiting, || {
            panic!("no new input")
        })));
        worker.try_recv().unwrap();
        assert!(queued(forward_preparation(&jobs, &mut waiting, || {
            panic!("no new input")
        })));
        let later = Instant::now() + Duration::from_secs(6);
        let command = worker
            .try_recv()
            .unwrap()
            .into_command(
                later,
                RendererCapabilities {
                    max_texture_dimension: 4096,
                },
            )
            .unwrap();
        let mut renderer = RendererSession::new(Epoch(83));
        assert_eq!(
            renderer.accept(command, later).outcome,
            Outcome::Rejected(DeliveryError::TimedOut)
        );
        assert!(renderer.pending().is_none());
        drop(worker);
        let mut other = Delivery::new(Epoch(97));
        waiting = Some(frame(&mut other, Lane::Cue, 41));
        assert_eq!(
            forward_preparation(&jobs, &mut waiting, || panic!("no new input"))
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::BrokenPipe
        );
    }

    /// A stage frame as the preparation worker keeps it (no GPU involved).
    fn stage_frame(clock: bool, extent: Extent) -> Arc<StageFrame> {
        let cue = Arc::new(
            PreparedCue::for_stage(
                ContentVersion { id: 5, revision: 1 },
                extent,
                sela::stage::BACKGROUND,
                sela::stage::StagePanel {
                    current_label: "Signal Hymn · Verse 1".into(),
                    current: "First original line".into(),
                    clock: clock.then(Default::default),
                    show_next: true,
                    ..Default::default()
                },
                (
                    ContentVersion { id: 9, revision: 1 },
                    Arc::from(sela::fonts::BUNDLED),
                    0,
                ),
                RendererCapabilities {
                    max_texture_dimension: 4096,
                },
            )
            .unwrap(),
        );
        let base = stage::base(cue.stage().unwrap(), extent).unwrap();
        Arc::new(StageFrame { cue, base })
    }

    const STAGE_EXTENT: Extent = Extent {
        width: 640,
        height: 360,
    };

    /// The fake upload: the clock text it was asked to draw.
    fn drew(_: &StageFrame, times: &Times) -> Result<String, PreparationFailure> {
        Ok(times.clock.clone())
    }

    fn at(clock: &str) -> Times {
        Times {
            clock: clock.into(),
            ..Times::default()
        }
    }

    fn redrawn(results: &Receiver<ClockResult<String>>) -> Option<(Arc<StageFrame>, String)> {
        match results.try_recv() {
            Ok(ClockResult::Redraw(clock)) => Some((clock.frame, clock.ready)),
            Ok(ClockResult::Failed) => panic!("unexpected failure"),
            Err(_) => None,
        }
    }

    #[test]
    fn the_clock_redraws_once_per_minute_and_retries_a_full_slot() {
        let slot = Mutex::new(None);
        let (results, received) = mpsc::sync_channel(1);
        let mut drawn = None;
        let now = std::cell::RefCell::new("10:41".to_owned());
        let clock = |_: &StagePanel| at(&now.borrow());
        // Nothing applied yet, then a frame with the clock off: idle, and the
        // clock is not even read.
        assert_eq!(
            clock_step(&slot, &mut drawn, &clock, drew, &results),
            ClockStep::Idle
        );
        *slot.lock().unwrap() = Some(stage_frame(false, STAGE_EXTENT));
        assert_eq!(
            clock_step(&slot, &mut drawn, &|_| unreachable!(), drew, &results),
            ClockStep::Idle
        );

        let frame = stage_frame(true, STAGE_EXTENT);
        *slot.lock().unwrap() = Some(frame.clone());
        assert_eq!(
            clock_step(&slot, &mut drawn, &clock, drew, &results),
            ClockStep::Sent
        );
        // Same frame, same minute: nothing new.
        assert_eq!(
            clock_step(&slot, &mut drawn, &clock, drew, &results),
            ClockStep::Idle
        );
        // The minute changes while the first redraw is still undrained: the
        // slot is full and the tick is retried, not lost.
        *now.borrow_mut() = "10:42".into();
        assert_eq!(
            clock_step(&slot, &mut drawn, &clock, drew, &results),
            ClockStep::Full
        );
        let (first, text) = redrawn(&received).unwrap();
        assert!(Arc::ptr_eq(&first, &frame));
        assert_eq!(text, "10:41");
        assert_eq!(
            clock_step(&slot, &mut drawn, &clock, drew, &results),
            ClockStep::Sent
        );
        assert_eq!(redrawn(&received).unwrap().1, "10:42");
        // A newly applied frame is redrawn even within the same minute.
        *slot.lock().unwrap() = Some(stage_frame(true, STAGE_EXTENT));
        assert_eq!(
            clock_step(&slot, &mut drawn, &clock, drew, &results),
            ClockStep::Sent
        );
        assert!(!Arc::ptr_eq(&redrawn(&received).unwrap().0, &frame));
        // The event loop gone: the worker ends.
        drop(received);
        *now.borrow_mut() = "10:43".into();
        assert_eq!(
            clock_step(&slot, &mut drawn, &clock, drew, &results),
            ClockStep::Stop
        );
    }

    #[test]
    fn a_clock_upload_failure_is_reported_never_a_silent_freeze() {
        let slot = Mutex::new(Some(stage_frame(true, STAGE_EXTENT)));
        let (results, received) = mpsc::sync_channel(1);
        let mut drawn = None;
        let failing = |_: &StageFrame, _: &Times| -> Result<String, PreparationFailure> {
            Err(PreparationFailure::Upload)
        };
        assert_eq!(
            clock_step(&slot, &mut drawn, &|_| at("10:41"), failing, &results),
            ClockStep::Stop
        );
        // Review finding (stage-display round 2): the event loop's reading
        // of that report ends the process instead of ignoring it.
        assert!(matches!(
            next_clock(&received),
            ClockPoll::End("stage clock upload failed")
        ));
        assert!(matches!(next_clock(&received), ClockPoll::Idle));
        // A worker that is gone (it stopped, or panicked) also ends the
        // stage instead of leaving the last minute on screen.
        drop(results);
        assert!(matches!(
            next_clock(&received),
            ClockPoll::End("stage clock worker ended")
        ));
    }

    #[test]
    fn the_event_loop_swaps_in_a_redraw_the_worker_sent() {
        let slot = Mutex::new(Some(stage_frame(true, STAGE_EXTENT)));
        let (results, received) = mpsc::sync_channel(1);
        let mut drawn = None;
        assert!(matches!(next_clock(&received), ClockPoll::Idle));
        assert_eq!(
            clock_step(&slot, &mut drawn, &|_| at("10:41"), drew, &results),
            ClockStep::Sent
        );
        let ClockPoll::Swap(clock) = next_clock(&received) else {
            panic!("a redraw was sent");
        };
        assert_eq!(clock.ready, "10:41");
        assert!(matches!(next_clock(&received), ClockPoll::Idle));
    }

    #[test]
    fn a_redraw_of_an_older_frame_never_replaces_the_applied_one() {
        let older = stage_frame(true, STAGE_EXTENT);
        let applied = stage_frame(true, STAGE_EXTENT);
        assert!(redraw_applies(Some(&applied), STAGE_EXTENT, &applied));
        assert!(!redraw_applies(Some(&applied), STAGE_EXTENT, &older));
        assert!(!redraw_applies(None, STAGE_EXTENT, &applied));
        // The surface was resized since: the redraw is for the old extent.
        let resized = Extent {
            width: 960,
            height: 540,
        };
        assert!(!redraw_applies(Some(&applied), resized, &applied));
    }
}
