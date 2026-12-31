//! Schedule documents: the native Save and Open dialogs, the file worker,
//! Open Recent and the unsaved-changes guard. A schedule is a
//! `.selaschedule` file (see `sela::schedule_file`); the library database only
//! stores the song revisions it pins. Nothing here touches Live.
use super::*;
use sela::schedule::{ItemTheme, Remarks, StoredItem};
use sela::schedule_file::{ReadError, ScheduleFile, WriteError};

/// A save waiting for the songs it embeds.
pub(crate) struct SaveJob {
    pub(crate) path: PathBuf,
    /// The song entries' revisions, in schedule order.
    pub(crate) versions: Vec<Version>,
    pub(crate) own: Vec<OwnParts>,
    /// Scripture entries with their positions (`.selaschedule` version 5).
    pub(crate) scripture: Vec<schedule_file::ScriptureItem>,
    /// Every entry's pin: the baseline once the file is written.
    pub(crate) pins: Vec<Pin>,
    /// Guarded command to continue with once the file is written.
    pub(crate) then: Option<Then>,
    /// `Schedule::document` when the save began.
    pub(crate) document: u64,
    /// Each song entry and its theme snapshot when the save began (M1-08),
    /// in the order of `versions`; an entry without one takes its song's
    /// library theme in the file.
    pub(crate) themes: Vec<(EntryId, Option<ItemTheme>)>,
    /// Export Standalone Schedule (M1-13): the document goes to the bundle
    /// worker instead of the file, and the schedule stays as it is.
    pub(crate) package: bool,
}

/// What a song's entry adds to its song: the arrangement, and the operator's
/// title and note.
pub(crate) type OwnParts = (Option<VariantId>, Option<Remarks>);

/// The one file operation on the schedule file worker.
pub(crate) enum FileJob {
    Write(SaveJob),
    Read(Opens),
}

/// What becomes of the items of a schedule file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opens {
    /// They are the Schedule.
    Alone,
    /// Import Schedule File…: they come after the items that are there.
    Behind,
}

/// `Schedule::open` derives the stamps.
fn opened_pin(version: Version, arrangement: Option<VariantId>) -> Pin {
    Pin {
        version,
        arrangement,
        theme: None,
        remarks: None,
    }
}

fn opened_verses(item: schedule_file::ScriptureItem) -> StoredItem {
    StoredItem {
        pin: opened_pin(item.snapshot.version(), None),
        title: item.title,
        theme: item.theme,
        scripture: Some(Arc::new(item.snapshot)),
        remarks: item.remarks,
    }
}

/// The looks of an item with verses as slides of a song, for the check of
/// their files and fonts.
pub(crate) fn looks_to_check(title: &str, look: Option<&ItemTheme>) -> Option<storage::Song> {
    let sections = look?.themes().map(|theme| storage::Section {
        elements: theme.elements.clone(),
        id: SectionId::allocate(),
        label: String::new(),
        lyrics: String::new(),
        format: theme.format.clone(),
        background: theme.background.clone(),
    });
    Some(storage::Song {
        masters: Default::default(),
        title: title.to_owned(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        sections: sections.collect(),
        variants: Vec::new(),
        master: None,
        looping: false,
    })
}

impl Operator {
    pub(crate) fn recent_schedules(&self) -> &[PathBuf] {
        &self.settings.current.recent_schedules
    }

    pub(crate) fn recent_label(&self, index: usize) -> String {
        self.recent_schedules()
            .get(index)
            .map(|path| schedule_file::display_name(path))
            .unwrap_or_default()
    }

    /// A schedule file save or open is running or about to start, or the songs
    /// are being reset: a file saved meanwhile would miss the themes that
    /// `songs_reset` keeps for the items.
    pub(crate) fn schedule_busy(&self) -> bool {
        use Request::{ImportSchedule, ResetSongs, SaveSchedule};
        let busy = |request: &Request| {
            matches!(request, SaveSchedule(_) | ImportSchedule(..) | ResetSongs)
        };
        self.file_job.is_some()
            || self.followup.is_some()
            || self.file_prompt.is_some()
            || self.request.as_ref().is_some_and(busy)
            || self.queued.as_ref().is_some_and(|(_, next)| busy(next))
    }

    /// A file write is queued or running; the window must not close yet.
    pub(crate) fn saving_file(&self) -> bool {
        matches!(self.file_job, Some(FileJob::Write(_)))
            || matches!(self.request, Some(Request::SaveSchedule(_)))
            || matches!(self.queued, Some((_, Request::SaveSchedule(_))))
    }

    /// The schedule pane's message row: the last result, or what a slow disk
    /// is still busy with.
    pub(crate) fn schedule_note(&self) -> Option<String> {
        if let Some(name) = self.profile_opening() {
            return Some(t!(Msg::ProfileOpening, name = name));
        }
        self.schedule_message.clone().or_else(|| {
            self.waits.schedule.slow().then(|| {
                if self.saving_file() {
                    t!(Msg::Saving).into()
                } else {
                    t!(Msg::OpeningSchedule).into()
                }
            })
        })
    }

    pub(crate) fn report_busy(&mut self) {
        self.schedule_message = Some(t!(Msg::WaitScheduleBusy).into());
    }

    /// Ctrl+S and the toolbar Save: the current file, or Save As when untitled.
    pub(crate) fn save_schedule(&mut self, cx: &mut Context<Self>) {
        self.save_then(None, cx);
    }

    pub(crate) fn save_then(&mut self, then: Option<Then>, cx: &mut Context<Self>) {
        if self.worker.is_none() || self.file_worker.is_none() {
            self.schedule_message = Some(t!(Msg::NoLibraryOpen).into());
        } else if self.schedule_busy() {
            self.report_busy();
        } else if let Some(path) = self.schedule.path().map(Path::to_path_buf) {
            self.begin_save(path, then);
        } else {
            self.prompt_save_as(then, cx);
        }
    }

    /// Save Schedule As...: always asks, then switches the current file.
    pub(crate) fn save_schedule_as(&mut self, cx: &mut Context<Self>) {
        if self.worker.is_none() || self.file_worker.is_none() {
            self.schedule_message = Some(t!(Msg::NoLibraryOpen).into());
        } else if self.schedule_busy() {
            self.report_busy();
        } else {
            self.prompt_save_as(None, cx);
        }
    }

    /// Where the native dialogs start: beside the current file, else beside
    /// the newest recent one, else the profile's `Schedules` folder.
    fn schedule_dir(&self) -> PathBuf {
        self.schedule
            .path()
            .or_else(|| self.recent_schedules().first().map(PathBuf::as_path))
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| self.profile.as_ref().map(|p| p.join("Schedules")))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn prompt_save_as(&mut self, then: Option<Then>, cx: &mut Context<Self>) {
        let suggested = self.schedule.name();
        let picked = cx.prompt_for_new_path(&self.schedule_dir(), suggested.as_deref());
        self.save_as_quits = matches!(then, Some(Then::Quit));
        self.file_prompt = Some(cx.spawn(async move |this, cx| {
            let picked = picked.await;
            let _ = this.update(cx, |this, cx| {
                this.finish_prompt();
                // The dialog has no type filter, so the extension is added
                // here, once. A cancelled dialog changes nothing.
                if let Ok(Ok(Some(path))) = picked {
                    this.begin_save(schedule_file::with_extension(&path), then);
                }
                cx.notify();
            });
        }));
    }

    fn finish_prompt(&mut self) {
        self.save_as_quits = false;
        if let Some(task) = self.file_prompt.take() {
            task.detach();
        }
    }

    /// Save was chosen in a quit's Unsaved prompt and has not finished: the
    /// window closes once the file is written. A cancelled Save As or a
    /// failed write drops the quit.
    pub(crate) fn quitting_after_save(&self) -> bool {
        let quits = |job: &SaveJob| matches!(job.then, Some(Then::Quit));
        self.save_as_quits
            || matches!(self.resume, Some(Then::Quit))
            || matches!(&self.file_job, Some(FileJob::Write(job)) if quits(job))
            || matches!(&self.request, Some(Request::SaveSchedule(job)) if quits(job))
            || matches!(&self.queued, Some((_, Request::SaveSchedule(job))) if quits(job))
    }

    pub(crate) fn begin_save(&mut self, path: PathBuf, then: Option<Then>) {
        self.begin_save_to(path, then, false);
    }

    /// File › Export Standalone Schedule…, after its Save dialog.
    pub(crate) fn begin_export(&mut self, path: PathBuf) {
        self.begin_save_to(path, None, true);
    }

    fn begin_save_to(&mut self, path: PathBuf, then: Option<Then>, package: bool) {
        if self.schedule_busy() {
            return self.report_busy();
        }
        // As a song never shown takes its library theme (`write_schedule`).
        self.capture_verses(|_| true);
        let entries = self.schedule.entries();
        let songs = || entries.iter().filter(|e| e.scripture.is_none());
        let versions: Vec<Version> = songs().map(|e| e.version).collect();
        let job = SaveJob {
            path,
            versions: versions.clone(),
            own: songs()
                .map(|e| (e.arrangement, e.remarks.clone()))
                .collect(),
            scripture: entries
                .iter()
                .enumerate()
                .filter_map(|(position, e)| {
                    e.scripture
                        .as_ref()
                        .map(|snapshot| schedule_file::ScriptureItem {
                            position,
                            title: e.title.clone(),
                            snapshot: (**snapshot).clone(),
                            theme: e.theme.clone(),
                            remarks: e.remarks.clone(),
                        })
                })
                .collect(),
            pins: self.schedule.pins().collect(),
            then,
            document: self.schedule.document(),
            themes: songs().map(|e| (e.id, e.theme.clone())).collect(),
            package,
        };
        if self.queue(
            storage::Command::ThemedSongs(versions),
            Request::SaveSchedule(job),
        ) && !package
        {
            self.schedule_message = None;
        }
    }

    /// Ctrl+O and the toolbar Open, after the unsaved-changes guard.
    pub(crate) fn open_schedule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.guard(Then::Open, window, cx);
    }

    pub(crate) fn prompt_open(&mut self, cx: &mut Context<Self>) {
        self.prompt_schedule(false, cx);
    }

    /// `add`: Import Schedule File….
    pub(crate) fn prompt_schedule(&mut self, add: bool, cx: &mut Context<Self>) {
        let to = if add { Opens::Behind } else { Opens::Alone };
        if self.worker.is_none() || self.file_worker.is_none() {
            return self.schedule_message = Some(t!(Msg::NoLibraryOpen).into());
        }
        if self.schedule_busy() {
            return self.report_busy();
        }
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!(Msg::BarOpenSchedule).into()),
        });
        self.file_prompt = Some(cx.spawn(async move |this, cx| {
            let picked = picked.await;
            let _ = this.update(cx, |this, cx| {
                this.finish_prompt();
                if let Ok(Ok(Some(paths))) = picked
                    && let Some(path) = paths.into_iter().next()
                {
                    // A standalone schedule is unpacked into the profile
                    // first (M1-13), then opened like any schedule file.
                    if sela::bundle::is_bundle(&path) {
                        this.begin_package_open(path, to);
                    } else {
                        this.begin_read(path, to);
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn open_recent(&mut self, path: PathBuf) {
        self.begin_read(path, Opens::Alone);
    }

    pub(crate) fn begin_read(&mut self, path: PathBuf, to: Opens) {
        if self.worker.is_none() {
            return self.schedule_message = Some(t!(Msg::NoLibraryOpen).into());
        }
        if self.schedule_busy() {
            return self.report_busy();
        }
        let queued = self
            .file_worker
            .as_ref()
            .is_some_and(|worker| worker.read(path));
        if queued {
            self.file_job = Some(FileJob::Read(to));
            self.schedule_message = None;
        } else {
            self.schedule_message = Some(t!(Msg::WaitScheduleBusy).into());
        }
    }

    /// The saved songs arrived: hand the document to the file worker.
    pub(crate) fn write_schedule(
        &mut self,
        job: SaveJob,
        songs: Vec<(storage::Song, sela::theme::Wish)>,
    ) {
        let title = job
            .path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut items = Vec::with_capacity(songs.len());
        for (((source, (song, wish)), (arrangement, remarks)), (entry, snapshot)) in job
            .versions
            .iter()
            .zip(songs)
            .zip(&job.own)
            .zip(&job.themes)
        {
            // A saved item carries its theme snapshot (M1-08), so the file
            // reopens with the same look on another library (image
            // backgrounds are references: name and SHA-256). One never shown
            // takes its song's library theme now, in the file and in the
            // session alike, unless that cannot be trusted (themes not
            // loaded, or the song's theme is missing): then it is saved
            // without a snapshot and resolves again when reopened.
            let theme = match snapshot {
                Some(snapshot) => Some(snapshot.clone()),
                None => self.capturable_theme(wish).map(|theme| {
                    if job.document == self.schedule.document() {
                        self.schedule.capture_theme(*entry, &theme);
                    }
                    ItemTheme::new(theme, false)
                }),
            };
            items.push(schedule_file::Item {
                source: *source,
                song,
                arrangement: *arrangement,
                theme,
                remarks: remarks.clone(),
            });
        }
        let document = ScheduleFile {
            title,
            items,
            scripture: job.scripture.clone(),
        };
        if job.package {
            // The title is the schedule's, not the package file's.
            let title = self
                .schedule
                .path()
                .and_then(Path::file_stem)
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or(document.title.clone());
            let document = ScheduleFile { title, ..document };
            self.export_document(job.path, document);
            return;
        }
        let queued = self
            .file_worker
            .as_ref()
            .is_some_and(|worker| worker.write(job.path.clone(), document));
        if queued {
            self.file_job = Some(FileJob::Write(job));
        } else {
            let name = schedule_file::display_name(&job.path);
            self.report_file_error(t!(
                Msg::ScheduleSaveFailed,
                name = name,
                error = "worker unavailable"
            ));
        }
    }

    /// A schedule file's songs are in the library: show them as the schedule.
    pub(crate) fn finish_open(
        &mut self,
        path: PathBuf,
        items: Vec<(Version, storage::Song)>,
        own: Vec<OwnParts>,
        to: Opens,
        cx: &mut Context<Self>,
    ) -> Option<Vec<storage::Song>> {
        // Also typed while the file was being chosen or read.
        if to == Opens::Alone {
            if self.item_words_wait(cx) {
                self.themes.opening = None;
                self.scripture.opening = None;
                return None;
            }
            crate::song_library::close_item_editors(None, cx);
        }
        let name = schedule_file::display_name(&path);
        let item_themes = match self.themes.opening.take() {
            Some((opened, themes)) if opened == path && themes.len() == items.len() => themes,
            _ => vec![None; items.len()],
        };
        let mut themes = item_themes.clone().into_iter();
        let mut songs = items
            .iter()
            .zip(own)
            .map(|((version, song), (arrangement, remarks))| StoredItem {
                pin: opened_pin(*version, arrangement),
                title: song.title.clone(),
                theme: themes.next().flatten(),
                scripture: None,
                remarks,
            })
            .peekable();
        // Scripture items go back to their places between the songs.
        let scripture = self.scripture.opening.take().unwrap_or_default();
        let looks: Vec<storage::Song> = scripture
            .iter()
            .filter_map(|item| looks_to_check(&item.title, item.theme.as_ref()))
            .collect();
        let mut scripture = scripture.into_iter().peekable();
        let mut entries = Vec::new();
        while songs.peek().is_some() || scripture.peek().is_some() {
            match scripture.next_if(|item| item.position == entries.len()) {
                Some(item) => entries.push(opened_verses(item)),
                None => match songs.next() {
                    Some(song) => entries.push(song),
                    // A position past the songs: keep the file order.
                    None => entries.extend(scripture.next().map(opened_verses)),
                },
            }
        }
        let count = entries.len();
        let opened = match to {
            Opens::Alone => self.schedule.open(path.clone(), entries).map(|()| {
                self.playlists.forget();
                self.clear_entry_selection();
                self.remember_recent(path);
                if !self.settings.current.no_schedule_check {
                    self.schedule_check.wanted = Some(schedule_check::Why::Opened);
                }
                t!(Msg::OpenedSchedule, title = name)
            }),
            Opens::Behind => match self.schedule.append(entries) {
                Err(sela::schedule::Error::Full) => {
                    self.schedule_message = Some(t!(Msg::ScheduleFull, max = MAX_ITEMS));
                    return None;
                }
                added => added.map(|added| {
                    self.select_new(Ok(added));
                    t!(Msg::AddedSchedule, title = name, count = count)
                }),
            },
        };
        match opened {
            Ok(message) => {
                self.schedule_message = Some(message);
                // Preflight checks what will be shown: a theme snapshot's
                // background stands behind songs without their own.
                let mut songs = match to {
                    Opens::Alone => Vec::new(),
                    Opens::Behind => self.assets.checked_songs(),
                };
                let added = items.into_iter().zip(item_themes);
                songs.extend(added.map(|((_, song), theme)| match theme {
                    Some(theme) => sela::theme::apply(&song, &theme.theme),
                    None => song,
                }));
                songs.extend(looks);
                Some(songs)
            }
            Err(_) => {
                self.report_file_error(t!(Msg::ScheduleReadCorrupt, name = name));
                None
            }
        }
    }

    pub(crate) fn poll_schedule_files(&mut self) -> bool {
        let mut changed = false;
        // One job is outstanding at a time; the bound is only a backstop.
        for _ in 0..4 {
            let Some(reply) = self
                .file_worker
                .as_ref()
                .and_then(schedule_file::Worker::poll)
            else {
                break;
            };
            changed = true;
            match (self.file_job.take(), reply) {
                (Some(FileJob::Write(job)), schedule_file::Reply::Written(path, result)) => {
                    self.file_written(job, path, result);
                }
                (Some(FileJob::Read(to)), schedule_file::Reply::Read(path, result)) => {
                    self.file_read(path, to, result);
                }
                (job, _) => self.file_job = job,
            }
        }
        changed
    }

    fn file_written(&mut self, job: SaveJob, path: PathBuf, result: Result<(), WriteError>) {
        let name = schedule_file::display_name(&path);
        match result {
            Ok(()) => {
                // The file is written either way, but a different document may
                // be showing now; it must keep its own title and baseline.
                if job.document == self.schedule.document() {
                    self.schedule.mark_saved(path.clone(), job.pins);
                    self.resume = job.then;
                }
                self.remember_recent(path);
                self.schedule_message = Some(t!(Msg::SavedSchedule, title = name));
            }
            Err(error) => {
                let reason = match error {
                    WriteError::TooLarge => "too large".to_owned(),
                    WriteError::Invalid => "invalid schedule".to_owned(),
                    WriteError::Io(reason) => reason,
                };
                self.report_file_error(t!(Msg::ScheduleSaveFailed, name = name, error = reason));
            }
        }
    }

    fn file_read(&mut self, path: PathBuf, to: Opens, result: Result<ScheduleFile, ReadError>) {
        let name = schedule_file::display_name(&path);
        match result {
            Ok(file) => {
                // Scripture items need no library; they rejoin the songs in
                // `finish_open`.
                self.scripture.opening = Some(file.scripture);
                let own = file
                    .items
                    .iter()
                    .map(|item| (item.arrangement, item.remarks.clone()))
                    .collect();
                // The snapshots wait beside the library import (M1-08).
                self.themes.opening = Some((
                    path.clone(),
                    file.items.iter().map(|item| item.theme.clone()).collect(),
                ));
                let items = file
                    .items
                    .into_iter()
                    .map(|item| (item.source, item.song))
                    .collect();
                self.followup = Some((
                    storage::Command::ImportSongs(items),
                    Request::ImportSchedule(path, own, to),
                ));
            }
            Err(error) => {
                let message = match error {
                    ReadError::NotFound => {
                        self.forget_recent(&path);
                        t!(Msg::ScheduleReadNotFound, name = name)
                    }
                    ReadError::Unreadable(reason) => {
                        t!(Msg::ScheduleReadUnreadable, name = name, error = reason)
                    }
                    ReadError::TooLarge => t!(Msg::ScheduleReadTooLarge, name = name),
                    ReadError::Corrupt => t!(Msg::ScheduleReadCorrupt, name = name),
                    ReadError::Newer(version) => {
                        t!(Msg::ScheduleReadNewer, name = name, version = version)
                    }
                    ReadError::TooManyItems => {
                        t!(Msg::ScheduleReadTooMany, name = name, max = MAX_ITEMS)
                    }
                    ReadError::TitleTooLong => t!(
                        Msg::ScheduleReadTitleLong,
                        name = name,
                        max = schedule_file::MAX_TITLE_BYTES
                    ),
                };
                self.report_file_error(message);
            }
        }
    }

    /// Footer note plus a dialog the operator dismisses; the open schedule and
    /// Live stay as they were.
    pub(crate) fn report_file_error(&mut self, message: String) {
        self.schedule_message = Some(message.clone());
        self.file_error = Some(message);
        self.show_dialog_later(Dialog::FileError);
    }

    fn remember_recent(&mut self, path: PathBuf) {
        self.update_recent(RecentChange::Remember(path));
    }

    fn forget_recent(&mut self, path: &Path) {
        self.update_recent(RecentChange::Forget(path.to_path_buf()));
    }

    /// Continues a guarded command after its Save landed. Runs from `render`,
    /// which has the window `proceed` needs.
    pub(crate) fn resume_guarded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(then) = self.resume.take() {
            cx.defer_in(window, move |this, window, cx| {
                this.guard(then, window, cx);
                cx.notify();
            });
        }
    }

    /// Title bar: the schedule file name with a dirty marker.
    pub(crate) fn sync_window_title(&mut self, window: &mut Window) {
        let title = match self.schedule.name() {
            Some(name) if self.schedule.is_dirty() => format!("{name}* — Sela"),
            Some(name) => format!("{name} — Sela"),
            // Localized like every other operator string (SC2-I18N-01).
            None if self.schedule.is_dirty() => t!(Msg::WindowTitleUntitledDirty).to_owned(),
            None => t!(Msg::WindowTitleIdle).to_owned(),
        };
        if title != self.window_title {
            window.set_window_title(&title);
            self.window_title = title;
            // GPUI names the accessibility tree's window node when a frame
            // begins, and this runs inside the frame: without another frame,
            // screen readers keep the old title until something else redraws
            // (SC2-A11Y-02).
            window.request_animation_frame();
        }
    }
}
