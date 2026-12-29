//! Presentations of images and videos that play one after another (M4-02,
//! EW8-OBS-105 and 106): the slide that follows by itself, and items of the
//! Schedule that become one. EasyWorship has no playlist of its own; it makes
//! a presentation out of media and times its slides.
//!
//! Songs are read and stored by the library worker, one change at a time, so
//! two files dropped on an item quickly both end up in it.
use super::*;
use sela::{
    background::Fill,
    deck,
    masks::SubmissionState,
    playback::PlayState,
    storage::{Command, Id, MediaFile, Song},
    timing::{Advance, Shown, Timing},
};
use std::collections::VecDeque;

mod editor;

/// What an item of the Schedule is read for.
#[derive(Clone, Debug)]
pub(crate) enum Want {
    /// Other items leave the Schedule and become slides of `into`.
    Combine {
        into: EntryId,
        items: Vec<EntryId>,
    },
    /// A file of the Media tab becomes its last slide.
    Add {
        into: EntryId,
        file: Version,
        title: String,
    },
    Edit(EntryId),
}

pub(crate) enum PlaylistJob {
    Read(Want),
    Store(Store),
}

pub(crate) struct Store {
    into: EntryId,
    /// They leave the Schedule.
    gone: Vec<EntryId>,
    /// Combined from the menu: its slides and times come next.
    edit: bool,
}

#[derive(Default)]
pub(crate) struct Playlists {
    wants: VecDeque<Want>,
    store: Option<(Song, Store)>,
    editor: Option<editor::Editor>,
    /// Saved; the dialog can close.
    done: bool,
    /// The time of the slide on screen, by the request that showed it.
    shown: Option<(u64, Shown)>,
}

/// The slide on screen when another one is to follow it by itself.
struct Timed {
    request: u64,
    index: usize,
    next: usize,
    timing: Timing,
    /// As `Shown::left` takes it.
    video: Option<Option<PlayState>>,
}

impl Item {
    /// The slide `offset` places from `index`. The first one follows the last
    /// of a presentation that loops.
    pub(crate) fn neighbour(&self, index: usize, offset: isize) -> Option<usize> {
        let count = self.slides.len();
        match index.checked_add_signed(offset) {
            Some(at) if at < count => Some(at),
            Some(_) if self.looping && count > 0 => Some(0),
            _ => None,
        }
    }

    /// Only images and videos, so its slides can be ordered and timed.
    pub(crate) fn is_deck(&self) -> bool {
        self.arrangements.is_empty()
            && self.footers.is_none()
            && !self.foreign
            && !self.slides.is_empty()
            && self.slides.iter().all(|slide| {
                slide.text.is_empty()
                    && !matches!(background::plan(slide.background.as_ref()), Plan::Color(_))
            })
    }
}

impl Operator {
    // -----------------------------------------------------------------------
    // The next slide by itself

    /// `send` for a slide the operator or its time moves to: a video of its own
    /// starts from the beginning, also when the slide before showed the same.
    pub(crate) fn send_from_start(&mut self, index: usize) {
        let again = self
            .live
            .as_ref()
            .and_then(|item| item.slides.get(index))
            .is_some_and(|slide| self.is_on_air_alone(slide));
        self.send(index);
        if again {
            self.restart_video();
        }
    }

    fn timed(&self) -> Option<Timed> {
        let (request, index, clean) = self.presented?;
        let (item, output) = (self.on_air.as_ref()?, self.output.as_ref()?);
        let live = self.live.as_ref()?;
        if live.projected() != item.projected() {
            return None;
        }
        let mut timing = item.slides.get(index)?.format.timing?;
        let next = item.neighbour(index, 1)?;
        let mut video = self
            .live_video()
            .map(|_| output.media_status().map(|status| status.state));
        let failed = output.submission(request) == SubmissionState::Failed;
        if !failed
            && slides::slide_version(item.version, index).map(LiveState::Confirmed)
                != Some(output.live())
        {
            return None;
        }
        if failed || !clean {
            // The renderer could not show it and keeps the slide before, or it
            // shows black for a file that is gone: one broken file does not
            // hold up the show (best guess).
            timing = Timing {
                advance: Advance::Fixed,
                delay: 0,
            };
            video = None;
        }
        Some(Timed {
            request,
            index,
            next,
            timing,
            video,
        })
    }

    /// Something else is on its way to the screen, or about to be.
    fn live_is_changing(&self) -> bool {
        let output = self.output.as_ref();
        !self.pending_cues.is_empty()
            || self.deferred_send.is_some()
            || self.assets.is_held()
            || self.waits_to_go_live()
            || self.media_items.going_live()
            || output.is_some_and(|o| o.wanted().or(o.in_flight()).is_some())
    }

    /// Sends the slide after the one on screen once its time is up. True when
    /// it did. Masks do not stop the time (EasyWorship unobserved).
    pub(crate) fn poll_playlist(&mut self, now: Instant) -> bool {
        let timed = self
            .timed()
            // A newer request is waiting or failed; its slide has no time yet.
            .filter(|timed| timed.request == self.request_generation);
        let Some(timed) = timed else {
            self.playlists.shown = None;
            return false;
        };
        let shown = match &mut self.playlists.shown {
            Some((request, shown)) if *request == timed.request => shown,
            other => &mut other.insert((timed.request, Shown::new(now))).1,
        };
        if shown.left(timed.timing, timed.video, now) != Some(Duration::ZERO)
            || self.live_is_changing()
        {
            return false;
        }
        // A single picture that loops is already there.
        if timed.next == timed.index && timed.video.is_none() {
            return false;
        }
        self.send_from_start(timed.next);
        true
    }

    // -----------------------------------------------------------------------
    // Items that become one

    /// Of a row's menu; every other item of a popup menu always is.
    pub(crate) fn playlist_item_enabled(&self, item: Control) -> bool {
        let Some((id, _)) = self.item_menu else {
            return true;
        };
        match item {
            // Known once Preview shows the item, a moment after the click.
            Control::ItemMenuEdit => self
                .preview
                .as_ref()
                .is_some_and(|item| item.entry == Some(id) && item.is_deck()),
            Control::ItemMenuCombine => self.group_of(id).len() > 1,
            _ => true,
        }
    }

    /// The two items of a row's menu about slides, always drawn, so nothing
    /// moves under the pointer when Preview has caught up.
    pub(crate) fn playlist_menu(&self, cx: &mut Context<Self>) -> [gpui::Stateful<gpui::Div>; 2] {
        [
            (
                Control::ItemMenuEdit,
                "item-menu-edit",
                Msg::MenuEditPresentation,
            ),
            (
                Control::ItemMenuCombine,
                "item-menu-combine",
                Msg::MenuCombine,
            ),
        ]
        .map(|(control, id, label)| {
            let enabled = self.playlist_item_enabled(control);
            self.menu_button(control, id, t!(label), cx)
                .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
        })
    }

    pub(crate) fn choose_playlist_item(
        &mut self,
        item: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((id, _)) = self.item_menu.filter(|_| self.playlist_item_enabled(item)) else {
            return;
        };
        self.dismiss_popup_menus(true, window, cx);
        if item == Control::ItemMenuEdit {
            self.want_playlist(Want::Edit(id));
            return;
        }
        let mut items = self.group_of(id);
        let into = items.remove(0);
        self.want_playlist(Want::Combine { into, items });
    }

    /// Preview shows an item of the Schedule that a file can be added to
    /// (EW8-OBS-106).
    pub(crate) fn preview_takes_media(&self) -> bool {
        let shown = self.preview.as_ref();
        shown.is_some_and(|item| {
            item.is_deck() && item.entry.is_some() && item.entry == self.selected_entry
        })
    }

    pub(crate) fn media_to_preview(&mut self, drag: &MediaDrag) {
        if let Some(into) = self.selected_entry {
            self.want_media(drag.0.clone(), resources::MediaUse::Join(into));
        }
    }

    pub(crate) fn want_playlist(&mut self, want: Want) {
        self.schedule_message = None;
        self.playlists.wants.push_back(want);
    }

    /// The versions a want needs, its own item first; `None` once an item is
    /// gone or holds Bible verses.
    fn wanted_versions(&self, want: &Want) -> Option<Vec<Version>> {
        let version = |id: &EntryId| {
            let entry = self.schedule.get(*id)?;
            entry.scripture.is_none().then_some(entry.version)
        };
        match want {
            Want::Combine { into, items } => {
                std::iter::once(into).chain(items).map(version).collect()
            }
            Want::Add { into, file, .. } => Some(vec![version(into)?, *file]),
            Want::Edit(id) => Some(vec![version(id)?]),
        }
    }

    /// Items are still being read or stored.
    pub(crate) fn playlists_waiting(&self) -> bool {
        self.playlists.store.is_some() || !self.playlists.wants.is_empty()
    }

    pub(crate) fn take_playlist_job(&mut self) -> Option<(Command, Request)> {
        if let Some((song, store)) = self.playlists.store.take() {
            // No library song has this version: it is always one of its own.
            let none = Version {
                id: Id([0; 16]),
                revision: 0,
            };
            return Some((
                Command::ImportSongs(vec![(none, song)]),
                Request::Playlist(PlaylistJob::Store(store)),
            ));
        }
        // The dialog has the item now. What it saves comes first, and a file
        // dropped before it opened joins that.
        if self.dialog == Some(Dialog::Playlist) {
            return None;
        }
        while let Some(want) = self.playlists.wants.pop_front() {
            match self.wanted_versions(&want) {
                Some(versions) => {
                    let read = Request::Playlist(PlaylistJob::Read(want));
                    return Some((Command::Songs(versions), read));
                }
                None => self.not_a_deck(want),
            }
        }
        None
    }

    /// A file dropped on something else is an item before it, as ever. An item
    /// that left the Schedule meanwhile takes what was meant for it along.
    fn not_a_deck(&mut self, want: Want) {
        let (Want::Combine { into, .. } | Want::Add { into, .. } | Want::Edit(into)) = &want;
        let Some(at) = self.schedule.index(*into) else {
            return;
        };
        match want {
            Want::Add { file, title, .. } => self.add_entry(at, file, title),
            _ => self.schedule_message = Some(t!(Msg::PlaylistOnlyMedia).into()),
        }
    }

    pub(crate) fn playlist_replied(
        &mut self,
        job: PlaylistJob,
        reply: Result<Reply, storage::Error>,
        cx: &mut Context<Self>,
    ) {
        match (job, reply) {
            (PlaylistJob::Read(want), Ok(Reply::Songs(songs))) => self.join(want, songs, cx),
            (PlaylistJob::Store(store), Ok(Reply::Imported(stored))) => {
                if let Some((version, song)) = stored.into_iter().next() {
                    self.playlist_stored(store, version, song.title);
                }
            }
            (job, reply) => {
                let error = match reply {
                    Err(error) => format!("{error:?}"),
                    Ok(_) => return,
                };
                let message = t!(Msg::ScheduleStorageFailed, error = error);
                let saving =
                    matches!(job, PlaylistJob::Store(_)) && self.dialog == Some(Dialog::Playlist);
                match saving {
                    true => self.playlist_not_saved(message),
                    false => self.schedule_message = Some(message),
                }
            }
        }
    }

    fn join(&mut self, want: Want, songs: Vec<Song>, cx: &mut Context<Self>) {
        let decks = songs.iter().all(deck::is_deck);
        let (into, gone, edit) = match &want {
            _ if !decks => return self.not_a_deck(want),
            Want::Edit(id) => {
                if let Some(song) = songs.into_iter().next() {
                    self.open_playlist(*id, song, cx);
                }
                return;
            }
            Want::Combine { into, items } => (*into, items.clone(), true),
            Want::Add { into, .. } => (*into, Vec::new(), false),
        };
        // A name somebody gave stays; one that is only the file's does not fit
        // several of them.
        let title = match songs.first() {
            Some(first) if !self.is_named_after_its_file(first) => first.title.clone(),
            _ => t!(Msg::PlaylistNew).to_owned(),
        };
        let parts: Vec<&Song> = songs.iter().collect();
        match deck::join(&title, &parts) {
            Some(song) => {
                let store = Store { into, gone, edit };
                self.playlists.store = Some((song, store));
            }
            None => {
                self.schedule_message = Some(t!(Msg::PlaylistFull, max = deck::MAX_SLIDES));
            }
        }
    }

    fn is_named_after_its_file(&self, song: &Song) -> bool {
        let [section] = song.sections.as_slice() else {
            return false;
        };
        let file = match section.background.as_ref().map(|b| &b.fill) {
            Some(Fill::Media(Some(image))) => MediaFile::Image(image.name.clone()),
            Some(Fill::Video { video, .. }) => MediaFile::Video(video.name.clone()),
            _ => return false,
        };
        song.title == file.title() || song.title == self.media_title(&file)
    }

    /// The item shows the stored slides from now on. Live keeps what it has.
    fn playlist_stored(&mut self, store: Store, version: Version, title: String) {
        let Store { into, gone, edit } = store;
        if self.dialog == Some(Dialog::Playlist) {
            self.playlists.done = true;
        }
        if !self.schedule.set_version(into, version, title) {
            return;
        }
        let selected = self.selected_entry;
        for id in &gone {
            self.remove_entry(*id);
        }
        if selected.is_some_and(|id| id == into || gone.contains(&id)) {
            match gone.is_empty() {
                true => self.selected_song = Some(version),
                false => self.select_entry(into),
            }
        }
        if edit {
            self.playlists.wants.push_front(Want::Edit(into));
        }
    }
}
