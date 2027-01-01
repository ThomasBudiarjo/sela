//! Frame timing of a renderer process (M0-09, M5-05): numbers only, in fixed
//! memory, never slide content.
//!
//! A change is timed from when the event loop has it to when its frame is
//! handed to the system. That is not when the display shows it: only a camera
//! can tell that.
use std::{
    sync::mpsc::{SyncSender, TrySendError},
    time::{Duration, Instant},
};

/// A change that takes longer than two frames at 60 Hz: one for the pacing,
/// one for the wait on the display.
const LATE: Duration = Duration::from_micros(33_334);
/// A line after trouble comes soon; one about calm running comes rarely.
const TROUBLE_EVERY: Duration = Duration::from_secs(60);
const CALM_EVERY: Duration = Duration::from_secs(600);

#[derive(Default)]
struct Span {
    count: u32,
    total: Duration,
    longest: Duration,
}
impl Span {
    fn add(&mut self, took: Duration) {
        self.count += 1;
        self.total += took;
        self.longest = self.longest.max(took);
    }
    fn average(&self) -> Duration {
        self.total / self.count.max(1)
    }
}

/// What happened since the last line.
#[derive(Default)]
struct Window {
    changes: Span,
    late: u32,
    /// Redraws that got no surface to draw on: occluded, timed out, outdated.
    no_surface: u32,
    prepared: Span,
    video_gaps: Span,
    video_skipped: u32,
}

pub struct Timing {
    name: &'static str,
    since: Instant,
    window: Window,
    /// When the oldest change not shown yet arrived.
    wanted: Option<Instant>,
    video_frame: bool,
    video_shown: Option<Instant>,
    /// The log writer: the event loop never writes a file itself.
    lines: SyncSender<String>,
}
impl Timing {
    pub fn new(name: &'static str, now: Instant, lines: SyncSender<String>) -> Self {
        Self {
            name,
            since: now,
            window: Window::default(),
            wanted: None,
            video_frame: false,
            video_shown: None,
            lines,
        }
    }

    /// Something new waits to be shown.
    pub fn want(&mut self, now: Instant) {
        self.wanted.get_or_insert(now);
    }

    /// The video put a new frame in its texture.
    pub fn video_frame(&mut self) {
        self.video_frame = true;
    }

    pub fn prepared(&mut self, took: Duration) {
        self.window.prepared.add(took);
    }

    /// A frame went out. `video` is the applied video, if any: whether it
    /// plays, and how many frames it skipped since the last call.
    pub fn shown(&mut self, now: Instant, video: Option<(bool, u32)>) {
        if let Some(wanted) = self.wanted.take() {
            let took = now.saturating_duration_since(wanted);
            self.window.changes.add(took);
            self.window.late += u32::from(took > LATE);
        }
        let fresh = std::mem::take(&mut self.video_frame);
        let (playing, skipped) = video.unwrap_or_default();
        self.window.video_skipped += skipped;
        if !playing {
            // A pause is no gap.
            self.video_shown = None;
        } else if fresh && let Some(last) = self.video_shown.replace(now) {
            self.window
                .video_gaps
                .add(now.saturating_duration_since(last));
        }
    }

    /// The redraw found no surface; it is tried again.
    pub fn no_surface(&mut self) {
        self.window.no_surface += 1;
        self.wanted = None;
    }

    /// Nobody sees the output (M1-03c): what it shows next ends no gap.
    pub fn unseen(&mut self) {
        self.wanted = None;
        self.video_frame = false;
        self.video_shown = None;
    }

    /// The change was refused, or needs no new frame.
    pub fn not_shown(&mut self) {
        self.wanted = None;
    }

    /// Hands a line to the writer when one is due. A busy writer keeps the
    /// numbers for the next try.
    pub fn report(&mut self, now: Instant) {
        let w = &self.window;
        let trouble = w.late + w.no_surface + w.video_skipped > 0;
        let every = if trouble { TROUBLE_EVERY } else { CALM_EVERY };
        if now.saturating_duration_since(self.since) < every {
            return;
        }
        if let Some(line) = self.line(now)
            && let Err(TrySendError::Full(_)) = self.lines.try_send(line)
        {
            return;
        }
        self.window = Window::default();
        self.since = now;
    }

    /// The numbers since the last line, or `None` when nothing happened.
    pub fn line(&self, now: Instant) -> Option<String> {
        let w = &self.window;
        if w.changes.count + w.no_surface + w.prepared.count == 0 {
            return None;
        }
        let ms = |time: Duration| time.as_secs_f64() * 1000.;
        let mut line = format!(
            "{} timing over {} s: {} changes shown, average {:.1} ms, longest {:.1} ms, {} late, \
             {} without a surface",
            self.name,
            now.saturating_duration_since(self.since).as_secs(),
            w.changes.count,
            ms(w.changes.average()),
            ms(w.changes.longest),
            w.late,
            w.no_surface,
        );
        if w.prepared.count > 0 {
            line += &format!(
                "; {} cues prepared, average {:.1} ms, longest {:.1} ms",
                w.prepared.count,
                ms(w.prepared.average()),
                ms(w.prepared.longest),
            );
        }
        if w.video_gaps.count + w.video_skipped > 0 {
            line += &format!(
                "; {} video gaps, average {:.1} ms, longest {:.1} ms, {} frames skipped",
                w.video_gaps.count,
                ms(w.video_gaps.average()),
                ms(w.video_gaps.longest),
                w.video_skipped,
            );
        }
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, sync_channel};

    fn timing() -> (Timing, Instant, Receiver<String>) {
        let start = Instant::now();
        let (lines, written) = sync_channel(1);
        (Timing::new("audience", start, lines), start, written)
    }

    const fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn a_change_is_timed_from_its_first_request_and_an_idle_redraw_is_not() {
        let (mut timing, start, _written) = timing();
        timing.shown(start, None);
        assert_eq!(timing.line(start), None, "an idle redraw is no change");
        timing.want(start);
        timing.want(start + ms(20));
        timing.shown(start + ms(30), None);
        timing.want(start + ms(100));
        timing.shown(start + ms(150), None);
        // Hidden for a second: no surface, not a late change.
        timing.want(start + ms(200));
        timing.no_surface();
        timing.want(start + ms(1200));
        timing.shown(start + ms(1210), None);
        timing.prepared(ms(12));
        assert_eq!(
            timing.line(start + ms(2000)).unwrap(),
            "audience timing over 2 s: 3 changes shown, average 30.0 ms, longest 50.0 ms, 1 late, \
             1 without a surface; 1 cues prepared, average 12.0 ms, longest 12.0 ms"
        );
    }

    #[test]
    fn a_video_that_nobody_sees_leaves_no_gap() {
        let (mut timing, start, _written) = timing();
        for (at, seen) in [(0, true), (40, true), (80, false), (60_000, true)] {
            timing.video_frame();
            match seen {
                true => timing.shown(start + ms(at), Some((true, 0))),
                false => timing.unseen(),
            }
        }
        assert_eq!(timing.window.video_gaps.count, 1);
        assert_eq!(timing.window.video_gaps.longest, ms(40));
    }

    #[test]
    fn video_gaps_leave_out_a_pause_and_redraws_without_a_new_frame() {
        let (mut timing, start, _written) = timing();
        let mut frame = |at, fresh, playing, skipped| {
            timing.want(start + ms(at));
            if fresh {
                timing.video_frame();
            }
            timing.shown(start + ms(at), Some((playing, skipped)));
        };
        frame(0, true, true, 0);
        frame(40, true, true, 0);
        frame(50, false, true, 0); // a mask over the running video
        frame(120, true, true, 1);
        frame(130, true, false, 0); // paused
        frame(9000, true, true, 0);
        frame(9030, true, true, 0);
        let line = timing.line(start + ms(9030)).unwrap();
        assert!(
            line.ends_with("; 3 video gaps, average 50.0 ms, longest 80.0 ms, 1 frames skipped"),
            "{line}"
        );
    }

    #[test]
    fn trouble_is_written_within_a_minute_calm_every_ten_and_idle_never() {
        let (mut timing, start, written) = timing();
        let minute = |n: u64| start + Duration::from_secs(60 * n);
        timing.report(minute(20));
        assert!(written.try_recv().is_err(), "idle");
        timing.want(minute(20));
        timing.shown(minute(20) + ms(5), None);
        timing.report(minute(29));
        assert!(written.try_recv().is_err(), "calm, not due yet");
        timing.report(minute(30));
        assert!(written.try_recv().unwrap().contains("over 600 s"));
        timing.want(minute(30));
        timing.shown(minute(30) + ms(500), None);
        timing.report(minute(31) - ms(1));
        assert!(written.try_recv().is_err(), "trouble, not due yet");
        timing.report(minute(31));
        // The writer is stuck on that line: the next one waits and adds up.
        for n in [31, 32] {
            timing.want(minute(n));
            timing.shown(minute(n) + ms(500), None);
            timing.report(minute(n + 1));
        }
        assert!(written.try_recv().unwrap().contains(" 1 changes shown"));
        timing.report(minute(34));
        let line = written.try_recv().unwrap();
        assert!(line.contains("over 180 s: 2 changes shown"), "{line}");
    }
}
