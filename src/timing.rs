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
    /// When the operator goes on. Only with Loop Slide: without it a slide has no
    /// timing at all.
    Click,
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
    /// Loop Slide: it comes again instead of the next one.
    pub looped: bool,
}

/// How long a video that was just sent may still be reported as ended: it is
/// being opened again from its start.
const REOPENING: Duration = Duration::from_secs(5);

impl Timing {
    /// The least time a slide without a video, or with a fixed time, stays:
    /// a loop of them never flickers (best guess, EW has no such limit).
    pub const SHORTEST: u32 = 1000;
    pub const LONGEST: u32 = 24 * 60 * 60 * 1000;
    /// EW's example of a fixed duration.
    pub const FIRST: u32 = 5000;
    /// What an arrow adds to the delay.
    pub const STEP: u32 = 1000;
    pub const BYTES: usize = 5;
    const LOOPED: u8 = 0x80;

    /// `None` for a slide that only waits for the operator.
    pub fn new(advance: Advance, delay: u32, looped: bool) -> Option<Self> {
        let click = advance == Advance::Click;
        (!click || looped).then_some(Self {
            advance,
            delay: if click { 0 } else { delay },
            looped,
        })
    }

    /// The three settings, also of a slide without a timing.
    pub fn parts(timing: Option<Self>) -> (Advance, u32, bool) {
        timing.map_or((Advance::Click, 0, false), |t| {
            (t.advance, t.delay, t.looped)
        })
    }

    /// `timing` with another Advance. `video` is whether the slide has one whose
    /// end it can wait for; any other slide needs a time.
    pub fn advancing(timing: Option<Self>, advance: Advance, video: bool) -> Option<Self> {
        let (was, before, looped) = Self::parts(timing);
        let delay = match advance {
            Advance::Fixed if before == 0 => Self::FIRST,
            Advance::Automatic if was == Advance::Click && !video => Self::FIRST,
            _ => before,
        };
        Self::new(advance, delay, looped)
    }

    /// One arrow longer or shorter.
    pub fn stepped(self, longer: bool) -> Self {
        let delay = match longer {
            true => (self.delay + Self::STEP).min(Self::LONGEST),
            false => self.delay.saturating_sub(Self::STEP),
        };
        Self { delay, ..self }
    }

    pub fn is_valid(&self) -> bool {
        self.delay <= Self::LONGEST
            && Self::new(self.advance, self.delay, self.looped) == Some(*self)
    }

    /// Whether its videos play again and again: a slide that loops without a
    /// wait in between. `None` leaves them as they are.
    pub fn repeats(&self) -> Option<bool> {
        match (self.advance, self.looped && self.delay == 0) {
            (Advance::Click | Advance::Automatic, true) => Some(true),
            // The end of one that repeats never comes (UNOBSERVED best guess).
            (Advance::Automatic, false) => Some(false),
            _ => None,
        }
    }

    pub fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut bytes = [0; Self::BYTES];
        bytes[0] = match self.advance {
            Advance::Automatic => 0,
            Advance::Fixed => 1,
            Advance::Click => 2,
        };
        if self.looped {
            bytes[0] |= Self::LOOPED;
        }
        bytes[1..].copy_from_slice(&self.delay.to_le_bytes());
        bytes
    }

    /// Strict inverse of [`Self::to_bytes`] for a valid timing.
    pub fn from_bytes(bytes: [u8; Self::BYTES]) -> Option<Self> {
        let [advance, delay @ ..] = bytes;
        let timing = Self {
            advance: match advance & !Self::LOOPED {
                0 => Advance::Automatic,
                1 => Advance::Fixed,
                2 => Advance::Click,
                _ => return None,
            },
            delay: u32::from_le_bytes(delay),
            looped: advance & Self::LOOPED != 0,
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
            (Advance::Click, _) => return None,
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
        Timing::new(advance, delay, false).unwrap()
    }

    #[test]
    fn bytes_round_trip_and_anything_else_is_refused() {
        for advance in [Advance::Automatic, Advance::Fixed] {
            for delay in [0, 1, 5000, Timing::LONGEST] {
                for looped in [false, true] {
                    let timing = Timing::new(advance, delay, looped).unwrap();
                    assert_eq!(Timing::from_bytes(timing.to_bytes()), Some(timing));
                }
            }
        }
        let click = Timing::new(Advance::Click, 5000, true).unwrap();
        assert_eq!(click.delay, 0);
        assert_eq!(Timing::from_bytes(click.to_bytes()), Some(click));
        // What says nothing is no timing, and there is one way to say the rest.
        assert_eq!(Timing::new(Advance::Click, 0, false), None);
        for bytes in [[2, 0, 0, 0, 0], [0x82, 1, 0, 0, 0], [3, 0, 0, 0, 0]] {
            assert_eq!(Timing::from_bytes(bytes), None);
        }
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
    fn videos_of_a_slide_that_loops_repeat_unless_it_waits() {
        use Advance::*;
        for (advance, delay, looped, repeats) in [
            (Click, 0, true, Some(true)),
            (Automatic, 0, true, Some(true)),
            // It comes again after the delay, so its video has to end.
            (Automatic, 3000, true, Some(false)),
            (Automatic, 0, false, Some(false)),
            (Fixed, 0, true, None),
            (Fixed, 5000, false, None),
        ] {
            let timing = Timing::new(advance, delay, looped).unwrap();
            assert_eq!(timing.repeats(), repeats, "{timing:?}");
        }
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
