//! Options dialog and the operator's view of the settings store. The sections
//! follow the observed EW Options inventory (EW8-OBS-054); Main Output ›
//! General (language, output monitor), Main Output › Song (Copyright Info,
//! `song.rs`), Scripture (`scripture.rs`), Transitions (`transitions.rs`) and Alerts (`alerts.rs`), Foldback › General (stage output, M3-01/02, drawn by
//! `stage::foldback_page`) and Alerts and Clocks (`foldback.rs`), Service Intervals (`services.rs`) and Advanced
//! (Schedule advance) exist so far, the rest are marked unavailable.

use super::controls::{Look, check_box, dialog_surface, dialog_title, mark_disabled};
use super::stage::OptionsSection;
use super::*;
use crate::{text_input, ui::icons};
use sela::{
    format::Margins,
    settings::{self, MonitorInfo, Settings},
};
use std::sync::Mutex;

mod alerts;
mod foldback;
mod fonts;
mod labels;
mod output;
mod scripture;
mod services;
mod song;
mod transitions;
pub(crate) use output::Which;
pub(crate) use song::OptionsTab;
pub(crate) use transitions::{DURATION_TAB, EASE_TAB};

/// The `--audience` monitor argument the audience launcher reads at spawn time.
#[derive(Default)]
pub(crate) struct MonitorSlot(Mutex<String>);

impl MonitorSlot {
    pub(crate) fn get(&self) -> String {
        let value = self.0.lock().map(|v| v.clone()).unwrap_or_default();
        if value.is_empty() {
            "secondary".into()
        } else {
            value
        }
    }

    fn set(&self, value: String) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = value;
        }
    }
}

type MonitorLister = Arc<dyn Fn() -> Vec<MonitorInfo> + Send + Sync>;

/// Process-level collaborators of the settings slice; tests inject fakes.
#[derive(Clone)]
pub(crate) struct SettingsConfig {
    pub(crate) slot: Arc<MonitorSlot>,
    pub(crate) list_monitors: MonitorLister,
    pub(crate) writer: settings::Writer,
    pub(crate) loader: settings::Loader,
    /// Writes `.selaschedule` files on the schedule file worker.
    pub(crate) schedule_writer: sela::schedule_file::Writer,
    /// Layout read before the window opened, so the first frame already uses it.
    pub(crate) initial_layout: Option<sela::pane_layout::Layout>,
    /// Finds FFmpeg once at startup on its own thread; `None` skips it.
    pub(crate) media_locator: Option<super::MediaLocator>,
}

pub(crate) enum RecentChange {
    Remember(PathBuf),
    Forget(PathBuf),
    SongOrder(SongOrder),
}

impl RecentChange {
    fn apply(self, settings: &mut Settings) {
        match self {
            Self::Remember(path) => settings.remember_recent(path),
            Self::Forget(path) => settings.forget_recent(&path),
            Self::SongOrder(order) => settings.song_order = order,
        }
    }
}

impl Default for SettingsConfig {
    fn default() -> Self {
        Self {
            slot: Arc::default(),
            list_monitors: Arc::new(Vec::new),
            writer: settings::default_writer(),
            loader: settings::default_loader(),
            schedule_writer: sela::schedule_file::default_writer(),
            initial_layout: None,
            media_locator: None,
        }
    }
}

pub(crate) struct SettingsState {
    pub(crate) current: Settings,
    worker: Option<settings::Worker>,
    load_note: Option<String>,
    save_error: Option<String>,
    /// The initial load replied (or there is nothing to load). Options stays
    /// inert until then so a draft never starts from defaults.
    loaded: bool,
    /// Accepted saves whose `Saved` reply has not been polled yet.
    pending_saves: usize,
    /// Recent-schedule changes made before `Loaded`, applied in order on top
    /// of the loaded list so a fast save or open is not forgotten.
    queued_recent: Vec<RecentChange>,
    /// A choice was applied before `Loaded`; the late reply must not undo it.
    applied: bool,
    /// Waiting for pending saves before the window closes.
    closing: Option<Task<()>>,
    /// The wait bound expired: the close skips the settings wait and only
    /// the schedule guard still applies.
    close_forced: bool,
    /// Don't Save was chosen for the quit: the schedule as it was then
    /// (document generation and pins). The settings wait that follows closes
    /// without asking about those edits again, but an edit made during the
    /// wait still prompts.
    discarded: Option<(u64, Vec<Pin>)>,
    /// `None` while the monitor list is loading.
    pub(crate) monitors: Option<Vec<MonitorInfo>>,
    slot: Arc<MonitorSlot>,
    /// Output monitor being edited while Options is open (`None` = default).
    pub(crate) draft: Option<Option<String>>,
    /// Language being edited while Options is open.
    pub(crate) language_draft: Option<Language>,
    rows: Vec<FocusHandle>,
    language_rows: Vec<FocusHandle>,
    /// `Settings::hold_schedule` being edited while Options is open.
    hold_draft: Option<bool>,
    advance_row: FocusHandle,
    lister: MonitorLister,
    _monitor_scan: Option<Task<()>>,
    /// Main Output tab choice and the Song tab's copyright drafts.
    pub(crate) song: song::SongOptions,
    /// Default Font, Song Font and the fonts beside it (M1-16a).
    pub(crate) fonts: fonts::FontOptions,
    /// The Alerts tab's drafts (M3-04).
    pub(crate) alerts: alerts::AlertOptions,
    /// The Scripture tab's drafts (M4-04a).
    pub(crate) scripture: scripture::ScriptureOptions,
    /// The Transitions tab's drafts (M0-07e).
    pub(crate) transitions: transitions::TransitionOptions,
    /// Custom Position, Screen Margins and Live at start (M1-16a).
    pub(crate) output: output::OutputOptions,
    /// Live output may still turn on by itself (`start_live`).
    pub(crate) start_live: bool,
    /// The Service Intervals being edited (M3-05).
    pub(crate) services: services::ServiceOptions,
    /// The table of Slide Labels being edited (M1-16a).
    pub(crate) labels: labels::LabelOptions,
    /// Foldback's tabs, and its Alerts and Clocks tab.
    pub(crate) clocks: foldback::ClockOptions,
}

/// Off the UI thread: it starts a process.
fn scan_monitors(lister: MonitorLister, cx: &mut Context<Operator>) -> gpui::Task<()> {
    let scan = cx.background_executor().spawn(async move { lister() });
    cx.spawn(async move |this, cx| {
        let monitors = scan.await;
        let _ = this.update(cx, |this, cx| {
            this.monitors_scanned(monitors);
            cx.notify();
        });
    })
}

impl SettingsState {
    pub(super) fn start(
        profile: Option<&Path>,
        config: SettingsConfig,
        cx: &mut Context<Operator>,
    ) -> Self {
        let worker = profile.and_then(|profile| {
            let worker = settings::Worker::start_with(
                settings::path_in(profile),
                config.writer.clone(),
                config.loader.clone(),
            )
            .ok()?;
            worker.load().then_some(worker)
        });
        let lister = config.list_monitors;
        let monitor_scan = scan_monitors(lister.clone(), cx);
        let loaded = worker.is_none();
        let state = Self {
            current: Settings::default(),
            worker,
            load_note: None,
            save_error: None,
            loaded,
            pending_saves: 0,
            queued_recent: Vec::new(),
            applied: false,
            closing: None,
            close_forced: false,
            discarded: None,
            monitors: None,
            slot: config.slot,
            draft: None,
            language_draft: None,
            rows: Vec::new(),
            language_rows: Vec::new(),
            hold_draft: None,
            advance_row: cx
                .focus_handle()
                .tab_index(ADVANCE_TAB_INDEX)
                .tab_stop(true),
            lister,
            _monitor_scan: Some(monitor_scan),
            song: song::SongOptions::new(cx),
            fonts: fonts::FontOptions::new(cx),
            alerts: alerts::AlertOptions::new(cx),
            scripture: scripture::ScriptureOptions::new(cx),
            transitions: transitions::TransitionOptions::new(cx),
            output: output::OutputOptions::new(cx),
            start_live: true,
            services: services::ServiceOptions::new(cx),
            labels: labels::LabelOptions::new(cx),
            clocks: foldback::ClockOptions::new(cx),
        };
        state.sync_slot();
        state
    }

    #[cfg(test)]
    pub(crate) fn loaded_for_test(&self) -> bool {
        self.loaded
    }

    #[cfg(test)]
    pub(crate) fn force_loaded_for_test(&mut self) {
        self.loaded = true;
    }

    pub(super) fn sync_slot(&self) {
        self.slot.set(match self.current.output_place {
            Some(place) => format!("at:{}", place.render()),
            None => settings::monitor_arg(
                self.current.output_monitor.as_deref(),
                self.monitors.as_deref(),
            ),
        });
    }

    fn monitor_missing(&self) -> bool {
        self.current.output_place.is_none()
            && settings::monitor_missing(
                self.current.output_monitor.as_deref(),
                self.monitors.as_deref(),
            )
    }
}

/// Section label, stable selector slug, built or not (EW8-OBS-054).
const SECTIONS: [(Msg, &str, bool); 6] = [
    (Msg::SectionMainOutput, "main-output", true),
    (Msg::SectionAlternateOutput, "alternate-output", false),
    (Msg::SectionFoldback, "foldback", true),
    (Msg::SectionServiceIntervals, "service-intervals", true),
    (Msg::SectionSlideLabels, "slide-labels", true),
    (Msg::SectionAdvanced, "advanced", true),
];

const MAIN_OUTPUT_TABS: [(Msg, &str, bool); 6] = [
    (Msg::OptionsTabGeneral, "general", true),
    (Msg::OptionsTabSong, "song", true),
    (Msg::OptionsTabScripture, "scripture", true),
    (Msg::TabPresentations, "presentations", true),
    (Msg::OptionsTabTransitions, "transitions", true),
    (Msg::ToolbarAlerts, "alerts", true),
];

/// Foldback tabs (EW8-OBS-056).
const FOLDBACK_TABS: [(Msg, &str, bool); 4] = [
    (Msg::OptionsTabGeneral, "general", true),
    (Msg::OptionsTabSong, "song", false),
    (Msg::OptionsTabScripture, "scripture", false),
    (Msg::OptionsTabAlertsClocks, "alerts-clocks", true),
];

const CLOSE_WAIT: Duration = Duration::from_secs(5);
const CLOSE_POLL: Duration = Duration::from_millis(25);
const MONITOR_TAB_INDEX: isize = 800;
const LANGUAGE_TAB_INDEX: isize = 780;
const ADVANCE_TAB_INDEX: isize = 850;

impl Operator {
    pub(crate) fn poll_settings(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        // The queue holds a handful of replies at most; bound the loop anyway.
        for _ in 0..4 {
            let Some(reply) = self
                .settings
                .worker
                .as_ref()
                .and_then(settings::Worker::poll)
            else {
                break;
            };
            changed = true;
            match reply {
                settings::Reply::Loaded(loaded) => {
                    self.settings.loaded = true;
                    self.settings.load_note = loaded.note;
                    if !self.settings.applied {
                        i18n::set_language(loaded.settings.language);
                        crate::ui::theme::set_dark(loaded.settings.dark);
                        let before = self.settings.current.transitions;
                        let margins = self.settings.current.screen_margins;
                        let stage_margins = self.settings.current.stage.margins;
                        self.settings.current = loaded.settings;
                        self.leave_scriptures(cx);
                        self.settings.sync_slot();
                        self.use_labels(cx);
                        if self.settings.current.transitions != before {
                            self.send_transitions();
                        }
                        if self.settings.current.screen_margins != margins {
                            self.send_margins();
                        }
                        if self.settings.current.stage.margins != stage_margins {
                            self.send_stage_margins();
                        }
                        if self.settings.draft.is_some() {
                            self.settings.draft =
                                Some(self.settings.current.output_monitor.clone());
                            self.settings.language_draft = Some(self.settings.current.language);
                            self.settings.hold_draft = Some(self.settings.current.hold_schedule);
                            let copyright = self.settings.current.copyright.clone();
                            self.reset_song_options(copyright, cx);
                            self.stage.draft = Some(self.settings.current.stage.clone());
                            self.settings.alerts.draft = Some(self.settings.current.alerts);
                            self.begin_transitions();
                            self.begin_scripture_options();
                            self.begin_font_options(cx);
                            self.begin_output(cx);
                            self.begin_services(cx);
                            self.begin_labels(cx);
                            self.begin_clocks(cx);
                        }
                    } else {
                        self.settings.current.recent_schedules = loaded.settings.recent_schedules;
                    }
                    let queued = std::mem::take(&mut self.settings.queued_recent);
                    if !queued.is_empty() {
                        for change in queued {
                            change.apply(&mut self.settings.current);
                        }
                        self.save_settings_now();
                    }
                    // The stored Songs order applies once, after the load.
                    if self.settings.current.song_order != self.song_order {
                        self.song_order = self.settings.current.song_order;
                        self.catalog_stale = true;
                    }
                    self.start_live();
                    // Live output may have come on before Foldback was known.
                    self.stage_inputs_landed();
                }
                settings::Reply::Saved(Ok(())) => {
                    self.settings.pending_saves = self.settings.pending_saves.saturating_sub(1);
                    self.settings.save_error = None;
                }
                settings::Reply::Saved(Err(error)) => {
                    self.settings.pending_saves = self.settings.pending_saves.saturating_sub(1);
                    self.settings.save_error = Some(t!(Msg::SettingsSaveFailed, error = error));
                }
            }
        }
        changed
    }

    /// Changes the stored settings (the recent schedule list) and writes them
    /// through the settings worker. Skipped until the initial load replied, so
    /// defaults never overwrite the stored file.
    pub(crate) fn update_recent(&mut self, change: RecentChange) {
        if !self.settings.loaded {
            self.settings.queued_recent.push(change);
            return;
        }
        change.apply(&mut self.settings.current);
        self.save_settings_now();
    }

    /// Writes the current splitters, collapsed state and window placement when
    /// they differ from the stored layout. Skipped until the initial load
    /// replied so defaults never overwrite the stored file.
    pub(crate) fn save_layout(&mut self, window: &Window) {
        if !self.settings.loaded {
            return;
        }
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(bounds) => (Some(bounds), false),
            WindowBounds::Maximized(bounds) => (Some(bounds), true),
            WindowBounds::Fullscreen(_) => (None, false),
        };
        let stored = self.settings.current.layout;
        let layout = sela::pane_layout::Layout {
            ratios: sela::pane_layout::Layout::from_fractions(self.ratios),
            collapsed: self.collapsed,
            window: bounds
                .map(|b| sela::pane_layout::Placement {
                    x: f32::from(b.origin.x).round() as i32,
                    y: f32::from(b.origin.y).round() as i32,
                    width: f32::from(b.size.width).round().max(1.) as u32,
                    height: f32::from(b.size.height).round().max(1.) as u32,
                    maximized,
                })
                .or(stored.and_then(|l| l.window)),
        };
        if stored != Some(layout) {
            self.settings.current.layout = Some(layout);
            self.save_settings_now();
        }
    }

    pub(crate) fn save_settings_now(&mut self) {
        let Some(worker) = &self.settings.worker else {
            return;
        };
        if worker.save(self.settings.current.clone()) {
            self.settings.pending_saves += 1;
        } else {
            self.settings.save_error = Some(t!(Msg::SettingsQueueFull).into());
        }
    }

    /// The startup monitor scan answered. A stage start that waited for the
    /// list is decided again.
    pub(crate) fn monitors_scanned(&mut self, monitors: Vec<MonitorInfo>) {
        // Those known stay when there is no answer.
        if monitors.is_empty() && self.settings.monitors.is_some() {
            return;
        }
        self.settings.monitors = Some(monitors);
        self.settings.sync_slot();
        self.start_live();
        self.stage_inputs_landed();
    }

    /// The Options dialog cannot show every saved choice yet.
    pub(crate) fn options_loading(&self) -> bool {
        !self.settings.loaded || self.settings.monitors.is_none()
    }

    /// The initial settings load replied; Options edits wait for it.
    pub(crate) fn settings_loaded_for_options(&self) -> bool {
        self.settings.loaded
    }

    /// Every settings write asked for has landed.
    pub(crate) fn settings_idle(&self) -> bool {
        self.settings.pending_saves == 0
    }

    /// The worker's initial `Loaded` reply has landed; OK is ignored before it.
    #[cfg(test)]
    pub(crate) fn settings_loaded(&self) -> bool {
        self.settings.loaded
    }

    /// Notes about the settings, shown until resolved or replaced.
    pub(crate) fn settings_note(&self) -> Option<String> {
        let mut notes = Vec::new();
        notes.extend(self.settings.load_note.clone());
        if self.close_pending() && self.waits.closing.slow() {
            let settings = self.settings.pending_saves > 0;
            let what = if settings {
                Msg::SavingSettings
            } else {
                Msg::Saving
            };
            notes.push(t!(what).into());
        }
        if self.settings.monitor_missing() {
            notes.push(t!(
                Msg::MonitorMissingNote,
                name = self
                    .settings
                    .current
                    .output_monitor
                    .as_deref()
                    .map(short)
                    .unwrap_or_default()
            ));
        }
        if self.settings.output_hidden(Which::Main) {
            notes.push(t!(Msg::PlaceNowhere).into());
        }
        if self.stage_enabled() && self.settings.output_hidden(Which::Stage) {
            notes.push(t!(Msg::FoldbackNowhere).into());
        }
        notes.extend(self.settings.save_error.clone());
        (!notes.is_empty()).then(|| notes.join(" · "))
    }

    pub(crate) fn open_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            return;
        }
        // A projector may have been connected since.
        self.settings._monitor_scan = Some(scan_monitors(self.settings.lister.clone(), cx));
        self.settings.draft = Some(self.settings.current.output_monitor.clone());
        self.settings.language_draft = Some(self.settings.current.language);
        self.settings.hold_draft = Some(self.settings.current.hold_schedule);
        self.settings.alerts.draft = Some(self.settings.current.alerts);
        self.begin_transitions();
        self.begin_scripture_options();
        self.begin_font_options(cx);
        self.begin_output(cx);
        self.begin_services(cx);
        self.begin_labels(cx);
        self.begin_clocks(cx);
        self.begin_song_options(cx);
        self.open_stage_options();
        self.open_dialog(Dialog::Options, window, cx);
    }

    /// OK: keeps the drafts, persists them through the worker and moves the
    /// audience window if Live output is on. A language change repaints every
    /// window at once; song content and live output are untouched.
    pub(crate) fn apply_options(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.settings.draft.take() else {
            return;
        };
        let copyright = self.song_options_draft(cx);
        self.settings.song.draft = None;
        let fonts = self.drafted_fonts(cx);
        let services = self.drafted_services(cx);
        let labels = self.drafted_labels(cx);
        let output = self.drafted_output(cx);
        // Alerts on the output follow at once (`poll_alerts`).
        let alerts = self.settings.alerts.draft.take();
        let transitions = self.settings.transitions.draft.take();
        // Reaches Preview and the Schedule at once, Live with the next cue.
        let scripture = self.settings.scripture.draft.take();
        let no_tab = self.settings.scripture.off_draft.take();
        if !self.settings.loaded {
            self.settings.language_draft = None;
            self.settings.hold_draft = None;
            self.stage.draft = None;
            return;
        }
        let language = self
            .settings
            .language_draft
            .take()
            .unwrap_or(self.settings.current.language);
        let copyright = copyright.unwrap_or_else(|| self.settings.current.copyright.clone());
        let monitor_changed = draft != self.settings.current.output_monitor;
        let language_changed = language != self.settings.current.language;
        // Reaches the next cue built for Live; the live scene is not redrawn.
        let copyright_changed = copyright != self.settings.current.copyright;
        let hold = self
            .settings
            .hold_draft
            .take()
            .unwrap_or(self.settings.current.hold_schedule);
        // Reaches the next Go Live; the Schedule selection stays as it is.
        let hold_changed = hold != self.settings.current.hold_schedule;
        self.draft_stage_place(cx);
        let stage_changed = self.apply_stage_options();
        let alerts = alerts.unwrap_or(self.settings.current.alerts);
        let alerts_changed = alerts != self.settings.current.alerts;
        let transitions = transitions.unwrap_or(self.settings.current.transitions);
        let transitions_changed = transitions != self.settings.current.transitions;
        let scripture = scripture.unwrap_or_else(|| self.settings.current.scripture.clone());
        let no_tab = no_tab.unwrap_or(self.settings.current.no_scripture_tab);
        let scripture_changed = scripture != self.settings.current.scripture
            || no_tab != self.settings.current.no_scripture_tab;
        // Reach Preview and the Schedule at once, Live with the next item.
        let fonts = fonts.unwrap_or_else(|| self.settings.current.fonts.clone());
        let fonts_changed = fonts != self.settings.current.fonts;
        // Reach the next message with a countdown to a service.
        let services = services.unwrap_or_else(|| self.settings.current.services.clone());
        let services_changed = services != self.settings.current.services;
        // Reach every window and the keys at once.
        let labels = labels.unwrap_or_else(|| self.settings.current.labels.clone());
        let labels_changed = labels != self.settings.current.labels;
        let output_was = output::Draft {
            place: self.settings.current.output_place,
            margins: self.settings.current.screen_margins,
            start: self.settings.current.live_on_start,
        };
        let output = output.unwrap_or(output_was);
        // Under a custom position the monitor does not count.
        let moved = output.place != output_was.place || output.place.is_none() && monitor_changed;
        if !monitor_changed
            && output == output_was
            && !language_changed
            && !copyright_changed
            && !hold_changed
            && !stage_changed
            && !alerts_changed
            && !transitions_changed
            && !scripture_changed
            && !fonts_changed
            && !services_changed
            && !labels_changed
        {
            return;
        }
        self.settings.applied = true;
        self.settings.current.output_monitor = draft;
        self.settings.current.output_place = output.place;
        self.settings.current.screen_margins = output.margins;
        self.settings.current.live_on_start = output.start;
        self.settings.current.language = language;
        self.settings.current.copyright = copyright;
        self.settings.current.hold_schedule = hold;
        self.settings.current.alerts = alerts;
        self.settings.current.transitions = transitions;
        self.settings.current.scripture = scripture;
        self.settings.current.fonts = fonts;
        self.settings.current.no_scripture_tab = no_tab;
        self.leave_scriptures(cx);
        self.settings.current.services = services;
        self.settings.current.labels = labels;
        if labels_changed {
            self.use_labels(cx);
        }
        self.settings.sync_slot();
        if let Some(worker) = &self.settings.worker {
            if worker.save(self.settings.current.clone()) {
                self.settings.pending_saves += 1;
            } else {
                self.settings.save_error = Some(t!(Msg::SettingsQueueFull).into());
            }
        } else {
            self.settings.save_error = Some(t!(Msg::SettingsNoProfile).into());
        }
        if transitions_changed {
            self.send_transitions();
        }
        if language_changed {
            i18n::set_language(language);
            cx.refresh_windows();
        }
        if moved && self.output.is_some() {
            // A new session spawns the audience in the chosen place.
            self.toggle_output();
            self.toggle_output();
        } else if output.margins != output_was.margins {
            self.send_margins();
        }
    }

    /// Items are on their way into the Schedule, and the wait is not over: the
    /// question about unsaved changes comes once they are in it.
    pub(crate) fn close_waits_for_items(&self) -> bool {
        !self.settings.close_forced && self.items_coming()
    }

    /// Settings or items are still being stored, and the wait is not over.
    fn close_waits(&self) -> bool {
        self.close_waits_for_items()
            || !self.settings.close_forced && self.settings.pending_saves > 0
    }

    /// Close guard for settings writes and items that are being stored. While
    /// one is unwritten the close is deferred, with a status, and retried once
    /// the writer answers; after `CLOSE_WAIT` the window closes anyway and the
    /// failure is recorded so a stuck writer cannot trap the operator.
    pub(crate) fn settings_allow_close(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.save_layout(window);
        if !self.close_waits() {
            return true;
        }
        if self.settings.closing.is_none() {
            let started = cx.background_executor().now();
            self.settings.closing = Some(cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor().timer(CLOSE_POLL).await;
                    let timed_out = cx.background_executor().now() - started >= CLOSE_WAIT;
                    let done = this.update_in(cx, |this, window, cx| {
                        if this.close_waits() {
                            if !timed_out {
                                return false;
                            }
                            if this.settings.pending_saves > 0 {
                                sela::diagnostics::note(t!(Msg::SettingsCloseTimeout));
                            }
                            if this.items_coming() {
                                sela::diagnostics::note(format!(
                                    "close: items not stored within {CLOSE_WAIT:?}"
                                ));
                            }
                            this.settings.close_forced = true;
                        }
                        // The request is finished: hand it back to the full
                        // guard, which may prompt for schedule edits made
                        // during the wait instead of closing silently.
                        if let Some(task) = this.settings.closing.take() {
                            task.detach();
                        }
                        if this.dialog == Some(Dialog::Unsaved(Then::Quit)) {
                            // The prompt already owns the decision.
                            return true;
                        }
                        // Don't Save covers the schedule only: an import
                        // preview opened during the wait still holds the
                        // close back (EW8-OBS-IMP-7, PP-IMPF-09); otherwise
                        // only the autosave flush (M1-12) may still have to
                        // finish first.
                        let discarded = !this.song_import.holds_dialog()
                            && this.discard_still_holds()
                            && !this.item_words_wait(cx);
                        let close = if discarded {
                            this.autosave_allow_close(window, cx)
                        } else {
                            this.may_close(window, cx)
                        };
                        if close {
                            this.remove_for_close(window, cx);
                        }
                        true
                    });
                    if done.unwrap_or(true) {
                        break;
                    }
                }
            }));
        }
        cx.notify();
        false
    }

    /// A close waits for a settings write (`settings_allow_close`).
    pub(crate) fn close_pending(&self) -> bool {
        self.settings.closing.is_some()
    }

    /// Drops a pending close request, e.g. when the operator cancels the
    /// unsaved-schedule prompt or something else holds the close back: the
    /// next one waits and asks again.
    pub(crate) fn cancel_close_request(&mut self) {
        self.settings.closing = None;
        self.settings.close_forced = false;
        self.settings.discarded = None;
    }

    /// Records Don't Save for the quit in progress.
    pub(crate) fn discard_for_quit(&mut self) {
        self.settings.discarded = Some((self.schedule.document(), self.schedule.pins().collect()));
    }

    /// Don't Save was chosen and the schedule has not changed since.
    pub(crate) fn discard_still_holds(&self) -> bool {
        self.settings
            .discarded
            .as_ref()
            .is_some_and(|(document, pins)| {
                *document == self.schedule.document()
                    && self.schedule.pins().eq(pins.iter().copied())
            })
    }

    /// The default, then the monitors, then Custom Position.
    fn choose_monitor(&mut self, index: usize, cx: &mut Context<Self>) {
        self.settings.output.of_mut(Which::Main).wrong = None;
        if index > self.settings.monitors.as_ref().map_or(0, Vec::len) {
            return self.choose_place(Which::Main, cx);
        }
        let name = index
            .checked_sub(1)
            .and_then(|i| self.settings.monitors.as_ref()?.get(i))
            .map(|m| m.name.clone());
        if self.settings.loaded && self.settings.draft.is_some() {
            self.settings.draft = Some(name);
            self.settings.output.of_mut(Which::Main).custom = false;
        }
    }

    fn choose_language(&mut self, language: Language) {
        if self.settings.loaded && self.settings.language_draft.is_some() {
            self.settings.language_draft = Some(language);
        }
    }

    fn toggle_advance_schedule(&mut self) {
        if self.settings.loaded
            && let Some(hold) = &mut self.settings.hold_draft
        {
            *hold = !*hold;
        }
    }

    /// One check box row of an Options page: whether it is on, and whether it
    /// can be changed. Inert until the settings load.
    pub(crate) fn option_check(
        &self,
        id: &'static str,
        label: &'static str,
        (on, enabled): (bool, bool),
        focus: &FocusHandle,
        toggle: impl Fn(&mut Self) + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (key_focus, click_focus) = (focus.clone(), focus.clone());
        let row = div()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::CheckBox)
            .aria_label(label)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .accessibility_id(id)
            .track_focus(focus)
            .key_context("SelaControl")
            .h(px(CONTROL_H + 2.))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS))
            .when(enabled, |d| d.cursor_pointer().hover(|d| d.bg(rgb(HOVER))))
            .when(!enabled, |d| d.text_color(rgb(DISABLED)))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                if key_focus.is_focused(window) {
                    window.prevent_default();
                    if enabled {
                        toggle(this);
                    }
                    cx.notify();
                }
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        return;
                    }
                    click_focus.focus(window, cx);
                    if enabled {
                        toggle(this);
                    }
                    cx.notify();
                }),
            )
            .child(check_box(on, enabled && self.settings.loaded))
            .child(div().flex_1().truncate().child(label));
        if enabled { row } else { mark_disabled(row) }.into_any_element()
    }

    /// Options › Advanced: the "Live Options" group (EW8-OBS-056). The other groups
    /// are not built yet.
    fn advanced_page(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .debug_selector(|| "options-advanced-page".into())
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::OptionsLiveHeading)),
            )
            .child(self.live_on_start_row(cx))
            .child(self.option_check(
                "options-advance-schedule",
                t!(Msg::OptionsAdvanceSchedule),
                (!self.settings.hold_draft.unwrap_or_default(), true),
                &self.settings.advance_row,
                Self::toggle_advance_schedule,
                cx,
            ))
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::OptionsAdvanceScheduleHint)),
            )
    }

    pub(crate) fn options_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let draft = self
            .settings
            .draft
            .clone()
            .filter(|_| self.dialog == Some(Dialog::Options))?;
        let monitors = self.settings.monitors.clone();
        let count = monitors.as_ref().map_or(0, Vec::len) + 1;
        while self.settings.rows.len() < count {
            let index = self.settings.rows.len() as isize;
            self.settings.rows.push(
                cx.focus_handle()
                    .tab_index(MONITOR_TAB_INDEX + index)
                    .tab_stop(true),
            );
        }
        let custom = self.settings.output.of(Which::Main).custom;
        let draft_missing =
            !custom && settings::monitor_missing(draft.as_deref(), monitors.as_deref());
        let language_draft = self.settings.language_draft.unwrap_or_default();
        while self.settings.language_rows.len() < Language::ALL.len() {
            let index = self.settings.language_rows.len() as isize;
            self.settings.language_rows.push(
                cx.focus_handle()
                    .tab_index(LANGUAGE_TAB_INDEX + index)
                    .tab_stop(true),
            );
        }
        let language_rows = Language::ALL
            .into_iter()
            .enumerate()
            .map(|(index, language)| {
                let selected = language_draft == language;
                div()
                    .id(("options-language", index))
                    .debug_selector(move || format!("options-language-{}", language.code()))
                    .track_focus(&self.settings.language_rows[index])
                    .key_context("SelaControl")
                    .h(px(CONTROL_H + 2.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        if this.settings.language_rows[index].is_focused(window) {
                            window.prevent_default();
                            this.choose_language(language);
                            cx.notify();
                        }
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                return;
                            }
                            this.settings.language_rows[index].focus(window, cx);
                            this.choose_language(language);
                            cx.notify();
                        }),
                    )
                    .child(div().w(px(14.)).child(if selected { "●" } else { "○" }))
                    .child(div().flex_1().truncate().child(language.label()))
            })
            .collect::<Vec<_>>();
        let mut options = vec![(t!(Msg::DefaultMonitor).to_string(), None)];
        for info in monitors.iter().flatten() {
            let primary = if info.primary {
                t!(Msg::PrimarySuffix)
            } else {
                ""
            };
            options.push((
                format!(
                    "{} · {}×{}{primary}",
                    info.short_name(),
                    info.width,
                    info.height
                ),
                Some(info.name.clone()),
            ));
        }
        options.push((t!(Msg::CustomPosition).to_string(), None));
        let last = options.len() - 1;
        let rows = options
            .into_iter()
            .enumerate()
            .map(|(index, (label, name))| {
                let (focus, selected) = match index == last {
                    true => (&self.settings.output.of(Which::Main).custom_row, custom),
                    false => (&self.settings.rows[index], !custom && draft == name),
                };
                let (pressed, clicked) = (focus.clone(), focus.clone());
                div()
                    .id(("options-monitor", index))
                    .debug_selector(move || format!("options-monitor-{index}"))
                    .role(Role::RadioButton)
                    .aria_label(label.clone())
                    .aria_selected(selected)
                    .accessibility_id(format!("options-monitor-{index}"))
                    .track_focus(focus)
                    .key_context("SelaControl")
                    .h(px(CONTROL_H + 2.))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        if pressed.is_focused(window) {
                            window.prevent_default();
                            this.choose_monitor(index, cx);
                            cx.notify();
                        }
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                return;
                            }
                            clicked.focus(window, cx);
                            this.choose_monitor(index, cx);
                            cx.notify();
                        }),
                    )
                    .child(div().w(px(14.)).child(if selected { "●" } else { "○" }))
                    .child(div().flex_1().truncate().child(label))
            })
            .collect::<Vec<_>>();
        let foldback = self.stage.section == OptionsSection::Foldback;
        let advanced = self.stage.section == OptionsSection::Advanced;
        let services = self.stage.section == OptionsSection::ServiceIntervals;
        let labels = self.stage.section == OptionsSection::SlideLabels;
        let shown = match self.stage.section {
            OptionsSection::MainOutput => Msg::SectionMainOutput,
            OptionsSection::Foldback => Msg::SectionFoldback,
            OptionsSection::ServiceIntervals => Msg::SectionServiceIntervals,
            OptionsSection::SlideLabels => Msg::SectionSlideLabels,
            OptionsSection::Advanced => Msg::SectionAdvanced,
        };
        let section_focus = [
            self.options_section_focus(OptionsSection::MainOutput, cx),
            self.options_section_focus(OptionsSection::Foldback, cx),
            self.options_section_focus(OptionsSection::ServiceIntervals, cx),
            self.options_section_focus(OptionsSection::SlideLabels, cx),
            self.options_section_focus(OptionsSection::Advanced, cx),
        ];
        let sections = SECTIONS.map(|(msg, slug, available)| {
            let section = match msg {
                Msg::SectionMainOutput => Some(OptionsSection::MainOutput),
                Msg::SectionFoldback => Some(OptionsSection::Foldback),
                Msg::SectionServiceIntervals => Some(OptionsSection::ServiceIntervals),
                Msg::SectionSlideLabels => Some(OptionsSection::SlideLabels),
                Msg::SectionAdvanced => Some(OptionsSection::Advanced),
                _ => None,
            };
            div()
                .id(slug)
                .debug_selector(move || format!("options-section-{slug}"))
                .min_h(px(CONTROL_H + 2.))
                .px(px(PANE_PAD_X))
                .flex()
                .flex_col()
                .justify_center()
                .when(!available, |d| d.py_1())
                .when(msg == shown, |d| {
                    d.bg(rgb(SELECTED_ROW)).font_weight(FontWeight::MEDIUM)
                })
                .when_some(section, |d, section| {
                    let focus = section_focus[section as usize].clone();
                    d.role(Role::Tab)
                        .aria_label(t!(msg))
                        .accessibility_id(format!("options-section-{slug}"))
                        .aria_selected(msg == shown)
                        .track_focus(&focus)
                        .key_context("SelaControl")
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(HOVER)))
                        .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                        .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                            if focus.is_focused(window) {
                                window.prevent_default();
                                this.select_options_section(section);
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                return;
                            }
                            this.select_options_section(section);
                            cx.notify();
                        }))
                })
                .when(!available, |d| d.text_color(rgb(DISABLED)))
                .child(div().child(t!(msg)))
                .when(!available, |d| {
                    d.child(
                        div()
                            .text_size(px(TEXT_CAPTION))
                            .child(t!(Msg::NotAvailable)),
                    )
                })
        });
        let tabs: Vec<gpui::AnyElement> = if foldback {
            self.foldback_tabs(cx)
        } else {
            self.options_tabs(&MAIN_OUTPUT_TABS, cx)
        };
        // The Song tab belongs to Main Output; the other sections show their
        // own page.
        let main_output = !foldback && !services && !labels && !advanced;
        let song_tab = main_output && self.settings.song.tab == OptionsTab::Song;
        let song_page = song_tab.then(|| self.song_options_page(cx));
        let alerts_tab = main_output && self.settings.song.tab == OptionsTab::Alerts;
        let alerts_page = alerts_tab.then(|| self.alert_options_page(cx));
        let scripture_tab = main_output && self.settings.song.tab == OptionsTab::Scripture;
        let scripture_page = scripture_tab.then(|| self.scripture_options_page(cx));
        let presentation_tab = main_output && self.settings.song.tab == OptionsTab::Presentations;
        let presentation_page = presentation_tab.then(|| self.presentation_page(cx));
        let transitions_tab = main_output && self.settings.song.tab == OptionsTab::Transitions;
        let transitions_page = transitions_tab.then(|| self.transitions_page(cx));
        let general_tab = main_output && self.settings.song.tab == OptionsTab::General;
        let default_font = general_tab.then(|| {
            let row = div().child(t!(Msg::OptionsDefaultFontHint));
            let row = row.text_size(px(TEXT_SMALL)).text_color(rgb(MUTED));
            self.font_menu(fonts::Menu::Default, row.into_any_element(), true, cx)
        });
        let slow = self.waits.options.slow();
        let loading = slow && monitors.is_none();
        let settings_loading = slow && !self.settings.loaded;
        let clocks = foldback && self.settings.clocks.shown;
        let clocks_page = clocks.then(|| self.clocks_page(cx));
        let foldback_page = (foldback && !clocks).then(|| self.foldback_page(cx));
        let services_page = services.then(|| self.services_page(cx));
        let labels_page = labels.then(|| self.labels_page(cx));
        let advanced_page = advanced.then(|| self.advanced_page(cx));
        let note = |text: SharedString, color| {
            let note = div().text_size(px(TEXT_SMALL)).text_color(rgb(color));
            note.child(text)
        };
        let monitor_rows = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(settings_loading.then(|| {
                note(t!(Msg::LoadingSettings).into(), MUTED)
                    .debug_selector(|| "options-loading".into())
            }))
            .children(loading.then(|| note(t!(Msg::DetectingMonitors).into(), MUTED)))
            .child(div().flex().flex_col().gap_1().children(rows))
            .children(draft_missing.then(|| {
                let name = draft.as_deref().map(short).unwrap_or_default();
                note(t!(Msg::MonitorMissingDialog, name = name).into(), WARNING)
                    .debug_selector(|| "options-missing".into())
            }));
        let output_fields = self.output_fields(Which::Main, true, cx);
        let dialog = {
            dialog_surface()
                .id("options-dialog")
                .debug_selector(|| "options-dialog".into())
                .role(Role::Dialog)
                .aria_label(t!(Msg::OptionsTitle))
                .accessibility_id("options-dialog")
                .w(px(720.))
                .h(px(712.))
                .child(
                    dialog_title(t!(Msg::OptionsTitle))
                        .h(px(44.))
                        .px(px(DIALOG_PAD))
                        .flex()
                        .items_center()
                        .border_b_1()
                        .border_color(rgb(BORDER)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .child(
                            div()
                                .w(px(224.))
                                .flex_shrink_0()
                                .flex()
                                .flex_col()
                                .py_1()
                                .border_r_1()
                                .border_color(rgb(BORDER))
                                .bg(rgb(CHROME))
                                .children(sections),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                // The others have no tabs.
                                .when(foldback || main_output, |d| {
                                    d.child(
                                        div()
                                            .h(px(TAB_BAR_H))
                                            .flex_shrink_0()
                                            .flex()
                                            .px_2()
                                            .border_b_1()
                                            .border_color(rgb(BORDER))
                                            .children(tabs),
                                    )
                                })
                                .children(services_page.or(labels_page).map(|page| {
                                    div().flex_1().min_h_0().p(px(DIALOG_PAD)).child(page)
                                }))
                                .children(advanced_page.map(|page| {
                                    div()
                                        .id("options-advanced")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p(px(DIALOG_PAD))
                                        .child(page)
                                }))
                                .children(song_page.map(|page| {
                                    div()
                                        .id("options-song")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p(px(DIALOG_PAD))
                                        .child(page)
                                }))
                                .children(scripture_page.map(|page| {
                                    div()
                                        .id("options-scripture")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p(px(DIALOG_PAD))
                                        .child(page)
                                }))
                                .children(presentation_page.map(|page| {
                                    div()
                                        .id("options-presentation")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p(px(DIALOG_PAD))
                                        .child(page)
                                }))
                                .children(alerts_page.map(|page| {
                                    div()
                                        .id("options-alerts")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p(px(DIALOG_PAD))
                                        .child(page)
                                }))
                                .children(transitions_page.map(|page| {
                                    div()
                                        .id("options-transitions")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p(px(DIALOG_PAD))
                                        .child(page)
                                }))
                                .children(clocks_page.map(|page| {
                                    div()
                                        .id("options-clocks")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p(px(DIALOG_PAD))
                                        .child(page)
                                }))
                                .children(foldback_page.map(|page| {
                                    div()
                                        .id("options-foldback")
                                        .debug_selector(|| "options-foldback-page".into())
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.settings.output.of(Which::Stage).scroll)
                                        .p(px(DIALOG_PAD))
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.))
                                        .children(page)
                                }))
                                .when(general_tab, |d| {
                                    d.child(
                                        div()
                                            .id("options-general")
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .track_scroll(
                                                &self.settings.output.of(Which::Main).scroll,
                                            )
                                            .p(px(DIALOG_PAD))
                                            .flex()
                                            .flex_col()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(t!(Msg::LanguageHeading)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(TEXT_SMALL))
                                                    .text_color(rgb(MUTED))
                                                    .child(t!(Msg::LanguageHint)),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1()
                                                    .children(language_rows),
                                            )
                                            .child(
                                                div()
                                                    .mt_4()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(t!(Msg::MonitorHeading)),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(TEXT_SMALL))
                                                    .text_color(rgb(MUTED))
                                                    .child(t!(Msg::MonitorHint)),
                                            )
                                            .child(monitor_rows)
                                            // At `Which::items`, as on the page of Foldback.
                                            .children(output_fields)
                                            .child(
                                                div()
                                                    .mt_4()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(t!(Msg::OptionsDefaultFont)),
                                            )
                                            .children(default_font),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .h(px(48.))
                        .flex_shrink_0()
                        .px(px(DIALOG_PAD))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .border_t_1()
                        .border_color(rgb(BORDER))
                        .child(self.dialog_button(
                            Control::DialogConfirm,
                            "dialog-confirm",
                            t!(Msg::ButtonOk),
                            Look::Primary,
                            cx,
                        ))
                        .child(self.dialog_button(
                            Control::DialogCancel,
                            "dialog-cancel",
                            t!(Msg::ButtonCancel),
                            Look::Secondary,
                            cx,
                        )),
                )
                .into_any_element()
        };
        Some(self.modal("options-backdrop", dialog, cx))
    }
}

/// A field with the two arrows EW has beside it; the arrow keys do the same.
fn spin_box(
    id: &str,
    name: &str,
    field: &Entity<TextInput>,
    step: impl Fn(&mut Operator, bool, &mut Window, &mut Context<Operator>) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::Div {
    const ARROW_W: f32 = 18.;
    let arrow = |up: bool, cx: &mut Context<Operator>| {
        let (way, label, icon) = if up {
            ("up", t!(Msg::OptionsMore, name = name), icons::CHEVRON_UP)
        } else {
            let label = t!(Msg::OptionsLess, name = name);
            ("down", label, icons::CHEVRON_DOWN)
        };
        let id = format!("{id}-{way}");
        let selector = id.clone();
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || selector)
            .role(Role::Button)
            .aria_label(label)
            .accessibility_id(id)
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_SMALL))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(HOVER)))
            .on_click(cx.listener(move |this, _, window, cx| step(this, up, window, cx)))
            .child(icons::icon(icon, MUTED).size(px(10.)))
    };
    div()
        .flex()
        .capture_action(cx.listener(move |this, _: &text_input::Up, window, cx| {
            cx.stop_propagation();
            step(this, true, window, cx);
        }))
        .capture_action(cx.listener(move |this, _: &text_input::Down, window, cx| {
            cx.stop_propagation();
            step(this, false, window, cx);
        }))
        .child(div().flex_1().min_w_0().child(field.clone()))
        .child(
            div()
                .w(px(ARROW_W))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .child(arrow(true, cx))
                .child(arrow(false, cx)),
        )
}

/// A tab of the observed dialog that is not built yet.
fn dead_tab(msg: Msg, slug: &'static str) -> gpui::AnyElement {
    div()
        .debug_selector(move || format!("options-tab-{slug}"))
        .h_full()
        .px_2()
        .flex()
        .items_center()
        .border_b_2()
        .border_color(rgb(SURFACE))
        .text_color(rgb(DISABLED))
        .child(t!(msg))
        .into_any_element()
}

fn short(name: &str) -> &str {
    name.rsplit('\\').next().unwrap_or(name)
}
