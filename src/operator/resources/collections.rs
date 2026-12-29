//! The collections of Songs (M1-04) and Media (M2-06): the tree beside the
//! list, its menus, and what the selected folder or collection holds. Layout
//! and words follow EasyWorship's manual ("Collections"; docs/
//! reference-observations.md, EW8-OBS-087..091 and 102).
use super::super::controls::menu_surface;
use super::*;
use crate::ui::icons;
use gpui::Anchor;
use sela::{
    collections::{self, Collection, Kind, MediaFilter, Shelf},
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
    Media(Id),
    MediaPut(String),
    MediaTaken {
        from: Id,
        file: MediaFile,
        name: String,
    },
}

impl CollectionJob {
    /// It only reads.
    fn asks(&self) -> bool {
        matches!(self, Self::Load | Self::Songs(_) | Self::Media(_))
    }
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

/// The question before songs or a file leave a collection.
pub(crate) struct Taking {
    from: Id,
    pub(crate) songs: Vec<(Version, String)>,
    /// Instead of songs, in the Media tab.
    file: Option<MediaFile>,
    /// "Permanently delete from the library too", for one song.
    delete: bool,
    delete_row: FocusHandle,
}

/// The tree of one tab.
struct Tree {
    /// Without one, Songs shows all songs, and Media its open category.
    selected: Option<Id>,
    /// On the selected row, or the first one.
    focus: FocusHandle,
    scroll: ScrollHandle,
}

pub(crate) struct CollectionState {
    /// Those of every tab.
    pub(crate) list: Vec<Collection>,
    /// The list has to be read from the library.
    stale: bool,
    /// By `Shelf`.
    trees: [Tree; 2],
    /// Folders whose content is hidden.
    closed: HashSet<Id>,
    /// What the selected row of Songs holds; `None` until the library has
    /// answered.
    pub(super) songs: Option<Arc<HashSet<Id>>>,
    songs_stale: bool,
    /// The catalog without the songs outside the selected row.
    rows: Vec<(Version, String)>,
    /// What the selected row of Media holds; `None` until the library has
    /// answered.
    pub(super) media: Option<MediaFilter>,
    media_stale: bool,
    /// One change waiting for the storage worker.
    change: Option<(Command, CollectionJob)>,
    pub(crate) menu: Option<CollectionMenu>,
    pub(crate) taking: Option<Taking>,
    pub(crate) editor: Option<collection_editor::Editor>,
    /// The collection the open editor just saved.
    pub(super) done: Option<Id>,
}

impl CollectionState {
    /// The library took a file out by itself.
    pub(super) fn media_changed(&mut self) {
        self.media_stale = self.selected(Shelf::Media).is_some();
    }

    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            list: Vec::new(),
            stale: true,
            trees: Shelf::ALL.map(|_| Tree {
                selected: None,
                focus: cx.focus_handle().tab_index(TREE_TAB_INDEX).tab_stop(true),
                scroll: ScrollHandle::new(),
            }),
            closed: HashSet::new(),
            songs: None,
            songs_stale: false,
            rows: Vec::new(),
            media: None,
            media_stale: false,
            change: None,
            menu: None,
            taking: None,
            editor: None,
            done: None,
        }
    }

    pub(crate) fn selected(&self, shelf: Shelf) -> Option<Id> {
        self.trees[shelf as usize].selected
    }

    pub(crate) fn focused(&self, window: &Window) -> bool {
        self.trees.iter().any(|tree| tree.focus.is_focused(window))
    }

    /// The rows of the selected folder or collection; `None` for All Songs.
    pub(crate) fn rows(&self) -> Option<&[(Version, String)]> {
        self.selected(Shelf::Songs).map(|_| &self.rows[..])
    }

    pub(crate) fn get(&self, id: Id) -> Option<&Collection> {
        self.list.iter().find(|c| c.id == id)
    }

    pub(super) fn current(&self, shelf: Shelf) -> Option<&Collection> {
        self.get(self.selected(shelf)?)
    }

    /// Shows another row of a tab, or none. What it holds is asked for.
    pub(super) fn show(&mut self, shelf: Shelf, id: Option<Id>) {
        self.trees[shelf as usize].selected = id;
        match shelf {
            Shelf::Songs => {
                self.songs = None;
                self.songs_stale = id.is_some();
                self.rows.clear();
            }
            Shelf::Media => {
                self.media = None;
                self.media_stale = id.is_some();
            }
        }
    }

    /// The library changed: `rows` follow now, the rules' answer comes later.
    pub(crate) fn catalog_changed(&mut self, catalog: &[(Version, String)]) {
        self.songs_stale = self.selected(Shelf::Songs).is_some();
        self.filter(catalog);
    }

    pub(crate) fn forget(&mut self, version: Version) {
        self.rows.retain(|(v, _)| *v != version);
    }

    /// The songs a search looks through; `None` is all of them.
    pub(crate) fn scope(&self) -> Option<Arc<HashSet<Id>>> {
        self.selected(Shelf::Songs).and(self.songs.clone())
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

    /// The tree as shown: in Songs `None` for All Songs, then id and depth.
    fn tree(&self, shelf: Shelf) -> Vec<(Option<Id>, usize)> {
        let rows = collections::rows(&self.list, shelf, &self.closed).into_iter();
        let all = (shelf == Shelf::Songs).then_some((None, 0));
        all.into_iter()
            .chain(rows.map(|(index, depth)| (Some(self.list[index].id), depth)))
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
    /// Whose collections the open tab shows.
    pub(crate) fn shelf(&self) -> Shelf {
        if self.tab == 2 {
            Shelf::Media
        } else {
            Shelf::Songs
        }
    }

    fn tree(&self) -> &Tree {
        &self.collections.trees[self.shelf() as usize]
    }

    pub(super) fn focus_tree(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.tree().focus.focus(window, cx);
    }

    /// Under the list of the tab.
    fn collection_message(&mut self, shelf: Shelf, message: Option<(String, bool)>) {
        match shelf {
            Shelf::Songs => self.song_message = message,
            Shelf::Media => self.media_message = message.map(|(message, _)| message),
        }
    }

    /// Shows what a folder or collection holds; `None` shows all songs.
    pub(crate) fn select_collection(&mut self, id: Option<Id>, cx: &mut Context<Self>) {
        let shelf = self.shelf();
        if self.collections.selected(shelf) != id {
            self.collections.show(shelf, id);
            self.collection_message(shelf, None);
            match shelf {
                Shelf::Songs => {
                    self.search.rescope();
                    self.song_scroll.scroll_to_item(0, ScrollStrategy::Top);
                }
                Shelf::Media => {
                    self.media_grid.scroll_to_top();
                    self.list_media();
                }
            }
            // Asks the library now, not at the next tick.
            self.poll(cx);
        }
        let tree = self.collections.tree(shelf);
        let place = tree.iter().position(|(row, _)| *row == id);
        if let Some(place) = place {
            self.tree().scroll.scroll_to_item(tree_child(shelf, place));
        }
        cx.notify();
    }

    fn step_collection(&mut self, forward: bool, cx: &mut Context<Self>) {
        let selected = self.tree().selected;
        let tree = self.collections.tree(self.shelf());
        let next = match tree.iter().position(|(id, _)| *id == selected) {
            None => 0,
            Some(at) if forward => (at + 1).min(tree.len() - 1),
            Some(at) => at.saturating_sub(1),
        };
        self.select_collection(tree[next].0, cx);
    }

    /// Opens or closes the folder `id`. One that hides the selected row takes
    /// the selection.
    fn fold(&mut self, id: Id, close: bool, cx: &mut Context<Self>) {
        let selected = self.tree().selected;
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
            && selected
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
        let Some(row) = self.collections.current(self.shelf()) else {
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

    /// The selected collection, when songs or files can be taken out of it.
    pub(crate) fn picked_collection(&self) -> Option<Id> {
        self.collections
            .current(self.shelf())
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
        self.ask_taking(from, songs, None, window, cx);
    }

    /// Delete on a tile, or from its menu: out of the collection while one is
    /// shown, else out of the profile.
    pub(super) fn ask_delete_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (self.picked_collection(), self.selected_media()) {
            (Some(from), Some(file)) => self.ask_taking(from, Vec::new(), Some(file), window, cx),
            _ => self.delete_media(window, cx),
        }
    }

    fn ask_taking(
        &mut self,
        from: Id,
        songs: Vec<(Version, String)>,
        file: Option<MediaFile>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_dialog(Dialog::TakeSongs, window, cx);
        self.collections.taking = Some(Taking {
            from,
            songs,
            file,
            delete: false,
            delete_row: cx.focus_handle().tab_index(DIALOG_TAB_INDEX).tab_stop(true),
        });
    }

    /// Under the question: a check box, or where the file stays.
    pub(crate) fn taking_body(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let taking = self.collections.taking.as_ref()?;
        if taking.file.is_some() {
            return Some(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::CollectionMediaNote))
                    .into_any_element(),
            );
        }
        (taking.songs.len() == 1).then(|| {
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
                .into_any_element()
        })
    }

    pub(crate) fn confirm_taking(&mut self) {
        let Some(taking) = self.collections.taking.take() else {
            return;
        };
        if let Some(file) = taking.file {
            let job = CollectionJob::MediaTaken {
                from: taking.from,
                file: file.clone(),
                name: self.collection_name(taking.from),
            };
            self.change_collections(
                Command::ChangeCollectionMedia(taking.from, file, false),
                job,
            );
            return;
        }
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

    /// The name of a collection that takes what is dropped on it; says why
    /// another one does not.
    fn takes_drop(&mut self, id: Id) -> Option<String> {
        let target = self.collections.get(id)?;
        let name = target.name.clone();
        if target.is_picked() {
            return Some(name);
        }
        let refusal = if target.is_folder() {
            Msg::CollectionFolderDrop
        } else {
            Msg::CollectionRulesDrop
        };
        self.collection_message(self.shelf(), Some((t!(refusal, name = name), true)));
        None
    }

    fn drop_media_on_collection(&mut self, id: Id, file: MediaFile) {
        if let Some(name) = self.takes_drop(id) {
            self.change_collections(
                Command::ChangeCollectionMedia(id, file, true),
                CollectionJob::MediaPut(name),
            );
        }
    }

    fn drop_on_collection(&mut self, id: Id, drag: &SongDrag) {
        let Some(name) = self.takes_drop(id) else {
            return;
        };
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
        let busy = (!free).then(|| (t!(Msg::CollectionBusy).into(), true));
        self.collection_message(self.shelf(), busy);
        if free {
            self.collections.change = Some((command, job));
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
            && !state.media_stale
            && !matches!(self.request, Some(Request::Collections(_)))
    }

    pub(crate) fn collections_busy(&self) -> bool {
        self.collections.change.is_some()
            || matches!(&self.request, Some(Request::Collections(job)) if !job.asks())
    }

    /// The next storage request: a change, then the list, then what the
    /// selected rows hold.
    pub(crate) fn take_collection_job(&mut self) -> Option<(Command, Request)> {
        let state = &mut self.collections;
        let (command, job) = if let Some(change) = state.change.take() {
            change
        } else if std::mem::take(&mut state.stale) {
            (Command::Collections, CollectionJob::Load)
        } else if let Some(id) = state.selected(Shelf::Songs).filter(|_| state.songs_stale) {
            state.songs_stale = false;
            (Command::CollectionSongs(id), CollectionJob::Songs(id))
        } else {
            let id = state.selected(Shelf::Media).filter(|_| state.media_stale)?;
            state.media_stale = false;
            (Command::CollectionMedia(id), CollectionJob::Media(id))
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
                let selected = self.collections.selected(Shelf::Songs);
                if matches!(job, CollectionJob::Songs(id) if Some(id) == selected) {
                    self.collections.songs = Some(Arc::new(songs));
                    self.collections.filter(&self.catalog);
                    self.search.refresh();
                    self.drop_hidden_selection();
                }
            }
            Ok(Reply::CollectionMedia(files)) => {
                if let CollectionJob::Media(id) = job
                    && Some(id) == self.collections.selected(Shelf::Media)
                {
                    let filter = MediaFilter::new(&self.collections.list, id, files);
                    self.collections.media = Some(filter);
                    self.list_media();
                }
            }
            Ok(Reply::Collections(list)) => {
                self.collections.list = list;
                self.collections.songs_stale = self.collections.selected(Shelf::Songs).is_some();
                self.collections.media_stale = self.collections.selected(Shelf::Media).is_some();
                return self.collections_changed(job);
            }
            Ok(_) => {}
            Err(error) => self.collections_failed(job, error),
        }
        None
    }

    fn collections_changed(&mut self, job: CollectionJob) -> Option<usize> {
        for shelf in Shelf::ALL {
            let selected = self.collections.selected(shelf).is_some();
            if selected && self.collections.current(shelf).is_none() {
                self.collections.show(shelf, None);
                match shelf {
                    Shelf::Songs => self.search.rescope(),
                    Shelf::Media => self.list_media(),
                }
            }
        }
        match job {
            CollectionJob::Load
            | CollectionJob::Songs(_)
            | CollectionJob::Media(_)
            | CollectionJob::Deleted => {}
            CollectionJob::MediaPut(name) => {
                self.media_message = Some(t!(Msg::CollectionPutOne, name = name));
            }
            CollectionJob::MediaTaken { from, file, name } => {
                self.media_message = Some(t!(Msg::CollectionTakenOne, name = name));
                if self.collections.selected(Shelf::Media) == Some(from) {
                    // The tile leaves now, not with the library's next answer.
                    self.preview_neighbour(&file);
                    if let Some(shown) = &mut self.collections.media {
                        shown.forget(&file);
                    }
                    self.list_media();
                }
            }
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
                if self.collections.selected(Shelf::Songs) == Some(from) {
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
        // Named, not shown as an endless wait.
        let shelf = match &job {
            CollectionJob::Songs(_) => {
                self.collections.songs = Some(Arc::default());
                self.collections.filter(&self.catalog);
                Shelf::Songs
            }
            CollectionJob::Media(id) => {
                let filter = MediaFilter::new(&[], *id, HashSet::new());
                self.collections.media = Some(filter);
                Shelf::Media
            }
            _ => self.shelf(),
        };
        match &mut self.collections.editor {
            Some(_) if matches!(job, CollectionJob::Saved(_)) => {
                self.dialog_message = Some(message);
            }
            _ => self.collection_message(shelf, Some((message, true))),
        }
        // Whatever happened, show what the library holds.
        self.collections.stale = !job.asks();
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
        let shelf = self.shelf();
        let current = self.collections.current(shelf)?;
        let answered = match shelf {
            Shelf::Songs => self.collections.songs.is_some(),
            Shelf::Media => self.collections.media.is_some(),
        };
        if !answered {
            // The answer comes within a few frames.
            return Some(div().size_full().into_any_element());
        }
        let hint = match &current.kind {
            Kind::Folder => t!(Msg::CollectionFolderEmpty),
            Kind::Items { matching: None, .. } => match shelf {
                Shelf::Songs => t!(Msg::CollectionEmpty),
                Shelf::Media => t!(Msg::CollectionMediaEmpty),
            },
            Kind::Items { .. } => t!(Msg::CollectionRulesEmpty),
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
        let origin = self.tree().focus.clone();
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
        let on = menu.target.or(self.tree().selected);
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
        if let Some(file) = &taking.file {
            return t!(
                Msg::CollectionTakeOne,
                title = self.media_title(file),
                name = name
            );
        }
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

    pub(crate) fn collection_delete_note(&self) -> &'static str {
        match self.shelf() {
            Shelf::Songs => t!(Msg::CollectionDeleteNote),
            Shelf::Media => t!(Msg::CollectionMediaNote),
        }
    }

    pub(crate) fn delete_collection(&mut self, id: Id) {
        self.change_collections(Command::DeleteCollection(id), CollectionJob::Deleted);
    }

    pub(crate) fn collection_menu(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let menu = self
            .collections
            .menu
            .filter(|_| matches!(self.tab, 0 | 2) && !self.collapsed)?;
        let items = self.popup_items().into_iter().map(|control| {
            let (id, label) = match control {
                Control::CollectionNewFolder => ("collection-new-folder", Msg::CollectionNewFolder),
                Control::CollectionNew => ("collection-new", Msg::CollectionNew),
                Control::CollectionEdit => ("collection-edit", Msg::ProfileEdit),
                _ => ("collection-delete", Msg::MenuDelete),
            };
            self.menu_button(control, id, t!(label), cx)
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

    /// Under the tree, as wide as it is.
    pub(crate) fn collection_foot(&self, tree: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .w(px(tree - SPACE_XS))
            .flex_shrink_0()
            .px_1()
            .child(self.collection_add(cx))
            .into_any_element()
    }

    /// The + button at the foot of the tree, with its menu above it.
    fn collection_add(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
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

    /// The header, and the rows or that there are none.
    pub(crate) fn media_collections(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let mut children = vec![collections_header().into_any_element()];
        let tree = self.collections.tree(Shelf::Media);
        if tree.is_empty() {
            children.push(no_collections().into_any_element());
        }
        for (index, (id, depth)) in tree.into_iter().enumerate() {
            children.push(self.collection_row(index, id, depth, cx));
        }
        children
    }

    pub(crate) fn tree_scroll(&self) -> &ScrollHandle {
        &self.tree().scroll
    }

    /// Songs › All Songs, then the folders and collections.
    pub(crate) fn collection_sidebar(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tree = self.collections.tree(Shelf::Songs);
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
            .track_scroll(self.tree_scroll())
            .flex()
            .flex_col()
            .gap(px(1.))
            // The order `tree_child` counts on.
            .child(tree_header(Msg::TabSongs))
            .children(rows)
            .child(collections_header())
            .when(rest.is_empty(), |d| d.child(no_collections()))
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
        let shelf = self.shelf();
        let tree = self.tree();
        let selected = tree.selected == id;
        let holds_focus = selected || (index == 0 && tree.selected.is_none());
        let folder = collection.is_some_and(Collection::is_folder);
        let open = folder && !id.is_some_and(|id| self.collections.closed.contains(&id));
        let takes = collection.is_some_and(Collection::is_picked);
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
            .when(holds_focus, |d| d.track_focus(&tree.focus))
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
            .when(takes, |d| {
                d.drag_over::<SongDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
                    .drag_over::<MediaDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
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
                    let scroll = this.tree_scroll();
                    let position = scroll
                        .bounds_for_item(tree_child(shelf, index))
                        .map(|bounds| {
                            let offset = scroll.offset();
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
                    this.focus_tree(window, cx);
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
                .on_drop(cx.listener(move |this, drag: &MediaDrag, _, cx| {
                    this.drop_media_on_collection(id, drag.0.clone());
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

fn tree_header(msg: Msg) -> gpui::Div {
    div()
        .flex_shrink_0()
        .px_1()
        .text_size(px(TEXT_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(MUTED))
        .child(t!(msg))
}

fn collections_header() -> gpui::Div {
    tree_header(Msg::CollectionsHeader).mt_2()
}

fn no_collections() -> gpui::Div {
    div()
        .px_1()
        .text_color(rgb(MUTED))
        .child(t!(Msg::NoCollections))
}

/// The place of tree row `index` among the scrolling element's children. In
/// Songs a header is before All Songs and one after it; in Media the
/// categories and two headers come first.
fn tree_child(shelf: Shelf, index: usize) -> usize {
    match shelf {
        Shelf::Songs if index == 0 => 1,
        Shelf::Songs => index + 2,
        Shelf::Media => index + 3,
    }
}
