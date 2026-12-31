//! Schedule preflight, the Go Live check and the import progress notes
//! (M1-11b; videos M2-02). Files are checked on `preflight::Worker` and
//! `images::Worker`; nothing here touches the disk on the UI thread. Policy:
//! `docs/images.md`, `docs/media.md`.
use super::*;
use sela::{
    background::{ImageRef, VideoRef},
    images::Substitute,
    media::backend::Availability,
    preflight::{self, LogoIssue},
    storage::Song,
    videos,
};

pub(crate) const PREFLIGHT_DIALOG_W: f32 = 560.;
/// First tab index of the Locate… buttons: after the dialog's own buttons.
const LOCATE_TAB_INDEX: isize = DIALOG_TAB_INDEX + 10;

/// A Go Live waiting for its slide's image or video to be checked.
struct HeldGoLive {
    /// `None` while the check is not yet queued (the queue was full).
    generation: Option<u64>,
    refs: Vec<ImageRef>,
    videos: Vec<VideoRef>,
    item: Item,
    index: usize,
    /// The Schedule moves on once it is live.
    advance: bool,
}

/// A file a Locate… button restores.
#[derive(Clone)]
pub(crate) enum Pinned {
    Image(ImageRef),
    Video(VideoRef),
}

impl Pinned {
    fn name(&self) -> &str {
        match self {
            Self::Image(image) => &image.name,
            Self::Video(video) => &video.name,
        }
    }
}

#[derive(Default)]
pub(crate) struct Assets {
    pub(crate) worker: Option<preflight::Worker>,
    /// The opened schedule's songs, kept for re-checks after a relink.
    songs: Vec<Song>,
    /// Generation of the schedule check in flight or shown.
    generation: u64,
    pub(crate) checking: bool,
    pub(crate) report: Option<preflight::Report>,
    held: Option<HeldGoLive>,
    pub(crate) held_problems: Vec<(ImageRef, Substitute)>,
    pub(crate) held_video_problems: Vec<(VideoRef, videos::Substitute)>,
    locate_rows: Vec<FocusHandle>,
    /// Last Locate… outcome, shown in the report; true when it failed.
    pub(crate) note: Option<(String, bool)>,
    /// A dialog opened from `poll` takes focus on the next render.
    pub(crate) focus_dialog: bool,
    /// A Go Live was sent or is waiting on its check; the next render hands
    /// focus to the Live pane once something is live.
    focus_live_pending: bool,
}

fn attention(report: &preflight::Report) -> bool {
    !report.items.is_empty() || report.logo.is_some()
}

fn problem_label(problem: Substitute) -> &'static str {
    t!(match problem {
        Substitute::Missing => Msg::PreflightProblemMissing,
        Substitute::Changed => Msg::PreflightProblemChanged,
        Substitute::TooLarge => Msg::PreflightProblemTooLarge,
        Substitute::Invalid => Msg::PreflightProblemCorrupt,
    })
}

fn video_problem_label(problem: videos::Substitute) -> &'static str {
    t!(match problem {
        videos::Substitute::Missing => Msg::PreflightProblemMissing,
        videos::Substitute::Changed => Msg::PreflightProblemChanged,
        videos::Substitute::Invalid => Msg::PreflightProblemUnreadable,
        videos::Substitute::Unavailable => Msg::PreflightProblemUnavailable,
    })
}

fn size_label(extent: Extent) -> String {
    format!("{}×{}", extent.width, extent.height)
}

/// One sentence per thing Sela did to the file, for the Media footer.
pub(crate) fn import_notes(imported: &images::Imported) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(from) = imported.downscaled_from {
        notes.push(t!(
            Msg::ImportNoteDownscaled,
            from = size_label(from),
            to = size_label(imported.extent)
        ));
    }
    if imported.reused {
        notes.push(t!(Msg::ImportNoteReused).into());
    }
    if imported.oriented {
        notes.push(t!(Msg::ImportNoteOriented).into());
    }
    if imported.icc_ignored {
        notes.push(t!(Msg::ImportNoteIcc).into());
    }
    notes
}

impl Assets {
    pub(crate) fn start(profile: Option<&Path>, visited: Vec<PathBuf>) -> Self {
        Self {
            worker: profile.and_then(|p| preflight::Worker::start(p.to_path_buf(), visited).ok()),
            ..Self::default()
        }
    }

    /// Whose files the report is about.
    pub(crate) fn checked_songs(&self) -> Vec<Song> {
        self.songs.clone()
    }

    pub(crate) fn needs_review(&self) -> bool {
        self.report.as_ref().is_some_and(attention)
    }

    pub(crate) fn held_item(&mut self) -> Option<&mut Item> {
        self.held.as_mut().map(|held| &mut held.item)
    }

    /// A newer explicit Live command supersedes a Go Live waiting on its check.
    pub(crate) fn drop_held(&mut self) {
        self.held = None;
        self.held_problems.clear();
        self.held_video_problems.clear();
    }

    pub(crate) fn is_held(&self) -> bool {
        self.held.is_some()
    }
}

/// Queues the Go Live check of one slide: its images, or else its video. With
/// both the video follows once the images are fine.
fn submit_go_live_check(
    worker: &mut preflight::Worker,
    refs: &[ImageRef],
    videos: &[VideoRef],
) -> Result<u64, images::Error> {
    if refs.is_empty() {
        worker.check_videos(videos.to_vec())
    } else {
        worker.check_images(refs.to_vec())
    }
}

impl Operator {
    /// A schedule was opened: remember its songs and check them.
    pub(crate) fn start_schedule_check(&mut self, songs: Vec<Song>) {
        self.assets.songs = songs;
        self.assets.report = None;
        self.assets.note = None;
        self.recheck_schedule();
    }

    /// The schedule is gone, and with it what was found about its files.
    pub(crate) fn forget_schedule_files(&mut self) {
        self.start_schedule_check(Vec::new());
    }

    fn recheck_schedule(&mut self) {
        let assets = &mut self.assets;
        if let Some(worker) = &mut assets.worker
            && let Ok(generation) = worker.check(assets.songs.clone())
        {
            assets.generation = generation;
            assets.checking = true;
        }
    }

    /// Opens a dialog from `poll`, which has no window: it takes focus on the
    /// next render. Refuses while another dialog is open.
    pub(crate) fn show_dialog_later(&mut self, dialog: Dialog) -> bool {
        if self.dialog.is_some() {
            return false;
        }
        self.dialog = Some(dialog);
        self.dialog_message = None;
        self.item_menu = None;
        self.song_menu = None;
        self.bar_menu = None;
        self.new_menu = false;
        self.assets.focus_dialog = true;
        true
    }

    /// Called from `render`, where the window is available.
    pub(crate) fn focus_pending_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A dialog closed from `poll` (no window), such as the bundle
        // working dialog replaced by the opened schedule, leaves focus on
        // something in it that vanished: hand it back like a closed dialog
        // does, and never treat that as the place to return to (M1-13).
        let stale = [
            Control::DialogCancel,
            Control::DialogConfirm,
            Control::DialogSave,
        ]
        .iter()
        .any(|c| self.controls[*c].is_focused(window));
        if self.dialog.is_none() && (stale || self.dialog_return.is_some()) {
            match self.dialog_return.take() {
                Some(handle) => handle.focus(window, cx),
                None => self.focus.focus(window, cx),
            }
        }
        if std::mem::take(&mut self.assets.focus_dialog) && self.dialog.is_some() {
            if !stale && self.dialog_return.is_none() {
                self.dialog_return = self.focus_to_return(window, cx);
            }
            // The non-destructive choice, so Enter never confirms by accident.
            // For the recovery prompt that is Restore: declining hides the
            // autosaved work (best guess, EW unobserved; M1-12).
            if self.dialog == Some(Dialog::Recovery) && self.recovery_restorable() {
                self.controls[Control::DialogConfirm].focus(window, cx);
            } else {
                self.controls[Control::DialogCancel].focus(window, cx);
            }
        }
    }

    /// Go Live by key, button, menu or a double-click in Songs or Schedule:
    /// the keys then drive Live and the Schedule moves on (EW8-OBS-081, -082).
    /// A double-click in Preview does neither (`go_live`).
    pub(crate) fn go_live_requested(&mut self) {
        if self.go_live_with_media()
            || self.go_live_advanced()
            || self.go_live_selected()
            || self.go_live_replaced()
        {
            return;
        }
        self.start_go_live(true);
        if self.live.is_some() || self.assets.held.is_some() {
            self.assets.focus_live_pending = true;
        }
    }

    /// Called from `render`: waits while a Go Live is still being checked or
    /// a dialog is open, and never takes focus from a text field.
    pub(crate) fn focus_live_if_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Moving the focus would forget the first digits of a slide number.
        let typing_keys = window.has_pending_keystrokes();
        if !self.assets.focus_live_pending || self.dialog.is_some() || typing_keys {
            return;
        }
        if self.live.is_none() {
            self.assets.focus_live_pending = self.assets.held.is_some();
            return;
        }
        self.assets.focus_live_pending = false;
        let typing = window
            .context_stack()
            .iter()
            .any(|context| context.contains("SelaTextInput"));
        if !typing {
            self.live_focus.focus(window, cx);
        }
    }

    pub(crate) fn review_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.assets.report.is_some() {
            self.open_dialog(Dialog::Preflight, window, cx);
        }
    }

    pub(crate) fn poll_preflight(&mut self) -> bool {
        let mut changed = self.retry_held_check();
        // Two replies are buffered at most; bound the loop anyway.
        for _ in 0..4 {
            let Some(reply) = self
                .assets
                .worker
                .as_ref()
                .and_then(preflight::Worker::poll)
            else {
                break;
            };
            changed = true;
            match reply {
                Err(_) => {
                    // The worker is gone: Go Live is not held up by it.
                    self.assets.worker = None;
                    self.assets.checking = false;
                    if let Some(held) = self.assets.held.take() {
                        self.go_live_item(held.item, held.index, held.advance);
                        self.assets.focus_live_pending = true;
                    }
                    break;
                }
                Ok(preflight::Reply::Checked(generation, report))
                    if generation == self.assets.generation =>
                {
                    self.assets.checking = false;
                    let items = report.items.len();
                    let attention = attention(&report);
                    self.assets.report = Some(report);
                    if attention {
                        if items > 0 {
                            self.schedule_message =
                                Some(t!(Msg::PreflightAttention, count = items));
                        }
                        self.show_dialog_later(Dialog::Preflight);
                    } else {
                        self.show_package_notes_if_clean();
                    }
                }
                Ok(preflight::Reply::Checked(..)) => {}
                Ok(preflight::Reply::VideoRelinked(video, result)) => {
                    self.assets.note = Some(match &result {
                        Ok(_) => (t!(Msg::PreflightRelinked, name = video.name), false),
                        Err(videos::Error::Cancelled) => {
                            (t!(Msg::PreflightRelinkInterrupted, name = video.name), true)
                        }
                        Err(error) => (
                            t!(
                                Msg::PreflightRelinkFailed,
                                name = video.name,
                                error = error.message()
                            ),
                            true,
                        ),
                    });
                    if result.is_ok() {
                        // Checks and posters made while the file was gone
                        // are stale; the Media list and the report refresh.
                        self.video.forget_checks();
                        self.video.rescan();
                        self.recheck_schedule();
                    }
                }
                Ok(preflight::Reply::VideosChecked(generation, mut problems)) => {
                    if self.assets.held.as_ref().and_then(|h| h.generation) != Some(generation) {
                        continue;
                    }
                    // The files are fine but nothing can play them: the
                    // operator is asked before the audience sees black.
                    if problems.is_empty()
                        && matches!(
                            self.media_backend.availability,
                            Availability::Unavailable(_)
                        )
                        && let Some(held) = &self.assets.held
                    {
                        problems = held
                            .videos
                            .iter()
                            .map(|video| (video.clone(), videos::Substitute::Unavailable))
                            .collect();
                    }
                    if problems.is_empty() {
                        if let Some(held) = self.assets.held.take() {
                            self.go_live_item(held.item, held.index, held.advance);
                            self.assets.focus_live_pending = true;
                        }
                    } else {
                        self.assets.held_video_problems = problems;
                        self.live_message = None;
                        if !self.show_dialog_later(Dialog::GoLiveMissing) {
                            self.hold_go_live_back();
                        }
                    }
                }
                Ok(preflight::Reply::Relinked(image, result)) => {
                    self.assets.note = Some(match result {
                        Ok(_) => (t!(Msg::PreflightRelinked, name = image.name), false),
                        Err(error) => (
                            t!(
                                Msg::PreflightRelinkFailed,
                                name = image.name,
                                error = error.message()
                            ),
                            true,
                        ),
                    });
                    if result.is_ok() {
                        // The file is back: shown backgrounds and the list
                        // must be rebuilt, and the report refreshed.
                        self.backgrounds.forget_substitutes();
                        self.forget_pictures();
                        // A thumbnail that failed while the file was gone
                        // is never requested again unless it is dropped.
                        self.tile_images.retain(|(_, found)| found.is_some());
                        self.prefetch_backgrounds();
                        if let Some(worker) = &self.image_worker {
                            let _ = worker.submit(images::Job::Scan);
                        }
                        self.recheck_schedule();
                    }
                }
                Ok(preflight::Reply::ImagesChecked(generation, problems)) => {
                    if self.assets.held.as_ref().and_then(|h| h.generation) != Some(generation) {
                        continue;
                    }
                    if problems.is_empty() {
                        if self.check_held_video() {
                            continue;
                        }
                        if let Some(held) = self.assets.held.take() {
                            self.go_live_item(held.item, held.index, held.advance);
                            self.assets.focus_live_pending = true;
                        }
                    } else {
                        self.assets.held_problems = problems;
                        self.live_message = None;
                        if !self.show_dialog_later(Dialog::GoLiveMissing) {
                            self.hold_go_live_back();
                        }
                    }
                }
            }
        }
        changed
    }

    /// Go Live, after the image or video of the slide being sent was
    /// checked. Returns true when the request was held for that check; the
    /// reply resumes it.
    pub(crate) fn hold_go_live_for_check(
        &mut self,
        item: &Item,
        index: usize,
        advance: bool,
    ) -> bool {
        let mut refs: Vec<ImageRef> = Vec::new();
        let mut videos: Vec<VideoRef> = Vec::new();
        if let Some(slide) = item.slides.get(index) {
            let behind = match background::plan(slide.background.as_ref()) {
                Plan::Image(image, _) => Some(image),
                Plan::Video(video, ..) => {
                    videos.push(video.clone());
                    None
                }
                Plan::Color(_) => None,
            };
            for image in slide.elements.list.iter().filter_map(|e| e.image()) {
                if !refs.contains(image) {
                    refs.push(image.clone());
                }
            }
            refs.extend(behind.filter(|image| !refs.contains(image)).cloned());
        }
        let Some(worker) = &mut self.assets.worker else {
            return false;
        };
        if refs.is_empty() && videos.is_empty() {
            return false;
        }
        // A full queue holds the request unsubmitted; `poll_preflight`
        // retries, so a missing file is never sent black without the prompt.
        let generation = match submit_go_live_check(worker, &refs, &videos) {
            Ok(generation) => Some(generation),
            Err(images::Error::Busy) => None,
            Err(_) => return false,
        };
        self.assets.held = Some(HeldGoLive {
            generation,
            refs,
            videos,
            item: item.clone(),
            index,
            advance,
        });
        self.assets.held_problems.clear();
        self.assets.held_video_problems.clear();
        self.live_message = None;
        true
    }

    /// The pictures of a held slide are settled: next is the video behind them.
    fn check_held_video(&mut self) -> bool {
        let Some(held) = &mut self.assets.held else {
            return false;
        };
        if held.refs.is_empty() || held.videos.is_empty() {
            return false;
        }
        held.refs.clear();
        held.generation = None;
        self.retry_held_check();
        true
    }

    /// Submits a held check that found the queue full. True when it queued.
    fn retry_held_check(&mut self) -> bool {
        let assets = &mut self.assets;
        let (Some(held), Some(worker)) = (&mut assets.held, &mut assets.worker) else {
            return false;
        };
        if held.generation.is_some() {
            return false;
        }
        match submit_go_live_check(worker, &held.refs, &held.videos) {
            Ok(generation) => {
                held.generation = Some(generation);
                true
            }
            Err(_) => false,
        }
    }

    /// The operator chose Go Live anyway: the usual cue, with its black
    /// substitute and warning.
    pub(crate) fn go_live_anyway(&mut self) {
        self.assets.held_problems.clear();
        self.assets.held_video_problems.clear();
        if self.check_held_video() {
            return;
        }
        if let Some(held) = self.assets.held.take() {
            self.go_live_item(held.item, held.index, held.advance);
            self.assets.focus_live_pending = true;
        }
    }

    /// The warning was declined (or could not be shown): the audience keeps
    /// the current scene.
    pub(crate) fn hold_go_live_back(&mut self) {
        self.assets.held = None;
        self.assets.focus_live_pending = false;
        self.assets.held_problems.clear();
        self.assets.held_video_problems.clear();
        self.live_message = Some(t!(Msg::GoLiveHeld).into());
    }

    pub(crate) fn go_live_missing_body(&self) -> gpui::AnyElement {
        const NAMED: usize = 4;
        let count = self.assets.held_problems.len() + self.assets.held_video_problems.len();
        div()
            .debug_selector(|| "go-live-missing".into())
            .flex()
            .flex_col()
            .gap_1()
            .text_size(px(TEXT_SMALL))
            .text_color(rgb(MUTED))
            .children(
                self.assets
                    .held_problems
                    .iter()
                    .map(|(image, problem)| (image.name.as_str(), problem_label(*problem)))
                    .chain(
                        self.assets
                            .held_video_problems
                            .iter()
                            .map(|(video, problem)| {
                                (video.name.as_str(), video_problem_label(*problem))
                            }),
                    )
                    .take(NAMED)
                    .map(|(name, problem)| {
                        div().child(t!(Msg::GoLiveMissingBody, name = name, problem = problem))
                    }),
            )
            .when(count > NAMED, |d| {
                d.child(t!(Msg::GoLiveMissingMore, count = count - NAMED))
            })
            .into_any_element()
    }

    pub(crate) fn preflight_body(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(report) = self.assets.report.clone() else {
            return div()
                .h(px(CONTROL_H))
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .when(self.waits.files.slow(), |d| {
                    d.child(t!(Msg::PreflightChecking))
                })
                .into_any_element();
        };
        let files: usize = report
            .items
            .iter()
            .map(|item| item.images.len() + item.videos.len())
            .sum();
        while self.assets.locate_rows.len() < files {
            let n = self.assets.locate_rows.len() as isize;
            self.assets.locate_rows.push(
                cx.focus_handle()
                    .tab_index(LOCATE_TAB_INDEX + n)
                    .tab_stop(true),
            );
        }
        let caption = |text: String, color: Color| {
            div()
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(color))
                .child(text)
        };
        let mut next = 0;
        let mut list = div()
            .id("preflight-list")
            .debug_selector(|| "preflight-list".into())
            .role(Role::List)
            .aria_label(t!(Msg::PreflightHeading))
            .accessibility_id("preflight-list")
            .max_h(px(280.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2();
        for item in &report.items {
            let mut group = div().flex().flex_col().gap_1().child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .child(shown_title(&item.title)),
            );
            let rows = item
                .images
                .iter()
                .map(|issue| {
                    (
                        Pinned::Image(issue.image.clone()),
                        problem_label(issue.problem),
                    )
                })
                .chain(item.videos.iter().map(|issue| {
                    (
                        Pinned::Video(issue.video.clone()),
                        video_problem_label(issue.problem),
                    )
                }));
            for (file, problem) in rows {
                let row = self.preflight_row(next, file, problem, &item.title, cx);
                next += 1;
                group = group.child(row);
            }
            for font in &item.fonts {
                group = group.child(caption(
                    t!(
                        Msg::PreflightFont,
                        family = font.family,
                        title = shown_title(&item.title)
                    ),
                    MUTED,
                ));
            }
            list = list.child(group);
        }
        let package = self.package_notes().map(|lines| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(t!(Msg::BundlePackageNotes)),
                )
                .child(super::bundles::bundle_lines("preflight-package", lines))
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .children(package)
            .child(caption(t!(Msg::PreflightIntro).into(), MUTED))
            .child(if report.items.is_empty() && report.logo.is_none() {
                caption(t!(Msg::PreflightAllClear).into(), MUTED).into_any_element()
            } else {
                list.into_any_element()
            })
            .children(report.logo.as_ref().map(|logo| {
                let error = match logo {
                    LogoIssue::Choice(error) | LogoIssue::Image { problem: error, .. } => error,
                };
                caption(t!(Msg::PreflightLogo, error = error.message()), ERROR)
            }))
            .children(
                (report.unchecked_images > 0
                    || report.unchecked_fonts > 0
                    || report.unchecked_videos > 0)
                    .then(|| caption(t!(Msg::PreflightUnchecked).into(), MUTED)),
            )
            .children(self.assets.note.clone().map(|(text, failed)| {
                caption(text, if failed { ERROR } else { MUTED })
                    .debug_selector(|| "preflight-note".into())
            }))
            .into_any_element()
    }

    fn preflight_row(
        &self,
        n: usize,
        file: Pinned,
        problem: &'static str,
        title: &str,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let name = file.name().to_owned();
        let label = t!(Msg::PreflightLocate);
        let run = move |this: &mut Self, cx: &mut Context<Self>| this.locate(file.clone(), cx);
        let focus = self.assets.locate_rows[n].clone();
        div()
            .id(("preflight-row", n))
            .debug_selector(move || format!("preflight-row-{n}"))
            .role(Role::ListItem)
            .aria_label(format!(
                "{name} · {problem} · {}",
                t!(Msg::PreflightUsedBy, title = title)
            ))
            .accessibility_id(format!("preflight-row-{n}"))
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .child(
                div()
                    .debug_selector(move || format!("preflight-problem-{n}"))
                    .flex_shrink_0()
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(ERROR))
                    .child(problem),
            )
            .child(
                div()
                    .id(("locate", n))
                    .debug_selector(move || format!("locate-{n}"))
                    .role(Role::Button)
                    .aria_label(label)
                    .accessibility_id(format!("locate-{n}"))
                    .track_focus(&focus)
                    .key_context("SelaControl")
                    .flex_shrink_0()
                    .px_3()
                    .h(px(CONTROL_H))
                    .flex()
                    .items_center()
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .text_color(rgb(MUTED))
                    .hover(|d| d.bg(rgb(HOVER)).text_color(rgb(TEXT)))
                    .active(|d| d.bg(rgb(PRESSED)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
                    .on_action(cx.listener({
                        let focus = focus.clone();
                        let run = run.clone();
                        move |this, _: &ActivateControl, window, cx| {
                            if focus.is_focused(window) {
                                window.prevent_default();
                                run(this, cx);
                            }
                        }
                    }))
                    .on_click(cx.listener(move |this, event, window, cx| {
                        if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            return;
                        }
                        focus.focus(window, cx);
                        run(this, cx);
                    }))
                    .child(label),
            )
            .into_any_element()
    }

    /// Asks for the original file and relinks it if its bytes match.
    pub(crate) fn locate(&mut self, file: Pinned, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!(Msg::PreflightLocatePrompt).into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.relink(file, path);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn relink(&mut self, file: Pinned, source: PathBuf) {
        let name = file.name().to_owned();
        let worker = self.assets.worker.as_mut();
        let result = match (file, worker) {
            (Pinned::Image(image), Some(worker)) => {
                worker.relink(image, source).map_err(|e| e.message())
            }
            (Pinned::Video(video), Some(worker)) => {
                worker.relink_video(video, source).map_err(|e| e.message())
            }
            (_, None) => Err(images::Error::Disconnected.message()),
        };
        if let Err(error) = result {
            self.assets.note = Some((
                t!(Msg::PreflightRelinkFailed, name = name, error = error),
                true,
            ));
        }
    }
}
