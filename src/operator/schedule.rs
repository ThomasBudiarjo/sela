use super::controls::Look;
use super::*;
use crate::ui::icons;
use item_edit::ItemMenu;
use menus::{MenuCloseSub, MenuOpenSub, OpenItemMenu};
use playlist::{Becomes, Want as Playlist};
use resources::MediaUse;
use sela::{schedule::Entry, settings::ItemsView};
use update_items::UpdateReview;

const SCHEDULE_ROW_H: f32 = 28.;
/// A row with a note under its title.
const NOTE_ROW_H: f32 = 44.;

fn shows_note(view: ItemsView, entry: &Entry) -> bool {
    view != ItemsView::Summary && !entry.note().is_empty()
}

pub(crate) fn row_h(view: ItemsView, entry: &Entry) -> f32 {
    let words = match shows_note(view, entry) {
        true => NOTE_ROW_H,
        false => SCHEDULE_ROW_H,
    };
    item_slides::picture(view).map_or(words, |(_, h)| words.max(h + 12.))
}
/// A narrower list has room for a small picture and a title, not for more.
const NARROW: f32 = 220.;
/// Pointer distance from the list edge where a drag starts autoscrolling.
const EDGE_ZONE: f32 = 24.;
const SCROLL_STEP: f32 = 10.;
const SCROLL_TICK: Duration = Duration::from_millis(30);

/// Where a drag over a row holds on to the row itself.
#[derive(Clone, Copy, Default)]
enum Onto {
    #[default]
    Never,
    Middle,
    Row,
}

impl Onto {
    /// With Ctrl a file is always meant for the row.
    fn media(ctrl: bool) -> Self {
        if ctrl { Self::Row } else { Self::Middle }
    }
}

/// Schedule pane state beyond the focused entry.
#[derive(Default)]
pub(crate) struct ScheduleView {
    /// Fixed end of a Shift range; the focused entry is the moving end.
    anchor: Option<EntryId>,
    /// Every selected entry, including the focused one.
    selected: HashSet<EntryId>,
    /// Drop indicator: the group lands before the row now at this index.
    drop_before: Option<usize>,
    /// Or it becomes slides of the row now at this index.
    drop_onto: Option<usize>,
    pub(crate) scroll: ScrollHandle,
    /// The item a drag is over, with its slides.
    over: Option<EntryId>,
    /// When the pointer is on a row and not between two.
    onto: Onto,
    list_bounds: Option<gpui::Bounds<Pixels>>,
    pointer: Option<Point<Pixels>>,
    scroller: Option<Task<()>>,
    narrow: bool,
    /// Update items was chosen while the catalog was refreshing.
    pub(crate) scan_wanted: bool,
    pub(crate) review: Option<UpdateReview>,
}

/// Horizontal insertion line at a row's top edge, or below the last one.
fn drop_line() -> gpui::Div {
    div()
        .debug_selector(|| "schedule-drop-indicator".into())
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(2.))
        .bg(rgb(ACCENT))
}

/// The arrangement a schedule entry stores; `None` for a library song.
pub(crate) fn entry_arrangement(schedule: &Schedule, entry: Option<EntryId>) -> Option<VariantId> {
    entry
        .and_then(|id| schedule.get(id))
        .and_then(|entry| entry.arrangement)
}

/// The line under the title of a pane with a button about what it shows.
pub(crate) fn pane_tool(button: impl IntoElement) -> gpui::Div {
    div()
        .flex_shrink_0()
        .flex()
        .px(px(PANE_PAD_X))
        .py_1()
        .border_b_1()
        .border_color(rgb(BORDER))
        .bg(rgb(SURFACE))
        .child(button)
}

impl Operator {
    pub(crate) fn is_entry_selected(&self, id: EntryId) -> bool {
        self.view.selected.contains(&id)
    }

    /// Selected entries in schedule order.
    pub(crate) fn selected_ids(&self) -> Vec<EntryId> {
        self.schedule
            .entries()
            .iter()
            .map(|e| e.id)
            .filter(|id| self.view.selected.contains(id))
            .collect()
    }

    pub(crate) fn clear_entry_selection(&mut self) {
        self.selected_entry = None;
        self.view.anchor = None;
        self.view.selected.clear();
    }

    /// The entries a drag or menu command acts on: the whole selection when
    /// `id` is part of it, otherwise just `id`.
    pub(crate) fn group_of(&self, id: EntryId) -> Vec<EntryId> {
        if self.view.selected.contains(&id) {
            self.selected_ids()
        } else {
            vec![id]
        }
    }

    /// Ctrl+click: adds or removes one entry. An added entry becomes the
    /// focused one; removing the focused one hands focus to the first entry
    /// still selected.
    pub(crate) fn toggle_entry(&mut self, id: EntryId) {
        if self.schedule.get(id).is_none() {
            return;
        }
        if !self.view.selected.remove(&id) {
            self.view.selected.insert(id);
            self.focus_entry(id);
            self.view.anchor = Some(id);
            return;
        }
        if self.selected_entry == Some(id) {
            match self.selected_ids().first().copied() {
                Some(next) => self.focus_entry(next),
                None => self.selected_entry = None,
            }
        }
        if self.view.anchor == Some(id) {
            self.view.anchor = self.selected_entry;
        }
    }

    /// Shift+click or Shift+Down/Up: selects the range from the anchor to
    /// `id` and focuses `id`.
    pub(crate) fn extend_to(&mut self, id: EntryId) {
        let Some(to) = self.schedule.index(id) else {
            return;
        };
        let anchor = self
            .view
            .anchor
            .filter(|a| self.schedule.get(*a).is_some())
            .or(self.selected_entry)
            .unwrap_or(id);
        let from = self.schedule.index(anchor).unwrap_or(to);
        let (low, high) = (from.min(to), from.max(to));
        self.view.selected = self.schedule.entries()[low..=high]
            .iter()
            .map(|e| e.id)
            .collect();
        self.view.anchor = Some(anchor);
        self.focus_entry(id);
    }

    /// The new item; `None` when the Schedule is full, which it says.
    pub(crate) fn add_entry(
        &mut self,
        at: usize,
        version: Version,
        title: String,
    ) -> Option<EntryId> {
        let added = self.schedule.insert(at, version, title);
        self.schedule_message = match added {
            Ok(id) => {
                // It comes as Preview shows it: without a look of its own too.
                if let Some(theme) = self.themes.composed_for(version).cloned() {
                    self.schedule.set_theme(&[id], Some(&theme));
                    self.theme_to_item(&theme, id, None);
                }
                None
            }
            Err(_) => Some(t!(Msg::ScheduleFull, max = MAX_ITEMS)),
        };
        added.ok()
    }

    /// Library songs dropped before entry `at`, in their list order. A full
    /// schedule takes the ones that fit and says so.
    pub(super) fn drop_songs(&mut self, at: usize, drag: &SongDrag) {
        for (place, (version, title)) in self.dragged_songs(drag).into_iter().enumerate() {
            self.add_entry(at.saturating_add(place), version, title);
            if self.schedule_message.is_some() {
                break;
            }
        }
    }

    /// Context menu Duplicate: a copy of each selected entry right after its
    /// original. The copies become the selection.
    pub(crate) fn duplicate_entries(&mut self, id: EntryId) {
        let group = self.group_of(id);
        let copies = self.schedule.duplicate(&group);
        self.select_new(copies);
    }

    /// Items that were just made become the selection.
    pub(crate) fn select_new(&mut self, made: Result<Vec<EntryId>, sela::schedule::Error>) {
        match made {
            Ok(made) => {
                self.schedule_message = None;
                if let Some(last) = made.last().copied() {
                    self.view.selected = made.iter().copied().collect();
                    self.view.anchor = made.first().copied();
                    self.focus_entry(last);
                }
            }
            Err(_) => self.schedule_message = Some(t!(Msg::ScheduleFull, max = MAX_ITEMS)),
        }
    }

    /// Preview stays on the item it shows.
    pub(crate) fn extend_selection_to_all(&mut self) {
        self.view.selected = self.schedule.entries().iter().map(|e| e.id).collect();
    }

    /// Drop of a dragged entry (or its selection) at the drop indicator.
    pub(crate) fn drop_entries(&mut self, dragged: EntryId, before: usize) {
        let group = self.group_of(dragged);
        self.schedule.move_group(&group, before);
        self.view.drop_before = None;
        self.view.scroller = None;
    }

    /// A file of the Media tab released over the list: on a row it becomes the
    /// background of that item (EW8-OBS-109), with Ctrl or among images and
    /// videos a slide of it (EW8-OBS-106), between two rows an item of its own.
    fn release_media(&mut self, drag: &MediaDrag, before: usize, ctrl: bool) {
        // Ctrl may have changed since the pointer last moved.
        self.view.onto = Onto::media(ctrl);
        self.locate_drop();
        let becomes = match ctrl {
            true => Becomes::Slide,
            false => Becomes::Background(None),
        };
        match self.drop_target() {
            Some(into) => self.media_joins(&drag.0, into, becomes),
            None => {
                let before = self.drop_indicator().unwrap_or(before);
                self.want_media(drag.0.clone(), MediaUse::Add(before));
            }
        }
        self.view.scroller = None;
    }

    pub(crate) fn drop_indicator(&self) -> Option<usize> {
        self.view.drop_before
    }

    /// A dragged item released over the list: with Ctrl held on a row it
    /// becomes slides of that one (EW8-OBS-106), else it moves. On itself or
    /// its selection nothing happens: that is a Ctrl+click that slipped.
    fn release_entry(&mut self, dragged: EntryId, before: usize, ctrl: bool) {
        // Ctrl may have changed since the pointer last moved.
        self.view.onto = if ctrl { Onto::Row } else { Onto::Never };
        self.locate_drop();
        match self.drop_target() {
            Some(into) => {
                let items = self.group_of(dragged);
                if !items.contains(&into) {
                    self.want_playlist(Playlist::Combine { into, items });
                }
                self.view.scroller = None;
            }
            None => self.drop_entries(dragged, self.drop_indicator().unwrap_or(before)),
        }
    }

    /// The row a drag is held on.
    fn drop_target(&self) -> Option<EntryId> {
        let entry = self.schedule.entries().get(self.view.drop_onto?)?;
        Some(entry.id)
    }

    /// Pointer over the list during a drag: where it would land, and whether
    /// it is close enough to an edge to scroll.
    fn drag_over_list<D: 'static>(
        &mut self,
        event: &DragMoveEvent<D>,
        onto: Onto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.view.list_bounds = Some(event.bounds);
        self.view.pointer = Some(event.event.position);
        self.view.onto = onto;
        if !event.bounds.contains(&event.event.position) {
            self.view.drop_before = None;
            self.view.drop_onto = None;
            self.rest_on_item(None, cx);
            return;
        }
        self.locate_drop();
        // A dragged item, song or a row's Ctrl never goes into one.
        let over = self.view.over.filter(|_| {
            let dragged = std::any::TypeId::of::<D>();
            [
                std::any::TypeId::of::<MediaDrag>(),
                std::any::TypeId::of::<ThemeDrag>(),
            ]
            .contains(&dragged)
        });
        self.rest_on_item(over, cx);
        let y = event.event.position.y;
        let near_top = y < event.bounds.top() + px(EDGE_ZONE);
        let near_bottom = y > event.bounds.bottom() - px(EDGE_ZONE);
        if (near_top || near_bottom) && self.view.scroller.is_none() {
            let up = near_top;
            self.view.scroller = Some(cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor().timer(SCROLL_TICK).await;
                    let go = this
                        .update_in(cx, |this, _, cx| {
                            if !cx.has_active_drag() || !this.autoscroll(up) {
                                this.view.scroller = None;
                                return false;
                            }
                            // Another row is under the pointer now.
                            this.rest_on_item(None, cx);
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !go {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    /// Scrolls one step while the pointer stays in the edge zone. False when
    /// it left the zone or the list cannot scroll further that way.
    fn autoscroll(&mut self, up: bool) -> bool {
        let (Some(bounds), Some(pointer)) = (self.view.list_bounds, self.view.pointer) else {
            return false;
        };
        let in_zone = if up {
            pointer.y < bounds.top() + px(EDGE_ZONE)
        } else {
            pointer.y > bounds.bottom() - px(EDGE_ZONE)
        } && bounds.contains(&pointer);
        let handle = &self.view.scroll;
        let mut offset = handle.offset();
        let limit = handle.max_offset().y;
        let next = if up {
            (offset.y + px(SCROLL_STEP)).min(px(0.))
        } else {
            (offset.y - px(SCROLL_STEP)).max(-limit)
        };
        if !in_zone || next == offset.y {
            return false;
        }
        offset.y = next;
        handle.set_offset(offset);
        self.locate_drop();
        true
    }

    /// Nearest row boundary under the pointer, in schedule order.
    fn locate_drop(&mut self) {
        let (Some(bounds), Some(pointer)) = (self.view.list_bounds, self.view.pointer) else {
            return;
        };
        let rel = f32::from(pointer.y - bounds.top() - self.view.scroll.offset().y);
        let entries = self.schedule.entries();
        let (mut row, mut top) = (0, 0.);
        let view = self.items_view();
        let height = |entry: &Entry| row_h(view, entry) + self.slides_h(entry.id);
        while let Some(height) = entries.get(row).map(height).filter(|h| rel >= top + h) {
            row += 1;
            top += height;
        }
        // How far down that row; none is under the pointer past the last. On
        // its slides it is past the middle.
        let part = entries
            .get(row)
            .map(|entry| (rel - top) / row_h(view, entry));
        self.view.over = entries.get(row).map(|entry| entry.id);
        // A slide takes a file itself.
        if matches!(self.view.onto, Onto::Middle) && part.is_some_and(|part| part >= 1.) {
            self.view.drop_onto = None;
            self.view.drop_before = None;
            return;
        }
        let held = part.is_some_and(|part| match self.view.onto {
            Onto::Never => false,
            // Its edges are the places between the rows.
            Onto::Middle => (0.25..0.75).contains(&part),
            Onto::Row => part >= 0.,
        });
        self.view.drop_onto = held.then_some(row);
        let below = part.is_some_and(|part| part >= 0.5);
        self.view.drop_before = (!held).then_some(row + usize::from(below));
    }

    /// Esc during an entry drag: nothing moves.
    pub(crate) fn cancel_entry_drag(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !cx.has_active_drag() {
            return false;
        }
        cx.stop_active_drag(window);
        self.view.drop_before = None;
        self.view.drop_onto = None;
        self.view.scroller = None;
        cx.notify();
        true
    }

    /// Never touches Live: a removed live item stays on screen (see `live_lines`).
    pub(crate) fn remove_entry(&mut self, id: EntryId) {
        if self.schedule.remove(id).is_some() {
            self.view.selected.remove(&id);
            if self.view.anchor == Some(id) {
                self.view.anchor = None;
            }
            if self.selected_entry == Some(id) {
                self.selected_entry = None;
            }
        }
    }

    /// A removed last row leaves its keys to the row that is last now. GPUI
    /// would send them to the root view, where no operator key works.
    pub(crate) fn keep_row_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.schedule.entries().len();
        let mut gone = self.schedule_rows.iter().skip(count);
        if gone.any(|row| row.is_focused(window)) {
            let heir = match count.checked_sub(1) {
                Some(last) => &self.schedule_rows[last],
                None => &self.focus,
            };
            heir.focus(window, cx);
        }
    }

    /// Remove from Schedule on `id`'s row.
    pub(crate) fn remove_group(&mut self, id: EntryId) {
        for id in self.group_of(id) {
            self.remove_entry(id);
        }
    }

    /// Focuses one entry (Preview follows) without touching the selection set.
    pub(crate) fn focus_entry(&mut self, id: EntryId) {
        if let Some(entry) = self.schedule.get(id) {
            let scripture = entry.scripture.clone();
            self.selected_entry = Some(id);
            self.selected_song = Some(entry.version);
            self.item_slides.forget_choice();
            self.media_items.forget_shown();
            self.live_on_load = None;
            self.live_entry_on_load = None;
            self.schedule_message = None;
            // A scripture item carries its own verses: Preview shows them
            // at once, with no library read.
            if let Some(snapshot) = scripture {
                self.selected_song = None;
                self.preview_snapshot(id, &snapshot);
                self.name_preview();
            }
        }
    }

    /// Plain click or keyboard selection: this entry alone.
    pub(crate) fn select_entry(&mut self, id: EntryId) {
        if self.schedule.get(id).is_some() {
            self.focus_entry(id);
            self.view.anchor = Some(id);
            self.view.selected.clear();
            self.view.selected.insert(id);
        }
    }

    /// Down/Up (`extend`: Shift+Down/Up). Stops at either end; provisional
    /// (EasyWorship unobserved).
    pub(crate) fn step_schedule(&mut self, forward: bool, extend: bool) {
        match self.schedule.neighbor(self.selected_entry, forward) {
            Some(id) if extend => self.extend_to(id),
            Some(id) => self.select_entry(id),
            None if self.schedule.entries().is_empty() => {
                self.schedule_message = Some(t!(Msg::ScheduleEmpty).into());
            }
            None => {}
        }
    }

    pub(crate) fn remove_selected(&mut self) {
        match self.selected_entry {
            Some(id) => self.remove_group(id),
            None => self.schedule_message = Some(t!(Msg::SelectScheduleItem).into()),
        }
    }

    /// Switches the previewed schedule entry to its song's next arrangement.
    /// Only the entry changes: not the library song, other entries or Live.
    pub(crate) fn cycle_arrangement(&mut self) {
        let target = self.preview.as_ref().and_then(|item| {
            let entry = item.entry.filter(|id| self.selected_entry == Some(*id))?;
            (item.arrangements.len() > 1).then_some((entry, item))
        });
        let Some((entry, item)) = target else {
            self.schedule_message = Some(t!(Msg::ArrangementPickItem).into());
            return;
        };
        let current = item.chosen_index();
        let next = item.arrangements[(current + 1) % item.arrangements.len()].0;
        self.schedule.set_arrangement(entry, Some(next));
        self.schedule_message = None;
    }

    /// The Preview toolbar button naming the entry's arrangement.
    pub(crate) fn arrangement_button(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let item = self.preview.as_ref()?;
        item.entry.filter(|id| self.selected_entry == Some(*id))?;
        (item.arrangements.len() > 1).then_some(())?;
        let index = item.chosen_index();
        let label = t!(
            Msg::ArrangementButton,
            name = item.arrangements[index].1,
            number = index + 1,
            count = item.arrangements.len()
        );
        let button = self.button(Control::Arrangement, "preview-arrangement", label, cx);
        Some(pane_tool(button).into_any_element())
    }

    pub(crate) fn queue(&mut self, command: storage::Command, request: Request) -> bool {
        if self.queued.is_some() || self.schedule_request() {
            self.schedule_message = Some(t!(Msg::WaitScheduleBusy).into());
            return false;
        }
        self.queued = Some((command, request));
        true
    }

    pub(crate) fn schedule_request(&self) -> bool {
        self.schedule_busy()
    }

    /// Quit and window-close guard: unsaved schedule changes are confirmed
    /// first, and a save in progress finishes before the window closes.
    /// An open import preview (reading, checking, review or commit) is
    /// finished or cancelled first: its state lives in that dialog, and an
    /// Unsaved prompt must never replace it (UNOBSERVED best guess,
    /// EW8-OBS-IMP-7, PP-IMPF-09).
    pub(crate) fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.song_import.holds_dialog() {
            let message: String = t!(Msg::ImportQuitBlocked).into();
            if self.dialog == Some(Dialog::ImportSongs) {
                self.song_import.quit_note = Some(message);
            } else {
                self.song_message = Some((message, true));
            }
        } else if self.presentation_running() {
            // Quitting now would leave PowerPoint and its export behind.
            self.dialog_message = Some(t!(Msg::ImportQuitBlocked).into());
        } else if self.saving_file() {
            self.schedule_message = Some(t!(Msg::SavingWaitDone).into());
        } else if self.bundles.running() {
            // Cancel is on the working dialog; nothing half-written stays.
            self.schedule_message = Some(t!(Msg::BundleBusy).into());
        } else if self.item_words_wait(cx) {
            // Stored first, they are part of what is saved next.
        } else if self.schedule.is_dirty() && !self.close_waits_for_items() {
            self.open_dialog(Dialog::Unsaved(Then::Quit), window, cx);
        } else {
            return self.allow_close(window, cx);
        }
        if self.dialog != Some(Dialog::Unsaved(Then::Quit)) {
            self.cancel_close_request();
        }
        cx.notify();
        false
    }

    /// Shift+F10 or the menu key on a row: the menu opens under it.
    fn item_menu_from_keys(
        &mut self,
        index: usize,
        id: EntryId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_entry_selected(id) {
            self.select_entry(id);
        }
        let bounds = self.view.scroll.bounds();
        let rows = self.schedule.entries().iter().take(index + 1);
        let above: f32 = rows.clone().take(index).map(|e| self.slides_h(e.id)).sum();
        let view = self.items_view();
        let bottom: f32 = above + rows.map(|entry| row_h(view, entry)).sum::<f32>();
        let under = bounds.top() + self.view.scroll.offset().y + px(bottom);
        let at = point(bounds.left() + px(16.), under.min(bounds.bottom()));
        let origin = self.schedule_rows.get(index).cloned();
        self.open_item_menu(ItemMenu::new(Some(id), at), origin, window, cx);
    }

    /// The chosen size of the pictures, as far as the list has room for it.
    pub(crate) fn items_view(&self) -> ItemsView {
        match self.settings.current.schedule_view {
            ItemsView::Medium | ItemsView::Large if self.view.narrow => ItemsView::Small,
            view => view,
        }
    }

    pub(crate) fn schedule_pane(&mut self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        self.view.narrow = width < NARROW;
        let narrow = self.view.narrow;
        let count = self.schedule.entries().len();
        while self.schedule_rows.len() < count {
            let index = self.schedule_rows.len() as isize;
            self.schedule_rows.push(
                cx.focus_handle()
                    .tab_index(SCHEDULE_TAB_INDEX + index)
                    .tab_stop(true),
            );
        }
        let confirmed = self.output.as_ref().and_then(|o| match o.live() {
            LiveState::Confirmed(version) => Some(version),
            LiveState::Unknown => None,
        });
        // Marked only once the renderer acknowledged a slide of this entry.
        let on_screen = self
            .live_index(confirmed)
            .and(self.live.as_ref())
            .and_then(|item| item.entry);
        let header = match self.schedule.name() {
            Some(name) => t!(Msg::ScheduleTitled, title = name),
            None => t!(Msg::PaneSchedule).into(),
        };
        let dirty = self.schedule.is_dirty();
        let idle = self.selected_entry.is_none();
        if !cx.has_active_drag() {
            self.view.drop_before = None;
            self.view.drop_onto = None;
        }
        let (drop_at, drop_onto) = (self.view.drop_before, self.view.drop_onto);
        let chosen = self.view.selected.len();
        let slides = self.open_rows(on_screen, confirmed, cx);
        let view = self.items_view();
        let rows = self
            .schedule
            .entries()
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let id = entry.id;
                let title = shown_title(entry.name());
                let note = shows_note(view, entry).then(|| entry.note().to_owned());
                let selected = self.is_entry_selected(id);
                let drag_title = if selected && chosen > 1 {
                    format!("{title} (+{})", chosen - 1)
                } else {
                    title.clone()
                };
                div()
                    .id(("schedule-item", index))
                    .debug_selector(move || format!("schedule-item-{index}"))
                    .role(Role::ListItem)
                    .aria_label(title.clone())
                    .when_some(note.clone(), |d, note| d.aria_description(note))
                    .aria_selected(selected)
                    .aria_position_in_set(index)
                    .aria_size_of_set(count)
                    .aria_expanded(self.is_item_open(id))
                    .accessibility_id(format!("schedule-item-{index}"))
                    .track_focus(&self.schedule_rows[index])
                    .key_context("SelaControl SelaScheduleRow")
                    .flex_shrink_0()
                    .relative()
                    .h(px(row_h(view, entry)))
                    .px(px(PANE_PAD_X))
                    .flex()
                    .items_center()
                    .gap(px(ROW_GAP))
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .cursor_pointer()
                    .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                    .drag_over::<SongDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
                    .when(drop_onto == Some(index), |d| {
                        d.drag_over::<MediaDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
                    })
                    .drag_over::<EntryDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        window.prevent_default();
                        this.select_entry(id);
                        cx.notify();
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_))
                                || event.is_right_click()
                            {
                                return;
                            }
                            this.schedule_rows[index].focus(window, cx);
                            let keys = event.modifiers();
                            if keys.shift {
                                this.extend_to(id);
                            } else if keys.secondary() {
                                this.toggle_entry(id);
                            } else {
                                this.select_entry(id);
                                if event.click_count() >= 2 {
                                    this.entry_to_live(id);
                                }
                            }
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            if !this.is_entry_selected(id) {
                                this.select_entry(id);
                            }
                            // The menu takes the keys and the focus, not the row
                            // (SC2-FOCUS-02).
                            window.prevent_default();
                            cx.stop_propagation();
                            let origin = this.schedule_rows.get(index).cloned();
                            let menu = ItemMenu::new(Some(id), event.position);
                            this.open_item_menu(menu, origin, window, cx);
                        }),
                    )
                    .on_action(cx.listener(move |this, _: &OpenItemMenu, window, cx| {
                        this.item_menu_from_keys(index, id, window, cx);
                    }))
                    .on_action(cx.listener(move |this, _: &MenuOpenSub, _, cx| {
                        this.open_item(id, true);
                        cx.notify();
                    }))
                    .on_action(cx.listener(move |this, _: &MenuCloseSub, _, cx| {
                        this.open_item(id, false);
                        cx.notify();
                    }))
                    .on_action(cx.listener(|this, _: &CutItems, _, cx| {
                        this.cut_items(cx);
                        cx.notify();
                    }))
                    .on_action(cx.listener(|this, _: &PasteItems, _, cx| {
                        this.paste_items(cx);
                        cx.notify();
                    }))
                    .on_action(cx.listener(|this, _: &SelectAllItems, _, cx| {
                        this.select_all_entries();
                        cx.notify();
                    }))
                    .on_drag(EntryDrag(id), move |_, grabbed, _, cx| {
                        let text = drag_title.clone().into();
                        cx.new(|_| DragLabel { text, grabbed })
                    })
                    // Dropping a library song on a row inserts it before the row.
                    .on_drop(cx.listener(move |this, drag: &SongDrag, _, cx| {
                        this.drop_songs(index, drag);
                        cx.notify();
                    }))
                    .on_drop(cx.listener(move |this, drag: &MediaDrag, window, cx| {
                        this.release_media(drag, index, window.modifiers().control);
                        cx.notify();
                    }))
                    .drag_over::<ThemeDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
                    .on_drop(cx.listener(move |this, drag: &ThemeDrag, _, cx| {
                        this.theme_to_item(&drag.0, id, None);
                        cx.notify();
                    }))
                    .on_drop(cx.listener(move |this, drag: &EntryDrag, window, cx| {
                        this.release_entry(drag.0, index, window.modifiers().control);
                        cx.notify();
                    }))
                    .when(drop_at == Some(index), |d| d.child(drop_line()))
                    .child(self.item_arrow(index, id, cx))
                    .child(
                        div()
                            .w(px(18.))
                            .flex_shrink_0()
                            .text_size(px(TEXT_CAPTION))
                            .text_color(rgb(MUTED))
                            .child(format!("{}", index + 1)),
                    )
                    .children(self.item_picture(entry))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(title))
                            .children(note.map(|note| {
                                div()
                                    .debug_selector(move || format!("schedule-note-{index}"))
                                    .truncate()
                                    .italic()
                                    .text_size(px(TEXT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .child(note)
                            })),
                    )
                    .when(on_screen == Some(id), |d| {
                        d.child(
                            div()
                                .debug_selector(|| "schedule-live-marker".into())
                                .flex_shrink_0()
                                .text_size(px(TEXT_CAPTION))
                                .text_color(rgb(ON_SCREEN_TEXT))
                                .child(if narrow {
                                    "●"
                                } else {
                                    t!(Msg::ScheduleLiveMarker)
                                }),
                        )
                    })
            })
            .collect::<Vec<_>>();
        let rows = rows
            .into_iter()
            .zip(slides)
            .flat_map(|(row, slides)| std::iter::once(row.into_any_element()).chain(slides))
            .collect::<Vec<_>>();
        div()
            .debug_selector(|| "Schedule".into())
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .h(px(PANE_HEADER_H))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(ROW_GAP))
                    .px(px(PANE_PAD_X))
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(CHROME))
                    .child(
                        div()
                            .id("schedule-title")
                            .debug_selector(|| "schedule-title".into())
                            .role(Role::Heading)
                            .aria_label(header.clone())
                            .accessibility_id("schedule-title")
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(header),
                    )
                    .when(dirty, |d| {
                        d.child(
                            div()
                                .id("schedule-unsaved")
                                .debug_selector(|| "schedule-unsaved".into())
                                .role(Role::Label)
                                .aria_label(t!(Msg::ScheduleUnsaved))
                                .accessibility_id("schedule-unsaved")
                                .flex_shrink_0()
                                .text_size(px(TEXT_CAPTION))
                                .text_color(rgb(MUTED))
                                .child(if narrow {
                                    "•"
                                } else {
                                    t!(Msg::ScheduleUnsaved)
                                }),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        div().flex().flex_shrink_0().mr(px(-SPACE_S)).children(
                            [
                                (
                                    Control::ScheduleView,
                                    "schedule-view",
                                    t!(Msg::ScheduleViewButton),
                                    icons::VIEW,
                                ),
                                (
                                    Control::ScheduleMore,
                                    "schedule-more",
                                    t!(Msg::ScheduleMoreButton),
                                    icons::MORE,
                                ),
                            ]
                            .map(|(control, id, label, icon)| {
                                self.icon_button(control, id, label, Look::Plain, icon, cx)
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .id("schedule-list")
                    .debug_selector(|| "schedule-list".into())
                    .role(Role::List)
                    .aria_label(t!(Msg::PaneSchedule))
                    .accessibility_id("schedule-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.view.scroll)
                    .flex()
                    .flex_col()
                    .bg(rgb(SURFACE))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            window.prevent_default();
                            let menu = ItemMenu::new(None, event.position);
                            let origin = this.controls[Control::ScheduleMore].clone();
                            this.open_item_menu(menu, Some(origin), window, cx);
                        }),
                    )
                    .drag_over::<SongDrag>(|s, _, _, _| s.bg(rgb(DROP_TARGET)))
                    .drag_over::<MediaDrag>(|s, _, _, _| s.bg(rgb(DROP_TARGET)))
                    .on_drag_move::<EntryDrag>(cx.listener(
                        |this, event: &DragMoveEvent<EntryDrag>, window, cx| {
                            let onto = match event.event.modifiers.control {
                                true => Onto::Row,
                                false => Onto::Never,
                            };
                            this.drag_over_list(event, onto, window, cx);
                        },
                    ))
                    .on_drag_move::<MediaDrag>(cx.listener(
                        |this, event: &DragMoveEvent<MediaDrag>, window, cx| {
                            let onto = Onto::media(event.event.modifiers.control);
                            this.drag_over_list(event, onto, window, cx);
                        },
                    ))
                    // Only to scroll: each row takes a theme itself.
                    .on_drag_move::<ThemeDrag>(cx.listener(
                        |this, event: &DragMoveEvent<ThemeDrag>, window, cx| {
                            this.drag_over_list(event, Onto::Row, window, cx);
                        },
                    ))
                    .on_drop(cx.listener(|this, drag: &SongDrag, _, cx| {
                        this.drop_songs(usize::MAX, drag);
                        cx.notify();
                    }))
                    .on_drop(cx.listener(|this, drag: &MediaDrag, window, cx| {
                        this.release_media(drag, usize::MAX, window.modifiers().control);
                        cx.notify();
                    }))
                    .on_drop(cx.listener(|this, drag: &EntryDrag, _, cx| {
                        let before = this.drop_indicator().unwrap_or(usize::MAX);
                        this.drop_entries(drag.0, before);
                        cx.notify();
                    }))
                    .when(rows.is_empty(), |d| {
                        d.items_center()
                            .justify_center()
                            .p(px(PANE_PAD_X))
                            .text_color(rgb(MUTED))
                            .text_center()
                            .child(t!(Msg::ScheduleEmptyHint))
                    })
                    .children(rows)
                    .when(drop_at == Some(count), |d| {
                        d.child(div().relative().flex_shrink_0().child(drop_line()))
                    }),
            )
            .children(self.schedule_note().map(|message| {
                div()
                    .debug_selector(|| "schedule-message".into())
                    .flex_shrink_0()
                    .px(px(PANE_PAD_X))
                    .py_1()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(MUTED))
                    .truncate()
                    .child(message)
            }))
            .children(self.autosave_footer())
            .when(self.assets.needs_review(), |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .px_1()
                        .border_t_1()
                        .border_color(rgb(BORDER))
                        .child(self.button(
                            Control::ReviewFiles,
                            "review-files",
                            t!(Msg::PreflightReview),
                            cx,
                        )),
                )
            })
            .child(
                div()
                    .h(px(STATUS_BAR_H))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .px_1()
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(CHROME))
                    .children(
                        [
                            (Control::MoveUp, "schedule-up", t!(Msg::ButtonUp)),
                            (Control::MoveDown, "schedule-down", t!(Msg::ButtonDown)),
                            (
                                Control::RemoveItem,
                                "schedule-remove",
                                t!(Msg::ButtonRemove),
                            ),
                        ]
                        .map(|(index, id, label)| {
                            self.button(index, id, label, cx)
                                .px_2()
                                .when(idle, |d| d.text_color(rgb(DISABLED)))
                        }),
                    ),
            )
    }
}
