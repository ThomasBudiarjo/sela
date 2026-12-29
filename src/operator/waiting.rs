//! The waits of the operator window that are named once they are slow
//! (`ui::wait`).

use super::*;
use crate::ui::wait::Wait;

/// One clock per place that names a wait.
#[derive(Default)]
pub(crate) struct Waits {
    /// The way of a slide, mask or logo to the audience.
    pub(crate) live: Wait,
    /// What the renderer had confirmed when `live` started: every slide that
    /// lands starts the clock again, so stepping quickly is not "slow".
    confirmed: Option<ContentVersion>,
    /// Saving or opening a schedule.
    pub(crate) schedule: Wait,
    /// Opening another profile.
    pub(crate) profile: Wait,
    /// The last writes before the window closes.
    pub(crate) closing: Wait,
    /// Settings and monitors for the Options dialog.
    pub(crate) options: Wait,
    /// The check behind the file review dialog.
    pub(crate) files: Wait,
    /// The Bibles, which install on the first visit to Scriptures.
    pub(crate) scripture: Wait,
}

impl Operator {
    pub(crate) fn poll_waits(&mut self, now: Instant) -> bool {
        let confirmed = self.output.as_ref().and_then(|output| match output.live() {
            LiveState::Confirmed(version) => Some(version),
            LiveState::Unknown => None,
        });
        let mut changed = false;
        if std::mem::replace(&mut self.waits.confirmed, confirmed) != confirmed {
            changed |= self.waits.live.follow(false, now);
        }
        changed |= self.waits.live.follow(self.live_busy(), now);
        changed |= self
            .waits
            .schedule
            .follow(self.schedule_busy() && self.file_prompt.is_none(), now);
        changed |= self
            .waits
            .profile
            .follow(self.profiles.switching.is_some(), now);
        changed |= self
            .waits
            .closing
            .follow(self.close_pending() || self.autosave_closing(), now);
        changed |= self.waits.options.follow(
            self.dialog == Some(Dialog::Options) && self.options_loading(),
            now,
        );
        changed |= self.waits.files.follow(
            self.dialog == Some(Dialog::Preflight) && self.assets.report.is_none(),
            now,
        );
        changed |= self
            .waits
            .scripture
            .follow(self.tab == 1 && self.scripture.catalog_pending, now);
        changed
    }

    /// Something the operator asked for has not reached the audience yet.
    pub(crate) fn live_busy(&self) -> bool {
        let Some(output) = &self.output else {
            return false;
        };
        let connected = matches!(output.status(), Status::Connected { .. });
        !self.pending_cues.is_empty()
            || self.deferred_send.is_some()
            || self.assets.is_held()
            || self
                .live_index(output.wanted().or(output.in_flight()))
                .is_some()
            || output.mask_pending().is_some()
            || (connected && self.masks.is_on(Mask::Logo) && !self.logo_ready())
    }
}
