use super::controls::{Look, dialog_surface, dialog_title};
use super::*;

actions!(operator, [DismissDialog, ScrollDialogUp, ScrollDialogDown]);

/// Upper bound on tab-stop hops while wrapping focus inside a dialog; far
/// above the number of tab stops the operator renders at once.
const TRAP_HOPS: usize = 4096;

/// What follows once unsaved schedule changes are discarded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Then {
    Open,
    /// Open Recent entry. Holds the path, not a list index: saving first
    /// reorders the recent list.
    Recent(PathBuf),
    /// New Schedule and Close Schedule.
    New,
    /// Another profile, by its folder (M1-12b).
    Switch(PathBuf),
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Dialog {
    /// Profiles › Utilities › Reset Songs to Default Theme.
    ResetSongs,
    /// Save / Don't Save / Cancel before a command that would drop edits.
    Unsaved(Then),
    /// A schedule file could not be saved or opened (ile_error).
    FileError,
    /// This item, or the whole selection when it is part of it.
    Remove(EntryId),
    /// Title and note of an item; drawn by `remarks_overlay` (M1-09a).
    ItemRemarks(EntryId),
    /// The words of an item's Bible verses; drawn by `verses_overlay` (M1-09d).
    EditVerses,
    /// Short name of a translation; drawn by `bible_name_overlay` (M4-04b).
    BibleName,
    /// Delete a library song (Songs menu → Delete).
    DeleteSong(Version),
    /// Songs leave a collection (`collections.taking`); they stay in the
    /// library unless its box is checked.
    TakeSongs,
    /// A folder or collection leaves the tree; its songs stay.
    DeleteCollection(sela::storage::Id),
    /// Delete an image or a video of the profile (`media_files`).
    DeleteMedia,
    /// Name and rules of a collection; drawn by `collection_overlay`.
    EditCollection,
    /// Title and settings of a media file; drawn by `media_overlay`.
    MediaProperties,
    /// Slides and times of an item made of media; drawn by
    /// `playlist_overlay`.
    Playlist,
    /// Check Schedule for changes…; drawn by `schedule_check_overlay`.
    ScheduleCheck,
    /// Options (Edit › Options in EW8-OBS-053); drawn by `options_overlay`.
    Options,
    /// Missing, changed or corrupt files found by the schedule preflight.
    Preflight,
    /// Go Live on an item whose images cannot be shown as chosen.
    GoLiveMissing,
    /// Songs menu → Update items in Schedule: the reviewable diff.
    UpdateItems,
    /// File › Import › Songs: the staged preview; drawn by `import_overlay`.
    ImportSongs,
    /// The previous run ended uncleanly: restore its autosave (M1-12).
    Recovery,
    /// Profiles › Profiles Manager…; drawn by `profiles_overlay` (M1-12b).
    Profiles,
    /// Live › Stage Message…; drawn by `stage_message_overlay`.
    StageMessage,
    /// Alerts › Add simple message alert…; drawn by `alert_message_overlay`.
    AlertMessage,
    /// Alerts › Create/Edit alert template…; drawn by
    /// `alert_templates_overlay`.
    AlertTemplates,
    /// A standalone schedule or profile backup job: progress with Cancel,
    /// then its result (M1-13).
    Bundle,
    /// Help › Troubleshooting Logs: the support report preview (M5-05).
    Diagnostics,
    /// Import of a PowerPoint file: progress, review, result (M4-06).
    Presentation,
    /// Help › About Sela: the version and the legal notices the AGPL asks an
    /// interactive program to show (M5-07).
    About,
}

fn about_body() -> gpui::AnyElement {
    let lines = [
        t!(Msg::AboutVersion, version = env!("CARGO_PKG_VERSION")),
        t!(Msg::AboutLicense).to_owned(),
        t!(Msg::AboutWarranty).to_owned(),
        t!(Msg::AboutFiles).to_owned(),
    ];
    div()
        .id("about-text")
        .debug_selector(|| "about-text".into())
        .role(Role::Label)
        .aria_label(lines.join(" "))
        .accessibility_id("about-text")
        .flex()
        .flex_col()
        .gap_2()
        .text_size(px(TEXT_SMALL))
        .text_color(rgb(MUTED))
        .children(lines.into_iter().map(|line| div().child(line)))
        .into_any_element()
}

impl Operator {
    pub(crate) fn open_dialog(
        &mut self,
        dialog: Dialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_none() {
            self.dialog_return = self.focus_to_return(window, cx);
        }
        // Replacing the import preview cancels the import as its Cancel
        // button does, so `song_import` never outlives its dialog.
        if self.dialog == Some(Dialog::ImportSongs) && dialog != Dialog::ImportSongs {
            self.cancel_song_import();
        }
        if self.dialog == Some(Dialog::Presentation) && dialog != Dialog::Presentation {
            self.cancel_presentation();
        }
        if self.dialog == Some(Dialog::GoLiveMissing) && dialog != Dialog::GoLiveMissing {
            self.hold_go_live_back();
        }
        self.dialog = Some(dialog);
        self.dialog_message = None;
        self.item_menu = None;
        self.song_menu = None;
        self.bar_menu = None;
        self.new_menu = false;
        // The non-destructive choice, so Enter never discards by accident.
        self.controls[Control::DialogCancel].focus(window, cx);
    }

    pub(crate) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog == Some(Dialog::Bundle) {
            self.bundles.view = None;
        }
        if self.dialog == Some(Dialog::Diagnostics) {
            self.diagnostics = Default::default();
        }
        self.dialog = None;
        self.dialog_message = None;
        self.settings.draft = None;
        self.settings.language_draft = None;
        self.settings.song.draft = None;
        self.settings.services.close();
        self.settings.labels.close();
        self.settings.output.close();
        self.stage.draft = None;
        self.stage.message_input = None;
        self.profiles.manager = None;
        self.collections.editor = None;
        self.media_files.forget_deletion();
        self.media_details.close();
        self.close_playlist();
        self.schedule_check.close();
        self.close_remarks();
        self.item_edits.verses = None;
        self.scripture.naming.close();
        self.close_template_editor(cx);
        self.collections.taking = None;
        match self.dialog_return.take() {
            Some(handle) => handle.focus(window, cx),
            None => self.focus.focus(window, cx),
        }
    }

    /// Tab/Shift+Tab inside a modal dialog: the next tab stop, skipping every
    /// stop outside the dialog so focus wraps within it.
    pub(crate) fn trap_focus(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for _ in 0..TRAP_HOPS {
            if forward {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }
            if self.dialog_scope.contains_focused(window, cx) {
                return;
            }
        }
        self.controls[Control::DialogCancel].focus(window, cx);
    }

    /// Esc closes a dialog as its Cancel button (EW8-OBS-065 saw Esc ignored
    /// on the Delete confirmation; Sela treats it as No).
    pub(crate) fn dismiss_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            self.activate(Control::DialogCancel, window, cx);
        }
    }

    /// A full-window backdrop that keeps the pointer from the window behind
    /// and centres `dialog` over it. Keyboard focus stays inside through
    /// `trap_focus`, and Esc cancels.
    pub(crate) fn modal(
        &self,
        id: &'static str,
        dialog: gpui::AnyElement,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .debug_selector(move || id.into())
            .occlude()
            .absolute()
            .size_full()
            .p(px(SPACE_L))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(SCRIM))
            .track_focus(&self.dialog_scope)
            .key_context("SelaDialog")
            .on_action(cx.listener(|this, _: &DismissDialog, window, cx| {
                this.dismiss_dialog(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ScrollDialogUp, _, cx| {
                this.scroll_report(false, cx);
            }))
            .on_action(cx.listener(|this, _: &ScrollDialogDown, _, cx| {
                this.scroll_report(true, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                this.trap_focus(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
                this.trap_focus(false, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, window, _| window.prevent_default()),
            )
            .child(dialog)
            .into_any_element()
    }

    /// Runs `then` now, or asks first when the schedule has unsaved changes.
    pub(crate) fn guard(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        // A running save would otherwise land on whichever document replaced
        // the one it was saving.
        if self.schedule_busy() {
            self.report_busy();
        } else if self.item_words_wait(cx) {
            // Stored first, they are part of what is saved next.
        } else if self.schedule.is_dirty() {
            self.open_dialog(Dialog::Unsaved(then), window, cx);
        } else {
            self.proceed(then, window, cx);
        }
    }

    pub(crate) fn clear_schedule(&mut self, cx: &mut App) {
        crate::song_library::close_item_editors(None, cx);
        self.schedule.clear();
        self.forget_schedule_files();
        self.playlists.forget();
        self.clear_entry_selection();
        self.schedule_message = None;
    }

    pub(crate) fn proceed(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        // Also typed while the question about unsaved changes was open.
        if self.item_words_wait(cx) {
            if then == Then::Quit {
                self.cancel_close_request();
            }
            return;
        }
        match then {
            Then::Open => self.prompt_open(cx),
            Then::Recent(path) => self.open_recent(path),
            Then::New => self.clear_schedule(cx),
            Then::Switch(folder) => self.begin_switch(folder, window, cx),
            // A Save-then-Quit resumes after the write; an import preview
            // opened meanwhile still holds the close back (PP-IMPF-09).
            Then::Quit if self.song_import.holds_dialog() => {
                self.may_close(window, cx);
            }
            Then::Quit => {
                if self.allow_close(window, cx) {
                    self.remove_for_close(window, cx);
                }
            }
        }
    }

    pub(crate) fn dialog_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let dialog = self.dialog.clone()?;
        let heading = match dialog {
            Dialog::Unsaved(_) => t!(Msg::DialogUnsaved).to_string(),
            Dialog::FileError => t!(Msg::ScheduleFileHeading).into(),
            Dialog::Remove(id) => match self.schedule.get(id) {
                Some(_) if self.group_of(id).len() > 1 => {
                    t!(Msg::DialogRemoveSeveral, count = self.group_of(id).len())
                }
                Some(entry) => t!(Msg::DialogRemoveTitled, title = shown_title(entry.name())),
                None => t!(Msg::DialogRemoveGeneric).into(),
            },
            Dialog::Options
            | Dialog::ImportSongs
            | Dialog::StageMessage
            | Dialog::AlertMessage
            | Dialog::AlertTemplates
            | Dialog::Profiles
            | Dialog::EditCollection
            | Dialog::Playlist
            | Dialog::ScheduleCheck
            | Dialog::ItemRemarks(_)
            | Dialog::EditVerses
            | Dialog::BibleName
            | Dialog::MediaProperties => {
                return None;
            }
            Dialog::TakeSongs => self.taking_heading(),
            Dialog::DeleteCollection(id) => self.delete_collection_heading(id),
            Dialog::DeleteMedia => self.delete_media_heading(),
            Dialog::ResetSongs => t!(Msg::ResetSongsAsk).into(),
            Dialog::Preflight => t!(Msg::PreflightHeading).into(),
            Dialog::Bundle => self
                .bundles
                .view
                .as_ref()
                .map(|view| view.heading.clone())
                .unwrap_or_default(),
            Dialog::About => t!(Msg::AboutHeading).into(),
            Dialog::Diagnostics => t!(Msg::DiagnosticsHeading).into(),
            Dialog::Presentation => t!(Msg::PresentationHeading).into(),
            Dialog::GoLiveMissing => t!(Msg::GoLiveMissingHeading).into(),
            Dialog::UpdateItems => t!(Msg::MenuUpdateSchedule).into(),
            Dialog::Recovery if self.recovery_restorable() => t!(Msg::RecoveryHeading).into(),
            Dialog::Recovery => t!(Msg::RecoveryLostHeading).into(),
            Dialog::DeleteSong(version) => match self.library_title(version) {
                Some(title) => t!(Msg::DialogDeleteTitled, title = shown_title(&title)),
                None => t!(Msg::DialogDeleteGeneric).into(),
            },
        };
        let confirm = match dialog {
            Dialog::Unsaved(_) => Some(t!(Msg::ConfirmDontSave)),
            Dialog::Remove(_) => Some(t!(Msg::ConfirmRemove)),
            Dialog::DeleteSong(_)
            | Dialog::TakeSongs
            | Dialog::DeleteCollection(_)
            | Dialog::DeleteMedia
            | Dialog::ResetSongs => Some(t!(Msg::ConfirmYes)),
            Dialog::EditCollection
            | Dialog::MediaProperties
            | Dialog::Playlist
            | Dialog::ScheduleCheck
            | Dialog::ItemRemarks(_)
            | Dialog::EditVerses
            | Dialog::BibleName
            | Dialog::Options
            | Dialog::StageMessage
            | Dialog::AlertMessage
            | Dialog::AlertTemplates
            | Dialog::Profiles
            | Dialog::Preflight
            | Dialog::FileError
            | Dialog::Bundle
            | Dialog::About
            | Dialog::ImportSongs => None,
            Dialog::Diagnostics => self.diagnostics_ready().then(|| t!(Msg::DiagnosticsSave)),
            Dialog::Presentation => self
                .presentation_reviewing()
                .then(|| t!(Msg::PresentationConfirm)),
            Dialog::GoLiveMissing => Some(t!(Msg::GoLiveAnyway)),
            Dialog::UpdateItems => Some(t!(Msg::UpdateItemsConfirm)),
            Dialog::Recovery => self.recovery_restorable().then(|| t!(Msg::RecoveryRestore)),
        };
        let body = match dialog {
            Dialog::FileError => self.file_error.clone().map(|message| {
                div()
                    .id("schedule-file-error")
                    .debug_selector(|| "schedule-file-error".into())
                    .role(Role::Label)
                    .aria_label(message.clone())
                    .accessibility_id("schedule-file-error")
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(ERROR))
                    .child(message)
                    .into_any_element()
            }),
            Dialog::Preflight => Some(self.preflight_body(cx)),
            Dialog::Bundle => Some(self.bundle_body()),
            Dialog::Diagnostics => Some(self.diagnostics_body(cx)),
            Dialog::About => Some(about_body()),
            Dialog::Presentation => Some(self.presentation_body()),
            Dialog::GoLiveMissing => Some(self.go_live_missing_body()),
            Dialog::UpdateItems => Some(self.update_items_body()),
            Dialog::Recovery => Some(self.recovery_body()),
            Dialog::TakeSongs => self.taking_body(cx),
            Dialog::DeleteMedia => Some(
                div()
                    .debug_selector(|| "delete-media-notes".into())
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .children(self.delete_media_notes())
                    .into_any_element(),
            ),
            Dialog::DeleteSong(_) | Dialog::DeleteCollection(_) | Dialog::ResetSongs => Some(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(match dialog {
                        Dialog::DeleteSong(_) => t!(Msg::DialogDeleteNote),
                        Dialog::ResetSongs => t!(Msg::ResetSongsNote),
                        _ => self.collection_delete_note(),
                    })
                    .into_any_element(),
            ),
            _ => None,
        };
        // Screen readers announce what is asked, not only the focused button
        // (SC2-A11Y-01).
        let description = match dialog {
            Dialog::DeleteSong(_) => Some(t!(Msg::DialogDeleteNote).to_string()),
            Dialog::DeleteCollection(_) => Some(self.collection_delete_note().to_string()),
            Dialog::DeleteMedia => Some(self.delete_media_notes().join(" ")),
            Dialog::ResetSongs => Some(t!(Msg::ResetSongsNote).to_string()),
            Dialog::FileError => self.file_error.clone(),
            _ => None,
        };
        let panel = dialog_surface()
            .id("schedule-dialog")
            .debug_selector(|| "schedule-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading.clone())
            .when_some(description, |d, text| d.aria_description(text))
            .accessibility_id("schedule-dialog")
            .w(px(
                if matches!(
                    dialog,
                    Dialog::Preflight
                        | Dialog::UpdateItems
                        | Dialog::Recovery
                        | Dialog::Bundle
                        | Dialog::Diagnostics
                        | Dialog::Presentation
                ) {
                    PREFLIGHT_DIALOG_W
                } else {
                    380.
                },
            ))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            .child(dialog_title(heading))
            .children(body)
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(ERROR))
                    .child(message)
            }))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .mt_1()
                    .justify_end()
                    .gap_2()
                    .when(matches!(dialog, Dialog::Unsaved(_)), |d| {
                        d.child(self.dialog_button(
                            Control::DialogSave,
                            "dialog-save",
                            t!(Msg::ConfirmSave),
                            Look::Primary,
                            cx,
                        ))
                    })
                    .children(confirm.map(|label| {
                        // Filled only when it loses nothing and holds no risk.
                        let removes = matches!(
                            dialog,
                            Dialog::Remove(_)
                                | Dialog::DeleteSong(_)
                                | Dialog::TakeSongs
                                | Dialog::DeleteCollection(_)
                                | Dialog::DeleteMedia
                                | Dialog::ResetSongs
                        );
                        let risky =
                            removes || matches!(dialog, Dialog::Unsaved(_) | Dialog::GoLiveMissing);
                        self.dialog_button(
                            Control::DialogConfirm,
                            "dialog-confirm",
                            label,
                            if risky {
                                Look::Secondary
                            } else {
                                Look::Primary
                            },
                            cx,
                        )
                        .when(removes, |d| d.text_color(rgb(ERROR)))
                        .when(
                            dialog == Dialog::DeleteMedia && !self.media_files.can_delete(),
                            |d| mark_disabled(d).text_color(rgb(DISABLED)),
                        )
                    }))
                    .child(self.dialog_button(
                        Control::DialogCancel,
                        "dialog-cancel",
                        if matches!(
                            dialog,
                            Dialog::DeleteSong(_)
                                | Dialog::TakeSongs
                                | Dialog::DeleteCollection(_)
                                | Dialog::DeleteMedia
                                | Dialog::ResetSongs
                        ) {
                            t!(Msg::ButtonNo)
                        } else if matches!(dialog, Dialog::Remove(_)) {
                            t!(Msg::ButtonKeep)
                        } else if matches!(
                            dialog,
                            Dialog::Preflight | Dialog::Diagnostics | Dialog::About
                        ) {
                            t!(Msg::PreflightClose)
                        } else if dialog == Dialog::Bundle {
                            if self.bundles.view.as_ref().is_some_and(|v| v.working) {
                                t!(Msg::ButtonCancel)
                            } else {
                                t!(Msg::ButtonOk)
                            }
                        } else if dialog == Dialog::FileError
                            || (dialog == Dialog::Recovery && !self.recovery_restorable())
                            || (dialog == Dialog::Presentation && self.presentation_finished())
                        {
                            t!(Msg::ButtonOk)
                        } else if dialog == Dialog::Recovery {
                            t!(Msg::RecoveryDiscard)
                        } else {
                            t!(Msg::ButtonCancel)
                        },
                        Look::Secondary,
                        cx,
                    )),
            )
            .into_any_element();
        Some(self.modal("dialog-backdrop", panel, cx))
    }
}
