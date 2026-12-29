//! Presentations tab (M4-06): PowerPoint files imported as still slides, kept
//! as documents beside the songs. The list, its commands and the import dialog
//! live here; Preview, Go Live and the Schedule treat a presentation as a song.
//! Placement and commands are best guesses (EW8-OBS-PRES-1, PP-PRES-01).
//! Policy: docs/presentations.md.

use super::*;
use sela::import::powerpoint::{self, Error, Export, Prepared};
use sela::storage::Song;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};

/// `powerpoint::export`, or a stand-in in tests.
pub(crate) type Exporter =
    Arc<dyn Fn(&Path, &Path, &AtomicBool) -> Result<Export, Error> + Send + Sync>;

/// Where the import dialog is.
enum Stage {
    Exporting(String),
    Review(Prepared),
    /// The slides are being copied, then saved.
    Saving,
    /// What was imported.
    Saved(String),
    /// The dialog shows only `failure`.
    Failed,
}

enum Done {
    Prepared(Result<Prepared, Error>),
    Stored(Result<Box<Song>, Error>),
}

struct Import {
    stage: Stage,
    replies: mpsc::Receiver<Done>,
    cancel: Arc<AtomicBool>,
}

pub(crate) struct PresentationsTab {
    list: Vec<(Version, String)>,
    selected: Option<Version>,
    rows: Vec<FocusHandle>,
    stale: bool,
    save: Option<Song>,
    /// Title and slide count of the document being saved.
    pending: Option<(String, usize)>,
    import: Option<Import>,
    failure: Option<String>,
    /// The deck being imported also goes to the end of the Schedule.
    adds: bool,
    exporter: Exporter,
}

impl Default for PresentationsTab {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            selected: None,
            rows: Vec::new(),
            stale: true,
            save: None,
            pending: None,
            import: None,
            failure: None,
            adds: false,
            exporter: Arc::new(powerpoint::export),
        }
    }
}

impl PresentationsTab {
    pub(crate) fn set_list(&mut self, list: Vec<(Version, String)>) {
        if !list.iter().any(|(v, _)| Some(*v) == self.selected) {
            self.selected = None;
        }
        self.list = list;
    }

    pub(crate) fn mark_stale(&mut self) {
        self.stale = true;
    }

    pub(crate) fn take_stale(&mut self) -> bool {
        std::mem::take(&mut self.stale)
    }

    pub(crate) fn take_save(&mut self) -> Option<Song> {
        self.save.take()
    }

    pub(crate) fn row_focused(&self, window: &Window) -> bool {
        self.rows.iter().any(|row| row.is_focused(window))
    }
}

/// What the operator reads for an export or copy failure.
fn message(error: &Error) -> String {
    match error {
        Error::Unavailable => t!(Msg::PresentationUnavailable).into(),
        Error::NotAPresentation => t!(Msg::PresentationNotAFile).into(),
        Error::PasswordProtected => t!(Msg::PresentationPassword).into(),
        Error::CouldNotOpen => t!(Msg::PresentationCouldNotOpen).into(),
        Error::TooLarge => t!(Msg::PresentationTooLarge).into(),
        Error::TooManySlides(count) => t!(
            Msg::PresentationTooMany,
            count = count,
            max = powerpoint::SHOWN_LIMIT
        ),
        Error::Empty => t!(Msg::PresentationNoSlides).into(),
        Error::TimedOut => t!(Msg::PresentationTimedOut).into(),
        Error::Canceled => String::new(),
        Error::Failed(reason) => t!(Msg::PresentationFailed, error = reason),
    }
}

impl Operator {
    /// A song or presentation title by version.
    pub(crate) fn library_title(&self, version: Version) -> Option<String> {
        self.catalog
            .iter()
            .chain(self.presentations.list.iter())
            .find(|(v, _)| *v == version)
            .map(|(_, title)| title.clone())
    }

    /// `add`: the deck also goes to the end of the Schedule (Browse For
    /// PowerPoint File…).
    pub(crate) fn prompt_presentation(&mut self, add: bool, cx: &mut Context<Self>) {
        if self.profile.is_none() {
            let why = Some(t!(Msg::PresentationNoProfile).into());
            match add {
                true => self.schedule_message = why,
                false => self.media_message = why,
            }
            return;
        }
        if self.presentations.import.is_some() || self.file_prompt.is_some() {
            return;
        }
        self.presentations.adds = add;
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!(Msg::PresentationPrompt).into()),
        });
        self.file_prompt = Some(cx.spawn(async move |this, cx| {
            let paths = paths.await;
            let _ = this.update(cx, |this, cx| {
                this.finish_file_prompt();
                if let Ok(Ok(Some(paths))) = paths
                    && let Some(path) = paths.into_iter().next()
                {
                    this.start_presentation(path);
                }
                cx.notify();
            });
        }));
    }

    /// Exports on a thread of its own: PowerPoint can take minutes, and the
    /// storage and image workers have to stay free for the service.
    pub(crate) fn start_presentation(&mut self, path: PathBuf) {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (sender, replies) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let exporter = self.presentations.exporter.clone();
        let started = std::thread::Builder::new()
            .name("sela-presentation".into())
            .spawn(move || {
                let prepared = powerpoint::prepare(&path, &flag, |source, out, cancel| {
                    exporter(source, out, cancel)
                });
                let _ = sender.send(Done::Prepared(prepared));
            });
        self.presentations.failure = None;
        match started {
            Ok(_) => {
                self.presentations.import = Some(Import {
                    stage: Stage::Exporting(name),
                    replies,
                    cancel,
                });
            }
            Err(error) => {
                self.presentations.failure = Some(t!(
                    Msg::PresentationFailed,
                    error = error.kind().to_string()
                ));
            }
        }
        // Another dialog got here first: no one could answer this one.
        if !self.show_dialog_later(Dialog::Presentation) {
            self.cancel_presentation();
        }
    }

    pub(crate) fn presentation_reviewing(&self) -> bool {
        matches!(
            self.presentations.import.as_ref().map(|i| &i.stage),
            Some(Stage::Review(_))
        )
    }

    /// Work is under way: quitting has to wait for it or for a Cancel.
    pub(crate) fn presentation_running(&self) -> bool {
        self.presentations.import.is_some() && !self.presentation_finished()
    }

    /// Only an OK is left to press.
    pub(crate) fn presentation_finished(&self) -> bool {
        let saved = matches!(
            self.presentations.import.as_ref().map(|i| &i.stage),
            Some(Stage::Saved(_))
        );
        saved || self.presentations.failure.is_some()
    }

    /// Import in the review: the copy runs off the UI thread as well.
    pub(crate) fn confirm_presentation(&mut self) {
        let fit = self.import_extent();
        let (Some(import), Some(profile)) =
            (self.presentations.import.as_mut(), self.profile.clone())
        else {
            return;
        };
        if !matches!(import.stage, Stage::Review(_)) {
            return;
        }
        let Stage::Review(prepared) = std::mem::replace(&mut import.stage, Stage::Saving) else {
            return;
        };
        let (sender, replies) = mpsc::channel();
        import.replies = replies;
        let cancel = import.cancel.clone();
        let started = std::thread::Builder::new()
            .name("sela-presentation".into())
            .spawn(move || {
                let stored = powerpoint::store(prepared, &profile, fit, &cancel);
                let _ = sender.send(Done::Stored(stored.map(Box::new)));
            });
        if let Err(error) = started {
            self.fail_presentation(&Error::Failed(error.kind().to_string()));
        }
    }

    fn fail_presentation(&mut self, error: &Error) {
        diagnostics_note(error);
        let text = message(error);
        if let Some(import) = self.presentations.import.as_mut() {
            import.stage = Stage::Failed;
        }
        if !text.is_empty() {
            self.presentations.failure = Some(text);
        }
    }

    /// Cancel or OK. A running export is told to stop and its thread reports
    /// to nobody; a Cancel at the review drops the private folder.
    pub(crate) fn cancel_presentation(&mut self) {
        if let Some(import) = self.presentations.import.take() {
            import.cancel.store(true, Ordering::Relaxed);
        }
        self.presentations.save = None;
        self.presentations.pending = None;
        self.presentations.failure = None;
    }

    pub(crate) fn poll_presentation(&mut self) -> bool {
        let Some(import) = self.presentations.import.as_mut() else {
            return false;
        };
        let done = match import.replies.try_recv() {
            Ok(done) => done,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                // Once stored, the song goes on through `save` and `pending`.
                let saving = matches!(import.stage, Stage::Saving)
                    && self.presentations.save.is_none()
                    && self.presentations.pending.is_none();
                if !saving && !matches!(import.stage, Stage::Exporting(_)) {
                    return false;
                }
                Done::Stored(Err(Error::Failed("the import stopped".into())))
            }
        };
        match done {
            Done::Prepared(Ok(prepared)) => import.stage = Stage::Review(prepared),
            Done::Stored(Ok(song)) => {
                self.presentations.pending = Some((song.title.clone(), song.sections.len()));
                self.presentations.save = Some(*song);
            }
            Done::Prepared(Err(error)) | Done::Stored(Err(error)) => {
                self.fail_presentation(&error);
            }
        }
        true
    }

    /// The storage reply: the import is over either way.
    pub(crate) fn presentation_saved(&mut self, reply: Result<Reply, storage::Error>) {
        self.presentations.stale = true;
        // A Cancel got here first: the deck is listed, and the selection and
        // any Go Live waiting on it belong to what the operator did since.
        let waiting = matches!(
            self.presentations.import.as_ref().map(|i| &i.stage),
            Some(Stage::Saving)
        );
        if !waiting {
            return;
        }
        let pending = self.presentations.pending.take();
        match reply {
            Ok(Reply::Saved(version)) => {
                self.presentations.selected = Some(version);
                self.focus_song(version);
                if let Some((title, _)) = pending.as_ref().filter(|_| self.presentations.adds) {
                    self.add_entry(usize::MAX, version, title.clone());
                }
                if let (Some(import), Some((title, slides))) =
                    (self.presentations.import.as_mut(), pending)
                {
                    import.stage =
                        Stage::Saved(t!(Msg::PresentationSlides, title = title, slides = slides));
                }
            }
            Ok(_) => {}
            Err(error) => self.fail_presentation(&Error::Failed(format!("{error:?}"))),
        }
    }

    /// Lines of the import dialog at its current stage.
    pub(crate) fn presentation_body(&self) -> gpui::AnyElement {
        let tab = &self.presentations;
        let lines: Vec<String> = if let Some(failure) = &tab.failure {
            vec![failure.clone()]
        } else {
            match tab.import.as_ref().map(|import| &import.stage) {
                Some(Stage::Exporting(name)) => {
                    vec![t!(Msg::PresentationReading, name = name)]
                }
                Some(Stage::Review(prepared)) => review_lines(prepared),
                Some(Stage::Saving) => vec![t!(Msg::PresentationSaving).into()],
                Some(Stage::Saved(line)) => vec![line.clone()],
                Some(Stage::Failed) | None => Vec::new(),
            }
        };
        div()
            .id("presentation-status")
            .debug_selector(|| "presentation-status".into())
            .role(Role::Status)
            .aria_label(lines.join(". "))
            .accessibility_id("presentation-status")
            .flex()
            .flex_col()
            .gap_1()
            .text_size(px(TEXT_SMALL))
            .text_color(rgb(if tab.failure.is_some() { ERROR } else { MUTED }))
            .children(lines.into_iter().map(|line| div().child(line)))
            .into_any_element()
    }

    pub(crate) fn add_presentation(&mut self) {
        let selected = self.presentations.selected;
        match selected.and_then(|v| self.library_title(v).map(|title| (v, title))) {
            Some((version, title)) => {
                self.add_entry(usize::MAX, version, title);
            }
            None => self.schedule_message = Some(t!(Msg::PresentationSelectFirst).into()),
        }
    }

    pub(crate) fn delete_presentation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(version) = self.presentations.selected {
            self.open_dialog(Dialog::DeleteSong(version), window, cx);
        }
    }

    fn select_presentation(&mut self, version: Version) {
        self.presentations.selected = Some(version);
        self.song_selection.clear();
        self.focus_song(version);
    }

    pub(crate) fn presentation_list(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.profile.is_none() {
            return empty_detail(
                t!(Msg::PresentationEmptyTitle),
                t!(Msg::PresentationNoProfile),
            );
        }
        if self.presentations.list.is_empty() {
            return empty_detail(
                t!(Msg::PresentationEmptyTitle),
                t!(Msg::PresentationEmptyHint),
            );
        }
        while self.presentations.rows.len() < self.presentations.list.len() {
            let index = self.presentations.rows.len() as isize;
            self.presentations.rows.push(
                cx.focus_handle()
                    .tab_index(IMAGE_TAB_INDEX + index)
                    .tab_stop(true),
            );
        }
        let tab = &self.presentations;
        div()
            .id("presentation-list")
            .role(Role::List)
            .aria_label(t!(Msg::PresentationListLabel))
            .accessibility_id("presentation-list")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(
                tab.list
                    .iter()
                    .enumerate()
                    .map(|(index, (version, title))| {
                        let version = *version;
                        let selected = tab.selected == Some(version);
                        let drag = SongDrag {
                            version,
                            title: title.clone(),
                        };
                        div()
                            .id(("presentation", index))
                            .debug_selector(move || format!("presentation-{index}"))
                            .role(Role::ListItem)
                            .aria_label(title.clone())
                            .aria_selected(selected)
                            .accessibility_id(format!("presentation-{index}"))
                            .track_focus(&tab.rows[index])
                            .key_context("SelaControl")
                            .flex_shrink_0()
                            .h(px(28.))
                            .px_3()
                            .flex()
                            .items_center()
                            .border_b_1()
                            .border_color(rgb(BORDER))
                            .cursor_pointer()
                            .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
                            .hover(|d| d.bg(rgb(HOVER)))
                            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                                window.prevent_default();
                                this.select_presentation(version);
                                cx.notify();
                            }))
                            .on_click(cx.listener(
                                move |this, event: &gpui::ClickEvent, window, cx| {
                                    if matches!(event, gpui::ClickEvent::Keyboard(_))
                                        || event.is_right_click()
                                    {
                                        return;
                                    }
                                    this.presentations.rows[index].focus(window, cx);
                                    this.select_presentation(version);
                                    if event.click_count() >= 2 {
                                        this.version_to_live(version);
                                    }
                                    cx.notify();
                                },
                            ))
                            .on_drag(drag, |drag, grabbed, _, cx| {
                                let text = drag.title.clone().into();
                                cx.new(|_| DragLabel { text, grabbed })
                            })
                            .child(div().truncate().child(title.clone()))
                    }),
            )
            .into_any_element()
    }

    pub(crate) fn presentation_footer(&self, cx: &mut Context<Self>) -> gpui::Div {
        let none = self.presentations.selected.is_none();
        let disabled = |d: gpui::Stateful<gpui::Div>| mark_disabled(d).text_color(rgb(DISABLED));
        div()
            .debug_selector(|| "presentation-footer".into())
            .h(px(STATUS_BAR_H))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_1()
            .border_t_1()
            .border_color(rgb(BORDER))
            .child(self.button(
                Control::ImportPresentation,
                "import-presentation",
                t!(Msg::PresentationImport),
                cx,
            ))
            .child(
                self.button(
                    Control::AddToSchedule,
                    "add-to-schedule",
                    t!(Msg::AddToSchedule),
                    cx,
                )
                .when(none, disabled),
            )
            .child(
                self.button(
                    Control::DeletePresentation,
                    "delete-presentation",
                    t!(Msg::PresentationDelete),
                    cx,
                )
                .when(none, disabled),
            )
    }
}

fn review_lines(prepared: &Prepared) -> Vec<String> {
    let mut lines = vec![t!(
        Msg::PresentationSlides,
        title = prepared.title,
        slides = prepared.slides.len()
    )];
    for (count, msg) in [
        (prepared.hidden, Msg::PresentationHidden),
        (prepared.with_effects(), Msg::PresentationEffects),
        (prepared.with_media(), Msg::PresentationMedia),
    ] {
        if count > 0 {
            lines.push(t!(msg, count = count));
        }
    }
    lines.push(t!(Msg::PresentationNote).into());
    lines
}

fn diagnostics_note(error: &Error) {
    if *error != Error::Canceled {
        sela::diagnostics::note(format!("presentation import: {error:?}"));
    }
}

#[cfg(test)]
impl Operator {
    pub(crate) fn fake_presentation_export(&mut self, exporter: Exporter) {
        self.presentations.exporter = exporter;
    }

    pub(crate) fn presentation_titles(&self) -> Vec<String> {
        self.presentations
            .list
            .iter()
            .map(|(_, title)| title.clone())
            .collect()
    }

    pub(crate) fn presentation_failure(&self) -> Option<&str> {
        self.presentations.failure.as_deref()
    }

    pub(crate) fn presentation_importing(&self) -> bool {
        self.presentations.import.is_some()
    }
}
