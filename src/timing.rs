//! When a slide gives way to the next one by itself (M4-02, EW8-OBS-105 and
//! 106): EasyWorship's Advance and Delay. No GPUI types; time is passed in.
//!
//! A slide without a timing waits for the operator (On Click). Whatever moves
//! on does so from here, so a slide the operator chose starts its own time and
//! no timer of an earlier one can end it.
use crate::playback::PlayState;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Advance {
    /// When its video ends; a picture has no end, so it is only the delay.
    Automatic,
    /// After the delay, whatever is on it.
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timing {
    pub advance: Advance,
    /// In milliseconds.
    pub delay: u32,
}

/// How long a video that was just sent may still be reported as ended: it is
/// being opened again from its start.
const REOPENING: Duration = Duration::from_secs(5);

impl Timing {
    /// The least time a slide without a video, or with a fixed time, stays:
    /// a loop of them never flickers (best guess, EW has no such limit).
    pub const SHORTEST: u32 = 1000;
    pub const LONGEST: u32 = 24 * 60 * 60 * 1000;
    pub const BYTES: usize = 5;

    pub fn is_valid(&self) -> bool {
        self.delay <= Self::LONGEST
    }

    pub fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut bytes = [0; Self::BYTES];
        bytes[0] = match self.advance {
            Advance::Automatic => 0,
            Advance::Fixed => 1,
        };
        bytes[1..].copy_from_slice(&self.delay.to_le_bytes());
        bytes
    }

    /// Strict inverse of [`Self::to_bytes`] for a valid timing.
    pub fn from_bytes(bytes: [u8; Self::BYTES]) -> Option<Self> {
        let [advance, delay @ ..] = bytes;
        let timing = Self {
            advance: match advance {
                0 => Advance::Automatic,
                1 => Advance::Fixed,
                _ => return None,
            },
            delay: u32::from_le_bytes(delay),
        };
        timing.is_valid().then_some(timing)
    }
}

/// The time of the slide on screen.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    last: Instant,
    /// Counted towards the delay.
    waited: Duration,
    /// Its video was seen before its end.
    seen: bool,
    /// How long it was not.
    unseen: Duration,
}

impl Shown {
    pub fn new(now: Instant) -> Self {
        Self {
            last: now,
            waited: Duration::ZERO,
            seen: false,
            unseen: Duration::ZERO,
        }
    }

    /// What is left before the next slide; `None` while that depends on the
    /// video. `video` is `None` for a slide without one, and its state is
    /// `None` until the renderer reports it. A paused video holds the time.
    pub fn left(
        &mut self,
        timing: Timing,
        video: Option<Option<PlayState>>,
        now: Instant,
    ) -> Option<Duration> {
        let passed = now.saturating_duration_since(self.last);
        self.last = now;
        let delay = Duration::from_millis(timing.delay.into());
        let shortest = Duration::from_millis(Timing::SHORTEST.into());
        let total = match (timing.advance, video) {
            (Advance::Fixed, Some(Some(PlayState::Paused))) => {
                return Some(delay.max(shortest).saturating_sub(self.waited));
            }
            (Advance::Fixed, _) | (Advance::Automatic, None) => delay.max(shortest),
            (Advance::Automatic, Some(state)) => match state {
                Some(PlayState::Ended) if !self.seen => {
                    self.unseen += passed;
                    self.seen = self.unseen >= REOPENING;
                    return None;
                }
                Some(PlayState::Ended) => delay,
                // Never one failure right after another.
                Some(PlayState::Failed) => delay.max(shortest),
                Some(_) => {
                    self.seen = true;
                    self.waited = Duration::ZERO;
                    return None;
                }
                None => return None,
            },
        };
        self.waited += passed;
        Some(total.saturating_sub(self.waited))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn timing(advance: Advance, delay: u32) -> Timing {
        Timing { advance, delay }
    }

    #[test]
    fn bytes_round_trip_and_anything_else_is_refused() {
        for advance in [Advance::Automatic, Advance::Fixed] {
            for delay in [0, 1, 5000, Timing::LONGEST] {
                let timing = timing(advance, delay);
                assert_eq!(Timing::from_bytes(timing.to_bytes()), Some(timing));
            }
        }
        assert_eq!(Timing::from_bytes([2, 0, 0, 0, 0]), None);
        let long = timing(Advance::Fixed, Timing::LONGEST + 1);
        assert_eq!(Timing::from_bytes(long.to_bytes()), None);
    }

    #[test]
    fn a_picture_stays_for_its_delay_and_never_less_than_a_second() {
        let start = Instant::now();
        for advance in [Advance::Automatic, Advance::Fixed] {
            for (delay, total) in [(0, 1000), (999, 1000), (5000, 5000)] {
                let timing = timing(advance, delay);
                let mut shown = Shown::new(start);
                let mut left = |at| shown.left(timing, None, start + ms(at));
                assert_eq!(left(0), Some(ms(total)));
                assert_eq!(left(400), Some(ms(total - 400)));
                assert_eq!(left(total - 1), Some(ms(1)));
                assert_eq!(left(total), Some(ms(0)));
                assert_eq!(left(total + 50), Some(ms(0)));
            }
        }
    }

    #[test]
    fn automatic_waits_for_the_end_of_the_video_and_then_for_the_delay() {
        let start = Instant::now();
        let mut shown = Shown::new(start);
        let mut left = |state, at| {
            let timing = timing(Advance::Automatic, 300);
            shown.left(timing, Some(state), start + ms(at))
        };
        assert_eq!(left(None, 100), None);
        // The end of its last round, reported while it is opened again.
        assert_eq!(left(Some(PlayState::Ended), 200), None);
        assert_eq!(left(Some(PlayState::Playing), 9000), None);
        assert_eq!(left(Some(PlayState::Paused), 60_000), None);
        assert_eq!(left(Some(PlayState::Playing), 60_100), None);
        assert_eq!(left(Some(PlayState::Ended), 60_200), Some(ms(200)));
        // The operator plays it again.
        assert_eq!(left(Some(PlayState::Playing), 60_300), None);
        assert_eq!(left(Some(PlayState::Failed), 60_350), Some(ms(950)));
        assert_eq!(left(Some(PlayState::Failed), 61_300), Some(ms(0)));
    }

    #[test]
    fn a_video_nobody_saw_playing_does_not_hold_the_show_forever() {
        let start = Instant::now();
        let mut shown = Shown::new(start);
        let mut left = |at| {
            let timing = timing(Advance::Automatic, 0);
            shown.left(timing, Some(Some(PlayState::Ended)), start + ms(at))
        };
        assert_eq!(left(4999), None);
        assert_eq!(left(5000), None);
        assert_eq!(left(5016), Some(ms(0)));
    }

    #[test]
    fn a_paused_video_holds_a_fixed_time() {
        let start = Instant::now();
        let mut shown = Shown::new(start);
        let mut left = |state, at| {
            let timing = timing(Advance::Fixed, 2000);
            shown.left(timing, Some(Some(state)), start + ms(at))
        };
        assert_eq!(left(PlayState::Playing, 500), Some(ms(1500)));
        assert_eq!(left(PlayState::Paused, 9000), Some(ms(1500)));
        // From here on, not from before the pause.
        assert_eq!(left(PlayState::Playing, 9100), Some(ms(1400)));
        // It does not wait for the end.
        assert_eq!(left(PlayState::Playing, 10_500), Some(ms(0)));
    }
}
