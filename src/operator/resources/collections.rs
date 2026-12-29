//! The Songs tab's collections (M1-04): the tree beside the list, its menus,
//! and the songs of the selected folder or collection. Layout and words follow
//! EasyWorship's manual ("Collections"; docs/reference-observations.md,
//! EW8-OBS-087..091).
use super::super::controls::menu_surface;
use super::*;
use crate::ui::icons;
use gpui::Anchor;
use sela::{
    collections::{self, Collection, Kind},
    storage::{Command, Id},
};

actions!(operator, [OpenCollectionMenu, DeleteCollectionRow]);

/// The tree is one tab stop, before its + button and the list.
const TREE_TAB_INDEX: isize = SONG_TAB_INDEX - 2;
const ROW_H: f32 = CONTROL_H;
const INDENT: f32 = 14.;
/// Deeper rows keep this indent, so their names stay readable.
const MAX_INDENT_DEPTH: usize = 6;

pub(crate) fn bind_collection_keys(cx: &mut App) {
    let context = Some("SelaCollections");
    cx.bind_keys([
        KeyBinding::new("down", MenuNext, context),
        KeyBinding::new("up", MenuPrevious, context),
        KeyBinding::new("right", MenuOpenSub, context),
        KeyBinding::new("left", MenuCloseSub, context),
        KeyBinding::new("shift-f10", OpenCollectionMenu, context),
        KeyBinding::new("menu", OpenCollectionMenu, context),
        KeyBinding::new("delete", DeleteCollectionRow, context),
    ]);
}

/// What a storage request about collections was for.
#[derive(Clone, Debug)]
pub(crate) enum CollectionJob {
    Load,
    Songs(Id),
    Saved(Id),
    Deleted,
    Put {
        name: String,
        count: usize,
    },
    /// `at`: the list place of the first song taken out.
    Taken {
        from: Id,
        songs: Vec<Version>,
        name: String,
        at: Option<usize>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CollectionMenu {
    /// The row it was opened on; `None` for the + button.
    target: Option<Id>,
    /// Where it opens; `None` above the + button.
    position: Option<Point<Pixels>>,
}

impl CollectionMenu {
    /// Opened with a row, and drawn where that was; otherwise the + button
    /// draws it.
    pub(crate) fn on_row(&self) -> bool {
        self.position.is_some()
    }
}

/// The question before songs leave a collection.
pub(crate) struct Taking {
    from: Id,
    pub(crate) songs: Vec<(Version, String)>,
    /// "Permanently delete from the library too", for one song.
    delete: bool,
    delete_row: FocusHandle,
}

pub(crate) struct CollectionState {
    pub(crate) list: Vec<Collection>,
    /// The list has to be read from the library.
    stale: bool,
    pub(crate) selected: Option<Id>,
    /// Folders whose content is hidden.
    closed: HashSet<Id>,
    /// The songs of `selected`; `None` until the library has answered.
    pub(super) songs: Option<Arc<HashSet<Id>>>,
    songs_stale: bool,
    /// The catalog without the songs outside `selected`.
    rows: Vec<(Version, String)>,
    /// One change waiting for the storage worker.
    change: Option<(Command, CollectionJob)>,
    /// Always on the selected row.
    pub(crate) focus: FocusHandle,
    scroll: ScrollHandle,
    pub(crate) menu: Option<CollectionMenu>,
    pub(crate) taking: Option<Taking>,
    pub(crate) editor: Option<collection_editor::Editor>,
    /// The collection the open editor just saved.
    pub(super) done: Option<Id>,
}

impl CollectionState {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            list: Vec::new(),
            stale: true,
            selected: None,
            closed: HashSet::new(),
            songs: None,
            songs_stale: false,
            rows: Vec::new(),
            change: None,
            focus: cx.focus_handle().tab_index(TREE_TAB_INDEX).tab_stop(true),
            scroll: ScrollHandle::new(),
            menu: None,
            taking: None,
            editor: None,
            done: None,
        }
    }

    /// The rows of the selected folder or collection; `None` for All Songs.
    pub(crate) fn rows(&self) -> Option<&[(Version, String)]> {
        self.selected.map(|_| &self.rows[..])
    }

    pub(crate) fn get(&self, id: Id) -> Option<&Collection> {
        self.list.iter().find(|c| c.id == id)
    }

    fn current(&self) -> Option<&Collection> {
        self.get(self.selected?)
    }

    /// The library changed: `rows` follow now, the rules' answer comes later.
    pub(crate) fn catalog_changed(&mut self, catalog: &[(Version, String)]) {
        self.songs_stale = self.selected.is_some();
        self.filter(catalog);
    }

    pub(crate) fn forget(&mut self, version: Version) {
        self.rows.retain(|(v, _)| *v != version);
    }

    /// The songs a search looks through; `None` is all of them.
    pub(crate) fn scope(&self) -> Option<Arc<HashSet<Id>>> {
        self.selected.and(self.songs.clone())
    }

    fn filter(&mut self, catalog: &[(Version, String)]) {
        self.rows = match &self.songs {
            Some(songs) => catalog
                .iter()
                .filter(|(v, _)| songs.contains(&v.id))
                .cloned()
                .collect(),
            None => Vec::new(),
        };
    }

    /// The tree as shown: `None` is All Songs, then id and depth.
    fn tree(&self) -> Vec<(Option<Id>, usize)> {
        std::iter::once((None, 0))
            .chain(
                collections::rows(&self.list, &self.closed)
                    .into_iter()
                    .map(|(index, depth)| (Some(self.list[index].id), depth)),
            )
            .collect()
    }

    /// Opens every folder above `id`.
    fn reveal(&mut self, id: Id) {
        let mut parent = self.get(id).and_then(|c| c.parent);
        // At most one step per folder, also in a damaged library.
        for _ in 0..self.list.len() {
            let Some(folder) = parent else { break };
            self.closed.remove(&folder);
            parent = self.get(folder).and_then(|c| c.parent);
        }
    }

    /// Where a new folder or collection goes: into the folder, or beside the
    /// collection, that `target` names.
    fn place(&self, target: Option<Id>) -> Option<Id> {
        let target = self.get(target?)?;
        if target.is_folder() {
            Some(target.id)
        } else {
            target.parent
        }
    }
}

impl Operator {
    /// Shows a folder's or collection's songs; `None` shows all songs.
    pub(crate) fn select_collection(&mut self, id: Option<Id>, cx: &mut Context<Self>) {
        let state = &mut self.collections;
        if state.selected != id {
            state.selected = id;
            state.songs = None;
            state.songs_stale = id.is_some();
            state.rows.clear();
            self.search.rescope();
            self.song_message = None;
            self.song_scroll.scroll_to_item(0, ScrollStrategy::Top);
            // Asks the library now, not at the next tick.
            self.poll(cx);
        }
        let place = self
            .collections
            .tree()
            .iter()
            .position(|(row, _)| *row == id);
        if let Some(place) = place {
            self.collections.scroll.scroll_to_item(tree_child(place));
        }
        cx.notify();
    }

    fn step_collection(&mut self, forward: bool, cx: &mut Context<Self>) {
        let tree = self.collections.tree();
        let at = tree
            .iter()
            .position(|(id, _)| *id == self.collections.selected)
            .unwrap_or(0);
        let next = if forward {
            (at + 1).min(tree.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.select_collection(tree[next].0, cx);
    }

    /// Opens or closes the folder `id`. One that hides the selected row takes
    /// the selection.
    fn fold(&mut self, id: Id, close: bool, cx: &mut Context<Self>) {
        let state = &mut self.collections;
        if !state.get(id).is_some_and(Collection::is_folder) {
            return;
        }
        if close {
            state.closed.insert(id);
        } else {
            state.closed.remove(&id);
        }
        let hidden = close
            && state
                .selected
                .is_some_and(|s| s != id && collections::under(&state.list, id).contains(&s));
        if hidden {
            self.select_collection(Some(id), cx);
        }
        cx.notify();
    }

    fn toggle_fold(&mut self, id: Id, cx: &mut Context<Self>) {
        let close = !self.collections.closed.contains(&id);
        self.fold(id, close, cx);
    }

    /// Right opens the selected folder; Left closes it, or goes to the folder
    /// the row is in.
    fn fold_selected(&mut self, close: bool, cx: &mut Context<Self>) {
        let Some(row) = self.collections.current() else {
            return;
        };
        let (id, parent) = (row.id, row.parent);
        let open = row.is_folder() && !self.collections.closed.contains(&id);
        if !close || open {
            self.fold(id, close, cx);
        } else if parent.is_some() {
            self.select_collection(parent, cx);
        }
    }

    /// The selected collection, when songs can be taken out of it.
    pub(crate) fn picked_collection(&self) -> Option<Id> {
        self.collections
            .current()
            .filter(|c| c.is_picked())
            .map(|c| c.id)
    }

    /// The Songs menu's and the Delete key's question: out of the collection
    /// while one is shown, else out of the library.
    pub(crate) fn ask_delete_song(
        &mut self,
        version: Version,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(from) = self.picked_collection() else {
            self.open_dialog(Dialog::DeleteSong(version), window, cx);
            return;
        };
        let mut songs = self.selected_songs();
        if !songs.iter().any(|(v, _)| *v == version) {
            songs = self
                .songs()
                .iter()
                .filter(|(v, _)| *v == version)
                .cloned()
                .collect();
        }
        if songs.is_empty() {
            return;
        }
        self.open_dialog(Dialog::TakeSongs, window, cx);
        self.collections.taking = Some(Taking {
            from,
            songs,
            delete: false,
            delete_row: cx.focus_handle().tab_index(DIALOG_TAB_INDEX).tab_stop(true),
        });
    }

    /// The check box under the question.
    pub(crate) fn taking_body(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let taking = self
            .collections
            .taking
            .as_ref()
            .filter(|t| t.songs.len() == 1)?;
        Some(
            div()
                // Its box lines up with the title.
                .ml(px(-SPACE_S))
                .child(self.option_check(
                    "collection-delete-song",
                    t!(Msg::CollectionDeleteToo),
                    (taking.delete, true),
                    &taking.delete_row,
                    |this| {
                        if let Some(taking) = &mut this.collections.taking {
                            taking.delete = !taking.delete;
                        }
                    },
                    cx,
                ))
                .into_any_element(),
        )
    }

    pub(crate) fn confirm_taking(&mut self) {
        let Some(taking) = self.collections.taking.take() else {
            return;
        };
        if let (true, [(version, _)]) = (taking.delete, &taking.songs[..]) {
            self.queue_delete(*version);
            return;
        }
        let songs: Vec<_> = taking.songs.iter().map(|(v, _)| *v).collect();
        let ids = songs.iter().map(|v| v.id).collect();
        let job = CollectionJob::Taken {
            from: taking.from,
            name: self.collection_name(taking.from),
            at: self.song_index_of(songs[0]),
            songs,
        };
        self.change_collections(Command::ChangeCollectionSongs(taking.from, ids, false), job);
    }

    fn collection_name(&self, id: Id) -> String {
        self.collections
            .get(id)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    }

    /// The song under the pointer, or every selected one when it is among
    /// them.
    pub(in crate::operator) fn dragged_songs(&self, drag: &SongDrag) -> Vec<(Version, String)> {
        let mut songs = Vec::new();
        if self.is_song_selected(drag.version) {
            songs = self.selected_songs();
        }
        if songs.is_empty() {
            songs.push((drag.version, drag.title.clone()));
        }
        songs
    }

    fn drop_on_collection(&mut self, id: Id, drag: &SongDrag) {
        let Some(target) = self.collections.get(id) else {
            return;
        };
        let name = target.name.clone();
        if !target.is_picked() {
            let refusal = if target.is_folder() {
                Msg::CollectionFolderDrop
            } else {
                Msg::CollectionRulesDrop
            };
            self.song_message = Some((t!(refusal, name = name), true));
            return;
        }
        let songs = self.dragged_songs(drag);
        let count = songs.len();
        let ids = songs.into_iter().map(|(v, _)| v.id).collect();
        self.change_collections(
            Command::ChangeCollectionSongs(id, ids, true),
            CollectionJob::Put { name, count },
        );
    }

    /// Hands one change to the storage worker. Says so and returns false while
    /// another is on its way.
    pub(crate) fn change_collections(&mut self, command: Command, job: CollectionJob) -> bool {
        let free = self.worker.is_some() && !self.collections_busy();
        if free {
            self.song_message = None;
            self.collections.change = Some((command, job));
        } else {
            self.song_message = Some((t!(Msg::CollectionBusy).into(), true));
        }
        free
    }

    /// Nothing about collections waits or is in flight.
    #[cfg(test)]
    pub(crate) fn collections_settled(&self) -> bool {
        let state = &self.collections;
        !state.stale
            && state.change.is_none()
            && !state.songs_stale
            && !matches!(self.request, Some(Request::Collections(_)))
    }

    pub(crate) fn collections_busy(&self) -> bool {
        self.collections.change.is_some()
            || matches!(
                &self.request,
                Some(Request::Collections(
                    CollectionJob::Saved(_)
                        | CollectionJob::Deleted
                        | CollectionJob::Put { .. }
                        | CollectionJob::Taken { .. }
                ))
            )
    }

    /// The next storage request: a change, then the list, then the songs of
    /// the selected row.
    pub(crate) fn take_collection_job(&mut self) -> Option<(Command, Request)> {
        let state = &mut self.collections;
        let (command, job) = if let Some(change) = state.change.take() {
            change
        } else if std::mem::take(&mut state.stale) {
            (Command::Collections, CollectionJob::Load)
        } else {
            let id = state.selected.filter(|_| state.songs_stale)?;
            state.songs_stale = false;
            (Command::CollectionSongs(id), CollectionJob::Songs(id))
        };
        Some((command, Request::Collections(job)))
    }

    /// Takes the reply to a collection request. Returns where the first song
    /// taken out was listed, once the list no longer shows it.
    pub(crate) fn collections_replied(
        &mut self,
        job: CollectionJob,
        reply: Result<Reply, storage::Error>,
    ) -> Option<usize> {
        match reply {
            Ok(Reply::CollectionSongs(songs)) => {
                // One that was asked for before another row was selected is late.
                if matches!(job, CollectionJob::Songs(id) if Some(id) == self.collections.selected)
                {
                    self.collections.songs = Some(Arc::new(songs));
                    self.collections.filter(&self.catalog);
                    self.search.refresh();
                    self.drop_hidden_selection();
                }
            }
            Ok(Reply::Collections(list)) => {
                self.collections.list = list;
                self.collections.songs_stale = self.collections.selected.is_some();
                return self.collections_changed(job);
            }
            Ok(_) => {}
            Err(error) => self.collections_failed(job, error),
        }
        None
    }

    fn collections_changed(&mut self, job: CollectionJob) -> Option<usize> {
        let gone = self.collections.selected.is_some() && self.collections.current().is_none();
        if gone {
            self.collections.selected = None;
            self.collections.songs = None;
            self.collections.songs_stale = false;
            self.search.rescope();
        }
        match job {
            CollectionJob::Load | CollectionJob::Songs(_) | CollectionJob::Deleted => {}
            CollectionJob::Saved(id) => {
                self.collections.reveal(id);
                self.collections.saved(id);
            }
            CollectionJob::Put { name, count } => {
                self.song_message = Some((
                    if count == 1 {
                        t!(Msg::CollectionPutOne, name = name)
                    } else {
                        t!(Msg::CollectionPut, count = count, name = name)
                    },
                    false,
                ));
            }
            CollectionJob::Taken {
                from,
                songs,
                name,
                at,
            } => {
                let count = songs.len();
                self.song_message = Some((
                    if count == 1 {
                        t!(Msg::CollectionTakenOne, name = name)
                    } else {
                        t!(Msg::CollectionTaken, count = count, name = name)
                    },
                    false,
                ));
                if self.collections.selected == Some(from) {
                    // The rows leave now, not with the library's next answer.
                    let taken: HashSet<Id> = songs.iter().map(|v| v.id).collect();
                    self.collections
                        .rows
                        .retain(|(v, _)| !taken.contains(&v.id));
                    self.search.forget_songs(&taken);
                    if self.drop_hidden_selection() {
                        return at;
                    }
                }
            }
        }
        None
    }

    fn collections_failed(&mut self, job: CollectionJob, error: storage::Error) {
        let message = match error {
            storage::Error::Missing => t!(Msg::CollectionGone).to_string(),
            storage::Error::Budget => {
                t!(Msg::CollectionsFull, max = collections::MAX_COLLECTIONS)
            }
            error => t!(Msg::CollectionFailed, error = format!("{error:?}")),
        };
        if let CollectionJob::Songs(_) = job {
            // Named, not shown as an endless wait.
            self.collections.songs = Some(Arc::default());
            self.collections.filter(&self.catalog);
        }
        match &mut self.collections.editor {
            Some(_) if matches!(job, CollectionJob::Saved(_)) => {
                self.dialog_message = Some(message);
            }
            _ => self.song_message = Some((message, true)),
        }
        // Whatever happened, show what the library holds.
        self.collections.stale = !matches!(job, CollectionJob::Load | CollectionJob::Songs(_));
    }

    /// Deselects a library song that the shown list does not have; Preview
    /// keeps its slides, as after a search.
    fn drop_hidden_selection(&mut self) -> bool {
        let hidden = self.selected_entry.is_none()
            && self
                .selected_song
                .is_some_and(|v| self.song_index_of(v).is_none());
        if hidden {
            self.selected_song = None;
            self.song_selection.clear();
        }
        hidden
    }

    /// Text in place of the list when it has no rows.
    pub(crate) fn empty_collection(&self) -> Option<gpui::AnyElement> {
        let current = self.collections.current()?;
        if self.collections.songs.is_none() {
            // The answer comes within a few frames.
            return Some(div().size_full().into_any_element());
        }
        let hint = match &current.kind {
            Kind::Folder => t!(Msg::CollectionFolderEmpty),
            Kind::Songs { matching: None, .. } => t!(Msg::CollectionEmpty),
            Kind::Songs { .. } => t!(Msg::CollectionRulesEmpty),
        };
        Some(empty_detail(current.name.clone(), hint))
    }

    // -----------------------------------------------------------------------
    // Menu

    /// The + button: New Folder and New Collection.
    pub(crate) fn toggle_collection_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.collections.menu.is_some() {
            self.dismiss_popup_menus(true, window, cx);
        } else {
            let origin = self.controls[Control::CollectionAdd].clone();
            self.open_collection_menu(None, None, origin, window, cx);
        }
    }

    fn open_collection_menu(
        &mut self,
        target: Option<Id>,
        position: Option<Point<Pixels>>,
        origin: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() {
            return;
        }
        self.new_menu = false;
        self.item_menu = None;
        self.media_menu = None;
        self.bar_menu = None;
        self.collections.menu = Some(CollectionMenu { target, position });
        self.popup_origin = Some(origin);
        self.controls[self.popup_items()[0]].focus(window, cx);
        cx.notify();
    }

    fn open_row_menu(
        &mut self,
        id: Option<Id>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_collection(id, cx);
        let origin = self.collections.focus.clone();
        self.open_collection_menu(id, Some(position), origin, window, cx);
    }

    /// Whether the open menu is about a folder or collection.
    pub(crate) fn collection_menu_on_row(&self) -> bool {
        self.collections.menu.is_some_and(|m| m.target.is_some())
    }

    /// A choice from the menu.
    pub(crate) fn choose_collection_item(
        &mut self,
        control: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.collections.menu else {
            return;
        };
        self.dismiss_popup_menus(true, window, cx);
        let on = menu.target.or(self.collections.selected);
        match control {
            Control::CollectionNewFolder | Control::CollectionNew => {
                let parent = self.collections.place(on);
                let folder = control == Control::CollectionNewFolder;
                self.new_collection(parent, folder, window, cx);
            }
            Control::CollectionEdit => {
                if let Some(id) = on {
                    self.edit_collection(id, window, cx);
                }
            }
            _ => {
                if let Some(id) = on {
                    self.open_dialog(Dialog::DeleteCollection(id), window, cx);
                }
            }
        }
    }

    pub(crate) fn taking_heading(&self) -> String {
        let Some(taking) = &self.collections.taking else {
            return String::new();
        };
        let name = self.collection_name(taking.from);
        match &taking.songs[..] {
            [(_, title)] => t!(
                Msg::CollectionTakeOne,
                title = shown_title(title),
                name = name
            ),
            songs => t!(Msg::CollectionTake, count = songs.len(), name = name),
        }
    }

    pub(crate) fn delete_collection_heading(&self, id: Id) -> String {
        let name = self.collection_name(id);
        if self.collections.get(id).is_some_and(Collection::is_folder) {
            t!(Msg::CollectionDeleteFolder, name = name)
        } else {
            t!(Msg::CollectionDelete, name = name)
        }
    }

    pub(crate) fn delete_collection(&mut self, id: Id) {
        self.change_collections(Command::DeleteCollection(id), CollectionJob::Deleted);
    }

    pub(crate) fn collection_menu(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let menu = self
            .collections
            .menu
            .filter(|_| self.tab == 0 && !self.collapsed)?;
        let items = self.popup_items().iter().map(|control| {
            let (id, label) = match control {
                Control::CollectionNewFolder => ("collection-new-folder", Msg::CollectionNewFolder),
                Control::CollectionNew => ("collection-new", Msg::CollectionNew),
                Control::CollectionEdit => ("collection-edit", Msg::ProfileEdit),
                _ => ("collection-delete", Msg::MenuDelete),
            };
            self.menu_button(*control, id, t!(label), cx)
        });
        let surface = menu_surface()
            .id("collection-menu")
            .debug_selector(|| "collection-menu".into())
            .role(Role::Menu)
            .aria_label(t!(Msg::CollectionsHeader))
            .accessibility_id("collection-menu")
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
            .on_mouse_down_out(
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    // A press on + itself closes it without reopening.
                    this.new_menu_pressed_outside(event);
                    this.dismiss_popup_menus(false, window, cx);
                }),
            );
        let popup = match menu.position {
            Some(position) => anchored().position(position),
            None => anchored().anchor(Anchor::BottomLeft),
        };
        Some(
            deferred(popup.snap_to_window_with_margin(px(8.)).child(surface))
                .with_priority(1)
                .into_any_element(),
        )
    }

    // -----------------------------------------------------------------------
    // Tree

    /// The + button at the foot of the tree, with its menu above it.
    pub(crate) fn collection_add(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let menu = self
            .collections
            .menu
            .filter(|m| !m.on_row())
            .and_then(|_| self.collection_menu(cx));
        div()
            .relative()
            .children(menu.map(|menu| div().absolute().top(px(-4.)).left_0().child(menu)))
            .child(
                self.button(Control::CollectionAdd, "collection-add", "+", cx)
                    .aria_label(t!(Msg::CollectionAdd))
                    .px_0()
                    .w(px(CONTROL_H + 4.))
                    .text_size(px(TEXT_TITLE))
                    .when(self.library.is_none(), |d| {
                        mark_disabled(d).text_color(rgb(DISABLED))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, _, _| {
                            this.new_button_pressed(event.position);
                        }),
                    ),
            )
            .into_any_element()
    }

    /// Songs › All Songs, then the folders and collections.
    pub(crate) fn collection_sidebar(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let header = |msg: Msg| {
            div()
                .flex_shrink_0()
                .px_1()
                .text_size(px(TEXT_SMALL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(MUTED))
                .child(t!(msg))
        };
        let tree = self.collections.tree();
        let mut rows = tree
            .iter()
            .enumerate()
            .map(|(index, (id, depth))| self.collection_row(index, *id, *depth, cx))
            .collect::<Vec<_>>();
        let rest = rows.split_off(1);
        div()
            .id("collection-tree")
            .debug_selector(|| "collection-tree".into())
            .role(Role::Tree)
            .aria_label(t!(Msg::CollectionsHeader))
            .accessibility_id("collection-tree")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.collections.scroll)
            .flex()
            .flex_col()
            .gap(px(1.))
            // The order `tree_child` counts on.
            .child(header(Msg::TabSongs))
            .children(rows)
            .child(header(Msg::CollectionsHeader).mt_2())
            .when(rest.is_empty(), |d| {
                d.child(
                    div()
                        .px_1()
                        .text_color(rgb(MUTED))
                        .child(t!(Msg::NoCollections)),
                )
            })
            .children(rest)
            .into_any_element()
    }

    fn collection_row(
        &self,
        index: usize,
        id: Option<Id>,
        depth: usize,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let collection = id.and_then(|id| self.collections.get(id));
        let selected = self.collections.selected == id;
        let folder = collection.is_some_and(Collection::is_folder);
        let open = folder && !id.is_some_and(|id| self.collections.closed.contains(&id));
        let takes_songs = collection.is_some_and(Collection::is_picked);
        let name: SharedString = match collection {
            Some(collection) => collection.name.clone().into(),
            None => t!(Msg::AllSongs).into(),
        };
        let icon = match collection {
            None => icons::SONGS,
            Some(_) if folder => icons::OPEN,
            Some(_) => icons::COLLECTION,
        };
        let color = if selected { FOCUS_TEXT } else { MUTED };
        div()
            .id(("collection-row", index))
            .debug_selector(move || format!("collection-row-{index}"))
            .role(Role::TreeItem)
            .aria_label(name.clone())
            .aria_selected(selected)
            .aria_level(depth + 1)
            .when(folder, |d| d.aria_expanded(open))
            .accessibility_id(format!("collection-row-{index}"))
            .when(selected, |d| d.track_focus(&self.collections.focus))
            .key_context("SelaControl SelaCollections")
            .flex_shrink_0()
            .h(px(ROW_H))
            .pl(px(2. + INDENT * depth.min(MAX_INDENT_DEPTH) as f32))
            .pr_2()
            .flex()
            .items_center()
            .gap(px(5.))
            .rounded(px(RADIUS))
            .cursor_pointer()
            .map(|d| match selected {
                true => d.bg(rgb(SELECTED_ROW)),
                false => d.hover(|d| d.bg(rgb(HOVER))),
            })
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .when(takes_songs, |d| {
                d.drag_over::<SongDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
            })
            .on_action(cx.listener(|this, _: &MenuNext, _, cx| this.step_collection(true, cx)))
            .on_action(cx.listener(|this, _: &MenuPrevious, _, cx| this.step_collection(false, cx)))
            .on_action(cx.listener(|this, _: &MenuOpenSub, _, cx| this.fold_selected(false, cx)))
            .on_action(cx.listener(|this, _: &MenuCloseSub, _, cx| this.fold_selected(true, cx)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                window.prevent_default();
                if let Some(id) = id {
                    this.toggle_fold(id, cx);
                }
            }))
            .on_action(
                cx.listener(move |this, _: &DeleteCollectionRow, window, cx| {
                    if let Some(id) = id {
                        this.open_dialog(Dialog::DeleteCollection(id), window, cx);
                    }
                }),
            )
            .on_action(
                cx.listener(move |this, _: &OpenCollectionMenu, window, cx| {
                    let position = this
                        .collections
                        .scroll
                        .bounds_for_item(tree_child(index))
                        .map(|bounds| {
                            let offset = this.collections.scroll.offset();
                            bounds.bottom_left() + point(px(16.), offset.y)
                        })
                        .unwrap_or_default();
                    this.open_row_menu(id, position, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    // The menu takes focus, not the row.
                    window.prevent_default();
                    this.open_row_menu(id, event.position, window, cx);
                }),
            )
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) || event.is_right_click() {
                        return;
                    }
                    this.collections.focus.focus(window, cx);
                    this.select_collection(id, cx);
                    if event.click_count() == 2
                        && let Some(id) = id
                    {
                        this.edit_collection(id, window, cx);
                    }
                }),
            )
            .when_some(id, |d, id| {
                d.on_drop(cx.listener(move |this, drag: &SongDrag, _, cx| {
                    this.drop_on_collection(id, drag);
                    cx.notify();
                }))
            })
            .child(
                div()
                    .id(("collection-fold", index))
                    .debug_selector(move || format!("collection-fold-{index}"))
                    .size(px(ICON))
                    .flex_shrink_0()
                    .when(folder, |d| {
                        d.child(icons::icon(
                            if open {
                                icons::CHEVRON_DOWN
                            } else {
                                icons::CHEVRON_RIGHT
                            },
                            MUTED,
                        ))
                    })
                    .when_some(id.filter(|_| folder), |d, id| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_fold(id, cx);
                        }))
                    }),
            )
            .child(icons::icon(icon, color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(selected, |d| d.font_weight(FontWeight::MEDIUM))
                    .child(name),
            )
            .into_any_element()
    }
}

/// The place of tree row `index` among the scrolling element's children,
/// which also hold a header before All Songs and one after it.
fn tree_child(index: usize) -> usize {
    index + if index == 0 { 1 } else { 2 }
}
