//! Video playback inside the renderer process (M2-02/M2-03): the background of a
//! slide, and the video among its elements (M4-01a).
//!
//! [`prime`] runs on the preparation worker: it starts a supervised FFmpeg
//! decoder for the cue's video, waits (bounded by the cue's deadline) for
//! the first frame and uploads it into a texture the composition samples.
//! Only then can the cue be accepted, so a video that does not open, is
//! damaged or is too slow never replaces the live scene: the worker rejects
//! the cue instead. A primed [`Playback`] stands on its first frame until
//! its scene is applied ([`Playback::start`]); its own thread then presents
//! decoded frames at their timestamps by writing them into the same texture
//! and waking the event loop, so the redraw only encodes a pass over
//! existing bindings (no decode, upload or file work on the frame path).
//!
//! A video may be set to play a part of itself (`playback::Clip`). Everything
//! here then counts from the start of the part; only what goes to FFmpeg
//! counts from the start of the file ([`Source`], [`Sound::decode`]).
//!
//! Masks never touch the playback: under Black or Logo the video runs on
//! (UNOBSERVED best guess for EW8-OBS-006), under Clear it shows without
//! text. Dropping the last handle stops the thread and kills FFmpeg without
//! waiting.
use super::{audio, compositor::Compositor};
use sela::{
    media::{
        audio::{AudioDecoder, DecodeState, Span},
        decode::{DecodeEvent, DecodeOptions, Decoder, Fit, Tools, VideoFrame},
    },
    playback::{AudioState, MediaAction, MediaStatus, PlayState, Timeline, Wanted},
    scene::{ContentVersion, Extent, VideoSource},
};
use std::{
    sync::{Arc, Condvar, Mutex, OnceLock, Weak},
    time::{Duration, Instant},
};

/// Decoded frames a playback may hold ahead of the presented one.
const QUEUE_FRAMES: usize = 4;
/// A restart's first frame must arrive within this.
const REOPEN_TIMEOUT: Duration = Duration::from_secs(5);
/// Margin kept before the cue's deadline, so the rejection receipt itself
/// still arrives in time.
const DEADLINE_MARGIN: Duration = Duration::from_millis(150);
/// How long before the end of a part that repeats its next round is opened, so
/// that its first frame is there in time.
const AHEAD: Duration = Duration::from_secs(2);
/// Longest wait between clock checks while playing.
const TICK: Duration = Duration::from_millis(10);
/// Idle wait while paused, primed or ended (commands wake it at once).
const IDLE: Duration = Duration::from_millis(200);

/// Why a video cue could not be prepared; the scene is never replaced.
#[derive(Debug)]
pub enum Failure {
    /// No usable FFmpeg in this process (missing, GPL or nonfree build).
    Unavailable,
    /// The decoder failed before the first frame (missing, damaged,
    /// unsupported, no video).
    Decode(sela::media::MediaError),
    /// The first frame did not arrive before the cue's deadline.
    TimedOut,
    /// The first frame could not be uploaded.
    Upload,
}

impl Failure {
    /// A diagnostic line for the renderer's stderr (never file contents).
    pub fn describe(&self) -> String {
        match self {
            Self::Unavailable => "no usable FFmpeg".into(),
            Self::Decode(error) => error.to_string(),
            Self::TimedOut => "the first frame missed the cue deadline".into(),
            Self::Upload => "the first frame could not be uploaded".into(),
        }
    }
}

/// FFmpeg as located by this renderer process (the operator's rules and
/// environment, `ffmpeg::locate`), found once on its own thread at start.
pub struct ToolsCell(OnceLock<Option<Tools>>);

impl ToolsCell {
    pub fn locate_in_background() -> Arc<Self> {
        let cell = Arc::new(Self(OnceLock::new()));
        let fill = cell.clone();
        let spawned = std::thread::Builder::new()
            .name("audience-media-locate".into())
            .spawn(move || {
                let tools = sela::media::ffmpeg::locate()
                    .ok()
                    .map(|located| Tools::from(&located));
                let _ = fill.0.set(tools);
            });
        if spawned.is_err() {
            let _ = cell.0.set(None);
        }
        cell
    }

    /// A renderer that never plays video (the stage).
    pub fn none() -> Arc<Self> {
        Self::ready(None)
    }

    pub fn ready(tools: Option<Tools>) -> Arc<Self> {
        let cell = Arc::new(Self(OnceLock::new()));
        let _ = cell.0.set(tools);
        cell
    }

    /// The tools once located, waiting up to `deadline` for the locate.
    fn wait(&self, deadline: Instant) -> Option<Tools> {
        loop {
            if let Some(tools) = self.0.get() {
                return tools.clone();
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// What makes two cues play the same video: they can share one playback,
/// so moving to the next slide over the same background keeps it running.
#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    pub source: VideoSource,
    pub extent: Extent,
    /// Of the whole picture.
    pub output: Extent,
    /// An element of a slide: bars of Maintain let through what is below.
    pub element: bool,
    pub version: ContentVersion,
}

struct Inner {
    timeline: Timeline,
    wanted: Wanted,
    /// Another scene took its place and it is only seen going. Silent, and
    /// not to be shared: the same video sent again starts from the beginning.
    left: bool,
    stop: bool,
    /// Time of the frame now in the texture.
    presented: Duration,
    /// Late frames left out since the last [`Playback::pace`].
    skipped: u32,
    duration: Option<Duration>,
    audio: AudioState,
}

struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// One playing (or primed) background video. Shared by every prepared or
/// applied composition that shows it.
pub struct Playback {
    pub key: Key,
    texture: wgpu::Texture,
    shared: Arc<Shared>,
}

impl Playback {
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Its scene was applied: start from the first frame unless running.
    pub fn start(&self) {
        let mut inner = self.shared.lock();
        inner.timeline.start(Instant::now());
        inner.left = false;
        drop(inner);
        self.shared.wake.notify_all();
    }

    /// Another scene was applied. The picture moves on for as long as a
    /// transition shows it; the sound ends here.
    pub fn leave(&self) {
        self.shared.lock().left = true;
        self.shared.wake.notify_all();
    }

    fn can_be_shared(&self) -> bool {
        let inner = self.shared.lock();
        !inner.left && inner.timeline.state() != PlayState::Failed
    }

    /// An operator command; the thread carries it out (another place reopens
    /// the decoder there, never on the caller's thread). False for a place in
    /// a video that has none to go to: one that repeats, or of unknown length.
    pub fn command(&self, action: MediaAction) -> bool {
        let mut inner = self.shared.lock();
        if matches!(action, MediaAction::Seek(_))
            && (self.key.source.repeat || inner.duration.is_none())
        {
            return false;
        }
        inner.wanted.add(action);
        drop(inner);
        self.shared.wake.notify_all();
        true
    }

    /// The report for `scene`: state and the presented frame's time.
    /// A repeating video reports its place in the clip (the decoder's
    /// timestamps keep rising across loops).
    pub fn status(&self, scene: ContentVersion) -> MediaStatus {
        let inner = self.shared.lock();
        let position = match inner.duration {
            Some(duration) if self.key.source.repeat && !duration.is_zero() => {
                Duration::from_nanos((inner.presented.as_nanos() % duration.as_nanos()) as u64)
            }
            _ => inner.presented,
        };
        inner
            .timeline
            .status(scene, position, inner.duration, inner.audio)
    }

    /// For the frame timing: whether it plays, and the frames skipped since
    /// the last call.
    pub fn pace(&self) -> (bool, u32) {
        let mut inner = self.shared.lock();
        let playing = inner.timeline.state() == PlayState::Playing;
        (playing, std::mem::take(&mut inner.skipped))
    }

    /// Play or Pause asked of the one it replaces while this one was prepared.
    pub fn follow(&self, before: &Self) {
        if self.key.replaces(&before.key) {
            match before.state() {
                PlayState::Playing => self.command(MediaAction::Play),
                PlayState::Paused => self.command(MediaAction::Pause),
                _ => false,
            };
        }
    }

    pub fn state(&self) -> PlayState {
        self.shared.lock().timeline.state()
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.wake.notify_all();
    }
}

/// Playbacks alive in this process, for sharing between consecutive cues.
#[derive(Default)]
pub struct Registry(Mutex<Vec<Weak<Playback>>>);

impl Registry {
    fn find(&self, same: impl Fn(&Key) -> bool) -> Option<Arc<Playback>> {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|weak| weak.strong_count() > 0);
        all.iter()
            .filter_map(Weak::upgrade)
            .find(|playback| same(&playback.key) && playback.can_be_shared())
    }

    /// State and place of the one this is to replace.
    fn before(&self, key: &Key) -> Option<(PlayState, Duration)> {
        let other = self.find(|other| key.replaces(other))?;
        let inner = other.shared.lock();
        Some((inner.timeline.state(), inner.presented))
    }

    fn add(&self, playback: &Arc<Playback>) {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.push(Arc::downgrade(playback));
    }

    #[cfg(test)]
    pub fn live(&self) -> usize {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|weak| weak.strong_count() > 0);
        all.len()
    }
}

/// Opens the sound of a video that has any.
#[derive(Clone)]
pub struct Speaker {
    pub open: fn(audio::Gain, f32) -> audio::Output,
    pub gain: audio::Gain,
}

impl Key {
    /// The same video on an output of another size: that or its margins changed.
    /// On an output of the same size it is an element of another slide.
    fn replaces(&self, other: &Self) -> bool {
        let moved = Self {
            extent: self.extent,
            output: self.output,
            ..other.clone()
        };
        other.output != self.output && moved == *self
    }

    /// FFmpeg repeats a whole file by itself, a part is opened again.
    fn repeats_part(&self) -> bool {
        self.source.repeat && !self.source.clip.is_whole()
    }

    /// Where FFmpeg has to stop, `length` being how long the part is. A video
    /// that plays to the end of its file is left to end by itself.
    fn cut(&self, length: Option<Duration>) -> Option<Duration> {
        let set = self.source.clip.length(None);
        if self.repeats_part() {
            length.or(set)
        } else {
            set
        }
    }
}

/// A decoder of the part that plays.
struct Source {
    decoder: Decoder,
    /// Where the part starts in the file.
    start: Duration,
    /// What the rounds before this one took.
    round: Duration,
}

impl Source {
    fn start(
        tools: &Tools,
        key: &Key,
        place: Duration,
        round: Duration,
        length: Option<Duration>,
    ) -> Self {
        let frame_bytes = key.extent.width as usize * key.extent.height as usize * 4;
        let start = key.source.clip.start();
        let options = DecodeOptions {
            fit: match key.element {
                true => Fit::for_element(key.source.aspect, key.extent),
                false => Fit::for_aspect(key.source.aspect, key.extent),
            },
            queue_frames: QUEUE_FRAMES,
            frame_budget: frame_bytes * QUEUE_FRAMES,
            looping: key.source.repeat && !key.repeats_part(),
            start: start + place,
            length: key.cut(length).map(|cut| cut.saturating_sub(place)),
            ..Default::default()
        };
        Self {
            decoder: Decoder::start(tools, &key.source.path, options),
            start,
            round,
        }
    }

    fn timed(&self, event: Option<DecodeEvent>) -> Option<DecodeEvent> {
        event.map(|event| match event {
            DecodeEvent::Frame(mut frame) => {
                frame.pts = frame.pts.saturating_sub(self.start) + self.round;
                DecodeEvent::Frame(frame)
            }
            event => event,
        })
    }

    fn try_next(&self) -> Option<DecodeEvent> {
        self.timed(self.decoder.try_next())
    }

    fn next_timeout(&self, timeout: Duration) -> Option<DecodeEvent> {
        self.timed(self.decoder.next_timeout(timeout))
    }
}

/// A started decoder with its first frame, how long the part is and whether
/// the file has an audio stream.
struct Opened {
    source: Source,
    first: VideoFrame,
    duration: Option<Duration>,
    has_audio: bool,
}

/// Starts a decoder at `place` and waits for its first frame until `deadline`.
fn open(
    tools: &Tools,
    key: &Key,
    place: Duration,
    length: Option<Duration>,
    deadline: Instant,
) -> Result<Opened, Failure> {
    if key.cut(length).is_some_and(|cut| cut <= place) {
        return Err(Failure::Decode(sela::media::MediaError::NoFrames));
    }
    let source = Source::start(tools, key, place, Duration::ZERO, length);
    let (mut duration, mut has_audio) = (None, false);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Failure::TimedOut);
        }
        match source.next_timeout(left) {
            Some(DecodeEvent::Opened(opened)) => {
                duration = key.source.clip.length(opened.info.duration);
                has_audio = opened.info.audio.is_some();
            }
            Some(DecodeEvent::Frame(first)) => {
                return Ok(Opened {
                    source,
                    first,
                    duration,
                    has_audio,
                });
            }
            Some(DecodeEvent::End { .. }) => {
                return Err(Failure::Decode(sela::media::MediaError::NoFrames));
            }
            Some(DecodeEvent::Failed(error)) => return Err(Failure::Decode(error)),
            None => return Err(Failure::TimedOut),
        }
    }
}

/// The playback for a video cue: a running one with the same key, else a
/// new decoder primed on its first frame. Blocks until the first frame is
/// uploaded or `deadline` (less a margin) passes: preparation worker only.
pub fn prime(
    tools: &ToolsCell,
    registry: &Registry,
    compositor: &Arc<Compositor>,
    key: Key,
    deadline: Instant,
    wake: Arc<dyn Fn() + Send + Sync>,
    speaker: &Speaker,
) -> Result<Arc<Playback>, Failure> {
    if let Some(running) = registry.find(|other| *other == key) {
        return Ok(running);
    }
    let deadline = deadline
        .checked_sub(DEADLINE_MARGIN)
        .unwrap_or_else(Instant::now);
    let tools = tools.wait(deadline).ok_or(Failure::Unavailable)?;
    let (state, place) = registry
        .before(&key)
        .unwrap_or((PlayState::Primed, Duration::ZERO));
    // One that repeats has no place to go to (`Playback::command`).
    let mut place = if key.source.repeat {
        Duration::ZERO
    } else {
        place
    };
    // FFmpeg takes whole milliseconds, and rounded up it would leave out the
    // frame that is there, which may be the last one.
    let from = place.saturating_sub(Duration::from_millis(1));
    let mut opened = open(&tools, &key, from, None, deadline);
    if let Err(Failure::Decode(sela::media::MediaError::NoFrames)) = opened
        && !place.is_zero()
    {
        // It stood where only sound is left.
        place = Duration::ZERO;
        opened = open(&tools, &key, place, None, deadline);
    }
    let Opened {
        source,
        first,
        duration,
        has_audio,
    } = opened?;
    let texture = compositor.video_texture(key.extent);
    compositor
        .upload_frame(&texture, &first.rgba)
        .map_err(|_| Failure::Upload)?;
    let mut timeline = Timeline::at(place);
    match state {
        PlayState::Paused => timeline.set_playing(false, Instant::now()),
        PlayState::Ended => timeline.end(place),
        _ => {}
    }
    let shared = Arc::new(Shared {
        inner: Mutex::new(Inner {
            timeline,
            wanted: Wanted::default(),
            left: false,
            stop: false,
            presented: first.pts,
            skipped: 0,
            duration,
            audio: AudioState::None,
        }),
        wake: Condvar::new(),
    });
    let playback = Arc::new(Playback {
        key: key.clone(),
        texture: texture.clone(),
        shared: shared.clone(),
    });
    // One that is set to silence is not decoded either.
    let audible = has_audio && key.source.clip.level.gain() > 0.;
    let player = Player {
        tools,
        key,
        length: duration,
        texture,
        compositor: compositor.clone(),
        shared,
        wake,
        speaker: audible.then(|| speaker.clone()),
    };
    std::thread::Builder::new()
        .name("audience-video".into())
        .spawn(move || player.run(source, place))
        .map_err(|_| Failure::Upload)?;
    registry.add(&playback);
    Ok(playback)
}

struct Player {
    tools: Tools,
    key: Key,
    /// Of the part that plays.
    length: Option<Duration>,
    texture: wgpu::Texture,
    compositor: Arc<Compositor>,
    shared: Arc<Shared>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// Only for a video that is heard.
    speaker: Option<Speaker>,
}

/// A playing video's audio: its output and the decode feeding it.
struct Sound {
    output: audio::Output,
    decoder: Option<AudioDecoder>,
}

impl Sound {
    fn decode(player: &Player, place: Duration, output: &audio::Output) -> AudioDecoder {
        let key = &player.key;
        let length = key.cut(player.length);
        let span = Span {
            start: key.source.clip.start() + place,
            length: length.map(|length| length.saturating_sub(place)),
            // A part of unknown length is played again as by Restart.
            repeat: key.source.repeat && (length.is_some() || !key.repeats_part()),
        };
        let ring = output.shared().ring.clone();
        AudioDecoder::start(&player.tools, &key.source.path, output.format(), span, ring)
    }

    fn state(&self) -> AudioState {
        match self.decoder.as_ref().map(AudioDecoder::state) {
            Some(DecodeState::Failed) => AudioState::Failed,
            _ => self.output.state(),
        }
    }
}

impl Player {
    fn present(&self, frame: &VideoFrame) -> bool {
        if self
            .compositor
            .upload_frame(&self.texture, &frame.rgba)
            .is_err()
        {
            return false;
        }
        self.shared.lock().presented = frame.pts;
        (self.wake)();
        true
    }

    /// The next round, from the first frame of the part.
    fn round(&self, round: Duration) -> Source {
        Source::start(&self.tools, &self.key, Duration::ZERO, round, self.length)
    }

    fn run(self, source: Source, place: Duration) {
        let mut source = Some(source);
        // The round after it.
        let mut ahead: Option<Source> = None;
        // The output opens here, off the preparation worker: a slow device
        // never delays the first-frame gate.
        let mut sound = self.speaker.as_ref().map(|speaker| {
            let own = self.key.source.clip.level.gain();
            let output = (speaker.open)(speaker.gain.clone(), own);
            if !place.is_zero() {
                output.flush(place);
            }
            let decoder = Sound::decode(&self, place, &output);
            Sound {
                output,
                decoder: Some(decoder),
            }
        });
        // A decoded frame not yet due.
        let mut next: Option<VideoFrame> = None;
        // A terminal event read while looking for later frames.
        let mut held: Option<DecodeEvent> = None;
        loop {
            let mut inner = self.shared.lock();
            if inner.stop {
                return;
            }
            let now = Instant::now();
            if let Some(sound) = &sound {
                // Audio follows the video's clock and state (masks never
                // mute it: best guess).
                let playing = inner.timeline.state() == PlayState::Playing && !inner.left;
                sound.output.follow(playing, inner.timeline.position(now));
                inner.audio = sound.state();
            }
            let mut wanted = std::mem::take(&mut inner.wanted);
            if wanted != Wanted::default() {
                let state = inner.timeline.state();
                // Play after the end replays from the first frame.
                if wanted.play == Some(true) && state == PlayState::Ended {
                    wanted.place.get_or_insert(Duration::ZERO);
                }
                if let Some(place) = wanted.place {
                    let play = wanted.play.unwrap_or(state == PlayState::Playing);
                    drop(inner);
                    // Reopening waits for FFmpeg: never under the lock.
                    source = None;
                    ahead = None;
                    next = None;
                    held = None;
                    if let Some(sound) = &mut sound {
                        // The old audio stops before the ring is emptied,
                        // then the new decode starts.
                        if let Some(old) = sound.decoder.take() {
                            old.stop(Duration::from_millis(500));
                        }
                        sound.output.flush(place);
                        let fresh = Sound::decode(&self, place, &sound.output);
                        sound.decoder = Some(fresh);
                    }
                    let deadline = Instant::now() + REOPEN_TIMEOUT;
                    match open(&self.tools, &self.key, place, self.length, deadline) {
                        Ok(Opened {
                            source: fresh,
                            first,
                            ..
                        }) => {
                            source = Some(fresh);
                            let shown = self.present(&first);
                            let mut inner = self.shared.lock();
                            inner.timeline.jump(first.pts, play, Instant::now());
                            if !shown {
                                inner.timeline.fail(Instant::now());
                            }
                        }
                        // Behind the last frame, so the picture stays: sound
                        // may go on longer than the picture does.
                        Err(Failure::Decode(sela::media::MediaError::NoFrames))
                            if !place.is_zero() =>
                        {
                            let mut inner = self.shared.lock();
                            inner.presented = place;
                            inner.timeline.end(place);
                        }
                        Err(_) => self.shared.lock().timeline.fail(Instant::now()),
                    }
                    (self.wake)();
                    continue;
                }
                if let Some(play) = wanted.play {
                    inner.timeline.set_playing(play, now);
                }
                drop(inner);
                (self.wake)();
                continue;
            }
            if inner.timeline.state() != PlayState::Playing {
                let _ = self.shared.wake.wait_timeout(inner, IDLE);
                continue;
            }
            let position = inner.timeline.position(now);
            drop(inner);
            if let (Some(length), Some(source), None) = (self.length, &source, &ahead)
                && self.key.repeats_part()
                && position + AHEAD >= source.round + length
            {
                ahead = Some(self.round(source.round + length));
            }
            if next.is_none() {
                let event = held
                    .take()
                    .or_else(|| source.as_ref().and_then(Source::try_next));
                match event {
                    Some(DecodeEvent::Frame(frame)) => next = Some(frame),
                    Some(DecodeEvent::Opened(_)) => continue,
                    Some(DecodeEvent::End { .. }) if self.key.repeats_part() => {
                        let ended = source.take().map(|source| source.round);
                        source = match (ahead.take(), ended, self.length) {
                            (Some(ahead), ..) => Some(ahead),
                            (None, Some(round), Some(length)) => Some(self.round(round + length)),
                            _ => {
                                self.shared.lock().wanted.add(MediaAction::Restart);
                                None
                            }
                        };
                        continue;
                    }
                    Some(DecodeEvent::End { .. }) => {
                        source = None;
                        let mut inner = self.shared.lock();
                        let last = inner.presented;
                        inner.timeline.end(last);
                        drop(inner);
                        (self.wake)();
                        continue;
                    }
                    Some(DecodeEvent::Failed(_)) => {
                        source = None;
                        self.shared.lock().timeline.fail(Instant::now());
                        (self.wake)();
                        continue;
                    }
                    None if source.is_none() => {
                        // Ended or failed already; wait for a command.
                        let inner = self.shared.lock();
                        let _ = self.shared.wake.wait_timeout(inner, IDLE);
                        continue;
                    }
                    None => {}
                }
            }
            let inner = self.shared.lock();
            let now = Instant::now();
            match &next {
                Some(frame) if inner.timeline.due(frame.pts, now) => {
                    drop(inner);
                    let mut frame = next.take().expect("matched");
                    // Late: skip to the newest frame that is already due.
                    // Anything else (the end, a failure) waits in `held`.
                    while held.is_none() {
                        match source.as_ref().and_then(Source::try_next) {
                            Some(DecodeEvent::Frame(later)) => {
                                let mut inner = self.shared.lock();
                                if inner.timeline.due(later.pts, Instant::now()) {
                                    inner.skipped += 1;
                                    frame = later;
                                } else {
                                    next = Some(later);
                                    break;
                                }
                            }
                            Some(other) => held = Some(other),
                            None => break,
                        }
                    }
                    if !self.present(&frame) {
                        self.shared.lock().timeline.fail(Instant::now());
                    }
                }
                Some(frame) => {
                    let wait = inner
                        .timeline
                        .until(frame.pts, now)
                        .unwrap_or(TICK)
                        .min(TICK);
                    let _ = self.shared.wake.wait_timeout(inner, wait);
                }
                None => {
                    // The decoder is behind; check again shortly.
                    let _ = self
                        .shared
                        .wake
                        .wait_timeout(inner, Duration::from_millis(2));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sela::background::Aspect;
    use sela::playback::{Clip, Level};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const EXTENT: Extent = Extent {
        width: 160,
        height: 90,
    };

    /// A real compositor and FFmpeg, or `None` with a SKIPPED line (unless
    /// `SELA_REQUIRE_FFMPEG=1` / `SELA_REQUIRE_GPU=1`).
    fn setup(test: &str) -> Option<(Arc<Compositor>, Tools)> {
        let skip = |why: String, flag: &str| {
            let message = format!("SKIPPED {test}: {why}");
            assert!(
                std::env::var_os(flag).is_none_or(|v| v != "1"),
                "{message} ({flag}=1)"
            );
            eprintln!("{message}");
            None
        };
        let tools = match sela::media::ffmpeg::locate() {
            Ok(found) => Tools::from(&found),
            Err(error) => return skip(format!("no FFmpeg ({error:?})"), "SELA_REQUIRE_FFMPEG"),
        };
        match Compositor::shared() {
            Ok(compositor) => Some((compositor, tools)),
            Err(error) => skip(format!("no GPU adapter ({error})"), "SELA_REQUIRE_GPU"),
        }
    }

    /// An original clip: a green 20x20 box moving right at 100 px/s over navy.
    fn clip(tools: &Tools, dir: &Path, seconds: &str) -> PathBuf {
        let out = dir.join("motion.mkv");
        let graph = format!(
            "color=c=0x203060:size=160x90:rate=20:d={seconds}[bg];\
             color=c=0x00ff00:size=20x20:rate=20[box];\
             [bg][box]overlay=x='t*100':y=10:shortest=1"
        );
        let status = Command::new(&tools.ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
            .args(["-filter_complex", &graph, "-c:v", "ffv1"])
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success());
        out
    }

    fn key(path: &Path, repeat: bool) -> Key {
        Key {
            source: VideoSource {
                path: path.to_owned(),
                aspect: Aspect::Stretch,
                repeat,
                clip: Clip::default(),
            },
            extent: EXTENT,
            output: EXTENT,
            element: false,
            version: ContentVersion { id: 1, revision: 1 },
        }
    }

    /// Left edge of the green box in row 20, if any.
    fn box_x(compositor: &Compositor, playback: &Playback) -> Option<u32> {
        let rgba = compositor.read_texture(playback.texture()).unwrap();
        let row = 20 * EXTENT.width as usize * 4;
        (0..EXTENT.width).find(|x| {
            let at = row + *x as usize * 4;
            rgba[at] < 60 && rgba[at + 1] > 200 && rgba[at + 2] < 60
        })
    }

    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < end, "bounded wait for {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn noop() -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(|| {})
    }

    fn null_audio(gain: audio::Gain, own: f32) -> audio::Output {
        audio::Output::null(sela::media::audio::AudioFormat::DEFAULT, gain, own)
    }

    fn speaker(open: fn(audio::Gain, f32) -> audio::Output) -> Speaker {
        let gain = audio::gain(1.);
        Speaker { open, gain }
    }

    #[test]
    fn a_primed_video_holds_its_first_frame_until_applied_then_plays_pauses_and_restarts() {
        let Some((compositor, tools)) = setup("a_primed_video_holds_its_first_frame") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = clip(&tools, dir.path(), "3");
        let registry = Registry::default();
        let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = woken.clone();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        });
        let playback = prime(
            &ToolsCell::ready(Some(tools)),
            &registry,
            &compositor,
            key(&path, true),
            Instant::now() + Duration::from_secs(5),
            wake,
            &speaker(null_audio),
        )
        .unwrap();
        let scene = ContentVersion { id: 7, revision: 1 };
        assert_eq!(playback.status(scene).state, PlayState::Primed);
        assert_eq!(box_x(&compositor, &playback), Some(0), "the first frame");
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(box_x(&compositor, &playback), Some(0), "primed: no clock");
        assert_eq!(woken.load(std::sync::atomic::Ordering::Relaxed), 0);
        // Applied: frames are presented at their timestamps.
        playback.start();
        wait("the box to move", || {
            box_x(&compositor, &playback).is_some_and(|x| x >= 30)
        });
        assert!(
            woken.load(std::sync::atomic::Ordering::Relaxed) > 0,
            "redraws asked"
        );
        assert_eq!(playback.status(scene).state, PlayState::Playing);
        // Pause holds the presented frame.
        playback.command(MediaAction::Pause);
        wait("paused", || playback.state() == PlayState::Paused);
        std::thread::sleep(Duration::from_millis(100));
        let held = box_x(&compositor, &playback);
        let position = playback.status(scene).position;
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(box_x(&compositor, &playback), held);
        assert_eq!(playback.status(scene).position, position);
        // Play continues from there, not from the start.
        playback.command(MediaAction::Play);
        wait("moving again", || {
            box_x(&compositor, &playback).is_some_and(|x| x > held.unwrap() + 10)
        });
        // Restart presents the first frames again.
        playback.command(MediaAction::Restart);
        wait("restarted", || {
            playback.state() == PlayState::Playing
                && box_x(&compositor, &playback).is_some_and(|x| x < 20)
        });
        // Past the 3 s clip it loops: playing, the position wraps.
        std::thread::sleep(Duration::from_millis(3300));
        let status = playback.status(scene);
        assert_eq!(status.state, PlayState::Playing);
        assert!(status.position < Duration::from_secs(1), "{status:?}");
        assert_eq!(status.duration, Some(Duration::from_secs(3)));
    }

    #[test]
    fn the_same_video_is_shared_and_stops_with_its_last_handle() {
        let Some((compositor, tools)) = setup("the_same_video_is_shared") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = clip(&tools, dir.path(), "2");
        let registry = Registry::default();
        let cell = ToolsCell::ready(Some(tools));
        let deadline = || Instant::now() + Duration::from_secs(5);
        let first = prime(
            &cell,
            &registry,
            &compositor,
            key(&path, true),
            deadline(),
            noop(),
            &speaker(null_audio),
        )
        .unwrap();
        let again = prime(
            &cell,
            &registry,
            &compositor,
            key(&path, true),
            deadline(),
            noop(),
            &speaker(null_audio),
        )
        .unwrap();
        assert!(Arc::ptr_eq(&first, &again), "a later slide keeps the video");
        let other = prime(
            &cell,
            &registry,
            &compositor,
            key(&path, false),
            deadline(),
            noop(),
            &speaker(null_audio),
        )
        .unwrap();
        assert!(
            !Arc::ptr_eq(&first, &other),
            "another repeat choice is another video"
        );
        assert_eq!(registry.live(), 2);
        drop((first, again, other));
        assert_eq!(registry.live(), 0);
    }

    #[test]
    fn the_bars_of_a_video_on_a_slide_are_clear() {
        let Some((compositor, tools)) = setup("the_bars_of_a_video_on_a_slide_are_clear") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = clip(&tools, dir.path(), "1");
        let (registry, cell) = (Registry::default(), ToolsCell::ready(Some(tools)));
        let alpha = |element: bool| {
            let mut key = key(&path, false);
            key.source.aspect = Aspect::Maintain;
            key.extent.height = 180;
            key.element = element;
            let deadline = Instant::now() + Duration::from_secs(5);
            let sound = speaker(null_audio);
            let playback =
                prime(&cell, &registry, &compositor, key, deadline, noop(), &sound).unwrap();
            let rgba = compositor.read_texture(playback.texture()).unwrap();
            [10, 90, 170].map(|y| rgba[y * EXTENT.width as usize * 4 + 3])
        };
        assert_eq!(alpha(true), [0, 255, 0], "what is below shows beside it");
        assert_eq!(alpha(false), [255; 3], "behind the slide they are black");
    }

    #[test]
    fn a_video_that_plays_once_ends_on_its_last_frame() {
        let Some((compositor, tools)) = setup("a_video_that_plays_once_ends") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = clip(&tools, dir.path(), "0.5");
        let playback = prime(
            &ToolsCell::ready(Some(tools)),
            &Registry::default(),
            &compositor,
            key(&path, false),
            Instant::now() + Duration::from_secs(5),
            noop(),
            &speaker(null_audio),
        )
        .unwrap();
        playback.start();
        wait("the end", || playback.state() == PlayState::Ended);
        let last = box_x(&compositor, &playback);
        assert!(last.is_some_and(|x| x >= 40), "{last:?}");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(box_x(&compositor, &playback), last, "the last frame stays");
        // Play replays it from the start.
        playback.command(MediaAction::Play);
        wait("replaying", || playback.state() == PlayState::Playing);
    }

    #[test]
    fn a_video_in_another_size_goes_on_as_it_was() {
        let Some((compositor, tools)) = setup("a_video_in_another_size") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = clip_with_audio(&tools, dir.path(), "2", "2");
        let (ms, scene) = (Duration::from_millis, ContentVersion { id: 7, revision: 1 });
        let registry = Registry::default();
        let sized = |repeat, width| {
            let mut key = key(&path, repeat);
            (key.extent.width, key.output.width) = (width, width);
            let playback = prime(
                &ToolsCell::ready(Some(tools.clone())),
                &registry,
                &compositor,
                key,
                Instant::now() + Duration::from_secs(5),
                noop(),
                &speaker(null_audio),
            );
            playback.unwrap()
        };
        let is = |playback: &Playback, state, place| {
            let status = playback.status(scene);
            (status.state, status.position) == (state, ms(place))
        };
        let first = sized(false, 160);
        first.start();
        first.command(MediaAction::Seek(ms(1200)));
        first.command(MediaAction::Pause);
        wait("the place", || is(&first, PlayState::Paused, 1200));
        // Paused there, also once its slide is applied.
        let second = sized(false, 128);
        second.start();
        std::thread::sleep(ms(200));
        assert!(is(&second, PlayState::Paused, 1200));
        drop(first);
        // One that plays goes on from there, one that ended stands at its end.
        second.command(MediaAction::Play);
        wait("playing", || second.state() == PlayState::Playing);
        let third = sized(false, 160);
        assert_eq!(third.state(), PlayState::Primed);
        assert!(third.status(scene).position >= ms(1200));
        // Its clock too, or the picture would stand until the clock got there.
        let clock = third.shared.lock().timeline.position(Instant::now());
        assert!(clock >= ms(1200), "{clock:?}");
        third.start();
        drop(second);
        wait("the end", || is(&third, PlayState::Ended, 1950));
        let fourth = sized(false, 128);
        assert_eq!(fourth.state(), PlayState::Ended, "before it is applied");
        fourth.start();
        std::thread::sleep(ms(200));
        assert!(is(&fourth, PlayState::Ended, 1950));
        // Behind the picture there is only sound: still a slide, and not playing.
        fourth.command(MediaAction::Seek(ms(1990)));
        wait("behind", || is(&fourth, PlayState::Ended, 1990));
        assert_eq!(sized(false, 160).state(), PlayState::Ended);
        // A background that repeats begins again, but not by itself.
        let round = sized(true, 160);
        round.start();
        wait("a while", || round.status(scene).position >= ms(500));
        round.command(MediaAction::Pause);
        wait("paused", || round.state() == PlayState::Paused);
        let other = sized(true, 128);
        other.start();
        assert!(is(&other, PlayState::Paused, 0));
        // What is asked of the old one while the new one is prepared counts.
        round.command(MediaAction::Play);
        wait("playing again", || round.state() == PlayState::Playing);
        other.follow(&round);
        wait("playing too", || other.state() == PlayState::Playing);
        round.command(MediaAction::Pause);
        wait("paused again", || round.state() == PlayState::Paused);
        other.follow(&round);
        wait("paused too", || other.state() == PlayState::Paused);
    }

    /// A clip of MPEG-4 in MP4 with one keyframe, whose times are not whole
    /// milliseconds.
    fn mp4(tools: &Tools, dir: &Path, size: &str, frames: &str) -> PathBuf {
        let out = dir.join(format!("{size}-{frames}.mp4"));
        let status = Command::new(&tools.ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
            .args([
                "-f",
                "lavfi",
                "-i",
                &format!("testsrc2=size={size}:rate=30"),
            ])
            .args([
                "-frames:v",
                frames,
                "-c:v",
                "mpeg4",
                "-g",
                "9999",
                "-sc_threshold",
                "1000000000",
            ])
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success());
        out
    }

    fn prime_in(
        (compositor, tools, registry): (&Arc<Compositor>, &Tools, &Registry),
        (path, repeat, element): (&Path, bool, bool),
        width: u32,
        wait: u64,
    ) -> Result<Arc<Playback>, Failure> {
        let mut key = key(path, repeat);
        (key.extent.width, key.element) = (width, element);
        // An element of another slide: the output is as it was.
        if !element {
            key.output.width = width;
        }
        prime(
            &ToolsCell::ready(Some(tools.clone())),
            registry,
            compositor,
            key,
            Instant::now() + Duration::from_millis(wait),
            noop(),
            &speaker(null_audio),
        )
    }

    #[test]
    fn one_that_ended_keeps_its_last_frame_in_another_size() {
        let Some((compositor, tools)) = setup("one_that_ended") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let scene = ContentVersion { id: 7, revision: 1 };
        for frames in ["28", "29", "30"] {
            let path = mp4(&tools, dir.path(), "160x90", frames);
            let registry = Registry::default();
            let with = (&compositor, &tools, &registry);
            let first = prime_in(with, (&path, false, false), 160, 5000).unwrap();
            first.start();
            wait("the end", || first.state() == PlayState::Ended);
            let second = prime_in(with, (&path, false, false), 128, 5000).unwrap();
            let (a, b) = (first.status(scene).position, second.status(scene).position);
            assert!(
                a.abs_diff(b) < Duration::from_millis(20),
                "{frames}: {a:?} {b:?}"
            );
        }
    }

    #[test]
    fn an_element_of_another_size_on_the_next_slide_plays() {
        let Some((compositor, tools)) = setup("an_element_of_another_size") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = clip(&tools, dir.path(), "2");
        let registry = Registry::default();
        let with = (&compositor, &tools, &registry);
        let small = prime_in(with, (&path, true, true), 128, 5000).unwrap();
        small.start();
        small.command(MediaAction::Pause);
        wait("paused", || small.state() == PlayState::Paused);
        let large = prime_in(with, (&path, true, true), 160, 5000).unwrap();
        small.leave();
        large.start();
        assert_eq!(large.state(), PlayState::Playing);
    }

    #[test]
    fn a_video_goes_to_another_place_and_plays_on_only_if_it_did() {
        let Some((compositor, tools)) = setup("a_video_goes_to_another_place") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        // Two seconds of picture, half a second more of sound.
        let path = clip_with_audio(&tools, dir.path(), "2", "2.5");
        let start = |repeat| {
            let playback = prime(
                &ToolsCell::ready(Some(tools.clone())),
                &Registry::default(),
                &compositor,
                key(&path, repeat),
                Instant::now() + Duration::from_secs(5),
                noop(),
                &speaker(null_audio),
            )
            .unwrap();
            playback.start();
            playback
        };
        let scene = ContentVersion { id: 7, revision: 1 };
        let ms = Duration::from_millis;
        let playback = start(false);
        // Paused before it gets there: it stands on that frame, 100 px a second.
        assert!(playback.command(MediaAction::Seek(ms(1200))));
        assert!(playback.command(MediaAction::Pause));
        let at = |place: u64| {
            let status = playback.status(scene);
            status.state == PlayState::Paused && status.position == ms(place)
        };
        wait("the place", || at(1200));
        assert_eq!(box_x(&compositor, &playback), Some(120));
        std::thread::sleep(ms(200));
        assert!(at(1200), "it stands still");
        // Backwards, and still paused.
        playback.command(MediaAction::Seek(ms(500)));
        wait("back", || at(500));
        assert_eq!(box_x(&compositor, &playback), Some(50));
        // Play goes on from there to the end.
        playback.command(MediaAction::Play);
        wait("the end", || playback.state() == PlayState::Ended);
        assert_eq!(playback.status(scene).position, ms(1950), "the last frame");
        // From the end back, it does not start by itself.
        playback.command(MediaAction::Seek(ms(1000)));
        wait("back from the end", || at(1000));
        // While it plays it plays on.
        playback.command(MediaAction::Play);
        playback.command(MediaAction::Seek(ms(100)));
        wait("playing on", || {
            let status = playback.status(scene);
            status.state == PlayState::Playing && (100..900).contains(&status.position.as_millis())
        });
        // Where only sound is left the picture has ended.
        playback.command(MediaAction::Seek(ms(2300)));
        wait("behind the picture", || {
            playback.state() == PlayState::Ended
        });
        // Stop shows the first frame.
        playback.command(MediaAction::Stop);
        wait("the first frame", || at(0));
        assert_eq!(box_x(&compositor, &playback), Some(0));
        // A background that repeats has no place to go to.
        assert!(!start(true).command(MediaAction::Seek(ms(500))));
    }

    #[test]
    fn a_part_of_a_video_is_all_there_is_of_it() {
        let Some((compositor, tools)) = setup("a_part_of_a_video") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let path = clip_with_audio(&tools, dir.path(), "3", "3");
        let start = |repeat, clip, open| {
            let mut key = key(&path, repeat);
            key.source.clip = clip;
            let playback = prime(
                &ToolsCell::ready(Some(tools.clone())),
                &Registry::default(),
                &compositor,
                key,
                Instant::now() + Duration::from_secs(5),
                noop(),
                &speaker(open),
            )
            .unwrap();
            assert_eq!(box_x(&compositor, &playback), Some(30), "its first frame");
            playback.start();
            playback
        };
        let scene = ContentVersion { id: 7, revision: 1 };
        let ms = Duration::from_millis;
        // From 0.3 s to 1.3 s, 100 px a second.
        let part = Clip {
            start: 300,
            end: Some(1300),
            level: Level::default(),
        };
        let playback = start(false, part, null_audio);
        wait("the end", || playback.state() == PlayState::Ended);
        // Drawn at even places only.
        assert_eq!(box_x(&compositor, &playback), Some(124), "its last frame");
        let status = playback.status(scene);
        assert_eq!(
            (status.position, status.duration),
            (ms(950), Some(ms(1000)))
        );
        // Places count from its start, and it stops there.
        let at = |place: u64| {
            let status = playback.status(scene);
            status.state == PlayState::Paused && status.position == ms(place)
        };
        playback.command(MediaAction::Seek(ms(500)));
        wait("the place", || at(500));
        assert_eq!(box_x(&compositor, &playback), Some(80));
        playback.command(MediaAction::Stop);
        wait("the start", || at(0));
        assert_eq!(box_x(&compositor, &playback), Some(30));
        playback.command(MediaAction::Seek(ms(1000)));
        wait("behind it", || playback.state() == PlayState::Ended);
        playback.command(MediaAction::Play);
        wait("again from its start", || {
            box_x(&compositor, &playback) == Some(30)
        });
        // Repeating it never leaves it, and the sound counts on in step.
        static HEARD: Mutex<Option<Arc<audio::Shared>>> = Mutex::new(None);
        let playback = start(true, part, |gain, own| {
            let output = null_audio(gain, own);
            *HEARD.lock().unwrap() = Some(output.shared().clone());
            output
        });
        let started = Instant::now();
        let mut rounds = 0;
        let mut before = 0;
        while started.elapsed() < ms(3500) {
            let x = box_x(&compositor, &playback).unwrap();
            assert!((30..=124).contains(&x), "{x}");
            rounds += u32::from(x < before);
            before = x;
            assert!(playback.status(scene).position < ms(1000));
            std::thread::sleep(ms(5));
        }
        assert_eq!(playback.state(), PlayState::Playing);
        assert_eq!(rounds, 3);
        let shared = HEARD.lock().unwrap().clone().unwrap();
        let clock = playback.shared.lock().timeline.position(Instant::now());
        let video = (clock.as_secs_f64() * 48_000.) as u64;
        assert!(
            shared.played().abs_diff(video) < 48_000 / 5,
            "audio {} frames, video {video}",
            shared.played()
        );
        // To the end of the file, and nothing to hear.
        let silent = Clip {
            end: None,
            level: Level {
                percent: 100,
                muted: true,
            },
            ..part
        };
        let playback = start(false, silent, null_audio);
        std::thread::sleep(ms(200));
        let status = playback.status(scene);
        assert_eq!(
            (status.duration, status.audio),
            (Some(ms(2700)), AudioState::None)
        );
    }

    #[test]
    fn failures_before_the_first_frame_never_give_a_playback() {
        let Some((compositor, tools)) = setup("failures_before_the_first_frame") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let registry = Registry::default();
        let deadline = Instant::now() + Duration::from_secs(5);
        let missing = dir.path().join("gone.mkv");
        let cell = ToolsCell::ready(Some(tools.clone()));
        assert!(matches!(
            prime(
                &cell,
                &registry,
                &compositor,
                key(&missing, true),
                deadline,
                noop(),
                &speaker(null_audio),
            ),
            Err(Failure::Decode(sela::media::MediaError::Missing))
        ));
        let garbage = dir.path().join("garbage.mkv");
        std::fs::write(&garbage, b"not a video").unwrap();
        assert!(matches!(
            prime(
                &cell,
                &registry,
                &compositor,
                key(&garbage, true),
                deadline,
                noop(),
                &speaker(null_audio),
            ),
            Err(Failure::Decode(_))
        ));
        let path = clip(&tools, dir.path(), "1");
        // A deadline already inside the margin: no time to wait.
        assert!(matches!(
            prime(
                &cell,
                &registry,
                &compositor,
                key(&path, true),
                Instant::now(),
                noop(),
                &speaker(null_audio),
            ),
            Err(Failure::TimedOut | Failure::Unavailable)
        ));
        assert!(matches!(
            prime(
                &ToolsCell::none(),
                &registry,
                &compositor,
                key(&path, true),
                deadline,
                noop(),
                &speaker(null_audio),
            ),
            Err(Failure::Unavailable)
        ));
        assert_eq!(registry.live(), 0);
    }

    /// The audio output the last audio test opened, to watch it consume.
    static OPENED: Mutex<Option<Arc<audio::Shared>>> = Mutex::new(None);

    fn watched_audio(gain: audio::Gain, own: f32) -> audio::Output {
        let output = null_audio(gain, own);
        *OPENED.lock().unwrap() = Some(output.shared().clone());
        output
    }

    /// `clip` with a 440 Hz tone of `sound` seconds, PCM in Matroska.
    fn clip_with_audio(tools: &Tools, dir: &Path, seconds: &str, sound: &str) -> PathBuf {
        let out = dir.join("motion-tone.mkv");
        let graph = format!(
            "color=c=0x203060:size=160x90:rate=20:d={seconds}[bg];\
             color=c=0x00ff00:size=20x20:rate=20[box];\
             [bg][box]overlay=x='t*100':y=10:shortest=1[v];\
             sine=frequency=440:sample_rate=48000:duration={sound}[a]"
        );
        let status = Command::new(&tools.ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
            .args(["-filter_complex", &graph, "-map", "[v]", "-map", "[a]"])
            .args(["-c:v", "ffv1", "-c:a", "pcm_s16le"])
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success());
        out
    }

    #[test]
    fn a_videos_audio_follows_its_clock_and_a_silent_one_has_none() {
        let Some((compositor, tools)) = setup("a_videos_audio_follows") else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let scene = ContentVersion { id: 3, revision: 1 };
        let cell = ToolsCell::ready(Some(tools.clone()));
        let deadline = || Instant::now() + Duration::from_secs(5);
        // A silent clip never opens an output.
        let silent = clip(&tools, dir.path(), "1");
        let quiet = prime(
            &cell,
            &Registry::default(),
            &compositor,
            key(&silent, true),
            deadline(),
            noop(),
            &speaker(watched_audio),
        )
        .unwrap();
        quiet.start();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(quiet.status(scene).audio, AudioState::None);
        assert!(OPENED.lock().unwrap().is_none(), "no output for no audio");
        drop(quiet);
        // With a tone: primed, the output (no device here) reads nothing.
        let path = clip_with_audio(&tools, dir.path(), "3", "3");
        let playback = prime(
            &cell,
            &Registry::default(),
            &compositor,
            key(&path, true),
            deadline(),
            noop(),
            &speaker(watched_audio),
        )
        .unwrap();
        wait("the output", || OPENED.lock().unwrap().is_some());
        let shared = OPENED.lock().unwrap().clone().unwrap();
        wait("the audio report", || {
            playback.status(scene).audio == AudioState::NoDevice
        });
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(shared.played(), 0, "primed: silent");
        // Applied: it consumes in step with the video (48 kHz frames).
        playback.start();
        std::thread::sleep(Duration::from_millis(1000));
        let played = shared.played();
        let position = playback.status(scene).position.as_secs_f64();
        let video = (position * 48_000.) as u64;
        assert!(
            played.abs_diff(video) < 48_000 / 5,
            "audio {played} frames, video {position:.3} s"
        );
        // Paused: the audio stops too.
        playback.command(MediaAction::Pause);
        wait("paused", || playback.state() == PlayState::Paused);
        std::thread::sleep(Duration::from_millis(100));
        let held = shared.played();
        std::thread::sleep(Duration::from_millis(300));
        assert!(shared.played() <= held + 48_000 / 50, "paused audio ran on");
        // Restart starts the audio over from the beginning.
        playback.command(MediaAction::Restart);
        wait("restarted", || {
            playback.state() == PlayState::Playing && shared.played() < 48_000 / 2
        });
        assert_eq!(playback.status(scene).audio, AudioState::NoDevice);
        drop(playback);
        // At another place the sound counts on from there, in step.
        let playback = prime(
            &cell,
            &Registry::default(),
            &compositor,
            key(&path, false),
            deadline(),
            noop(),
            &speaker(watched_audio),
        )
        .unwrap();
        playback.start();
        wait("its output", || {
            playback.status(scene).audio == AudioState::NoDevice
        });
        let shared = OPENED.lock().unwrap().clone().unwrap();
        playback.command(MediaAction::Seek(Duration::from_millis(1500)));
        wait("sound at the place", || shared.played() > 48_000 * 17 / 10);
        let video = playback.status(scene).position.as_secs_f64() * 48_000.;
        assert!(
            shared.played().abs_diff(video as u64) < 48_000 / 5,
            "audio {} frames, video {video}",
            shared.played()
        );
        drop(playback);
        // Another scene took its place: seen for a while, not heard, and not
        // the one the same video gets when it is sent again.
        let registry = Registry::default();
        let again = || {
            let speaker = speaker(watched_audio);
            let key = key(&path, true);
            prime(
                &cell,
                &registry,
                &compositor,
                key,
                deadline(),
                noop(),
                &speaker,
            )
            .unwrap()
        };
        let playback = again();
        playback.start();
        wait("its output", || {
            playback.status(scene).audio == AudioState::NoDevice
        });
        let shared = OPENED.lock().unwrap().clone().unwrap();
        wait("its sound", || shared.played() > 48_000 / 4);
        playback.leave();
        std::thread::sleep(Duration::from_millis(100));
        let (heard, seen) = (shared.played(), playback.status(scene).position);
        std::thread::sleep(Duration::from_millis(500));
        assert!(shared.played() <= heard + 48_000 / 50, "it is still heard");
        let moved = playback.status(scene).position.saturating_sub(seen);
        assert!(moved > Duration::from_millis(250), "it stands: {moved:?}");
        let next = again();
        assert!(!Arc::ptr_eq(&playback, &next), "from the beginning");
    }
}
