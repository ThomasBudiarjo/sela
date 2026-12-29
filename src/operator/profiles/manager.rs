//! Profiles › Profiles Manager… (M1-12b, EW8-OBS-077): the list of profiles
//! with New, Switch To, Edit… and −, laid out as EasyWorship's.
//!
//! Every change runs in the background on the list as it is on disk then, and
//! the rows shown are the ones read back after it. A refused change names its
//! reason in the dialog and changes nothing.
use super::*;
use crate::{
    operator::controls::{Look, dialog_surface, dialog_title, mark_disabled},
    text_input,
};
use sela::profile::registry::{Error, MAX_NAME_CHARS, MAX_PROFILES};

/// Before the dialog's buttons; one per row.
const ROW_TAB_INDEX: isize = DIALOG_TAB_INDEX - 200;
const LIST_W: f32 = 220.;
const LIST_H: f32 = 220.;

pub(crate) struct Manager {
    /// Folder of the selected row.
    selected: PathBuf,
    page: Page,
}

enum Page {
    List,
    Name(NamePage),
    /// Asks before the selected profile leaves the list.
    Delete,
}

struct NamePage {
    /// The profile being renamed; `None` for a new one.
    folder: Option<PathBuf>,
    /// The name the field started with.
    before: String,
    input: Entity<TextInput>,
    /// "Start using this profile when finished", for a new one.
    start: bool,
    start_row: FocusHandle,
}

impl Operator {
    pub(crate) fn open_profiles_manager(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            return;
        }
        let first = self.profiles.list.first().map(|p| &p.folder);
        let Some(selected) = self.profile.as_ref().or(first).cloned() else {
            return;
        };
        self.open_dialog(Dialog::Profiles, window, cx);
        self.profiles.manager = Some(Manager {
            selected,
            page: Page::List,
        });
        self.focus_selected_profile(window, cx);
    }

    /// The selected row; the open profile's once the selected one is gone.
    pub(crate) fn selected_profile(&self) -> Option<usize> {
        let at = |folder: &Path| self.profiles.list.iter().position(|p| p.folder == folder);
        at(&self.profiles.manager.as_ref()?.selected)
            .or_else(|| at(self.profile.as_ref()?))
            .or((!self.profiles.list.is_empty()).then_some(0))
    }

    fn select_profile(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self.profile_at(index).map(|p| p.folder.clone()) else {
            return;
        };
        if let Some(manager) = &mut self.profiles.manager {
            manager.selected = folder;
        }
        self.dialog_message = None;
        self.focus_selected_profile(window, cx);
    }

    fn focus_selected_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.selected_profile() {
            self.profiles.scroll.scroll_to_item(index);
            self.profile_row_focus(index, cx).focus(window, cx);
        }
        cx.notify();
    }

    fn profile_row_focus(&mut self, index: usize, cx: &mut Context<Self>) -> FocusHandle {
        while self.profiles.rows.len() <= index {
            let tab = ROW_TAB_INDEX + self.profiles.rows.len() as isize;
            self.profiles
                .rows
                .push(cx.focus_handle().tab_index(tab).tab_stop(true));
        }
        self.profiles.rows[index].clone()
    }

    fn step_profile(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.selected_profile() {
            let next = if forward {
                (index + 1).min(self.profiles.list.len() - 1)
            } else {
                index.saturating_sub(1)
            };
            self.select_profile(next, window, cx);
        }
    }

    fn profile_control_enabled(&self, control: Control) -> bool {
        let Some(index) = self.selected_profile() else {
            return false;
        };
        // A profile opened by its path is shown, but is not on the list.
        let listed = index < self.profiles.listed;
        match control {
            Control::ProfileSwitch => !self.is_current_profile(index),
            Control::ProfileEdit => listed,
            Control::ProfileDelete => listed && self.profiles.listed > 1,
            _ => true,
        }
    }

    /// New, +, −, Switch To and Edit….
    pub(crate) fn manage_profiles(
        &mut self,
        control: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on_list = matches!(
            self.profiles.manager,
            Some(Manager {
                page: Page::List,
                ..
            })
        );
        if !on_list || self.profiles.writing.is_some() || !self.profile_control_enabled(control) {
            return;
        }
        let Some(index) = self.selected_profile() else {
            return;
        };
        let folder = self.profiles.list[index].folder.clone();
        self.dialog_message = None;
        match control {
            Control::ProfileSwitch => {
                // Before the question about unsaved changes, whose Cancel
                // also leaves the manager closed (EW8-OBS-077).
                self.close_dialog(window, cx);
                self.choose_profile(index, window, cx);
            }
            Control::ProfileDelete => {
                let name = self.profile_label(index);
                let held = cx
                    .try_global::<HeldProfiles>()
                    .is_some_and(|held| held.holds(&folder));
                if self.is_current_profile(index) {
                    self.dialog_message = Some(t!(Msg::ProfileDeleteOpen, name = name));
                } else if held {
                    self.dialog_message = Some(t!(Msg::ProfileDeleteHeld, name = name));
                } else if let Some(manager) = &mut self.profiles.manager {
                    manager.selected = folder;
                    manager.page = Page::Delete;
                    self.controls[Control::DialogCancel].focus(window, cx);
                }
            }
            Control::ProfileEdit => {
                let name = self.profile_label(index);
                self.ask_profile_name(Some(folder), name, window, cx);
            }
            _ => self.ask_profile_name(None, t!(Msg::ProfileNewName).into(), window, cx),
        }
        cx.notify();
    }

    fn ask_profile_name(
        &mut self,
        folder: Option<PathBuf>,
        before: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            // Room to type past the limit, so it can be named.
            let bytes = 2 * MAX_NAME_CHARS * char::MAX.len_utf8();
            let mut input = TextInput::new(&before, false, bytes, DIALOG_TAB_INDEX, cx)
                .expect("a profile name is one short line");
            input.set_accessible("profile-name-input", t!(Msg::ProfileName));
            input.select_all(cx);
            input
        });
        input.read(cx).focus_handle(cx).focus(window, cx);
        if let Some(manager) = &mut self.profiles.manager {
            manager.page = Page::Name(NamePage {
                folder,
                before,
                input,
                start: true,
                start_row: cx
                    .focus_handle()
                    .tab_index(DIALOG_TAB_INDEX + 1)
                    .tab_stop(true),
            });
        }
    }

    /// OK on the name page, Yes on the delete question.
    pub(crate) fn confirm_profile_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(manager) = self
            .profiles
            .manager
            .as_ref()
            .filter(|_| self.profiles.writing.is_none())
        else {
            return;
        };
        // The folders this Sela holds, the open one first.
        let mut open: Vec<PathBuf> = self.profile.iter().cloned().collect();
        if let Some(held) = cx.try_global::<HeldProfiles>() {
            open.extend(
                held.folders()
                    .filter(|f| Some(*f) != self.profile.as_ref())
                    .cloned(),
            );
        }
        match &manager.page {
            Page::List => {}
            Page::Delete => {
                let folder = manager.selected.clone();
                let next = self.profile.clone().unwrap_or_default();
                self.change_profiles(
                    move |registry| registry.remove(&folder, &open).map(|()| next),
                    window,
                    cx,
                );
            }
            Page::Name(page) => {
                let name = page.input.read(cx).text().trim().to_owned();
                let folder = page.folder.clone();
                if folder.is_some() && name == page.before {
                    self.leave_profile_page(window, cx);
                    return;
                }
                // The list on disk keeps "Default" in English; a second
                // profile must not look like it in another language either.
                let taken = self.profiles.list.iter().any(|p| {
                    Some(&p.folder) != folder.as_ref()
                        && shown_name(p).to_lowercase() == name.to_lowercase()
                });
                if taken {
                    self.refuse_change(t!(Msg::ProfileNameTaken).into(), window, cx);
                    return;
                }
                self.change_profiles(
                    move |registry| match folder {
                        Some(folder) => registry.rename(&folder, &name, &open).map(|()| folder),
                        None => registry.create(&name).map(|made| made.folder),
                    },
                    window,
                    cx,
                );
            }
        }
    }

    /// Cancel, No, Close and Esc: back to the list, then out.
    pub(crate) fn leave_profile_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog_message = None;
        match &mut self.profiles.manager {
            Some(manager) if !matches!(manager.page, Page::List) => {
                manager.page = Page::List;
                self.focus_selected_profile(window, cx);
            }
            _ => self.close_dialog(window, cx),
        }
    }

    /// Runs `change`, which returns the folder to select, off the UI thread.
    /// It is finished also when the dialog is closed meanwhile.
    fn change_profiles(
        &mut self,
        change: impl FnOnce(&Registry) -> Result<PathBuf, Error> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(registry) = cx.try_global::<ProfileRegistry>().map(|r| r.0.clone()) else {
            return;
        };
        self.dialog_message = None;
        let work = cx
            .background_executor()
            .spawn(async move { (change(&registry), registry.load()) });
        self.profiles.writing = Some(cx.spawn_in(window, async move |this, cx| {
            let (changed, loaded) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Some(task) = this.profiles.writing.take() {
                    task.detach();
                }
                this.profiles_loaded(loaded, cx);
                this.profiles_changed(changed, window, cx);
                cx.notify();
            });
        }));
    }

    fn profiles_changed(
        &mut self,
        changed: Result<PathBuf, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match changed {
            Ok(folder) => {
                let Some(manager) = &mut self.profiles.manager else {
                    return;
                };
                let start = matches!(
                    &manager.page,
                    Page::Name(NamePage {
                        folder: None,
                        start: true,
                        ..
                    })
                );
                manager.selected = folder;
                manager.page = Page::List;
                match self.selected_profile().filter(|_| start) {
                    Some(index) => {
                        self.close_dialog(window, cx);
                        self.choose_profile(index, window, cx);
                    }
                    None => self.focus_selected_profile(window, cx),
                }
            }
            Err(error) => {
                let name = self
                    .selected_profile()
                    .map(|index| self.profile_label(index))
                    .unwrap_or_default();
                self.refuse_change(change_error(error, &name), window, cx);
            }
        }
    }

    /// Says why nothing changed, with the name ready to be corrected.
    fn refuse_change(&mut self, message: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(manager) = &self.profiles.manager else {
            self.schedule_message = Some(message);
            return;
        };
        if let Page::Name(page) = &manager.page {
            page.input.read(cx).focus_handle(cx).focus(window, cx);
        }
        self.dialog_message = Some(message);
        cx.notify();
    }

    pub(crate) fn profiles_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.dialog != Some(Dialog::Profiles) {
            return None;
        }
        let selected = self.selected_profile()?;
        let name = self.profile_label(selected);
        let folder = self.profiles.list[selected].folder.display().to_string();
        for index in 0..self.profiles.list.len() {
            self.profile_row_focus(index, cx);
        }
        let ok = |this: &Self, label, look, cx: &mut Context<Self>| {
            this.dialog_button(Control::DialogConfirm, "dialog-confirm", label, look, cx)
        };
        let cancel = |this: &Self, label, cx: &mut Context<Self>| {
            this.dialog_button(
                Control::DialogCancel,
                "dialog-cancel",
                label,
                Look::Secondary,
                cx,
            )
        };
        let (heading, width, body, buttons) = match &self.profiles.manager.as_ref()?.page {
            Page::List => (
                t!(Msg::ProfilesHeading).to_string(),
                620.,
                self.profiles_page(selected, name, folder, cx),
                vec![
                    self.profile_button(Control::ProfileNew, "profile-new", Msg::ProfileNew, cx),
                    self.profile_button(
                        Control::ProfileSwitch,
                        "profile-switch",
                        Msg::ProfileSwitchTo,
                        cx,
                    ),
                    self.profile_button(Control::ProfileEdit, "profile-edit", Msg::ProfileEdit, cx),
                    cancel(self, t!(Msg::PreflightClose), cx),
                ],
            ),
            Page::Name(page) => {
                let (start, start_row) = (page.start, page.start_row.clone());
                let new = page.folder.is_none();
                let field = div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(caption(Msg::ProfileName))
                    // The field keeps Enter to itself; here it means OK.
                    .child(
                        div()
                            .capture_action(cx.listener(
                                |this, _: &text_input::Enter, window, cx| {
                                    cx.stop_propagation();
                                    this.confirm_profile_page(window, cx);
                                },
                            ))
                            .child(page.input.clone()),
                    )
                    .when(new, |d| {
                        // Its box lines up with the field above.
                        d.child(div().ml(px(-SPACE_S)).child(self.option_check(
                            "profile-start",
                            t!(Msg::ProfileStart),
                            (start, true),
                            &start_row,
                            Self::toggle_profile_start,
                            cx,
                        )))
                    });
                let heading = if new {
                    Msg::ProfileAddHeading
                } else {
                    Msg::ProfileEditHeading
                };
                (
                    t!(heading).to_string(),
                    420.,
                    field,
                    vec![
                        ok(self, t!(Msg::ButtonOk), Look::Primary, cx),
                        cancel(self, t!(Msg::ButtonCancel), cx),
                    ],
                )
            }
            Page::Delete => (
                t!(Msg::ProfileDeleteQuestion, name = name),
                420.,
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::ProfileDeleteNote, folder = folder)),
                vec![
                    ok(self, t!(Msg::ConfirmYes), Look::Secondary, cx).text_color(rgb(ERROR)),
                    cancel(self, t!(Msg::ButtonNo), cx),
                ],
            ),
        };
        let panel = dialog_surface()
            .id("profiles-dialog")
            .debug_selector(|| "profiles-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading.clone())
            .accessibility_id("profiles-dialog")
            .w(px(width))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            .child(dialog_title(heading))
            .child(body)
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("profiles-message")
                    .debug_selector(|| "profiles-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("profiles-message")
                    .flex_shrink_0()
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
                    .children(buttons),
            )
            .into_any_element();
        Some(self.modal("profiles-backdrop", panel, cx))
    }

    fn toggle_profile_start(&mut self) {
        if let Some(Manager {
            page: Page::Name(page),
            ..
        }) = &mut self.profiles.manager
        {
            page.start = !page.start;
        }
    }

    /// The list with + and − under it, then what the selected profile is.
    fn profiles_page(
        &self,
        selected: usize,
        name: String,
        folder: String,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let rows = (0..self.profiles.list.len()).map(|index| {
            let label = self.profile_label(index);
            let current = self.is_current_profile(index);
            let focus = self.profiles.rows[index].clone();
            div()
                .id(("profile-row", index))
                .debug_selector(move || format!("profile-row-{index}"))
                .role(Role::ListItem)
                .aria_label(label.clone())
                .aria_selected(index == selected)
                .accessibility_id(format!("profile-row-{index}"))
                .track_focus(&focus)
                .key_context("SelaControl")
                .h(px(CONTROL_H + 2.))
                .px_2()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .rounded(px(RADIUS))
                .cursor_pointer()
                .when(index == selected, |d| d.bg(rgb(SELECTED_ROW)))
                .hover(|d| d.bg(rgb(HOVER)))
                .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                    window.prevent_default();
                    this.select_profile(index, window, cx);
                }))
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            this.select_profile(index, window, cx);
                        }
                    }),
                )
                .child(div().w(px(14.)).flex_shrink_0().child(if current {
                    "\u{2713}"
                } else {
                    ""
                }))
                .child(div().flex_1().min_w_0().truncate().child(label))
        });
        let list = div()
            .id("profile-list")
            .debug_selector(|| "profile-list".into())
            .role(Role::List)
            .aria_label(t!(Msg::BarProfiles))
            .accessibility_id("profile-list")
            .key_context("SelaPopupMenu")
            .on_action(cx.listener(|this, _: &MenuNext, window, cx| {
                this.step_profile(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MenuPrevious, window, cx| {
                this.step_profile(false, window, cx);
            }))
            .flex_1()
            .min_h_0()
            .p(px(SPACE_XS))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.profiles.scroll)
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(FIELD_BORDER))
            .bg(rgb(FIELD))
            .children(rows);
        let sign = |control, id, sign: &'static str, msg: Msg, cx: &mut Context<Self>| {
            let enabled = self.profile_control_enabled(control);
            self.look_button(control, id, sign, Look::Secondary, None, cx)
                // No tooltip: it would cover the reason a delete is refused.
                .aria_label(t!(msg))
                .px_0()
                .w(px(CONTROL_H + 2.))
                .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
        };
        let detail = |id: &'static str, label: Msg, value: String| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(caption(label))
                .child(
                    div()
                        .id(id)
                        .debug_selector(move || id.into())
                        .role(Role::Label)
                        .aria_label(value.clone())
                        .aria_value(value.clone())
                        .accessibility_id(id)
                        .child(value),
                )
        };
        div()
            .flex()
            .min_h_0()
            .h(px(LIST_H))
            .gap(px(SPACE_L))
            .child(
                div()
                    .w(px(LIST_W))
                    .flex_shrink_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .gap_1()
                            .child(sign(
                                Control::ProfileAdd,
                                "profile-add",
                                "+",
                                Msg::ProfileAddHeading,
                                cx,
                            ))
                            .child(sign(
                                Control::ProfileDelete,
                                "profile-delete",
                                "\u{2212}",
                                Msg::ProfileDelete,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_M))
                    .child(detail("profile-name", Msg::ProfileName, name))
                    .child(detail("profile-location", Msg::ProfileLocation, folder)),
            )
    }

    fn profile_button(
        &self,
        control: Control,
        id: &'static str,
        label: Msg,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let enabled = self.profile_control_enabled(control);
        self.dialog_button(control, id, t!(label), Look::Secondary, cx)
            .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
    }
}

fn caption(msg: Msg) -> gpui::Div {
    div()
        .text_size(px(TEXT_SMALL))
        .text_color(rgb(MUTED))
        .child(t!(msg))
}

fn change_error(error: Error, name: &str) -> String {
    match error {
        Error::NameEmpty => t!(Msg::ProfileNameEmpty).into(),
        Error::NameTooLong => t!(Msg::ProfileNameTooLong, max = MAX_NAME_CHARS),
        Error::NameTaken => t!(Msg::ProfileNameTaken).into(),
        Error::Gone => t!(Msg::ProfileGone).into(),
        Error::Last => t!(Msg::ProfileLast).into(),
        Error::InUse => t!(Msg::ProfileInUse, name = name),
        Error::Full => t!(Msg::ProfilesFull, max = MAX_PROFILES),
        Error::Damaged => t!(Msg::ProfileListUnreadable).into(),
        Error::Io(kind) => t!(Msg::ProfileChangeFailed, error = bundles::io_line(kind)),
    }
}
