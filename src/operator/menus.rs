use super::controls::menu_surface;
use super::item_edit::{ItemMenu, item_menu_controls};
use super::*;
use sela::settings::WindowView;

actions!(
    operator,
    [
        OpenSongMenu,
        MenuNext,
        MenuPrevious,
        MenuConfirm,
        MenuDismiss,
        OpenFileMenu,
        OpenEditMenu,
        OpenLiveMenu,
        OpenProfilesMenu,
        OpenViewMenu,
        OpenHelpMenu,
        BarMenuLeft,
        BarMenuRight,
        MenuOpenSub,
        MenuCloseSub,
        OpenItemMenu,
        CutItems,
        PasteItems,
        SelectAllItems
    ]
);

/// Songs row context menu entries, in the EW8-OBS-021 order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SongItem {
    NewSong,
    EditSong,
    Delete,
    UpdateSchedule,
    SortBy,
    Refresh,
}

pub(crate) const SONG_MENU: [SongItem; 6] = [
    SongItem::NewSong,
    SongItem::EditSong,
    SongItem::Delete,
    SongItem::UpdateSchedule,
    SongItem::SortBy,
    SongItem::Refresh,
];

impl SongItem {
    pub(crate) fn label(self) -> &'static str {
        t!(match self {
            Self::NewSong => Msg::MenuNewSong,
            Self::EditSong => Msg::MenuEditSong,
            Self::Delete => Msg::MenuDelete,
            Self::UpdateSchedule => Msg::MenuUpdateSchedule,
            Self::SortBy => Msg::MenuSortBy,
            Self::Refresh => Msg::MenuRefresh,
        })
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::NewSong => "song-menu-new",
            Self::EditSong => "song-menu-edit",
            Self::Delete => "song-menu-delete",
            Self::UpdateSchedule => "song-menu-update",
            Self::SortBy => "song-menu-sort",
            Self::Refresh => "song-menu-refresh",
        }
    }

    /// Update items in Schedule needs a schedule with items (EW8-OBS-061).
    pub(crate) fn enabled(self, schedule_items: usize) -> bool {
        match self {
            Self::UpdateSchedule => schedule_items > 0,
            _ => true,
        }
    }
}

/// One line of the open Songs menu. The Sort by choices follow their item
/// in place, because a flyout cannot be positioned reliably at a window edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SongLine {
    Item(SongItem),
    Sort(SongSort),
    Descending(bool),
}

pub(crate) fn song_menu_lines(sort_open: bool) -> Vec<SongLine> {
    let mut lines = Vec::new();
    for item in SONG_MENU {
        lines.push(SongLine::Item(item));
        if item == SongItem::SortBy && sort_open {
            lines.extend(SongSort::ALL.map(SongLine::Sort));
            lines.extend([SongLine::Descending(false), SongLine::Descending(true)]);
        }
    }
    lines
}

impl SongLine {
    fn label(self) -> &'static str {
        match self {
            Self::Item(item) => item.label(),
            Self::Sort(SongSort::Title) => t!(Msg::MenuSortTitle),
            Self::Sort(SongSort::Author) => t!(Msg::MenuSortAuthor),
            Self::Sort(SongSort::Copyright) => t!(Msg::MenuSortCopyright),
            Self::Sort(SongSort::Administrator) => t!(Msg::MenuSortAdministrator),
            Self::Sort(SongSort::SongNumber) => t!(Msg::MenuSortSongNumber),
            Self::Sort(SongSort::Modified) => t!(Msg::MenuSortModified),
            Self::Descending(false) => t!(Msg::MenuSortAscending),
            Self::Descending(true) => t!(Msg::MenuSortDescending),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Item(item) => item.id(),
            Self::Sort(SongSort::Title) => "song-sort-title",
            Self::Sort(SongSort::Author) => "song-sort-author",
            Self::Sort(SongSort::Copyright) => "song-sort-copyright",
            Self::Sort(SongSort::Administrator) => "song-sort-administrator",
            Self::Sort(SongSort::SongNumber) => "song-sort-song-number",
            Self::Sort(SongSort::Modified) => "song-sort-modified",
            Self::Descending(false) => "song-sort-ascending",
            Self::Descending(true) => "song-sort-descending",
        }
    }

    fn enabled(self, schedule_items: usize) -> bool {
        match self {
            Self::Item(item) => item.enabled(schedule_items),
            _ => true,
        }
    }

    fn checked(self, order: SongOrder) -> bool {
        match self {
            Self::Item(_) => false,
            Self::Sort(sort) => order.sort == sort,
            Self::Descending(descending) => order.descending == descending,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SongMenu {
    pub(crate) version: Version,
    position: Point<Pixels>,
    /// Keyboard highlight; the pointer uses hover styling only.
    pub(crate) highlight: Option<usize>,
    /// The Sort by choices are shown.
    pub(crate) sort_open: bool,
}

impl Operator {
    /// Right-click (`position`) or Shift+F10 / Menu key (`None`) on a Songs
    /// row: selects the row like a click and opens its context menu.
    pub(crate) fn open_song_menu(
        &mut self,
        index: usize,
        position: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() {
            return;
        }
        let Some((version, _)) = self.songs().get(index).cloned() else {
            return;
        };
        // A right-click inside a multi-selection keeps it.
        if !(position.is_some() && self.is_song_selected(version)) {
            self.select_song(index, cx);
        }
        let keyboard = position.is_none();
        let position = position.unwrap_or_else(|| {
            let state = self.song_scroll.0.borrow();
            let bounds = state.base_handle.bounds();
            let top = bounds.origin.y + state.base_handle.offset().y;
            let row_bottom = top + px((index + 1) as f32 * super::resources::SONG_ROW_H);
            point(
                bounds.origin.x + px(16.),
                row_bottom.clamp(bounds.origin.y, bounds.bottom_left().y),
            )
        });
        self.new_menu = false;
        self.item_menu = None;
        self.media_menu = None;
        self.bar_menu = None;
        self.song_message = None;
        self.song_menu = Some(SongMenu {
            version,
            position,
            highlight: keyboard.then_some(0),
            sort_open: false,
        });
        self.song_menu_focus.focus(window, cx);
        cx.notify();
    }

    /// Closes the Songs menu; keyboard focus returns to the song's row.
    pub(crate) fn dismiss_song_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.song_menu.take() else {
            return;
        };
        if self.song_menu_focus.is_focused(window) {
            match self.song_index_of(menu.version) {
                Some(index) => {
                    self.song_scroll
                        .scroll_to_item(index, ScrollStrategy::Nearest);
                    self.focus_song_row(index, window, cx);
                }
                None => self.focus.focus(window, cx),
            }
        }
        cx.notify();
    }

    /// Up/Down (and Tab) move the highlight over enabled items, wrapping.
    pub(crate) fn move_song_highlight(&mut self, forward: bool, cx: &mut Context<Self>) {
        let items = self.schedule.entries().len();
        let Some(menu) = &mut self.song_menu else {
            return;
        };
        let lines = song_menu_lines(menu.sort_open);
        let count = lines.len();
        let mut next = menu.highlight;
        for _ in 0..count {
            let index = match next {
                None if forward => 0,
                None => count - 1,
                Some(index) if forward => (index + 1) % count,
                Some(index) => (index + count - 1) % count,
            };
            next = Some(index);
            if lines[index].enabled(items) {
                break;
            }
        }
        menu.highlight = next;
        cx.notify();
    }

    /// Right opens the Sort by choices from their item; Left closes them.
    pub(crate) fn set_song_sort_open(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.song_menu else {
            return;
        };
        let sort_at = SONG_MENU.iter().position(|i| *i == SongItem::SortBy);
        if open && menu.highlight == sort_at {
            menu.sort_open = true;
            menu.highlight = sort_at.map(|i| i + 1);
        } else if !open && menu.sort_open {
            menu.sort_open = false;
            menu.highlight = sort_at;
        }
        cx.notify();
    }

    pub(crate) fn choose_song_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.song_menu else {
            return;
        };
        let Some(line) = song_menu_lines(menu.sort_open).get(index).copied() else {
            return;
        };
        if !line.enabled(self.schedule.entries().len()) {
            return;
        }
        let item = match line {
            SongLine::Item(SongItem::SortBy) => {
                if let Some(menu) = &mut self.song_menu {
                    menu.sort_open = !menu.sort_open;
                    menu.highlight = Some(index);
                }
                cx.notify();
                return;
            }
            SongLine::Item(item) => item,
            SongLine::Sort(sort) => {
                self.set_song_order(
                    SongOrder {
                        sort,
                        ..self.song_order
                    },
                    window,
                    cx,
                );
                return;
            }
            SongLine::Descending(descending) => {
                self.set_song_order(
                    SongOrder {
                        descending,
                        ..self.song_order
                    },
                    window,
                    cx,
                );
                return;
            }
        };
        self.dismiss_song_menu(window, cx);
        match item {
            SongItem::NewSong => self.open_editor(None, cx),
            SongItem::EditSong => self.open_editor(Some(menu.version), cx),
            SongItem::Delete => self.ask_delete_song(menu.version, window, cx),
            SongItem::Refresh => self.catalog_stale = true,
            SongItem::UpdateSchedule => self.begin_update_scan(),
            SongItem::SortBy => {}
        }
        cx.notify();
    }

    /// Applies and remembers a new Songs order; the list reloads from the
    /// storage worker.
    fn set_song_order(&mut self, order: SongOrder, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_song_menu(window, cx);
        if order != self.song_order {
            self.song_order = order;
            self.update_recent(RecentChange::SongOrder(order));
            self.catalog_stale = true;
            self.song_scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    /// The Songs row context menu, drawn above the panes and kept inside the
    /// window (`deferred` + `anchored`, as in GPUI's popover example).
    pub(crate) fn song_menu_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let menu = self
            .song_menu
            .filter(|_| self.tab == 0 && !self.collapsed)?;
        let schedule_items = self.schedule.entries().len();
        let order = self.song_order;
        let picked = self.picked_collection().is_some();
        let items = song_menu_lines(menu.sort_open)
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let enabled = item.enabled(schedule_items);
                let checked = item.checked(order);
                let nested = !matches!(item, SongLine::Item(_));
                let label = match item {
                    SongLine::Item(SongItem::Delete) if picked => t!(Msg::MenuRemove),
                    item => item.label(),
                };
                div()
                    .id(item.id())
                    .debug_selector(move || item.id().into())
                    .role(Role::MenuItem)
                    .aria_label(label)
                    .accessibility_id(item.id())
                    .when(!enabled, mark_disabled)
                    .when(nested, |d| {
                        d.role(Role::MenuItemCheckBox).aria_toggled(if checked {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                    })
                    .h(px(CONTROL_H))
                    .px(px(MENU_ITEM_PAD_X))
                    .when(nested, |d| d.pl(px(MENU_ITEM_PAD_X + 16.)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .rounded(px(RADIUS))
                    .text_color(rgb(if enabled { TEXT } else { DISABLED }))
                    .when(enabled, |d| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(rgb(HOVER)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_song_item(index, window, cx);
                            }))
                    })
                    .when(menu.highlight == Some(index), |d| {
                        d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT))
                    })
                    .child(label)
                    .when(checked, |d| d.child("\u{2713}"))
            })
            .collect::<Vec<_>>();
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        menu_surface()
                            .id("song-menu")
                            .debug_selector(|| "song-menu".into())
                            .role(Role::Menu)
                            .aria_label(t!(Msg::A11ySongMenu))
                            .accessibility_id("song-menu")
                            .track_focus(&self.song_menu_focus)
                            .key_context("SelaSongMenu")
                            .occlude()
                            .min_w(px(220.))
                            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                                this.dismiss_song_menu(window, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuNext, _, cx| {
                                this.move_song_highlight(true, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuPrevious, _, cx| {
                                this.move_song_highlight(false, cx);
                            }))
                            // Tab stays inside the open menu.
                            .on_action(cx.listener(|this, _: &FocusNext, _, cx| {
                                this.move_song_highlight(true, cx);
                            }))
                            .on_action(cx.listener(|this, _: &FocusPrevious, _, cx| {
                                this.move_song_highlight(false, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuOpenSub, _, cx| {
                                this.set_song_sort_open(true, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuCloseSub, _, cx| {
                                this.set_song_sort_open(false, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuConfirm, window, cx| {
                                if let Some(index) = this.song_menu.and_then(|m| m.highlight) {
                                    this.choose_song_item(index, window, cx);
                                }
                            }))
                            .on_action(cx.listener(|this, _: &MenuDismiss, window, cx| {
                                this.dismiss_song_menu(window, cx);
                            }))
                            .children(items),
                    ),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}

// ---------------------------------------------------------------------------
// New, Schedule item and image popup menus (SC2-FOCUS-02). Like the Songs
// menu they are modal for the keyboard while open: the operator root drops
// `SelaShow` (so show keys, row keys and Ctrl+Delete are inert), a
// right-click menu takes the focus, Up/Down and Tab stay inside it, and Esc
// closes it with focus back where it came from.

/// Items of each popup menu, in order.
const NEW_MENU_ITEMS: [Control; 3] = [
    Control::NewSongItem,
    Control::NewPresentationItem,
    Control::NewSchedule,
];
/// EasyWorship's order; what Sela has not is left out (EW8-OBS-118).
const PRESENTATION_MENU_ITEMS: [Control; 5] = [
    Control::PresentationMenuNew,
    Control::PresentationMenuEdit,
    Control::PresentationMenuImport,
    Control::PresentationMenuDelete,
    Control::PresentationMenuUpdate,
];
/// The order of EW8-OBS-100.
const IMAGE_MENU_ITEMS: [Control; 9] = [
    Control::MediaMenuImport,
    Control::MediaMenuProperties,
    Control::MediaMenuSongTheme,
    Control::MediaMenuScriptureTheme,
    Control::MediaMenuPresentationTheme,
    Control::ImageMenuLogo,
    Control::MediaMenuDelete,
    Control::MediaMenuLocation,
    Control::MediaMenuRefresh,
];
const VIDEO_MENU_ITEMS: [Control; 8] = [
    Control::MediaMenuImport,
    Control::MediaMenuProperties,
    Control::MediaMenuSongTheme,
    Control::MediaMenuScriptureTheme,
    Control::MediaMenuPresentationTheme,
    Control::MediaMenuDelete,
    Control::MediaMenuLocation,
    Control::MediaMenuRefresh,
];
/// The + button of the collections has the first two (EW8-OBS-088).
const COLLECTION_MENU_ITEMS: [Control; 4] = [
    Control::CollectionNewFolder,
    Control::CollectionNew,
    Control::CollectionEdit,
    Control::CollectionDelete,
];

impl Operator {
    /// A New, Schedule item or (shown) image popup menu is open.
    pub(crate) fn popup_menu_open(&self) -> bool {
        self.new_menu
            || self.item_menu.is_some()
            || self.media_menu_shown().is_some()
            || self.collections.menu.is_some()
            || self.scripture.naming.menu.is_some()
            || self.presentations.menu.is_some()
    }

    /// Drawn only on the Media tab of open Resources.
    pub(crate) fn media_menu_shown(&self) -> Option<Point<Pixels>> {
        self.media_menu.filter(|_| self.tab == 2 && !self.collapsed)
    }

    /// The items of the open popup menu that can be chosen.
    pub(crate) fn popup_items(&self) -> Vec<Control> {
        if self.item_menu.is_some() {
            return self.item_menu_choices();
        }
        let items: &[Control] = if self.collections.menu.is_some() {
            if self.collection_menu_on_row() {
                &COLLECTION_MENU_ITEMS
            } else {
                &COLLECTION_MENU_ITEMS[..2]
            }
        } else if self.media_menu_shown().is_some() {
            match self.video.category {
                super::video::Category::Images => &IMAGE_MENU_ITEMS,
                super::video::Category::Videos => &VIDEO_MENU_ITEMS,
            }
        } else if self.scripture.naming.menu.is_some() {
            &[Control::BibleName]
        } else if self.presentations.menu.is_some() {
            &PRESENTATION_MENU_ITEMS
        } else if self.new_menu {
            &NEW_MENU_ITEMS
        } else {
            &[]
        };
        items.to_vec()
    }

    /// Opens a menu of the Schedule with focus on its first item, and gives
    /// that back to `origin`.
    pub(crate) fn open_item_menu(
        &mut self,
        menu: ItemMenu,
        origin: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_menu = false;
        self.media_menu = None;
        self.item_menu = Some(menu);
        self.popup_origin = origin;
        if let Some(first) = self.popup_items().first() {
            self.controls[*first].focus(window, cx);
        }
        cx.notify();
    }

    /// Opens the menu of a row of the Media tab with focus on its first item.
    pub(crate) fn open_media_menu(
        &mut self,
        row: FocusHandle,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_menu = false;
        self.item_menu = None;
        self.media_menu = Some(position);
        self.popup_origin = Some(row);
        self.controls[Control::MediaMenuImport].focus(window, cx);
        cx.notify();
    }

    /// Toolbar New ▾: opens or closes the New menu; focus stays on the
    /// button, Tab reaches the items. Keyboard activation always toggles: a
    /// swallow left by a press that never completed a click is dropped here
    /// (SC2-FOCUS-03).
    pub(crate) fn toggle_new_menu(&mut self) {
        self.bar_menu = None;
        self.new_menu_swallow_click = false;
        self.new_menu_closed_at = None;
        self.new_menu = !self.new_menu;
        if self.new_menu {
            self.item_menu = None;
            self.media_menu = None;
            self.popup_origin = Some(self.controls[Control::NewMenu].clone());
        }
    }

    /// A left press on the New button: when the same press just closed the
    /// menu from outside, the click that follows must not reopen it. Every
    /// press replaces the previous verdict, so it never outlives its click.
    pub(crate) fn new_button_pressed(&mut self, position: Point<Pixels>) {
        self.new_menu_swallow_click = self.new_menu_closed_at.take() == Some(position);
    }

    /// A press outside the open New menu closed it. Only a left press can be
    /// the start of a click on New ▾, so only its position is kept.
    pub(crate) fn new_menu_pressed_outside(&mut self, event: &gpui::MouseDownEvent) {
        self.new_menu_closed_at =
            (event.button == gpui::MouseButton::Left).then_some(event.position);
    }

    /// A mouse click on New ▾ whose press already closed the menu: consumed
    /// without reopening it. Only the mouse click path asks.
    pub(crate) fn swallow_new_menu_click(&mut self) -> bool {
        if !std::mem::take(&mut self.new_menu_swallow_click) {
            return false;
        }
        self.bar_menu = None;
        self.new_menu = false;
        true
    }

    /// A popup item (rendered or just closed) holds the keyboard focus.
    fn popup_item_focused(&self, window: &Window) -> bool {
        NEW_MENU_ITEMS
            .iter()
            .chain(&IMAGE_MENU_ITEMS)
            .chain(&COLLECTION_MENU_ITEMS)
            .chain(&[Control::BibleName])
            .chain(&PRESENTATION_MENU_ITEMS)
            .copied()
            .chain(item_menu_controls())
            .any(|c| self.controls[c].is_focused(window))
    }

    /// The focus a dialog or the menu bar returns to: a popup item that is
    /// closing gives way to the row or button that opened its menu.
    pub(crate) fn focus_to_return(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        if self.popup_item_focused(window) {
            self.popup_origin.clone()
        } else {
            window.focused(cx)
        }
    }

    /// Closes every popup menu. With `refocus` (Esc, a menu choice) focus
    /// returns to the menu's origin; otherwise (a press elsewhere) only a
    /// focus left on a vanished popup item does.
    pub(crate) fn dismiss_popup_menus(
        &mut self,
        refocus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.popup_menu_open();
        self.new_menu = false;
        self.item_menu = None;
        self.media_menu = None;
        self.collections.menu = None;
        self.scripture.naming.menu = None;
        self.presentations.menu = None;
        if (open && refocus) || self.popup_item_focused(window) {
            match self.popup_origin.clone() {
                Some(origin) => origin.focus(window, cx),
                None => self.focus.focus(window, cx),
            }
        }
        cx.notify();
    }

    /// Up/Down (and Tab in the right-click menus) move among a popup's items,
    /// wrapping.
    pub(crate) fn move_popup_focus(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.popup_items();
        if items.is_empty() {
            return;
        }
        let count = items.len();
        let next = match items
            .iter()
            .position(|c| self.controls[*c].is_focused(window))
        {
            None if forward => 0,
            None => count - 1,
            Some(index) if forward => (index + 1) % count,
            Some(index) => (index + count - 1) % count,
        };
        self.controls[items[next]].focus(window, cx);
        self.scroll_to_choice(items[next]);
        cx.notify();
    }
}

// ---------------------------------------------------------------------------
// Main menu bar (M1-02/M1-03): File, Edit, Live, Profiles, View, Help in the
// observed EW 8.0.49 order (EW8-OBS-010/053). GPUI app menus are macOS-only
// (zed rev a846890 gpui/src/app.rs set_menus), so this is an in-window menu
// bar with deferred+anchored popups like crates/gpui/examples/popover.rs.

/// Top-level menus in the observed EW 8.0.49 order (EW8-OBS-010).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TopMenu {
    File,
    Edit,
    Live,
    Profiles,
    View,
    Help,
}

pub(crate) const TOP_MENUS: [TopMenu; 6] = [
    TopMenu::File,
    TopMenu::Edit,
    TopMenu::Live,
    TopMenu::Profiles,
    TopMenu::View,
    TopMenu::Help,
];

impl TopMenu {
    fn label(self) -> &'static str {
        t!(match self {
            TopMenu::File => Msg::BarFile,
            TopMenu::Edit => Msg::BarEdit,
            TopMenu::Live => Msg::BarLive,
            TopMenu::Profiles => Msg::BarProfiles,
            TopMenu::View => Msg::BarView,
            TopMenu::Help => Msg::BarHelp,
        })
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            TopMenu::File => "bar-file",
            TopMenu::Edit => "bar-edit",
            TopMenu::Live => "bar-live",
            TopMenu::Profiles => "bar-profiles",
            TopMenu::View => "bar-view",
            TopMenu::Help => "bar-help",
        }
    }

    /// Menu rows; File grows one row per recent schedule file and Profiles
    /// one per profile (EW8-OBS-077).
    fn entries(self, operator: &Operator) -> Vec<BarEntry> {
        match self {
            TopMenu::File => {
                let mut rows = Vec::with_capacity(FILE_MENU.len() + sela::settings::MAX_RECENT);
                for entry in FILE_MENU {
                    rows.push(*entry);
                    if *entry == BarEntry::Item(BarItem::OpenRecent) {
                        rows.extend(
                            (0..operator.recent_schedules().len())
                                .map(|index| BarEntry::Item(BarItem::Recent(index as u8))),
                        );
                    }
                }
                rows
            }
            TopMenu::Edit => EDIT_MENU.to_vec(),
            TopMenu::Live => LIVE_MENU.to_vec(),
            TopMenu::Profiles => (0..operator.profile_rows())
                .map(|index| BarEntry::Item(BarItem::Profile(index as u8)))
                .chain(PROFILES_MENU.iter().copied())
                .collect(),
            TopMenu::View => VIEW_MENU.to_vec(),
            TopMenu::Help => HELP_MENU.to_vec(),
        }
    }
}

const RECENT_IDS: [&str; sela::settings::MAX_RECENT] = [
    "bar-file-recent-0",
    "bar-file-recent-1",
    "bar-file-recent-2",
    "bar-file-recent-3",
    "bar-file-recent-4",
    "bar-file-recent-5",
    "bar-file-recent-6",
    "bar-file-recent-7",
    "bar-file-recent-8",
    "bar-file-recent-9",
];

static PROFILE_IDS: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
    (0..=u8::MAX)
        .map(|index| format!("bar-profiles-{index}"))
        .collect()
});

/// A menu row, or a separator between groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BarEntry {
    Separator,
    Item(BarItem),
}

/// Menu items across all six menus. The File › New ▸ submenu is flattened
/// into the popup as an inert group row followed by Song.../Schedule because
/// the popover only supports one level; later milestones may nest it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BarItem {
    NewHeader,
    NewSong,
    NewPresentation,
    NewScheduleItem,
    OpenSchedule,
    OpenRecent,
    /// One Open Recent entry, flattened under its header like File › New.
    Recent(u8),
    SaveSchedule,
    SaveScheduleAs,
    ExportStandalone,
    CloseSchedule,
    /// File › Import ▸, flattened like New ▸ (UNOBSERVED placement).
    ImportHeader,
    ImportSongs,
    ImportFolder,
    /// File › Import ▸ EasyWorship Library… (M4-07; UNOBSERVED placement).
    ImportEasyWorship,
    ReportsPrinting,
    Exit,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    Options,
    GoLive,
    GoBack,
    LogoOnLive,
    BlackOnLive,
    ClearOnLive,
    ShowLiveOutput,
    /// Sela addition (UNOBSERVED in EW8-OBS-053): restarts or stops only the
    /// stage output.
    ShowStageOutput,
    /// Sela addition (UNOBSERVED): the stage-only message line.
    StageMessage,
    /// One profile, by its place in the list.
    Profile(u8),
    ProfilesManager,
    /// Sela addition (UNOBSERVED placement, M1-13): whole-profile backup.
    BackupProfile,
    /// Sela addition (UNOBSERVED placement, M1-13): restore as a new profile.
    RestoreProfile,
    DemoData,
    Utilities,
    ResetSongs,
    RebuildSearch,
    ClearThumbnails,
    ViewPreviewLive,
    ViewCombined,
    ViewResourcePreview,
    /// Sela rows (EW has a view button on each pane): slides as text.
    PreviewText,
    LiveText,
    InterfaceColor,
    Light,
    Dark,
    HelpContents,
    GettingStarted,
    TroubleshootingLogs,
    CheckUpdates,
    BackgroundHelper,
    About,
}

impl BarItem {
    fn label(self) -> &'static str {
        t!(match self {
            BarItem::NewHeader => Msg::BarNew,
            BarItem::NewSong => Msg::BarNewSong,
            BarItem::NewPresentation => Msg::BarNewPresentation,
            BarItem::NewScheduleItem => Msg::BarNewSchedule,
            BarItem::OpenSchedule => Msg::BarOpenSchedule,
            BarItem::OpenRecent | BarItem::Recent(_) => Msg::BarOpenRecent,
            BarItem::SaveSchedule => Msg::BarSaveSchedule,
            BarItem::SaveScheduleAs => Msg::BarSaveScheduleAs,
            BarItem::ExportStandalone => Msg::BarExportStandalone,
            BarItem::CloseSchedule => Msg::BarCloseSchedule,
            BarItem::ImportHeader => Msg::BarImport,
            BarItem::ImportSongs => Msg::BarImportSongs,
            BarItem::ImportFolder => Msg::BarImportFolder,
            BarItem::ImportEasyWorship => Msg::BarImportEasyWorship,
            BarItem::ReportsPrinting => Msg::BarReportsPrinting,
            BarItem::Exit => Msg::BarExit,
            BarItem::Cut => Msg::BarCut,
            BarItem::Copy => Msg::BarCopy,
            BarItem::Paste => Msg::BarPaste,
            BarItem::Delete => Msg::BarDelete,
            BarItem::SelectAll => Msg::BarSelectAll,
            BarItem::Options => Msg::BarOptions,
            BarItem::GoLive => Msg::BarGoLive,
            BarItem::GoBack => Msg::BarGoBack,
            BarItem::LogoOnLive => Msg::BarLogoOnLive,
            BarItem::BlackOnLive => Msg::BarBlackOnLive,
            BarItem::ClearOnLive => Msg::BarClearOnLive,
            BarItem::ShowLiveOutput => Msg::BarShowLiveOutput,
            BarItem::ShowStageOutput => Msg::BarShowStageOutput,
            BarItem::StageMessage => Msg::BarStageMessage,
            BarItem::Profile(_) => Msg::BarDefault,
            BarItem::ProfilesManager => Msg::BarProfilesManager,
            BarItem::BackupProfile => Msg::BarBackupProfile,
            BarItem::RestoreProfile => Msg::BarRestoreProfile,
            BarItem::DemoData => Msg::BarDemoData,
            BarItem::Utilities => Msg::BarUtilities,
            BarItem::ResetSongs => Msg::BarResetSongs,
            BarItem::RebuildSearch => Msg::BarRebuildSearch,
            BarItem::ClearThumbnails => Msg::BarClearThumbnails,
            BarItem::ViewPreviewLive => Msg::BarPreviewLive,
            BarItem::ViewCombined => Msg::BarLiveCombined,
            BarItem::ViewResourcePreview => Msg::BarLiveResourcePreview,
            BarItem::PreviewText => Msg::BarPreviewText,
            BarItem::LiveText => Msg::BarLiveText,
            BarItem::InterfaceColor => Msg::BarInterfaceColor,
            BarItem::Light => Msg::BarLight,
            BarItem::Dark => Msg::BarDark,
            BarItem::HelpContents => Msg::BarHelpContents,
            BarItem::GettingStarted => Msg::BarGettingStarted,
            BarItem::TroubleshootingLogs => Msg::BarTroubleshootingLogs,
            BarItem::CheckUpdates => Msg::BarCheckUpdates,
            BarItem::BackgroundHelper => Msg::BarBackgroundHelper,
            BarItem::About => Msg::BarAbout,
        })
    }

    /// Right-aligned accelerator column, matching EW8-OBS-053.
    fn shortcut(self) -> Option<&'static str> {
        match self {
            BarItem::OpenSchedule => Some("Ctrl+O"),
            BarItem::SaveSchedule => Some("Ctrl+S"),
            BarItem::Cut => Some("Ctrl+X"),
            BarItem::Copy => Some("Ctrl+C"),
            BarItem::Paste => Some("Ctrl+V"),
            BarItem::Delete => Some("Ctrl+Del"),
            BarItem::SelectAll => Some("Ctrl+A"),
            _ => None,
        }
    }

    pub(crate) fn id(self) -> &'static str {
        match self {
            BarItem::NewHeader => "bar-file-new",
            BarItem::NewSong => "bar-file-new-song",
            BarItem::NewPresentation => "bar-file-new-presentation",
            BarItem::NewScheduleItem => "bar-file-new-schedule",
            BarItem::OpenSchedule => "bar-file-open",
            BarItem::OpenRecent => "bar-file-open-recent",
            BarItem::Recent(index) => RECENT_IDS[index as usize % RECENT_IDS.len()],
            BarItem::SaveSchedule => "bar-file-save",
            BarItem::SaveScheduleAs => "bar-file-save-as",
            BarItem::ExportStandalone => "bar-file-export",
            BarItem::CloseSchedule => "bar-file-close",
            BarItem::ImportHeader => "bar-file-import",
            BarItem::ImportSongs => "bar-file-import-songs",
            BarItem::ImportFolder => "bar-file-import-folder",
            BarItem::ImportEasyWorship => "bar-file-import-easyworship",
            BarItem::ReportsPrinting => "bar-file-reports",
            BarItem::Exit => "bar-file-exit",
            BarItem::Cut => "bar-edit-cut",
            BarItem::Copy => "bar-edit-copy",
            BarItem::Paste => "bar-edit-paste",
            BarItem::Delete => "bar-edit-delete",
            BarItem::SelectAll => "bar-edit-select-all",
            BarItem::Options => "bar-edit-options",
            BarItem::GoLive => "bar-live-go-live",
            BarItem::GoBack => "bar-live-go-back",
            BarItem::LogoOnLive => "bar-live-logo",
            BarItem::BlackOnLive => "bar-live-black",
            BarItem::ClearOnLive => "bar-live-clear",
            BarItem::ShowLiveOutput => "bar-live-show",
            BarItem::ShowStageOutput => "bar-live-stage",
            BarItem::StageMessage => "bar-live-stage-message",
            BarItem::Profile(index) => &PROFILE_IDS[usize::from(index)],
            BarItem::ProfilesManager => "bar-profiles-manager",
            BarItem::BackupProfile => "bar-profiles-backup",
            BarItem::RestoreProfile => "bar-profiles-restore",
            BarItem::DemoData => "bar-profiles-demo-data",
            BarItem::Utilities => "bar-profiles-utilities",
            BarItem::ResetSongs => "bar-profiles-reset-songs",
            BarItem::RebuildSearch => "bar-profiles-rebuild-search",
            BarItem::ClearThumbnails => "bar-profiles-clear-thumbnails",
            BarItem::ViewPreviewLive => "bar-view-preview-live",
            BarItem::ViewCombined => "bar-view-combined",
            BarItem::ViewResourcePreview => "bar-view-resource",
            BarItem::PreviewText => "bar-view-preview-text",
            BarItem::LiveText => "bar-view-live-text",
            BarItem::InterfaceColor => "bar-view-interface-color",
            BarItem::Light => "bar-view-light",
            BarItem::Dark => "bar-view-dark",
            BarItem::HelpContents => "bar-help-contents",
            BarItem::GettingStarted => "bar-help-getting-started",
            BarItem::TroubleshootingLogs => "bar-help-logs",
            BarItem::CheckUpdates => "bar-help-updates",
            BarItem::BackgroundHelper => "bar-help-helper",
            BarItem::About => "bar-help-about",
        }
    }

    /// Only items whose feature exists are enabled (M1-02 scope); EW's
    /// unbuilt rows stay visible but inert so later tickets flip them on.
    fn enabled(self, operator: &Operator) -> bool {
        match self {
            BarItem::NewSong
            | BarItem::NewPresentation
            | BarItem::NewScheduleItem
            | BarItem::OpenSchedule
            | BarItem::SaveSchedule
            | BarItem::SaveScheduleAs
            | BarItem::CloseSchedule
            | BarItem::Exit
            | BarItem::Options
            | BarItem::GoLive
            | BarItem::BlackOnLive
            | BarItem::ClearOnLive
            | BarItem::ShowLiveOutput
            | BarItem::ViewPreviewLive
            | BarItem::ViewCombined
            | BarItem::ViewResourcePreview
            | BarItem::LiveText
            | BarItem::Light
            | BarItem::Dark
            | BarItem::TroubleshootingLogs
            | BarItem::About => true,
            // Mirrors the toolbar Logo button: usable only when a logo is
            // chosen or already showing.
            BarItem::LogoOnLive => !(operator.logo.is_none() && !operator.masks.is_on(Mask::Logo)),
            BarItem::ImportSongs | BarItem::ImportFolder | BarItem::ImportEasyWorship => {
                !operator.song_import.active()
            }
            // M1-13: a library and profile are needed, and one job at a time.
            BarItem::ExportStandalone => operator.worker.is_some() && operator.bundle_enabled(true),
            BarItem::BackupProfile | BarItem::RestoreProfile => {
                operator.worker.is_some() && operator.bundle_enabled(false)
            }
            // Foldback must be enabled in Options (EW8-OBS-056), a stage
            // child must exist and Live output must be on (the stage starts
            // and stops with it); a running stage can always be stopped. The
            // message can be prepared before Live.
            BarItem::ShowStageOutput => {
                operator.stage_enabled() && operator.stage_available() && operator.output.is_some()
                    || operator.stage.output.is_some()
            }
            BarItem::StageMessage => operator.takes_stage_message(),
            BarItem::Utilities
            | BarItem::ResetSongs
            | BarItem::RebuildSearch
            | BarItem::ClearThumbnails => {
                operator.worker.is_some() && operator.bundle_enabled(false)
            }
            BarItem::GoBack => operator.go_back.is_some(),
            // Only a list of slides can be text.
            BarItem::PreviewText => operator.view() == WindowView::PreviewLive,
            BarItem::OpenRecent => !operator.recent_schedules().is_empty(),
            BarItem::Recent(index) => (index as usize) < operator.recent_schedules().len(),
            BarItem::Profile(index) => operator.profile_at(usize::from(index)).is_some(),
            BarItem::ProfilesManager => operator.profile_at(0).is_some(),
            // Of the field that had the focus, else of the Schedule.
            BarItem::Cut
            | BarItem::Copy
            | BarItem::Paste
            | BarItem::Delete
            | BarItem::SelectAll
                if operator.bar_text =>
            {
                true
            }
            BarItem::Cut | BarItem::Copy | BarItem::Delete => !operator.selected_ids().is_empty(),
            BarItem::Paste => operator.can_paste_items(),
            BarItem::SelectAll => !operator.schedule.entries().is_empty(),
            _ => false,
        }
    }

    fn checked(self, operator: &Operator) -> bool {
        match self {
            BarItem::ShowLiveOutput => operator.output.is_some(),
            BarItem::ShowStageOutput => operator.stage.output.is_some(),
            BarItem::PreviewText => operator.settings.current.preview_text,
            BarItem::LiveText => operator.settings.current.live_text,
            BarItem::Light => !operator.settings.current.dark,
            BarItem::Dark => operator.settings.current.dark,
            BarItem::Profile(index) => operator.is_current_profile(usize::from(index)),
            BarItem::ViewPreviewLive => operator.view() == WindowView::PreviewLive,
            BarItem::ViewCombined => operator.view() == WindowView::Combined,
            BarItem::ViewResourcePreview => operator.view() == WindowView::ResourcePreview,
            _ => false,
        }
    }

    /// Items EW draws with a checkmark column; exposed as checkable menu
    /// items to assistive technology.
    fn checkable(self) -> bool {
        matches!(
            self,
            BarItem::ShowLiveOutput
                | BarItem::ShowStageOutput
                | BarItem::Profile(_)
                | BarItem::ViewPreviewLive
                | BarItem::ViewCombined
                | BarItem::ViewResourcePreview
                | BarItem::PreviewText
                | BarItem::LiveText
                | BarItem::Light
                | BarItem::Dark
        )
    }

    /// Group rows that only head the flattened rows below them.
    fn is_header(self) -> bool {
        matches!(
            self,
            BarItem::NewHeader
                | BarItem::OpenRecent
                | BarItem::ImportHeader
                | BarItem::InterfaceColor
                | BarItem::Utilities
        )
    }

    /// Rows the keyboard highlight can land on and Enter can run.
    fn selectable(self, operator: &Operator) -> bool {
        self.enabled(operator) && !self.is_header()
    }
}

/// A menu row as the assistant's `run_command` sees it.
pub(crate) struct Command {
    pub(crate) id: &'static str,
    pub(crate) label: String,
    pub(crate) enabled: bool,
    pub(crate) item: BarItem,
}

/// Every command of the six menus.
pub(crate) fn commands(operator: &Operator) -> Vec<Command> {
    TOP_MENUS
        .into_iter()
        .flat_map(|top| top.entries(operator))
        .filter_map(|entry| match entry {
            BarEntry::Item(item) if !item.is_header() => Some(Command {
                id: item.id(),
                label: operator.bar_label(item),
                enabled: item.selectable(operator),
                item,
            }),
            _ => None,
        })
        .collect()
}

// EW8-OBS-053 (File/Edit/Live) and the menu-p/v/h.png captures; separators
// are read from the menuF-full.png capture (EW shows none in the ledger text).
const FILE_MENU: &[BarEntry] = &[
    BarEntry::Item(BarItem::NewHeader),
    BarEntry::Item(BarItem::NewSong),
    BarEntry::Item(BarItem::NewPresentation),
    BarEntry::Item(BarItem::NewScheduleItem),
    BarEntry::Separator,
    BarEntry::Item(BarItem::OpenSchedule),
    BarEntry::Item(BarItem::OpenRecent),
    BarEntry::Item(BarItem::SaveSchedule),
    BarEntry::Item(BarItem::SaveScheduleAs),
    BarEntry::Item(BarItem::ExportStandalone),
    BarEntry::Item(BarItem::CloseSchedule),
    BarEntry::Separator,
    BarEntry::Item(BarItem::ImportHeader),
    BarEntry::Item(BarItem::ImportSongs),
    BarEntry::Item(BarItem::ImportFolder),
    BarEntry::Item(BarItem::ImportEasyWorship),
    BarEntry::Separator,
    BarEntry::Item(BarItem::ReportsPrinting),
    BarEntry::Separator,
    BarEntry::Item(BarItem::Exit),
];
const EDIT_MENU: &[BarEntry] = &[
    BarEntry::Item(BarItem::Cut),
    BarEntry::Item(BarItem::Copy),
    BarEntry::Item(BarItem::Paste),
    BarEntry::Item(BarItem::Delete),
    BarEntry::Item(BarItem::SelectAll),
    BarEntry::Separator,
    BarEntry::Item(BarItem::Options),
];
const LIVE_MENU: &[BarEntry] = &[
    BarEntry::Item(BarItem::GoLive),
    BarEntry::Item(BarItem::GoBack),
    BarEntry::Separator,
    BarEntry::Item(BarItem::LogoOnLive),
    BarEntry::Item(BarItem::BlackOnLive),
    BarEntry::Item(BarItem::ClearOnLive),
    BarEntry::Separator,
    BarEntry::Item(BarItem::ShowLiveOutput),
    BarEntry::Item(BarItem::ShowStageOutput),
    BarEntry::Item(BarItem::StageMessage),
];
const PROFILES_MENU: &[BarEntry] = &[
    BarEntry::Item(BarItem::ProfilesManager),
    BarEntry::Item(BarItem::BackupProfile),
    BarEntry::Item(BarItem::RestoreProfile),
    BarEntry::Separator,
    BarEntry::Item(BarItem::DemoData),
    BarEntry::Separator,
    BarEntry::Item(BarItem::Utilities),
    BarEntry::Item(BarItem::ResetSongs),
    BarEntry::Item(BarItem::RebuildSearch),
    BarEntry::Item(BarItem::ClearThumbnails),
];
const VIEW_MENU: &[BarEntry] = &[
    BarEntry::Item(BarItem::ViewPreviewLive),
    BarEntry::Item(BarItem::ViewCombined),
    BarEntry::Item(BarItem::ViewResourcePreview),
    BarEntry::Separator,
    BarEntry::Item(BarItem::PreviewText),
    BarEntry::Item(BarItem::LiveText),
    BarEntry::Separator,
    BarEntry::Item(BarItem::InterfaceColor),
    BarEntry::Item(BarItem::Light),
    BarEntry::Item(BarItem::Dark),
];
const HELP_MENU: &[BarEntry] = &[
    BarEntry::Item(BarItem::HelpContents),
    BarEntry::Item(BarItem::GettingStarted),
    BarEntry::Separator,
    BarEntry::Item(BarItem::TroubleshootingLogs),
    BarEntry::Item(BarItem::CheckUpdates),
    BarEntry::Separator,
    BarEntry::Item(BarItem::BackgroundHelper),
    BarEntry::Separator,
    BarEntry::Item(BarItem::About),
];

/// State of the one open menu-bar popup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarMenu {
    pub(crate) top: TopMenu,
    /// Keyboard highlight into `top.entries()`; `None` for a plain mouse open.
    pub(crate) highlight: Option<usize>,
}

impl Operator {
    /// First enabled (selectable) entry index of a menu, if any.
    fn first_enabled(&self, top: TopMenu) -> Option<usize> {
        top.entries(self)
            .iter()
            .position(|e| matches!(e, BarEntry::Item(item) if item.selectable(self)))
    }

    /// Alt+mnemonic (`keyboard: true`) or label click. Keyboard opens
    /// highlight the first selectable row like EW's underlined mnemonics;
    /// clicking the open menu's label closes it again.
    pub(crate) fn toggle_bar_menu(
        &mut self,
        top: TopMenu,
        keyboard: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.bar_menu.is_some_and(|menu| menu.top == top) {
            self.dismiss_bar_menu(window, cx);
            return;
        }
        self.open_bar_menu(top, window, cx);
        if keyboard {
            let first = self.first_enabled(top);
            if let Some(menu) = self.bar_menu.as_mut() {
                menu.highlight = first;
            }
            cx.notify();
        }
    }

    pub(crate) fn open_bar_menu(
        &mut self,
        top: TopMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() {
            return;
        }
        if self.bar_menu.is_none() {
            self.bar_return = self.focus_to_return(window, cx);
            let field = self.bar_return.as_ref();
            self.bar_text =
                field.is_some_and(|field| window.is_action_available_in(&text_input::Paste, field));
        }
        self.new_menu = false;
        self.item_menu = None;
        self.media_menu = None;
        self.collections.menu = None;
        self.scripture.naming.menu = None;
        self.presentations.menu = None;
        self.song_menu = None;
        self.bar_menu = Some(BarMenu {
            top,
            highlight: None,
        });
        self.bar_menu_focus.focus(window, cx);
        if top == TopMenu::Profiles {
            // Another Sela may have changed the list.
            self.load_profiles(cx);
        }
        cx.notify();
    }

    /// Close the popup and return focus to whatever was focused before it
    /// opened (Esc/selection/dismiss all share this path).
    pub(crate) fn dismiss_bar_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bar_menu.take().is_none() {
            return;
        }
        self.bar_opened_with_mouse = None;
        self.bar_text = false;
        match self.bar_return.take() {
            Some(handle) => handle.focus(window, cx),
            None => self.focus.focus(window, cx),
        }
        cx.notify();
    }

    /// Up/Down move the keyboard highlight, wrapping and skipping separators,
    /// disabled rows, and the inert New group header.
    pub(crate) fn move_bar_highlight(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(menu) = self.bar_menu else {
            return;
        };
        let entries = menu.top.entries(self);
        let selectable = |index: usize| matches!(entries.get(index), Some(BarEntry::Item(item)) if item.selectable(self));
        if !(0..entries.len()).any(&selectable) {
            return;
        }
        let mut next = menu.highlight;
        for _ in 0..entries.len() {
            let index = match next {
                None if forward => 0,
                None => entries.len() - 1,
                Some(i) if forward => (i + 1) % entries.len(),
                Some(i) => (i + entries.len() - 1) % entries.len(),
            };
            next = Some(index);
            if selectable(index) {
                break;
            }
        }
        if let Some(menu) = self.bar_menu.as_mut() {
            menu.highlight = next;
        }
        cx.notify();
    }

    /// Right moves to the next menu, Left to the previous one, wrapping;
    /// both highlight the next menu's first selectable row (keyboard flow).
    pub(crate) fn move_bar_menu(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.bar_menu else {
            return;
        };
        let index = TOP_MENUS.iter().position(|t| *t == menu.top).unwrap_or(0);
        let next = if forward {
            TOP_MENUS[(index + 1) % TOP_MENUS.len()]
        } else {
            TOP_MENUS[(index + TOP_MENUS.len() - 1) % TOP_MENUS.len()]
        };
        self.open_bar_menu(next, window, cx);
        let first = self.first_enabled(next);
        if let Some(menu) = self.bar_menu.as_mut() {
            menu.highlight = first;
        }
        cx.notify();
    }

    /// Enter/Space activates the highlighted row.
    pub(crate) fn confirm_bar_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.bar_menu.and_then(|menu| menu.highlight) else {
            return;
        };
        let Some(menu) = self.bar_menu else {
            return;
        };
        let Some(BarEntry::Item(item)) = menu.top.entries(self).get(index).copied() else {
            return;
        };
        self.choose_bar_item(item, window, cx);
    }

    /// Dispatch the same handler the toolbar/keyboard equivalent uses.
    pub(crate) fn choose_bar_item(
        &mut self,
        item: BarItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !item.selectable(self) {
            return;
        }
        let text = self.bar_text;
        self.dismiss_bar_menu(window, cx);
        match item {
            BarItem::Cut if text => window.dispatch_action(Box::new(text_input::Cut), cx),
            BarItem::Copy if text => window.dispatch_action(Box::new(text_input::Copy), cx),
            BarItem::Paste if text => window.dispatch_action(Box::new(text_input::Paste), cx),
            BarItem::Delete if text => window.dispatch_action(Box::new(text_input::Delete), cx),
            BarItem::SelectAll if text => {
                window.dispatch_action(Box::new(text_input::SelectAll), cx);
            }
            BarItem::Cut => self.cut_items(cx),
            BarItem::Copy => {
                self.copy_items(cx);
            }
            BarItem::Paste => self.paste_items(cx),
            BarItem::Delete => self.remove_selected(),
            BarItem::SelectAll => self.select_all_entries(),
            BarItem::NewSong => self.open_editor(None, cx),
            BarItem::NewPresentation => self.open_presentation_editor(None, cx),
            BarItem::NewScheduleItem => self.guard(Then::New, window, cx),
            BarItem::OpenSchedule => self.open_schedule(window, cx),
            BarItem::SaveSchedule => self.save_schedule(cx),
            BarItem::SaveScheduleAs => self.save_schedule_as(cx),
            BarItem::CloseSchedule => self.guard(Then::New, window, cx),
            BarItem::Recent(index) => {
                match self.recent_schedules().get(usize::from(index)).cloned() {
                    Some(path) => self.guard(Then::Recent(path), window, cx),
                    None => self.schedule_message = Some(t!(Msg::ScheduleEmpty).into()),
                }
            }
            BarItem::Exit => {
                window.dispatch_action(Box::new(Quit), cx);
            }
            BarItem::Options => self.open_options(window, cx),
            BarItem::TroubleshootingLogs => self.open_diagnostics(window, cx),
            BarItem::About => self.open_dialog(Dialog::About, window, cx),
            BarItem::GoLive => self.go_live_pressed(),
            BarItem::GoBack => self.go_back_requested(),
            BarItem::LogoOnLive => self.toggle_mask(Mask::Logo),
            BarItem::BlackOnLive => self.toggle_mask(Mask::Black),
            BarItem::ClearOnLive => self.toggle_mask(Mask::Clear),
            BarItem::ShowLiveOutput => self.toggle_output(),
            BarItem::ExportStandalone => self.prompt_export_standalone(cx),
            BarItem::Profile(index) => self.choose_profile(usize::from(index), window, cx),
            BarItem::ProfilesManager => self.open_profiles_manager(window, cx),
            BarItem::BackupProfile => self.prompt_backup_profile(cx),
            BarItem::RestoreProfile => self.prompt_restore_profile(cx),
            BarItem::ImportSongs => self.begin_song_import(false, cx),
            BarItem::ImportFolder => self.begin_song_import(true, cx),
            BarItem::ImportEasyWorship => self.begin_ew_library_import(cx),
            BarItem::ShowStageOutput => self.toggle_stage_output(),
            BarItem::PreviewText => self.set_text_view(false, !self.settings.current.preview_text),
            BarItem::LiveText => self.set_text_view(true, !self.settings.current.live_text),
            BarItem::ViewPreviewLive => self.set_view(WindowView::PreviewLive, window, cx),
            BarItem::ViewCombined => self.set_view(WindowView::Combined, window, cx),
            BarItem::ViewResourcePreview => {
                self.set_view(WindowView::ResourcePreview, window, cx);
            }
            BarItem::ResetSongs => self.open_dialog(Dialog::ResetSongs, window, cx),
            BarItem::RebuildSearch => {
                self.queue(storage::Command::RebuildSearch, Request::RebuildSearch);
            }
            BarItem::ClearThumbnails => self.clear_thumbnails(window, cx),
            BarItem::Light => self.set_dark(false, cx),
            BarItem::Dark => self.set_dark(true, cx),
            BarItem::StageMessage => self.open_stage_message(window, cx),
            _ => unreachable!("enabled() gates unbuilt items"),
        }
        cx.notify();
    }

    /// The EW-style menu row rendered above the toolbar (not a tab stop;
    /// Alt+mnemonics and mouse reach it, keeping the pane traversal intact).
    pub(crate) fn menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.bar_menu.map(|menu| menu.top);
        let bounds = self.bar_bounds.clone();
        div()
            .h(px(MENU_BAR_H))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .px_1()
            .border_b_1()
            .border_color(rgb(BORDER))
            .children(TOP_MENUS.into_iter().map(|top| {
                let is_open = open == Some(top);
                div()
                    .id(top.id())
                    .debug_selector(move || top.id().into())
                    .role(Role::MenuItem)
                    .aria_label(top.label())
                    .aria_expanded(is_open)
                    .accessibility_id(top.id())
                    .h(px(CONTROL_H))
                    .px_2()
                    .flex()
                    .items_center()
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .text_size(px(TEXT_BASE))
                    .text_color(rgb(if is_open { FOCUS_TEXT } else { TEXT }))
                    .when(is_open, |d| d.bg(rgb(FOCUS_BG)))
                    .when(!is_open, |d| d.hover(|d| d.bg(rgb(HOVER))))
                    .child(top.label())
                    // While a menu is open, hovering another label switches
                    // to it, like the EW menu bar (and Windows menus generally).
                    .on_hover(cx.listener(move |this, hovered, window, cx| {
                        if *hovered && this.bar_menu.is_some_and(|menu| menu.top != top) {
                            this.open_bar_menu(top, window, cx);
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            // Keep the root's track_focus auto-focus from
                            // stealing the menu's focus on this same press.
                            window.prevent_default();
                            this.open_bar_menu(top, window, cx);
                            if this.bar_menu.is_some() {
                                this.bar_opened_with_mouse = Some((top, Instant::now()));
                            }
                        }),
                    )
                    .on_click(cx.listener(move |this, event, window, cx| {
                        if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            return;
                        }
                        // The mouse-up completing the press that opened this
                        // menu must not immediately close it again.
                        if this.bar_opened_with_mouse.is_some_and(|(t, at)| {
                            t == top && at.elapsed() < Duration::from_millis(400)
                        }) {
                            this.bar_opened_with_mouse = None;
                            return;
                        }
                        if this.bar_menu.is_some_and(|menu| menu.top == top) {
                            this.dismiss_bar_menu(window, cx);
                        }
                    }))
            }))
            .on_children_prepainted(move |child_bounds, _, _| {
                *bounds.borrow_mut() = child_bounds.into_iter().collect();
            })
            .id("menu-bar")
            .role(Role::MenuBar)
            .aria_label(t!(Msg::A11yMenuBar))
            .accessibility_id("menu-bar")
    }

    /// A row's shown name: a file's or a profile's own, else the item's.
    fn bar_label(&self, item: BarItem) -> String {
        match item {
            BarItem::Recent(index) => self.recent_label(usize::from(index)),
            BarItem::Profile(index) => self.profile_label(usize::from(index)),
            _ => item.label().into(),
        }
    }

    fn bar_row(&self, item: BarItem, index: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let enabled = item.enabled(self);
        let highlighted = self
            .bar_menu
            .is_some_and(|menu| menu.highlight == Some(index));
        let checked = item.checked(self);
        let label: SharedString = self.bar_label(item).into();
        // Ctrl+C copies only in a text field; elsewhere it is Clear.
        let clears = item == BarItem::Copy && !self.bar_text;
        let shortcut = item.shortcut().filter(|_| !clears);
        let is_header = item.is_header();
        let recent = matches!(item, BarItem::Recent(_));
        div()
            .id(item.id())
            .debug_selector(move || item.id().into())
            .role(if item.checkable() {
                Role::MenuItemCheckBox
            } else {
                Role::MenuItem
            })
            .aria_label(label.clone())
            .accessibility_id(item.id())
            .when(!enabled, mark_disabled)
            .when(item.checkable(), |d| {
                d.aria_toggled(if checked {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .h(px(CONTROL_H))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS))
            .text_color(rgb(if enabled { TEXT } else { DISABLED }))
            .when(is_header, |d| d.text_color(rgb(MUTED)))
            .when(highlighted, |d| {
                d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT))
            })
            .when(enabled && !is_header, |d| {
                d.cursor_pointer()
                    .when(!highlighted, |d| d.hover(|d| d.bg(rgb(HOVER))))
                    .on_click(cx.listener(move |this, event, window, cx| {
                        if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            return;
                        }
                        this.choose_bar_item(item, window, cx);
                    }))
            })
            .when(is_header, |d| d.child(label.clone()))
            .when(recent, |d| d.pl_4())
            .when(!is_header, |d| {
                d.child(
                    div()
                        .w(px(16.))
                        .flex_shrink_0()
                        .child(if checked { "✓" } else { "" }),
                )
                .child(div().flex_1().min_w_0().truncate().child(label))
                .children(shortcut.map(|s| {
                    div()
                        .flex_shrink_0()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(s)
                }))
            })
            .into_any_element()
    }

    /// The deferred+anchored popup for the open menu, with a focused
    /// SelaMenuBar context so Esc/arrows/Enter work and dismiss restores the
    /// previous focus (zed rev a846890 gpui/examples/popover.rs pattern).
    pub(crate) fn bar_menu_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let menu = self.bar_menu?;
        let index = TOP_MENUS.iter().position(|t| *t == menu.top).unwrap_or(0);
        let position = self
            .bar_bounds
            .borrow()
            .get(index)
            .map(|b| b.bottom_left())
            .unwrap_or(point(px(4.), px(MENU_BAR_H)));
        let rows: Vec<gpui::AnyElement> = menu
            .top
            .entries(self)
            .iter()
            .enumerate()
            .map(|(index, entry)| match entry {
                BarEntry::Separator => div()
                    .h(px(1.))
                    .mx_2()
                    .my_1()
                    .bg(rgb(BORDER))
                    .into_any_element(),
                BarEntry::Item(item) => self.bar_row(*item, index, cx),
            })
            .collect();
        let width = if menu.top == TopMenu::File {
            px(280.)
        } else {
            px(240.)
        };
        let popup = menu_surface().w(width).children(rows);
        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        div()
                            .id("bar-menu")
                            .debug_selector(|| "bar-menu".into())
                            .role(Role::Menu)
                            .aria_label(menu.top.label())
                            .accessibility_id("bar-menu")
                            .track_focus(&self.bar_menu_focus)
                            .key_context("SelaMenuBar")
                            .occlude()
                            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                                this.dismiss_bar_menu(window, cx);
                                // Swallow the dismissing press like a Windows
                                // menu: it must not also open another menu,
                                // move focus, or trigger what lies beneath.
                                cx.stop_propagation();
                            }))
                            .on_action(cx.listener(|this, _: &MenuNext, _, cx| {
                                this.move_bar_highlight(true, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuPrevious, _, cx| {
                                this.move_bar_highlight(false, cx);
                            }))
                            .on_action(cx.listener(|this, _: &BarMenuRight, window, cx| {
                                this.move_bar_menu(true, window, cx);
                            }))
                            .on_action(cx.listener(|this, _: &BarMenuLeft, window, cx| {
                                this.move_bar_menu(false, window, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuConfirm, window, cx| {
                                this.confirm_bar_menu(window, cx);
                            }))
                            .on_action(cx.listener(|this, _: &MenuDismiss, window, cx| {
                                this.dismiss_bar_menu(window, cx);
                            }))
                            .child(popup),
                    ),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}
