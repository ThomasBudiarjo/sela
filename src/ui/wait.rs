//! When a wait is worth a message. Most of Sela's background work ends within
//! a few frames; naming it each time made the panes flicker and pushed the
//! slides down and up again. A wait is only named once it lasts longer than
//! [`PATIENCE`], so the message always means something is slow.

use std::time::{Duration, Instant};

/// Shorter waits pass without a message.
pub(crate) const PATIENCE: Duration = Duration::from_millis(600);

#[derive(Default)]
pub(crate) struct Wait {
    since: Option<Instant>,
    slow: bool,
}

impl Wait {
    /// Follows whether the work is still running. True when the message has
    /// to appear or go away.
    pub(crate) fn follow(&mut self, busy: bool, now: Instant) -> bool {
        if !busy {
            self.since = None;
        }
        let since = busy.then(|| *self.since.get_or_insert(now));
        let slow = since.is_some_and(|since| now.duration_since(since) >= PATIENCE);
        std::mem::replace(&mut self.slow, slow) != slow
    }

    /// The work has been running for a noticeable time.
    pub(crate) fn slow(&self) -> bool {
        self.slow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_is_named_only_once_it_is_long() {
        let start = Instant::now();
        let mut wait = Wait::default();
        assert!(!wait.follow(true, start));
        assert!(!wait.follow(true, start + PATIENCE - Duration::from_millis(1)));
        assert!(!wait.slow());
        assert!(wait.follow(true, start + PATIENCE), "the message appears");
        assert!(wait.slow());
        assert!(!wait.follow(true, start + 2 * PATIENCE), "once");
        assert!(wait.follow(false, start + 2 * PATIENCE), "and goes away");
        // The next wait starts from its own beginning.
        assert!(!wait.follow(true, start + 5 * PATIENCE));
        assert!(!wait.slow());
    }
}
