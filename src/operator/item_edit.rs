//! What the operator changes on an item of the Schedule and nowhere else
//! (M1-09a, EW8-OBS-108): its menu, a title and a note of its own, Cut, Copy
//! and Paste, and Edit Item…, whose words the library song never gets.
use super::controls::{Look, dialog_surface, dialog_title, menu_surface};
use super::*;
use sela::schedule::{Entry, MAX_REMARK_BYTES, Remarks};

/// The menu of a row in EasyWorship's order; Duplicate and Combine are Sela's.
const GROUPS: [&[(Control, &str, Msg)]; 5] = [
    &[(Control::ItemMenuEdit, "item-menu-edit", Msg::MenuEditItem)],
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
];

/// `GROUPS` without the lines between them.
pub(crate) fn item_menu_controls() -> impl Iterator<Item = Control> {
    GROUPS.into_iter().flatten().map(|(control, ..)| *control)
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
}

impl Operator {
    /// Whether an item of a row's menu can be chosen; every item of another
    /// popup menu always can.
    pub(crate) fn item_choice_enabled(&self, item: Control) -> bool {
        let Some((id, _)) = self.item_menu else {
            return true;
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
            Control::ItemMenuEdit => {
                let entry = self.schedule.get(id);
                entry.is_some_and(|entry| entry.scripture.is_none())
            }
            Control::ItemMenuUp => movable(true),
            Control::ItemMenuDown => movable(false),
            Control::ItemMenuCombine => self.group_of(id).len() > 1,
            _ => true,
        }
    }

    pub(crate) fn choose_item(
        &mut self,
        item: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((id, _)) = self.item_menu.filter(|_| self.item_choice_enabled(item)) else {
            return;
        };
        self.dismiss_popup_menus(true, window, cx);
        match item {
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

    pub(crate) fn item_menu_overlay(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let (_, position) = self.item_menu?;
        let menu = GROUPS
            .into_iter()
            .enumerate()
            .fold(menu_surface(), |menu, (index, group)| {
                let line = div().h(px(1.)).mx_2().my_1().bg(rgb(BORDER));
                menu.when(index > 0, |d| d.child(line))
                    .children(group.iter().map(|&(control, id, label)| {
                        // Always drawn, so nothing moves under the pointer
                        // when Preview has caught up.
                        let enabled = self.item_choice_enabled(control);
                        self.menu_button(control, id, t!(label), cx)
                            .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
                    }))
            });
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
            .occlude()
            .min_w(px(220.))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.dismiss_popup_menus(false, window, cx);
            }));
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(position)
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
        to: Version,
        song: &storage::Song,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(entry) = self.schedule.get(id).filter(|e| e.version == from) else {
            return false;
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
