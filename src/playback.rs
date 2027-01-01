//! Video playback transport shared by the operator and the renderer
//! (M2-03): the operator's commands, the renderer's reported state and the
//! renderer's media clock. No GPUI, wgpu or FFmpeg types; time is passed in,
//! so the clock is tested with a fake one.
//!
//! Behavior rules and their sources (docs/media.md "Playback"):
//! - A background video starts at its first frame when its cue is applied,
//!   never earlier: preparation only primes the first frame.
//! - Repeating on loops until something else goes live (SRC-10); off, the
//!   video plays once and holds its last frame (UNOBSERVED best guess).
//! - Pause holds the current frame; Play continues from there; Restart plays
//!   from the first frame, also from Paused or Ended (UNOBSERVED best guess).
//! - Stop shows the first frame and stands still. Seek goes to a place in a
//!   video that plays once and never starts one that stands still, so nothing
//!   moves or sounds before Play (UNOBSERVED best guess).
//! - Masks never pause the clock: Black, Clear and Logo hide or show the
//!   picture while the video keeps running underneath (EW8-OBS-006 is
//!   unobserved; best guess, so lifting a mask shows the current position).
use crate::scene::ContentVersion;
use std::time::{Duration, Instant};

/// An operator transport command for the live video (Safety lane: it never
/// waits behind a slide in preparation).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaAction {
    Play,
    Pause,
    Restart,
    Stop,
    Seek(Duration),
}

/// How loud the output plays, whatever video is on it (M2-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Level {
    /// 0 to 100.
    pub percent: u8,
    pub muted: bool,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            percent: 100,
            muted: false,
        }
    }
}

impl Level {
    /// What samples are multiplied by. Squared, because loudness is heard
    /// about like that: half way sounds like half (best guess, EW's curve is
    /// unobserved).
    pub fn gain(self) -> f32 {
        if self.muted {
            return 0.;
        }
        let share = f32::from(self.percent.min(100)) / 100.;
        share * share
    }
}

/// What a video file is set to (EW8-OBS-104): the part of it that plays, and
/// how loud that part is before the output's own [`Level`]. In milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Clip {
    pub start: u32,
    /// `None` is the end of the file.
    pub end: Option<u32>,
    pub level: Level,
}

impl Clip {
    /// The shortest part, in milliseconds.
    pub const SHORTEST: u32 = 1000;
    pub const BYTES: usize = 10;

    pub fn is_valid(&self) -> bool {
        self.level.percent <= 100
            && self
                .end
                .is_none_or(|end| end >= self.start.saturating_add(Self::SHORTEST))
    }

    pub fn start(&self) -> Duration {
        Duration::from_millis(self.start.into())
    }

    /// Whether the whole file plays.
    pub fn is_whole(&self) -> bool {
        self.start == 0 && self.end.is_none()
    }

    /// How long the part is, `file` being the length of the whole video.
    pub fn length(&self, file: Option<Duration>) -> Option<Duration> {
        let end = self.end.map(|end| Duration::from_millis(end.into()));
        let end = match (end, file) {
            (Some(end), Some(file)) => end.min(file),
            (end, file) => end.or(file)?,
        };
        Some(end.saturating_sub(self.start()))
    }

    /// Start, end (0 is the end of the file), percent, muted.
    pub fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut bytes = [0; Self::BYTES];
        bytes[..4].copy_from_slice(&self.start.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.end.unwrap_or(0).to_le_bytes());
        bytes[8] = self.level.percent;
        bytes[9] = u8::from(self.level.muted);
        bytes
    }

    /// Strict inverse of [`Self::to_bytes`] for a valid clip.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; Self::BYTES] = bytes.try_into().ok()?;
        let number = |at: usize| u32::from_le_bytes([0, 1, 2, 3].map(|i| bytes[at + i]));
        let clip = Self {
            start: number(0),
            end: Some(number(4)).filter(|end| *end > 0),
            level: Level {
                percent: bytes[8],
                muted: match bytes[9] {
                    0 => false,
                    1 => true,
                    _ => return None,
                },
            },
        };
        clip.is_valid().then_some(clip)
    }
}

/// `hh:mm:ss.cc` of a place in a video, as EW writes Start and End Position.
pub fn place_text(ms: u32) -> String {
    let seconds = ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{hours:02}:{minutes:02}:{seconds:02}.{:02}", ms % 1000 / 10)
}

/// The milliseconds of a typed place: `s`, `m:s` or `h:m:s`, the seconds with
/// up to two decimals after a dot or a comma. Only the first number may be
/// larger than a clock shows.
pub fn read_place(text: &str) -> Option<u32> {
    let digits = |part: &str, most: usize| {
        (!part.is_empty() && part.len() <= most && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    let (whole, decimals) = match text.trim().split_once(['.', ',']) {
        Some((whole, decimals)) => (
            whole,
            digits(decimals, 2)? * 10u32.pow(3 - decimals.len() as u32),
        ),
        None => (text.trim(), 0),
    };
    let mut seconds = 0u32;
    for (at, part) in whole.split(':').enumerate() {
        let part = digits(part.trim(), if at == 0 { 5 } else { 2 })?;
        if at > 2 || (at > 0 && part >= 60) {
            return None;
        }
        seconds = seconds.checked_mul(60)?.checked_add(part)?;
    }
    seconds.checked_mul(1000)?.checked_add(decimals)
}

/// What the player still has to do. Commands that arrive while it opens the
/// video at another place are merged, so a Pause right after a Seek keeps the
/// place and a dragged slider ends at the last one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub place: Option<Duration>,
    pub play: Option<bool>,
}

impl Wanted {
    pub fn add(&mut self, action: MediaAction) {
        match action {
            MediaAction::Play => self.play = Some(true),
            MediaAction::Pause => self.play = Some(false),
            MediaAction::Restart | MediaAction::Stop => {
                self.place = Some(Duration::ZERO);
                self.play = Some(action == MediaAction::Restart);
            }
            MediaAction::Seek(place) => self.place = Some(place),
        }
    }
}

/// Where the renderer's applied video stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayState {
    /// First frame shown, clock not started (prepared, not yet applied).
    Primed,
    Playing,
    Paused,
    /// Played once to the end (Repeating off); the last frame stays.
    Ended,
    /// The decoder failed after the cue was applied; the last good frame
    /// stays on screen.
    Failed,
}

/// The audio of the applied video (M2-04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioState {
    /// The video has no audio stream.
    #[default]
    None,
    /// Playing to an audio device.
    Playing,
    /// No device could be opened (or none is built for this platform): the
    /// audio is decoded and consumed in step with the video, but silent.
    NoDevice,
    /// The device or the audio decode failed; the video plays on silently.
    Failed,
}

/// The renderer's report about the video of its applied scene. Position is
/// the presented frame's time, not the requested one. Both count from the
/// start of the part that plays ([`Clip`]), and so does a `Seek`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MediaStatus {
    /// The applied scene the video belongs to.
    pub scene: ContentVersion,
    pub state: PlayState,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub audio: AudioState,
}

/// The media clock of one playing video: position advances with wall time
/// only while playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeline {
    state: PlayState,
    /// Position when the clock last stopped or `since` was taken.
    base: Duration,
    /// When the clock started running from `base` (Playing only).
    since: Option<Instant>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Timeline {
    pub fn new() -> Self {
        Self::at(Duration::ZERO)
    }

    /// Primed, to start from `place`.
    pub fn at(place: Duration) -> Self {
        Self {
            state: PlayState::Primed,
            base: place,
            since: None,
        }
    }

    pub fn state(&self) -> PlayState {
        self.state
    }

    /// The media time to present at `now`.
    pub fn position(&self, now: Instant) -> Duration {
        match self.since {
            Some(since) => self.base + now.saturating_duration_since(since),
            None => self.base,
        }
    }

    /// The cue was applied: a primed video starts from the frame it shows.
    /// Idempotent for a video already running (a later slide sharing it).
    pub fn start(&mut self, now: Instant) {
        if self.state == PlayState::Primed {
            self.run(self.base, now);
        }
    }

    fn run(&mut self, from: Duration, now: Instant) {
        self.state = PlayState::Playing;
        self.base = from;
        self.since = Some(now);
    }

    fn hold(&mut self, state: PlayState, now: Instant) {
        self.base = self.position(now);
        self.since = None;
        self.state = state;
    }

    /// Play or Pause. Changes nothing for a video that already does, has
    /// ended or has failed: the last two need a [`Self::jump`] first.
    pub fn set_playing(&mut self, play: bool, now: Instant) {
        match (play, self.state) {
            (false, PlayState::Playing | PlayState::Primed) => self.hold(PlayState::Paused, now),
            (true, PlayState::Paused | PlayState::Primed) => self.run(self.base, now),
            _ => {}
        }
    }

    /// The video was opened again at `place`, from any state.
    pub fn jump(&mut self, place: Duration, play: bool, now: Instant) {
        self.run(place, now);
        if !play {
            self.hold(PlayState::Paused, now);
        }
    }

    /// The source ran out (Repeating off) at the last frame's time.
    pub fn end(&mut self, last: Duration) {
        self.base = last;
        self.since = None;
        self.state = PlayState::Ended;
    }

    pub fn fail(&mut self, now: Instant) {
        self.hold(PlayState::Failed, now);
    }

    /// Whether a frame stamped `pts` is due at `now`.
    pub fn due(&self, pts: Duration, now: Instant) -> bool {
        pts <= self.position(now)
    }

    /// How long until a frame stamped `pts` is due; `None` while the clock
    /// stands still (nothing becomes due by waiting).
    pub fn until(&self, pts: Duration, now: Instant) -> Option<Duration> {
        self.since?;
        Some(pts.saturating_sub(self.position(now)))
    }

    /// The renderer's report, `position` being the presented frame's time.
    pub fn status(
        &self,
        scene: ContentVersion,
        position: Duration,
        duration: Option<Duration>,
        audio: AudioState,
    ) -> MediaStatus {
        MediaStatus {
            scene,
            state: self.state,
            position,
            duration,
            audio,
        }
    }
}

/// "m:ss" (or "h:mm:ss") of a media position, for the Live transport row.
pub fn clock_text(position: Duration) -> String {
    let seconds = position.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn a_primed_video_stands_still_until_its_cue_applies() {
        let t0 = Instant::now();
        let mut timeline = Timeline::new();
        assert_eq!(timeline.state(), PlayState::Primed);
        assert_eq!(timeline.position(t0 + ms(500)), Duration::ZERO);
        assert!(timeline.due(Duration::ZERO, t0));
        assert!(!timeline.due(ms(1), t0 + ms(900)));
        assert_eq!(timeline.until(ms(40), t0), None);
        timeline.start(t0 + ms(1000));
        assert_eq!(timeline.state(), PlayState::Playing);
        assert_eq!(timeline.position(t0 + ms(1250)), ms(250));
        assert_eq!(timeline.until(ms(300), t0 + ms(1250)), Some(ms(50)));
        // A later slide sharing the video does not restart it.
        timeline.start(t0 + ms(2000));
        assert_eq!(timeline.position(t0 + ms(2000)), ms(1000));
    }

    #[test]
    fn pause_holds_play_continues_and_a_jump_moves_the_clock() {
        let t0 = Instant::now();
        let mut timeline = Timeline::new();
        timeline.start(t0);
        timeline.set_playing(false, t0 + ms(700));
        assert_eq!(timeline.state(), PlayState::Paused);
        assert_eq!(timeline.position(t0 + ms(5000)), ms(700));
        timeline.set_playing(true, t0 + ms(5000));
        assert_eq!(timeline.position(t0 + ms(5300)), ms(1000));
        timeline.set_playing(true, t0 + ms(5300));
        assert_eq!(timeline.position(t0 + ms(5400)), ms(1100), "repeat");
        // Opened again elsewhere: standing still, then playing.
        timeline.jump(ms(2000), false, t0 + ms(6000));
        assert_eq!(timeline.state(), PlayState::Paused);
        assert_eq!(timeline.position(t0 + ms(6900)), ms(2000));
        timeline.set_playing(true, t0 + ms(7000));
        assert_eq!(timeline.position(t0 + ms(7010)), ms(2010));
        timeline.jump(Duration::ZERO, true, t0 + ms(8000));
        assert_eq!(timeline.position(t0 + ms(8100)), ms(100));
    }

    #[test]
    fn the_end_and_a_failure_hold_until_a_jump() {
        let t0 = Instant::now();
        let mut timeline = Timeline::new();
        timeline.start(t0);
        timeline.end(ms(2900));
        assert_eq!(timeline.state(), PlayState::Ended);
        assert_eq!(timeline.position(t0 + ms(9000)), ms(2900));
        for play in [false, true] {
            timeline.set_playing(play, t0 + ms(9000));
            assert_eq!(timeline.state(), PlayState::Ended);
        }
        timeline.jump(Duration::ZERO, true, t0 + ms(9000));
        timeline.fail(t0 + ms(9400));
        for play in [false, true] {
            timeline.set_playing(play, t0 + ms(9500));
            assert_eq!(timeline.state(), PlayState::Failed);
        }
        assert_eq!(timeline.position(t0 + ms(9900)), ms(400));
        timeline.jump(Duration::ZERO, true, t0 + ms(9900));
        assert_eq!(timeline.state(), PlayState::Playing);
    }

    #[test]
    fn commands_for_a_busy_player_add_up_to_the_last_intent() {
        let after = |actions: &[MediaAction]| {
            let mut wanted = Wanted::default();
            actions.iter().for_each(|action| wanted.add(*action));
            (wanted.place, wanted.play)
        };
        use MediaAction::*;
        let (five, nine) = (ms(5000), ms(9000));
        assert_eq!(after(&[Seek(five), Seek(nine)]), (Some(nine), None));
        assert_eq!(after(&[Seek(five), Pause]), (Some(five), Some(false)));
        assert_eq!(after(&[Pause, Seek(five), Play]), (Some(five), Some(true)));
        assert_eq!(
            after(&[Restart, Pause]),
            (Some(Duration::ZERO), Some(false))
        );
        assert_eq!(after(&[Seek(five), Stop]), after(&[Restart, Pause]));
        assert_eq!(after(&[Stop, Seek(five)]), (Some(five), Some(false)));
        assert_eq!(after(&[Stop, Restart]), (Some(Duration::ZERO), Some(true)));
    }

    #[test]
    fn pause_before_apply_keeps_the_first_frame_and_play_starts_it() {
        let t0 = Instant::now();
        let mut timeline = Timeline::new();
        timeline.set_playing(false, t0);
        timeline.start(t0 + ms(100)); // applied while paused: stays paused
        assert_eq!(timeline.state(), PlayState::Paused);
        timeline.set_playing(true, t0 + ms(200));
        assert_eq!(timeline.position(t0 + ms(300)), ms(100));
    }

    #[test]
    fn a_typed_place_reads_as_a_clock_or_as_seconds() {
        for (text, ms) in [
            ("00:01:05.50", Some(65_500)),
            ("1:05", Some(65_000)),
            (" 7 ", Some(7_000)),
            ("90", Some(90_000)),
            ("90:00", Some(5_400_000)),
            ("7,25", Some(7_250)),
            ("0.05", Some(50)),
            ("1:02:03.4", Some(3_723_400)),
            ("1:60", None),
            ("1:5:99", None),
            ("1:2:3:4", None),
            ("", None),
            ("1:", None),
            ("1.", None),
            (".5", None),
            ("1.234", None),
            ("-1", None),
            ("99999:00:00", None),
        ] {
            assert_eq!(read_place(text), ms, "{text:?}");
        }
        assert_eq!(place_text(3_723_456), "01:02:03.45");
        assert_eq!(read_place(&place_text(359_999_990)), Some(359_999_990));
    }

    #[test]
    fn a_clip_is_long_enough_and_its_bytes_read_back() {
        let clip = Clip {
            start: 1_500,
            end: Some(2_500),
            level: Level {
                percent: 40,
                muted: true,
            },
        };
        for clip in [Clip::default(), clip] {
            assert_eq!(Clip::from_bytes(&clip.to_bytes()), Some(clip));
        }
        assert_eq!(clip.length(Some(ms(9_000))), Some(ms(1_000)));
        assert_eq!(
            clip.length(Some(ms(2_000))),
            Some(ms(500)),
            "a shorter file"
        );
        assert_eq!(clip.length(None), Some(ms(1_000)));
        let open = Clip { end: None, ..clip };
        assert_eq!(open.length(Some(ms(9_000))), Some(ms(7_500)));
        assert_eq!(open.length(None), None);
        for (at, value) in [(4, 0xc3), (8, 101), (9, 2)] {
            let mut bytes = clip.to_bytes();
            bytes[at] = value; // 2,499 ms: a moment too short
            assert_eq!(Clip::from_bytes(&bytes), None, "{at}");
        }
        assert_eq!(Clip::from_bytes(&clip.to_bytes()[..9]), None);
    }

    #[test]
    fn clock_text_uses_minutes_and_seconds_then_hours() {
        assert_eq!(clock_text(Duration::ZERO), "0:00");
        assert_eq!(clock_text(ms(65_900)), "1:05");
        assert_eq!(clock_text(Duration::from_secs(3 * 3600 + 7)), "3:00:07");
    }
}
