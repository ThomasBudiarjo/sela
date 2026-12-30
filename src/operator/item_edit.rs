//! What the operator changes on an item of the Schedule and nowhere else
//! (M1-09a, EW8-OBS-108): its menu, a title and a note of its own, Cut, Copy
//! and Paste, and Edit Item…, whose words the library song never gets.
use super::controls::{Look, dialog_surface, dialog_title, menu_surface};
use super::menus::{MenuCloseSub, MenuOpenSub};
use super::*;
use crate::ui::icons;
use sela::theme::{Kind, Wish};
use sela::{
    schedule::{Entry, MAX_REMARK_BYTES, Remarks},
    settings::{ItemsView, WindowView},
};

type Choice = (Control, &'static str, Msg);

/// The menu of a row in EasyWorship's order; Duplicate and Combine are Sela's.
const GROUPS: [&[Choice]; 8] = [
    &[
        (Control::ItemMenuAdd, "item-menu-add", Msg::MenuAddItem),
        (Control::ItemMenuEdit, "item-menu-edit", Msg::MenuEditItem),
    ],
    &[
        (
            Control::ItemMenuTitle,
            "item-menu-title",
            Msg::MenuEditTitle,
        ),
        (Control::ItemMenuNote, "item-menu-note", Msg::MenuEditNote),
    ],
    &[
        (Control::ItemMenuUp, "item-menu-up", Msg::MenuMoveUp),
        (Control::ItemMenuDown, "item-menu-down", Msg::MenuMoveDown),
    ],
    &[
        (
            Control::ItemMenuDuplicate,
            "item-menu-duplicate",
            Msg::ScheduleDuplicate,
        ),
        (
            Control::ItemMenuCombine,
            "item-menu-combine",
            Msg::MenuCombine,
        ),
    ],
    &[(
        Control::ItemMenuRemove,
        "item-menu-remove",
        Msg::RemoveFromSchedule,
    )],
    &[
        (
            Control::ItemMenuExpand,
            "item-menu-expand",
            Msg::MenuExpandAll,
        ),
        (
            Control::ItemMenuCollapse,
            "item-menu-collapse",
            Msg::MenuCollapseAll,
        ),
    ],
    &[
        (
            Control::ItemMenuCheck,
            "item-menu-check",
            Msg::MenuCheckSchedule,
        ),
        (
            Control::ItemMenuAutoExpand,
            "item-menu-auto-expand",
            Msg::MenuAutoExpand,
        ),
        (
            Control::ItemMenuRefresh,
            "item-menu-refresh",
            Msg::MenuRefreshThumbnails,
        ),
    ],
    &[(Control::ItemMenuView, "item-menu-view", Msg::MenuView)],
];

/// Under Add Item. EasyWorship also has Browse For Presentation File…; Sela has
/// no file of its own for one.
const ADDS: [Choice; 4] = [
    (
        Control::AddSchedule,
        "item-add-schedule",
        Msg::AddScheduleFile,
    ),
    (
        Control::AddBlank,
        "item-add-blank",
        Msg::AddBlankPresentation,
    ),
    (
        Control::AddPowerPoint,
        "item-add-powerpoint",
        Msg::AddPowerPointFile,
    ),
    (Control::AddMedia, "item-add-media", Msg::AddMediaFile),
];

/// Under View, in the order of `ItemsView::ALL`.
/// Contiguous is a switch of its own.
const VIEWS: [Choice; 5] = [
    (
        Control::ViewSmall,
        "schedule-view-small",
        Msg::ViewSmallIcons,
    ),
    (
        Control::ViewMedium,
        "schedule-view-medium",
        Msg::ViewMediumIcons,
    ),
    (
        Control::ViewLarge,
        "schedule-view-large",
        Msg::ViewLargeIcons,
    ),
    (
        Control::ViewSummary,
        "schedule-view-summary",
        Msg::ViewSummary,
    ),
    (
        Control::ViewContiguous,
        "schedule-view-contiguous",
        Msg::ViewContiguous,
    ),
];

/// What a choice of a menu opens under itself.
fn nested(parent: Control) -> &'static [Choice] {
    match parent {
        Control::ItemMenuAdd => &ADDS,
        Control::ItemMenuView => &VIEWS,
        _ => &[],
    }
}

/// Choices for the whole Schedule: they need no item.
fn for_all(choice: Control) -> bool {
    let nested = ADDS.iter().chain(&VIEWS);
    matches!(
        choice,
        Control::ItemMenuAdd
            | Control::ItemMenuExpand
            | Control::ItemMenuCollapse
            | Control::ItemMenuCheck
            | Control::ItemMenuAutoExpand
            | Control::ItemMenuRefresh
            | Control::ItemMenuView
    ) || nested.into_iter().any(|(control, ..)| *control == choice)
}

fn view_of(choice: Control) -> Option<ItemsView> {
    let at = VIEWS.iter().position(|(control, ..)| *control == choice)?;
    ItemsView::ALL.get(at).copied()
}

/// Every choice of the menus of the Schedule.
pub(crate) fn item_menu_controls() -> impl Iterator<Item = Control> {
    let rows = GROUPS.into_iter().flatten();
    rows.flat_map(|row| std::iter::once(row).chain(nested(row.0)))
        .map(|(control, ..)| *control)
}

/// The open menu of the Schedule.
#[derive(Clone, Copy)]
pub(crate) struct ItemMenu {
    /// The row it is for; without one it has only what is for the whole
    /// Schedule.
    pub(crate) item: Option<EntryId>,
    pub(crate) position: Point<Pixels>,
    /// Only the views, from their own button.
    views: bool,
    /// The choice whose own choices are shown under it.
    sub: Option<Control>,
}

impl ItemMenu {
    pub(crate) fn new(item: Option<EntryId>, position: Point<Pixels>) -> Self {
        Self {
            item,
            position,
            views: false,
            sub: None,
        }
    }

    /// Its choices between the lines, and whether each is under another one.
    fn rows(self) -> Vec<Vec<(Choice, bool)>> {
        if self.views {
            return vec![VIEWS.map(|choice| (choice, false)).to_vec()];
        }
        let group = |group: &[Choice]| {
            let kept = |choice: &&Choice| self.item.is_some() || for_all(choice.0);
            let rows = group.iter().filter(kept).flat_map(|choice| {
                let open = self.sub == Some(choice.0);
                let under = nested(choice.0).iter().filter(move |_| open);
                std::iter::once((*choice, false)).chain(under.map(|choice| (*choice, true)))
            });
            rows.collect::<Vec<_>>()
        };
        let groups = GROUPS.into_iter().map(group);
        groups.filter(|group| !group.is_empty()).collect()
    }
}

#[derive(Default)]
pub(crate) struct ItemEdits {
    /// Items cut or copied, with the text that stands for them on the
    /// system's clipboard: once that holds something else, they are no longer
    /// what Paste means. They pin songs of this profile, so they stay in it.
    clipboard: Option<(String, Vec<Entry>)>,
    /// Edit Item… was chosen and Preview does not show the item yet.
    pub(crate) wanted: Option<EntryId>,
    /// Title and note in the open dialog, after the title it opened with.
    fields: Option<(String, [Entity<TextInput>; 2])>,
    /// The open dialog for the words of Bible verses.
    pub(crate) verses: Option<super::item_verses::VerseEditor>,
    /// Of the open menu, which can be higher than the window.
    menu_scroll: ScrollHandle,
}

impl Operator {
    /// Whether an item of a row's menu can be chosen; every item of another
    /// popup menu always can.
    pub(crate) fn item_choice_enabled(&self, item: Control) -> bool {
        let Some(menu) = self.item_menu else {
            return true;
        };
        // The other views have no pane that could show it.
        if item == Control::ViewContiguous {
            return self.view() == WindowView::Combined;
        }
        let Some(id) = menu.item else {
            return for_all(item);
        };
        // Moving the group would change the order.
        let movable = |up: bool| {
            let group = self.group_of(id);
            let count = self.schedule.entries().len();
            let edge = if up {
                0
            } else {
                count - group.len().min(count)
            };
            let at_edge = &self.schedule.entries()[edge..edge + group.len().min(count)];
            at_edge.iter().any(|entry| !group.contains(&entry.id))
        };
        match item {
            Control::ItemMenuEdit => self.schedule.get(id).is_some(),
            Control::ItemMenuUp => movable(true),
            Control::ItemMenuDown => movable(false),
            Control::ItemMenuCombine => self.group_of(id).len() > 1,
            // Summary does not show it (EW8-OBS-110).
            Control::ItemMenuNote => self.settings.current.schedule_view != ItemsView::Summary,
            _ => true,
        }
    }

    pub(crate) fn choose_item(
        &mut self,
        item: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.item_menu.filter(|_| self.item_choice_enabled(item)) else {
            return;
        };
        if !nested(item).is_empty() {
            self.open_sub(menu.sub != Some(item), window, cx);
            return;
        }
        self.dismiss_popup_menus(true, window, cx);
        if let Some(view) = view_of(item) {
            self.settings.current.schedule_view = view;
            self.save_settings_now();
            return;
        }
        match item {
            Control::ItemMenuExpand => self.open_all_items(true),
            Control::ItemMenuCollapse => self.open_all_items(false),
            Control::ItemMenuCheck => {
                self.schedule_check.wanted = Some(schedule_check::Why::Asked);
            }
            Control::ItemMenuAutoExpand => {
                self.settings.current.expand_on_drag ^= true;
                self.save_settings_now();
            }
            Control::ItemMenuRefresh => self.refresh_schedule_pictures(),
            Control::ViewContiguous => {
                self.settings.current.contiguous ^= true;
                self.views.follow_again();
                self.save_settings_now();
            }
            Control::AddSchedule => self.prompt_schedule(true, cx),
            Control::AddBlank => self.add_blank(),
            Control::AddPowerPoint => self.prompt_presentation(true, cx),
            Control::AddMedia => self.prompt_media_import(true, cx),
            _ => {
                if let Some(id) = menu.item {
                    self.choose_for_item(id, item, window, cx);
                }
            }
        }
    }

    fn choose_for_item(
        &mut self,
        id: EntryId,
        item: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match item {
            Control::ItemMenuEdit if self.has_verses(id) => self.open_verses(id, window, cx),
            Control::ItemMenuEdit => {
                // A Go Live that waits for the same item goes on.
                if self.selected_entry != Some(id) {
                    self.focus_entry(id);
                }
                self.item_edits.wanted = Some(id);
            }
            Control::ItemMenuTitle => self.open_remarks(id, false, window, cx),
            Control::ItemMenuNote => self.open_remarks(id, true, window, cx),
            Control::ItemMenuUp | Control::ItemMenuDown => {
                let group = self.group_of(id);
                self.schedule
                    .move_group_by(&group, item == Control::ItemMenuUp);
                // The keyboard stays on the item, not on its old place.
                if let Some(index) = self.schedule.index(id) {
                    self.schedule_rows[index].focus(window, cx);
                }
            }
            Control::ItemMenuDuplicate => self.duplicate_entries(id),
            Control::ItemMenuCombine => self.combine_items(id),
            Control::ItemMenuRemove => self.open_dialog(Dialog::Remove(id), window, cx),
            _ => {}
        }
    }

    /// The choices of the open menu of the Schedule that can be chosen.
    pub(crate) fn item_menu_choices(&self) -> Vec<Control> {
        let rows = self.item_menu.map(ItemMenu::rows).unwrap_or_default();
        rows.into_iter()
            .flatten()
            .map(|((control, ..), _)| control)
            .filter(|control| self.item_choice_enabled(*control))
            .collect()
    }

    /// Brings a choice into view in a menu that is higher than the window.
    pub(crate) fn scroll_to_choice(&self, choice: Control) {
        let mut at = 0;
        for group in self.item_menu.map(ItemMenu::rows).unwrap_or_default() {
            if let Some(row) = group
                .iter()
                .position(|((control, ..), _)| *control == choice)
            {
                self.item_edits.menu_scroll.scroll_to_item(at + row);
                return;
            }
            // And the line after it.
            at += group.len() + 1;
        }
    }

    /// New Blank Presentation…: an item of one empty slide, open for editing.
    pub(crate) fn add_blank(&mut self) {
        let song = storage::Song {
            title: t!(Msg::PlaylistNew).into(),
            authors: String::new(),
            copyright: String::new(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            sections: vec![storage::Section {
                elements: Default::default(),
                id: SectionId::allocate(),
                label: String::new(),
                lyrics: String::new(),
                format: Default::default(),
                background: None,
            }],
            variants: Vec::new(),
            master: None,
            looping: false,
        };
        self.queue(storage::Command::BlankItem(song), Request::BlankItem);
    }

    pub(crate) fn blank_stored(&mut self, songs: Vec<(Version, storage::Song)>) {
        let Some((version, song)) = songs.into_iter().next() else {
            return;
        };
        if let Some(id) = self.add_entry(usize::MAX, version, song.title) {
            let wish = Wish {
                kind: Kind::Presentation,
                theme: None,
            };
            if let Some(theme) = self.capturable_theme(wish) {
                self.schedule.capture_theme(id, &theme);
            }
            self.select_entry(id);
            self.item_edits.wanted = Some(id);
        }
    }

    /// Right, Left, Enter and a click on a choice that has choices of its own:
    /// they open under it, as in the Songs menu.
    fn open_sub(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let focused = self.item_menu_choices();
        let focused = focused
            .into_iter()
            .find(|c| self.controls[*c].is_focused(window));
        let Some((menu, focused)) = self.item_menu.as_mut().zip(focused) else {
            return;
        };
        if open && !nested(focused).is_empty() {
            menu.sub = Some(focused);
            if let Some((last, ..)) = nested(focused).last() {
                self.scroll_to_choice(*last);
            }
        } else if !open && let Some(sub) = menu.sub.take() {
            self.controls[sub].focus(window, cx);
        }
        cx.notify();
    }

    /// The buttons in the header of the Schedule: how it draws its items, and
    /// what its menu has for all of them.
    pub(crate) fn open_schedule_menu(
        &mut self,
        button: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let list = self.view.scroll.bounds();
        let from_right = if button == Control::ScheduleView {
            64.
        } else {
            36.
        };
        let menu = ItemMenu {
            views: button == Control::ScheduleView,
            ..ItemMenu::new(None, point(list.right() - px(from_right), list.top()))
        };
        self.open_item_menu(menu, Some(self.controls[button].clone()), window, cx);
    }

    pub(crate) fn item_menu_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let open = self.item_menu?;
        let row = |((control, id, label), under): (Choice, bool), cx: &mut Context<Self>| {
            // Always drawn, so nothing moves under the pointer when Preview has
            // caught up.
            let enabled = self.item_choice_enabled(control);
            let view = view_of(control);
            let settings = &self.settings.current;
            let on = match control {
                Control::ItemMenuAutoExpand => Some(settings.expand_on_drag),
                Control::ViewContiguous => Some(settings.contiguous),
                _ => view.map(|view| view == settings.schedule_view),
            };
            let arrow = (!nested(control).is_empty()).then(|| match open.sub == Some(control) {
                true => icons::CHEVRON_DOWN,
                false => icons::CHEVRON_RIGHT,
            });
            self.menu_button(control, id, t!(label), cx)
                .flex_shrink_0()
                .when(under, |d| d.pl(px(MENU_ITEM_PAD_X + 16.)))
                .when_some(on, |d, on| {
                    d.aria_toggled(if on { Toggled::True } else { Toggled::False })
                })
                .when(on == Some(true), |d| {
                    d.child(div().ml_auto().child("\u{2713}"))
                })
                .when_some(arrow, |d, arrow| {
                    d.aria_expanded(open.sub == Some(control)).child(
                        div()
                            .ml_auto()
                            .child(icons::icon(arrow, MUTED).size(px(12.))),
                    )
                })
                .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
        };
        let mut menu = menu_surface();
        for (index, group) in open.rows().into_iter().enumerate() {
            let line = div()
                .h(px(1.))
                .flex_shrink_0()
                .mx_2()
                .my_1()
                .bg(rgb(BORDER));
            menu = menu.when(index > 0, |d| d.child(line));
            for choice in group {
                menu = menu.child(row(choice, cx));
            }
        }
        let menu = menu
            .id("item-menu-popup")
            .role(Role::Menu)
            .aria_label(t!(Msg::A11yScheduleItemMenu))
            .accessibility_id("item-menu-popup")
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
            .on_action(cx.listener(|this, _: &MenuOpenSub, window, cx| {
                this.open_sub(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MenuCloseSub, window, cx| {
                this.open_sub(false, window, cx);
            }))
            .occlude()
            .min_w(px(220.))
            .max_h(window.viewport_size().height - px(16.))
            .overflow_y_scroll()
            .track_scroll(&self.item_edits.menu_scroll)
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.dismiss_popup_menus(false, window, cx);
            }));
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(open.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(menu),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    // -----------------------------------------------------------------------
    // Edit Item…

    /// Opens the editor once Preview shows the item, mostly at once. By then
    /// the item has the theme its song had (M1-08), which the edited copy could
    /// no longer look up. Another selection meanwhile takes it back.
    pub(crate) fn poll_item_edit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.item_edits.wanted else {
            return false;
        };
        let entry = self.schedule.get(id);
        if self.selected_entry != Some(id) || entry.is_none() {
            self.item_edits.wanted = None;
            return false;
        }
        let shown = self.preview.as_ref().filter(|item| {
            let same = entry.is_some_and(|entry| entry.version == item.version);
            // A file or theme on its way would change it under the editor.
            item.entry == Some(id) && same && !item.foreign && !self.look_is_changing(id)
        });
        if shown.is_none() {
            return false;
        }
        self.item_edits.wanted = None;
        self.edit_item(id, cx);
        true
    }

    /// Images and videos open their list of slides (M4-02), everything else
    /// the Song Editor on this item's copy.
    fn edit_item(&mut self, id: EntryId, cx: &mut Context<Self>) {
        if self.preview.as_ref().is_some_and(Item::is_deck) {
            // A theme's picture behind a song without words looks the same.
            self.want_playlist(playlist::Want::Edit(id));
            return;
        }
        self.edit_words(id, cx);
    }

    pub(crate) fn edit_words(&mut self, id: EntryId, cx: &mut Context<Self>) {
        let Some(version) = self.schedule.get(id).map(|entry| entry.version) else {
            return;
        };
        let library = self
            .library
            .clone()
            .or_else(crate::song_library::default_path);
        let Some(path) = library.clone() else {
            self.schedule_message = Some(t!(Msg::NoUserDataDir).into());
            return;
        };
        let operator = cx.weak_entity();
        let stored: crate::song_library::Stored = Box::new(move |from, to, song, cx| {
            operator
                .update(cx, |this, cx| {
                    // Another profile may count its items from one again.
                    let here = this.library.is_none() || this.library == library;
                    here && this.item_edited(id, from, to, song, cx)
                })
                .unwrap_or(false)
        });
        self.schedule_message = crate::song_library::open_item(path, id, version, stored, cx).err();
    }

    /// The editor stored `song` for the item that showed `from`. False when it
    /// left the Schedule or shows something else by now: the words stay in the
    /// editor. Live keeps what it has until the next Go Live.
    fn item_edited(
        &mut self,
        id: EntryId,
        from: Version,
        to: Option<Version>,
        song: &storage::Song,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(entry) = self.schedule.get(id).filter(|e| e.version == from) else {
            return false;
        };
        let Some(to) = to else {
            return true;
        };
        let kept = entry
            .arrangement
            .filter(|chosen| song.variants.iter().any(|v| v.id == *chosen));
        self.schedule.set_arrangement(id, kept);
        self.schedule.set_version(id, to, song.title.clone());
        if self.selected_entry == Some(id) {
            self.selected_song = Some(to);
        }
        cx.notify();
        true
    }

    /// Whether an editor of an item holds back what would end this Schedule:
    /// afterwards its words could no longer be stored.
    pub(crate) fn item_words_wait(&mut self, cx: &mut Context<Self>) -> bool {
        let waits = crate::song_library::ask_item_editor(None, cx);
        if waits {
            self.schedule_message = Some(t!(Msg::ItemEditorWaits).into());
        }
        waits
    }

    // -----------------------------------------------------------------------
    // Edit Title… and Edit Note…

    fn open_remarks(
        &mut self,
        id: EntryId,
        note: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.schedule.get(id) else {
            return;
        };
        let texts = [entry.name().to_owned(), entry.note().to_owned()];
        let names = [
            ("item-title", Msg::ItemTitleLabel),
            ("item-note", Msg::ItemNoteLabel),
        ];
        let fields = [0, 1].map(|index| {
            cx.new(|cx| {
                let tab = DIALOG_TAB_INDEX - 2 + index as isize;
                let mut input = TextInput::new(&texts[index], false, MAX_REMARK_BYTES, tab, cx)
                    .unwrap_or_else(|_| {
                        TextInput::new("", false, MAX_REMARK_BYTES, tab, cx)
                            .expect("empty text is valid")
                    });
                input.set_accessible(names[index].0, t!(names[index].1));
                input
            })
        });
        self.open_dialog(Dialog::ItemRemarks(id), window, cx);
        let field = &fields[usize::from(note)];
        field.read(cx).focus_handle(cx).focus(window, cx);
        field.update(cx, |field, cx| field.select_all(cx));
        let opened = fields[0].read(cx).text().to_owned();
        self.item_edits.fields = Some((opened, fields));
    }

    pub(crate) fn close_remarks(&mut self) {
        self.item_edits.fields = None;
    }

    /// OK. A title left empty, or as the song has it, is no title of its own:
    /// the item then follows its song again.
    pub(crate) fn confirm_remarks(
        &mut self,
        id: EntryId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entry = self.schedule.get(id);
        if let (Some((opened, fields)), Some(entry)) = (&self.item_edits.fields, entry) {
            let [title, note] = [0, 1].map(|index| fields[index].read(cx).text().to_owned());
            let own = match title.trim() {
                // Edit Item… may have given the song another title meanwhile.
                _ if title == *opened => entry.remarks.as_ref().map_or("", Remarks::title),
                title if title == entry.title.trim() => "",
                title => title,
            };
            self.schedule.set_remarks(id, Remarks::new(own, &note));
            self.name_preview();
        }
        self.close_dialog(window, cx);
    }

    /// Preview calls an item what the Schedule does.
    pub(crate) fn name_preview(&mut self) {
        if let Some(item) = &mut self.preview
            && let Some(entry) = item.entry.and_then(|id| self.schedule.get(id))
        {
            item.title = entry.name().to_owned();
        }
    }

    pub(crate) fn remarks_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let Some(Dialog::ItemRemarks(id)) = self.dialog else {
            return None;
        };
        let (_, [title, note]) = self.item_edits.fields.clone()?;
        let heading = t!(Msg::ItemRemarksHeading);
        let field = |label: Msg, input: Entity<TextInput>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(t!(label)),
                )
                .child(input)
        };
        let dialog = dialog_surface()
            .id("item-remarks-dialog")
            .debug_selector(|| "item-remarks-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading)
            .aria_description(t!(Msg::ItemRemarksHint))
            .accessibility_id("item-remarks-dialog")
            .capture_action(cx.listener(move |this, _: &text_input::Enter, window, cx| {
                this.confirm_remarks(id, window, cx);
                cx.stop_propagation();
                cx.notify();
            }))
            .w(px(460.))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            .child(dialog_title(heading))
            .child(field(Msg::ItemTitleLabel, title))
            .child(field(Msg::ItemNoteLabel, note))
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::ItemRemarksHint)),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .mt_1()
                    .justify_end()
                    .gap_2()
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
            .into_any_element();
        Some(self.modal("item-remarks-backdrop", dialog, cx))
    }

    // -----------------------------------------------------------------------
    // Cut, Copy, Paste and Select All

    pub(crate) fn can_paste_items(&self) -> bool {
        self.item_edits.clipboard.is_some()
    }

    /// The selected items, in schedule order. False when there are none.
    pub(crate) fn copy_items(&mut self, cx: &mut Context<Self>) -> bool {
        let ids = self.selected_ids();
        let items: Vec<Entry> = ids
            .iter()
            .filter_map(|id| self.schedule.get(*id).cloned())
            .collect();
        if items.is_empty() {
            self.schedule_message = Some(t!(Msg::SelectScheduleItem).into());
            return false;
        }
        let names: Vec<&str> = items.iter().map(Entry::name).collect();
        let text = names.join("\n");
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
        self.item_edits.clipboard = Some((text, items));
        self.schedule_message = None;
        true
    }

    /// Asks nothing: Paste brings them back.
    pub(crate) fn cut_items(&mut self, cx: &mut Context<Self>) {
        if self.copy_items(cx) {
            self.remove_selected();
        }
    }

    /// After the last selected item, else at the end. What was pasted is
    /// selected (EasyWorship unobserved).
    pub(crate) fn paste_items(&mut self, cx: &mut Context<Self>) {
        let on_system = cx.read_from_clipboard().and_then(|item| item.text());
        let Some((_, items)) = self
            .item_edits
            .clipboard
            .take_if(|(text, _)| on_system.as_ref() == Some(text))
        else {
            self.item_edits.clipboard = None;
            self.schedule_message = Some(t!(Msg::NothingToPaste).into());
            return;
        };
        let last = self.selected_ids().last().copied();
        let at = last
            .and_then(|id| self.schedule.index(id))
            .map_or(usize::MAX, |index| index + 1);
        let pasted = self.schedule.paste(at, &items);
        self.item_edits.clipboard = on_system.map(|text| (text, items));
        self.select_new(pasted);
    }

    pub(crate) fn select_all_entries(&mut self) {
        let Some(first) = self.schedule.entries().first().map(|entry| entry.id) else {
            self.schedule_message = Some(t!(Msg::ScheduleEmpty).into());
            return;
        };
        if self.selected_entry.is_none() {
            self.select_entry(first);
        }
        self.extend_selection_to_all();
    }
}
