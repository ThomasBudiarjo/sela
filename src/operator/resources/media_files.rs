//! Files of the Media tab (M2-06): taken in several at a time, from the file
//! dialog or dropped from a file manager, and deleted once the operator has
//! seen what shows them. Copying and deleting run on the image and video
//! workers. Menu and dialog follow EasyWorship's manual ("Adding and Using
//! Videos", "Editing Videos"; EW8-OBS-100).
use super::super::controls::menu_surface;
use super::super::video::Category;
use super::*;
use sela::theme::Kind;
use sela::{collections::Shelf, storage::MediaUsers, videos};
use std::collections::VecDeque;

/// Most files waiting to be copied in.
const MAX_WAITING: usize = 4096;
/// Files named under the list when they were not taken.
const SHOWN_FAILURES: usize = 4;
/// Titles named in the delete dialog.
const SHOWN_USERS: usize = 3;

struct Deleting {
    file: MediaFile,
    /// `None` until the library answers.
    users: Option<Result<MediaUsers, storage::Error>>,
    asked: bool,
}

#[derive(Default)]
pub(crate) struct MediaFiles {
    /// The file being copied in.
    pub(crate) importing: Option<MediaFile>,
    /// Files still to be copied in, and whether each becomes an item of the
    /// Schedule (Browse For Media File…).
    waiting: VecDeque<(PathBuf, bool)>,
    /// The same of the file being copied in.
    adds: bool,
    /// Of this import: files chosen, and files stored.
    total: usize,
    stored: usize,
    cancelled: bool,
    failed: usize,
    /// Under the list: what Sela did to a single file, or why files of many
    /// were not taken.
    pub(crate) notes: Vec<String>,
    deleting: Option<Deleting>,
}

impl MediaFiles {
    pub(crate) fn busy(&self) -> bool {
        self.importing.is_some() || !self.waiting.is_empty()
    }

    /// A file being copied in becomes an item of the Schedule.
    pub(crate) fn adding(&self) -> bool {
        self.adds || self.waiting.iter().any(|(_, adds)| *adds)
    }

    /// The next question for the library.
    pub(crate) fn take_question(&mut self) -> Option<MediaFile> {
        let deleting = self.deleting.as_mut().filter(|d| !d.asked)?;
        deleting.asked = true;
        Some(deleting.file.clone())
    }

    pub(crate) fn answered(&mut self, file: &MediaFile, users: Result<MediaUsers, storage::Error>) {
        if let Some(deleting) = self.deleting.as_mut().filter(|d| d.file == *file) {
            deleting.users = Some(users);
        }
    }

    pub(crate) fn forget_deletion(&mut self) {
        self.deleting = None;
    }

    /// The dialog says what the deletion does, so it can be confirmed.
    pub(crate) fn can_delete(&self) -> bool {
        self.deleting.as_ref().is_some_and(|d| d.users.is_some())
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Operator {
    /// `add`: what is chosen also goes to the end of the Schedule.
    pub(crate) fn prompt_media_import(&mut self, add: bool, cx: &mut Context<Self>) {
        let refused = if self.profile.is_none() {
            Some(t!(Msg::NoProfileImport))
        } else {
            self.media_files.busy().then_some(t!(Msg::MediaImportRuns))
        };
        if let Some(why) = refused {
            match add {
                true => self.schedule_message = Some(why.into()),
                false => self.media_message = Some(why.into()),
            }
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(t!(Msg::ImportPrompt).into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.take_media(paths, add);
                cx.notify();
            });
        })
        .detach();
    }

    /// Copies files into the profile one after another: videos by their
    /// extension, anything else as an image. More of them join an import that
    /// is running.
    pub(crate) fn import_media(&mut self, paths: Vec<PathBuf>) {
        self.take_media(paths, false);
    }

    pub(crate) fn take_media(&mut self, paths: Vec<PathBuf>, add: bool) {
        let is_video = |path: &PathBuf| videos::extension(&file_name(path)).is_some();
        if paths.is_empty() {
            return;
        }
        // The list that gets the files is the one to look at.
        if paths.iter().all(is_video) {
            self.video.category = Category::Videos;
        } else if !paths.iter().any(is_video) {
            self.video.category = Category::Images;
        }
        self.collections.show(Shelf::Media, None);
        self.list_media();
        let files = &mut self.media_files;
        if !files.busy() {
            files.total = 0;
            files.stored = 0;
            files.failed = 0;
            files.cancelled = false;
            files.notes.clear();
        }
        files.total += paths.len();
        let room = MAX_WAITING - files.waiting.len();
        let paths = paths.into_iter().map(|path| (path, add));
        files.waiting.extend(paths.take(room));
        self.next_import();
    }

    /// Hands the next file to its worker. One that is busy is asked again at
    /// the next poll. True when something visible changed.
    pub(crate) fn next_import(&mut self) -> bool {
        let mut changed = false;
        while self.media_files.importing.is_none()
            && let Some((path, adds)) = self.media_files.waiting.front().cloned()
        {
            let name = file_name(&path);
            let video = videos::extension(&name).is_some();
            let submitted = if video {
                match (&self.video.worker, self.media_tools()) {
                    (Some(worker), Some(tools)) => {
                        match worker.submit(videos::Job::Import(path, tools)) {
                            Err(videos::Error::Busy) => return changed,
                            submitted => submitted.map_err(|e| e.message()),
                        }
                    }
                    _ => Err(videos::Error::Unavailable.message()),
                }
            } else {
                match &self.image_worker {
                    Some(worker) => {
                        match worker.submit(images::Job::Import(path, self.import_extent())) {
                            Err(images::Error::Busy) => return changed,
                            submitted => submitted.map_err(|e| e.message()),
                        }
                    }
                    None => Err(t!(Msg::NoProfileImages).into()),
                }
            };
            changed = true;
            let files = &mut self.media_files;
            files.waiting.pop_front();
            files.adds = adds;
            let at = files.total - files.waiting.len();
            self.media_message = Some(if files.total == 1 {
                t!(Msg::ImportingName, name = name)
            } else {
                t!(Msg::ImportingOf, at = at, total = files.total, name = name)
            });
            files.importing = Some(if video {
                MediaFile::Video(name)
            } else {
                MediaFile::Image(name)
            });
            if let Err(error) = submitted {
                let failed = if video {
                    t!(Msg::VideoImportFailed, error = error)
                } else {
                    t!(Msg::ImportFailed, error = error)
                };
                self.import_ended(Err((error, failed)), Vec::new());
            }
        }
        changed
    }

    /// The file being copied in is stored, with the message for it alone, or
    /// was refused: the reason, and the message for it alone.
    pub(crate) fn import_ended(
        &mut self,
        result: Result<String, (String, String)>,
        notes: Vec<String>,
    ) {
        let files = &mut self.media_files;
        let Some(file) = files.importing.take() else {
            return;
        };
        files.stored += usize::from(result.is_ok());
        let adds = std::mem::take(&mut files.adds);
        if let (true, Err((_, message))) = (adds, &result) {
            self.schedule_message = Some(message.clone());
        }
        // Its own name in the profile, which another file may have had.
        let stored = match file {
            MediaFile::Image(_) => self.selected_image.clone().map(MediaFile::Image),
            MediaFile::Video(_) => self.video.selected.clone().map(MediaFile::Video),
        };
        if let Some(stored) = stored.filter(|_| adds && result.is_ok()) {
            self.want_media(stored, MediaUse::Add(usize::MAX));
        }
        let files = &mut self.media_files;
        if files.total == 1 {
            files.notes = notes;
            self.media_message = Some(match result {
                Ok(message) | Err((_, message)) => message,
            });
        } else {
            if let Err((reason, _)) = result
                && !files.cancelled
            {
                files.failed += 1;
                if files.failed <= SHOWN_FAILURES {
                    files.notes.push(format!("{}: {reason}", file.name()));
                }
            }
            if files.waiting.is_empty() {
                self.report_import();
            }
        }
        if self.media_files.waiting.is_empty() && self.media_files.stored > 0 {
            self.submit_image_job(images::Job::Scan);
            self.video.rescan();
        }
    }

    fn report_import(&mut self) {
        let files = &mut self.media_files;
        let hidden = files.failed.saturating_sub(SHOWN_FAILURES);
        if hidden > 0 {
            files.notes.push(t!(Msg::ImportMoreFailed, count = hidden));
        }
        let (stored, total) = (files.stored, files.total);
        self.media_message = Some(if files.cancelled {
            t!(Msg::MediaImportStopped, stored = stored, total = total)
        } else {
            t!(Msg::ImportedCount, stored = stored, total = total)
        });
    }

    /// Ends the import. The file in flight leaves nothing behind; those
    /// already stored stay.
    pub(crate) fn cancel_import(&mut self) {
        if !self.media_files.busy() {
            return;
        }
        self.media_files.waiting.clear();
        self.media_files.cancelled = true;
        if self.media_files.importing.is_none() {
            self.report_import();
            return;
        }
        if let Some(worker) = &self.image_worker {
            worker.cancel_imports();
        }
        if let Some(worker) = &self.video.worker {
            worker.cancel_imports();
        }
        self.media_message = Some(t!(Msg::ImportCancelling).into());
    }

    /// The two lists share their message; it is about the one that was open.
    pub(crate) fn show_media_category(&mut self, category: Category) {
        let collection = self.collections.selected(Shelf::Media).is_some();
        if self.video.category != category || collection {
            self.media_grid.scroll_to_top();
            if !self.media_files.busy() {
                self.media_message = None;
                self.media_files.notes.clear();
            }
        }
        self.collections.show(Shelf::Media, None);
        self.video.category = category;
        self.list_media();
    }

    /// Why this file must stay: the audience sees it, or may at any moment.
    fn media_kept(&self, file: &MediaFile) -> Option<String> {
        let shows = |item: &Item| {
            let mut slides = item.slides.iter();
            slides.any(|slide| match background::plan(slide.background.as_ref()) {
                Plan::Image(image, _) => *file == MediaFile::Image(image.name.clone()),
                Plan::Video(video, ..) => *file == MediaFile::Video(video.name.clone()),
                _ => false,
            })
        };
        let logo = self.logo.as_ref().map(|logo| &logo.name);
        if self.live.iter().chain(&self.on_air).any(shows) {
            Some(t!(Msg::MediaIsLive, name = self.media_title(file)))
        } else if matches!(file, MediaFile::Image(name) if logo == Some(name)) {
            Some(t!(Msg::MediaIsLogo, name = self.media_title(file)))
        } else {
            None
        }
    }

    /// Asks before the selected file is deleted.
    pub(crate) fn delete_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.selected_media() else {
            return;
        };
        if let Some(reason) = self.media_kept(&file) {
            self.media_message = Some(reason);
            cx.notify();
            return;
        }
        self.media_files.deleting = Some(Deleting {
            file,
            users: self.worker.is_none().then_some(Err(storage::Error::Closed)),
            asked: self.worker.is_none(),
        });
        self.open_dialog(Dialog::DeleteMedia, window, cx);
    }

    pub(crate) fn delete_media_heading(&self) -> String {
        let deleting = self.media_files.deleting.as_ref();
        let title = deleting.map_or("", |d| self.media_title(&d.file));
        t!(Msg::DialogDeleteTitled, title = title)
    }

    /// What the deletion does, one sentence per line.
    pub(crate) fn delete_media_notes(&self) -> Vec<String> {
        let mut notes = vec![t!(Msg::MediaDeleteNote).to_owned()];
        let deleting = self.media_files.deleting.as_ref();
        match deleting.and_then(|d| d.users.as_ref()) {
            None => {}
            Some(Err(_)) => notes.push(t!(Msg::MediaUsersUnknown).into()),
            Some(Ok(users)) => {
                let quoted = |title: &String| format!("“{}”", shown_title(title));
                let shown = users.titles.iter().take(SHOWN_USERS).map(quoted);
                let names = shown.collect::<Vec<_>>().join(", ");
                match users.titles.len() {
                    0 => {}
                    count if count > SHOWN_USERS => {
                        let more = count - SHOWN_USERS;
                        let names = t!(Msg::BundleMore, names = names, count = more);
                        notes.push(t!(Msg::MediaUsedBy, names = names));
                    }
                    _ => notes.push(t!(Msg::MediaUsedBy, names = names)),
                }
                // The library knows the songs of the Schedule, not its looks.
                let file = deleting.map(|d| &d.file);
                let mut looks = self
                    .schedule
                    .entries()
                    .iter()
                    .filter_map(|e| e.theme.as_ref());
                let in_look = looks.any(|look| {
                    let mut behind = look.themes().filter_map(|theme| theme.background.as_ref());
                    behind.any(|it| file.is_some_and(|file| file.is_shown_by(it)))
                });
                if users.scheduled || in_look {
                    notes.push(t!(Msg::MediaScheduled).into());
                }
            }
        }
        notes
    }

    /// Yes in the dialog.
    pub(crate) fn confirm_media_deletion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let deleting = self.media_files.deleting.take();
        self.close_dialog(window, cx);
        let Some(Deleting { file, .. }) = deleting else {
            return;
        };
        // It may have gone live behind the dialog.
        if let Some(reason) = self.media_kept(&file) {
            self.media_message = Some(reason);
            return;
        }
        let submitted = match &file {
            MediaFile::Image(name) => match &self.image_worker {
                Some(worker) => worker
                    .submit(images::Job::Delete(name.clone()))
                    .map_err(|e| e.message()),
                None => Err(images::Error::Disconnected.message()),
            },
            MediaFile::Video(name) => match &self.video.worker {
                Some(worker) => worker
                    .submit(videos::Job::Delete(name.clone()))
                    .map_err(|e| e.message()),
                None => Err(videos::Error::Disconnected.message()),
            },
        };
        match submitted {
            Err(error) => self.media_deleted(&file, Err(error)),
            // The last row goes away with the focus the dialog gave back.
            Ok(()) => {
                let rows = self.media_shown();
                if rows.last() == Some(&file) {
                    match rows.len().checked_sub(2) {
                        Some(before) => self.media_grid.tiles[before].clone().focus(window, cx),
                        None => self.focus.clone().focus(window, cx),
                    }
                }
            }
        }
    }

    pub(crate) fn media_deleted(&mut self, file: &MediaFile, result: Result<(), String>) {
        let name = self.media_title(file).to_owned();
        if let Err(error) = result {
            self.media_message = Some(t!(Msg::MediaNotDeleted, name = name, error = error));
            return;
        }
        self.media_files.notes.clear();
        self.media_message = Some(t!(Msg::MediaDeleted, name = name));
        self.media_details.forget(file);
        self.preview_neighbour(file);
        match file {
            MediaFile::Image(_) => self.submit_image_job(images::Job::Scan),
            MediaFile::Video(_) => self.video.rescan(),
        }
    }

    /// The next tile takes the place of one that leaves, also in Preview.
    pub(crate) fn preview_neighbour(&mut self, leaving: &MediaFile) {
        if self.selected_media().as_ref() != Some(leaving) {
            return;
        }
        let tiles = self.media_shown();
        let at = tiles.iter().position(|tile| tile == leaving);
        let next = at.and_then(|at| {
            let before = || tiles.get(at.checked_sub(1)?);
            tiles.get(at + 1).or_else(before)
        });
        match (next.cloned(), leaving) {
            (Some(next), _) => {
                self.video.category = match next {
                    MediaFile::Image(_) => Category::Images,
                    MediaFile::Video(_) => Category::Videos,
                };
                self.select_media(next, MediaUse::Preview);
            }
            (None, MediaFile::Image(_)) => self.selected_image = None,
            (None, MediaFile::Video(_)) => self.video.selected = None,
        }
    }

    pub(crate) fn select_media(&mut self, file: MediaFile, to: MediaUse) {
        match &file {
            MediaFile::Image(name) => self.selected_image = Some(name.clone()),
            MediaFile::Video(name) => self.video.selected = Some(name.clone()),
        }
        self.want_media(file, to);
    }

    /// A choice from a row's right-click menu.
    pub(crate) fn choose_media_item(
        &mut self,
        control: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dismiss_popup_menus(true, window, cx);
        match control {
            Control::MediaMenuImport => self.prompt_media_import(false, cx),
            Control::MediaMenuProperties => self.edit_media(window, cx),
            Control::MediaMenuSongTheme => self.media_to_theme(Kind::Song),
            Control::MediaMenuScriptureTheme => self.media_to_theme(Kind::Scripture),
            Control::MediaMenuPresentationTheme => self.media_to_theme(Kind::Presentation),
            Control::ImageMenuLogo => self.use_as_logo(),
            Control::MediaMenuDelete => self.ask_delete_media(window, cx),
            Control::MediaMenuLocation => {
                if let (Some(profile), Some(file)) = (&self.profile, self.selected_media()) {
                    cx.reveal_path(&match file {
                        MediaFile::Image(name) => images::images_dir(profile).join(name),
                        MediaFile::Video(name) => videos::path(profile, &name),
                    });
                }
            }
            _ => match self.video.category {
                Category::Images => self.submit_image_job(images::Job::Scan),
                Category::Videos => self.video.rescan(),
            },
        }
    }

    fn media_to_theme(&mut self, kind: Kind) {
        if let Some(file) = self.selected_media() {
            self.want_media(file, MediaUse::Theme(kind));
        }
    }

    pub(crate) fn media_menu_popup(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let position = self.media_menu_shown()?;
        let items = self.popup_items().into_iter().map(|control| {
            let (id, label) = match control {
                Control::MediaMenuImport if self.video.category == Category::Videos => {
                    ("media-menu-import", Msg::ImportVideo)
                }
                Control::MediaMenuImport => ("media-menu-import", Msg::ImportImage),
                Control::MediaMenuProperties if self.video.category == Category::Videos => {
                    ("media-menu-properties", Msg::MenuVideoProperties)
                }
                Control::MediaMenuProperties => ("media-menu-properties", Msg::MenuImageProperties),
                Control::MediaMenuSongTheme => ("media-menu-song-theme", Msg::CopyToSongTheme),
                Control::MediaMenuScriptureTheme => {
                    ("media-menu-scripture-theme", Msg::CopyToScriptureTheme)
                }
                Control::MediaMenuPresentationTheme => (
                    "media-menu-presentation-theme",
                    Msg::CopyToPresentationTheme,
                ),
                Control::ImageMenuLogo => ("image-menu-logo", Msg::UseAsLogo),
                Control::MediaMenuDelete => ("media-menu-delete", Msg::MenuDelete),
                Control::MediaMenuLocation => ("media-menu-location", Msg::MediaOpenLocation),
                _ => ("media-menu-refresh", Msg::MediaRefresh),
            };
            self.menu_button(control, id, t!(label), cx)
        });
        let surface = menu_surface()
            .id("media-menu")
            .debug_selector(|| "media-menu".into())
            .role(Role::Menu)
            .aria_label(t!(Msg::A11yMediaMenu))
            .accessibility_id("media-menu")
            .min_w(px(180.))
            .children(items)
            .key_context("SelaPopupMenu")
            .on_action(cx.listener(|this, _: &MenuNext, window, cx| {
                this.move_popup_focus(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MenuPrevious, window, cx| {
                this.move_popup_focus(false, window, cx);
            }))
            // Tab stays inside the open menu.
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                this.move_popup_focus(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
                this.move_popup_focus(false, window, cx);
            }))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.dismiss_popup_menus(false, window, cx);
            }));
        let popup = anchored()
            .position(position)
            .snap_to_window_with_margin(px(8.));
        Some(
            deferred(popup.child(surface))
                .with_priority(1)
                .into_any_element(),
        )
    }

    /// Files dropped from a file manager go into the profile. The frame says
    /// that they will.
    pub(crate) fn media_drop_zone(
        &self,
        list: gpui::AnyElement,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .id("media-drop")
            .size_full()
            .relative()
            .group("media-drop")
            .child(list)
            .when(self.profile.is_some(), |d| {
                d.on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| {
                    this.import_media(dropped.paths().to_vec());
                    cx.notify();
                }))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_2()
                        .border_color(gpui::transparent_black())
                        .group_drag_over::<ExternalPaths>("media-drop", |s| {
                            s.border_color(rgb(ACCENT))
                        }),
                )
            })
            .into_any_element()
    }

    /// Under both lists: a new collection under the tree, `tree` wide, then
    /// import, the Schedule, the logo, and what happened.
    pub(crate) fn media_footer(&self, tree: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let images = self.video.category == Category::Images;
        let importing = self.media_files.busy();
        let import = if images {
            self.button(
                Control::ImportImage,
                "import-image",
                t!(Msg::ImportImage),
                cx,
            )
        } else {
            self.button(
                Control::ImportVideo,
                "import-video",
                t!(Msg::ImportVideo),
                cx,
            )
        };
        let notes = &self.media_files.notes;
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .when(!notes.is_empty(), |d| {
                d.child(
                    div()
                        .id("import-notes")
                        .debug_selector(|| "import-notes".into())
                        .role(Role::Status)
                        .aria_label(notes.join(". "))
                        .accessibility_id("import-notes")
                        .flex()
                        .flex_col()
                        .px_3()
                        .py_1()
                        .border_t_1()
                        .border_color(rgb(BORDER))
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(MUTED))
                        .children(
                            notes
                                .iter()
                                .map(|note| div().truncate().child(note.clone())),
                        ),
                )
            })
            .child(
                div()
                    .h(px(STATUS_BAR_H))
                    .flex()
                    .items_center()
                    .gap_1()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .child(self.collection_foot(tree, cx))
                    .child(import.when(importing, |d| mark_disabled(d).text_color(rgb(DISABLED))))
                    .when(importing, |d| {
                        d.child(self.button(
                            Control::CancelImport,
                            "cancel-import",
                            t!(Msg::ImportCancel),
                            cx,
                        ))
                    })
                    .child(self.media_add_button(cx))
                    .when(images, |d| {
                        d.child(
                            self.button(Control::UseAsLogo, "use-as-logo", t!(Msg::UseAsLogo), cx)
                                .when(self.selected_image.is_none(), |d| {
                                    mark_disabled(d).text_color(rgb(DISABLED))
                                }),
                        )
                    })
                    .children(self.media_message.clone().map(|message| {
                        div()
                            .id("media-message")
                            .debug_selector(|| "media-message".into())
                            .role(Role::Status)
                            .aria_label(message.clone())
                            .accessibility_id("media-message")
                            .px_2()
                            .min_w_0()
                            .truncate()
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(MUTED))
                            .child(message)
                    }))
                    .children(self.logo_error.clone().filter(|_| images).map(|error| {
                        div()
                            .px_2()
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(ERROR))
                            .truncate()
                            .child(error)
                    })),
            )
            .into_any_element()
    }
}
