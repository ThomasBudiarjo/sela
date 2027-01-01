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
    deck, look,
    masks::SubmissionState,
    playback::{PlayState, clock_text, place_text},
    schedule::ItemTheme,
    storage::{Command, MediaFile, Song},
    theme::Theme,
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
    /// A file of the Media tab dropped on it.
    Add {
        into: EntryId,
        file: MediaFile,
        /// Its song and title, once it is read; what follows waits for it.
        stored: Option<(Version, String)>,
        becomes: Becomes,
    },
    /// A theme dropped on it, or on one slide of it.
    Look {
        into: EntryId,
        theme: Box<Theme>,
        slide: Option<SlidePart>,
    },
    Edit(EntryId),
    /// The theme in a presentation makes way for that of the item.
    Free(EntryId),
}

impl Want {
    /// Its own item first.
    fn items(&self) -> Vec<EntryId> {
        match self {
            Self::Combine { into, items } => std::iter::once(into).chain(items).copied().collect(),
            Self::Add { into, .. } | Self::Look { into, .. } => vec![*into],
            Self::Edit(into) | Self::Free(into) => vec![*into],
        }
    }

    /// The item that gets another look.
    fn changes(&self) -> Option<EntryId> {
        match self {
            Self::Add { into, .. } | Self::Look { into, .. } | Self::Free(into) => Some(*into),
            _ => None,
        }
    }

    fn reads_file(&self) -> bool {
        matches!(self, Self::Add { stored: None, .. })
    }
}

/// One slide of an item, by what stays the same when its look changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SlidePart {
    /// The part of its song it shows.
    Words(SectionId),
    Verse(VersePart),
}

impl SlidePart {
    pub(crate) fn of(item: &Item, at: usize) -> Option<Self> {
        let words = item.sections.get(at).copied().map(Self::Words);
        words.or_else(|| item.verses.get(at).copied().map(Self::Verse))
    }
}

/// What a file becomes of the item it is dropped on (EW8-OBS-106, 109). An item
/// of images and videos takes it as a slide in either case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Becomes {
    /// Its last slide.
    Slide,
    /// The background of all slides, or of one.
    Background(Option<SlidePart>),
}

pub(crate) enum PlaylistJob {
    /// With the version of its item.
    Read(Want, Version),
    Store(Box<Store>),
}

pub(crate) struct Store {
    into: EntryId,
    /// What it had when `want` was read.
    from: Version,
    /// Done again if it has something else by the time this is stored. `None`
    /// from the dialog, which nothing gets past.
    want: Option<Want>,
    /// They leave the Schedule.
    gone: Vec<EntryId>,
    /// Combined from the menu: its slides and times come next.
    edit: bool,
    /// It follows this theme from now on.
    theme: Option<Theme>,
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

impl Playlists {
    /// Those that need nothing but the library, with their place. One whose file
    /// is still being read holds back what came later for the same items.
    fn ready(&self) -> impl Iterator<Item = (usize, &Want)> {
        let mut held = Vec::new();
        self.wants.iter().enumerate().filter(move |(_, want)| {
            let items = want.items();
            let ready = !want.reads_file() && items.iter().all(|id| !held.contains(id));
            if !ready {
                held.extend(items);
            }
            ready
        })
    }

    fn next_ready(&mut self) -> Option<Want> {
        let at = self.ready().next()?.0;
        self.wants.remove(at)
    }

    /// The Schedule they were meant for is gone.
    pub(crate) fn forget(&mut self) {
        self.wants.clear();
        self.store = None;
    }
}

/// How a slide gives way, beside its name.
pub(crate) fn timing_text(timing: Option<Timing>) -> String {
    let (advance, delay, looped) = Timing::parts(timing);
    let time = match delay % 1000 {
        0 => clock_text(Duration::from_millis(delay.into())),
        _ => place_text(delay),
    };
    match advance {
        _ if looped => t!(Msg::LoopSlide).into(),
        Advance::Click => t!(Msg::AdvanceClick).into(),
        Advance::Fixed => time,
        Advance::Automatic if delay == 0 => t!(Msg::AdvanceAutomatic).into(),
        Advance::Automatic => format!("{} + {time}", t!(Msg::AdvanceAutomatic)),
    }
}

/// What that means. `video` is as in `Timing::advancing`.
pub(crate) fn timing_note(timing: Option<Timing>, video: bool) -> &'static str {
    let (advance, _, looped) = Timing::parts(timing);
    t!(match advance {
        _ if looped => Msg::LoopSlideNote,
        Advance::Click => Msg::AdvanceClickNote,
        Advance::Automatic if video => Msg::AdvanceVideoNote,
        Advance::Fixed if video => Msg::AdvanceFixedNote,
        _ => Msg::AdvanceImageNote,
    })
}

/// In EW's order.
pub(crate) const ADVANCES: [(Advance, Msg); 3] = [
    (Advance::Click, Msg::AdvanceClick),
    (Advance::Automatic, Msg::AdvanceAutomatic),
    (Advance::Fixed, Msg::AdvanceFixed),
];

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

    /// The slide that follows `index` by itself. One that loops comes again, with
    /// the rest of its words where they need several pages and there is a time to
    /// read them.
    fn follows(&self, index: usize, timing: Timing) -> Option<usize> {
        if !timing.looped {
            return self.neighbour(index, 1);
        }
        let page = self.pages.get(index).copied().flatten();
        let page = page.filter(|_| timing.delay > 0);
        Some(page.map_or(index, |page| match page.number < page.of {
            true => index + 1,
            false => index + 1 - usize::from(page.of),
        }))
    }

    /// Only images and videos, so its slides can be ordered and timed.
    pub(crate) fn is_deck(&self) -> bool {
        self.arrangements.is_empty()
            && self.passage.is_none()
            && !self.foreign
            && !self.slides.is_empty()
            && self.slides.iter().all(|slide| {
                slide.text.is_empty()
                    && slide.elements.is_empty()
                    // A blank slide of the Presentation Editor is edited there.
                    && slide.elements.kind.is_none()
                    && !matches!(background::plan(slide.background.as_ref()), Plan::Color(_))
            })
    }

    /// A deck, or slides of the Presentation Editor (M4-01b).
    pub(crate) fn is_presentation(&self) -> bool {
        self.is_deck() || self.slides.iter().any(|s| s.elements.says_kind())
    }
}

impl Operator {
    // -----------------------------------------------------------------------
    // The next slide by itself

    /// `send` for a slide the operator or its time moves to: a video of its own
    /// starts from the beginning, also when the slide before showed the same, and
    /// so does one on a slide that has ended when that slide comes again.
    pub(crate) fn send_from_start(&mut self, index: usize) {
        let again = self.starts_again(index);
        self.send(index);
        if again {
            self.restart_video();
        }
    }

    fn starts_again(&self, index: usize) -> bool {
        let slide = self.live.as_ref().and_then(|item| item.slides.get(index));
        // One that is to wait for the end needs a video that has not ended yet.
        let waits = slide.is_some_and(|slide| {
            let timing = slide.format.timing;
            timing.is_some_and(|t| t.advance == Advance::Automatic)
        });
        let status = self.output.as_ref().and_then(Supervisor::media_status);
        let ended = status.is_some_and(|status| status.state == PlayState::Ended);
        slide.is_some_and(|slide| self.is_on_air_alone(slide))
            || self.ended_on_air(index)
            || (waits && ended && self.keeps_video(index))
    }

    /// The same for a slide that follows by itself: a video that both have and
    /// whose end was waited for plays once more, and so does that of a slide that
    /// loops. The renderer alone would keep it as it is.
    fn plays_again(&self, timed: &Timed) -> bool {
        let round = timed.timing.looped && timed.next <= timed.index;
        let waited = timed.timing.advance == Advance::Automatic
            && timed.video == Some(Some(PlayState::Ended));
        (round || waited) && self.keeps_video(timed.next)
    }

    /// Whether the renderer goes on with the video on air for the slide at
    /// `index`. Another part of the file is opened anew, and so is one among the
    /// elements of another slide: the one before must not begin again meanwhile.
    fn keeps_video(&self, index: usize) -> bool {
        let slide = self.live.as_ref().and_then(|i| i.slides.get(index));
        let same = self.live.as_ref().map(Item::projected);
        let same = same == self.on_air.as_ref().map(Item::projected);
        let shown = match self.presented {
            Some(sent) if sent.background => slide.and_then(|s| s.background.as_ref()),
            Some(sent) if same && sent.slide == index => slide.and_then(|s| s.elements.film()),
            _ => None,
        };
        matches!(
            (background::plan(shown), self.live_video()),
            (Plan::Video(video, aspect, false, clip), Some((on_air, shape, false, played)))
                if *video == on_air && aspect == shape && clip == played
        )
    }

    fn timed(&self) -> Option<Timed> {
        let sent = self.presented?;
        let (request, index) = (sent.submission, sent.slide);
        let (item, output) = (self.on_air.as_ref()?, self.output.as_ref()?);
        let live = self.live.as_ref()?;
        if live.projected() != item.projected() {
            return None;
        }
        let slide = item.slides.get(index)?;
        let timing = slide.format.timing;
        let mut timing = timing.filter(|t| t.advance != Advance::Click)?;
        let shown = self.live_video();
        // A video beside or behind words that repeats has no end to wait for.
        let words = !slide.text.is_empty() || !slide.elements.is_empty();
        let endless = words && matches!(shown, Some((_, _, true, _)));
        let mut video = shown.map(|_| output.media_status().map(|status| status.state));
        let failed = output.submission(request) == SubmissionState::Failed;
        if !failed
            && slides::slide_version(item.version, index).map(LiveState::Confirmed)
                != Some(output.live())
        {
            return None;
        }
        if failed || (!sent.clean && video.is_none() && !words) {
            // The renderer could not show it and keeps the slide before, or it
            // shows only black for a file that is gone: one broken file does
            // not hold up the show (best guess). Words are still to be read.
            timing = Timing {
                advance: Advance::Fixed,
                delay: 0,
                ..timing
            };
            video = None;
        } else if endless && video != Some(Some(PlayState::Paused)) {
            video = None;
        }
        Some(Timed {
            request,
            index,
            next: item.follows(index, timing)?,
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
        let again = self.starts_again(timed.next) || self.plays_again(&timed);
        // What loops and does not begin again is already there.
        if timed.next == timed.index && !again {
            return false;
        }
        self.send(timed.next);
        if again {
            self.restart_video();
        }
        true
    }

    // -----------------------------------------------------------------------
    // Items that become one

    /// The items selected with `id` become slides of the first of them.
    pub(crate) fn combine_items(&mut self, id: EntryId) {
        let mut items = self.group_of(id);
        let into = items.remove(0);
        self.want_playlist(Want::Combine { into, items });
    }

    /// The item of the Schedule in Preview that a file or a theme can change.
    fn preview_entry(&self) -> Option<&Item> {
        let shown = self.preview.as_ref();
        shown.filter(|item| {
            let listed = item.entry.is_some_and(|id| self.schedule.get(id).is_some());
            listed && !item.foreign
        })
    }

    /// The item, and the part of its song on slide `at`, that something let go
    /// over Preview is for. Beside the slides it is for the selected item, which
    /// Preview may not show yet.
    fn dropped_on(&self, at: Option<usize>) -> Option<(EntryId, Option<SlidePart>)> {
        if let Some(at) = at {
            let item = self.preview_entry()?;
            return Some((item.entry?, Some(SlidePart::of(item, at)?)));
        }
        let entry = self.schedule.get(self.selected_entry?)?;
        Some((entry.id, None))
    }

    /// Whether Preview takes a file, and whether it matters on which slide.
    pub(crate) fn preview_takes_media(&self) -> (bool, bool) {
        let shown = self.preview_entry();
        (shown.is_some(), shown.is_some_and(|item| !item.is_deck()))
    }

    pub(crate) fn media_to_preview(&mut self, drag: &MediaDrag, slide: Option<usize>, ctrl: bool) {
        let Some((into, slide)) = self.dropped_on(slide) else {
            self.media_message = Some(t!(Msg::MediaOnItemsOnly).into());
            return;
        };
        let becomes = match ctrl {
            true => Becomes::Slide,
            false => Becomes::Background(slide),
        };
        self.media_joins(&drag.0, into, becomes);
    }

    /// A file for this item. Bible verses take one behind them only.
    pub(crate) fn media_joins(&mut self, file: &MediaFile, into: EntryId, becomes: Becomes) {
        if becomes == Becomes::Slide && self.has_verses(into) {
            self.media_message = Some(t!(Msg::MediaBehindVerses).into());
            return;
        }
        self.want_media(file.clone(), resources::MediaUse::Join(into, becomes));
    }

    pub(crate) fn has_verses(&self, id: EntryId) -> bool {
        let entry = self.schedule.get(id);
        entry.is_some_and(|entry| entry.scripture.is_some())
    }

    /// A file let go on an item, not on one of its slides.
    pub(crate) fn media_to_item(&mut self, drag: &MediaDrag, into: EntryId, ctrl: bool) {
        let becomes = match ctrl {
            true => Becomes::Slide,
            false => Becomes::Background(None),
        };
        self.media_joins(&drag.0, into, becomes);
    }

    /// A theme for what Preview shows, or for one slide of it (EW8-OBS-109). A
    /// song that is not in the Schedule wears it only here, on Live and when it
    /// is added. False when what it shows takes none.
    pub(crate) fn theme_to_preview(&mut self, theme: &Theme, slide: Option<usize>) -> bool {
        if let Some((into, slide)) = self.dropped_on(slide) {
            self.theme_to_item(theme, into, slide);
            return true;
        }
        let why = match &self.preview {
            None => Msg::ThemeSelectSong,
            Some(item) if item.foreign || item.is_deck() => Msg::LookOnlyWords,
            Some(_) if slide.is_some() => Msg::LookAddFirst,
            // A search or another click left it behind, or its item is gone.
            Some(item)
                if match item.verses.is_empty() {
                    true => self.selected_song != Some(item.version),
                    false => item.entry.is_some(),
                } =>
            {
                Msg::ThemeSelectSong
            }
            Some(item) => {
                self.themes.composed = Some((item.version, theme.clone()));
                self.dress_verses();
                let name = resources::theme_name(theme);
                self.themes.message = Some((t!(Msg::ThemeInPreviewOnly, name = name), false));
                return true;
            }
        };
        self.themes.message = Some((t!(why).into(), true));
        false
    }

    pub(crate) fn theme_to_item(&mut self, theme: &Theme, into: EntryId, slide: Option<SlidePart>) {
        self.themes.message = None;
        // A file dropped before it comes first.
        let mut wants = self.playlists.wants.iter();
        let waits = wants.any(|want| want.changes() == Some(into)) || self.look_is_changing(into);
        if self.has_verses(into) && !waits {
            return self.theme_on_verses(theme, into, slide);
        }
        self.want_playlist(Want::Look {
            into,
            theme: Box::new(theme.clone()),
            slide,
        });
    }

    fn theme_on_verses(&mut self, theme: &Theme, into: EntryId, slide: Option<SlidePart>) {
        match slide {
            Some(SlidePart::Verse(verse)) => {
                self.change_verses(into, |look| look.with_verse(verse, theme.clone()));
            }
            _ => {
                self.follow_theme(into, theme);
                self.dress_verses();
            }
        }
    }

    pub(crate) fn want_playlist(&mut self, want: Want) {
        self.schedule_message = None;
        self.playlists.wants.push_back(want);
    }

    /// A file somebody dropped on an item has a song now.
    pub(crate) fn playlist_file_stored(&mut self, read: &MediaFile, version: Version, title: &str) {
        for want in &mut self.playlists.wants {
            if let Want::Add { file, stored, .. } = want
                && file == read
                && stored.is_none()
            {
                *stored = Some((version, title.to_owned()));
            }
        }
    }

    pub(crate) fn playlist_file_failed(&mut self, read: &MediaFile) {
        let waits =
            |want: &Want| matches!(want, Want::Add { file, stored: None, .. } if file == read);
        self.playlists.wants.retain(|want| !waits(want));
    }

    /// A file or a theme is about to change this item, and the library is all
    /// that is asked for it: Go Live waits for that, but not for a file that is
    /// still being read.
    pub(crate) fn look_is_changing(&self, id: EntryId) -> bool {
        let running = match &self.request {
            Some(Request::Playlist(PlaylistJob::Read(want, _))) => Some(want),
            Some(Request::Playlist(PlaylistJob::Store(store))) => store.want.as_ref(),
            _ => None,
        };
        let stored = self.playlists.store.as_ref();
        let next = self.playlists.ready().map(|(_, want)| want);
        running
            .into_iter()
            .chain(stored.and_then(|(_, store)| store.want.as_ref()))
            .chain(next)
            .any(|want| want.changes() == Some(id))
    }

    /// The versions a want needs, its own item first; `None` once an item is
    /// gone or holds Bible verses.
    fn wanted_versions(&self, want: &Want) -> Option<Vec<Version>> {
        // Bible verses are in the Schedule: only the file is asked for.
        if let Want::Add {
            into,
            stored: Some((file, _)),
            becomes: Becomes::Background(_),
            ..
        } = want
            && self.has_verses(*into)
        {
            return Some(vec![*file]);
        }
        let version = |id: &EntryId| {
            let entry = self.schedule.get(*id)?;
            entry.scripture.is_none().then_some(entry.version)
        };
        match want {
            Want::Combine { into, items } => {
                std::iter::once(into).chain(items).map(version).collect()
            }
            Want::Add { into, stored, .. } => Some(vec![version(into)?, stored.as_ref()?.0]),
            Want::Edit(id) | Want::Free(id) | Want::Look { into: id, .. } => {
                Some(vec![version(id)?])
            }
        }
    }

    /// Items are still being read or stored.
    pub(crate) fn playlists_waiting(&self) -> bool {
        self.playlists.store.is_some() || !self.playlists.wants.is_empty()
    }

    /// Something is being read or stored that changes the Schedule once it is.
    /// A close before that would lose it without a question.
    pub(crate) fn items_coming(&self) -> bool {
        let stores =
            |request: &Request| matches!(request, Request::Playlist(_) | Request::BlankItem);
        self.playlists_waiting()
            || self.media_items.adding()
            || self.media_files.adding()
            || self.request.as_ref().is_some_and(stores)
            || self.queued.as_ref().is_some_and(|(_, next)| stores(next))
    }

    pub(crate) fn take_playlist_job(&mut self) -> Option<(Command, Request)> {
        if let Some((song, store)) = self.playlists.store.take() {
            return Some((
                Command::ImportItem(store.from, song),
                Request::Playlist(PlaylistJob::Store(Box::new(store))),
            ));
        }
        // The dialog has the item now. What it saves comes first, and a file
        // dropped before it opened joins that.
        if self.dialog == Some(Dialog::Playlist) {
            return None;
        }
        while let Some(want) = self.playlists.next_ready() {
            if let Want::Look { into, theme, slide } = &want
                && self.has_verses(*into)
            {
                self.theme_on_verses(theme, *into, *slide);
                continue;
            }
            match self.wanted_versions(&want) {
                Some(versions) => {
                    let read = Request::Playlist(PlaylistJob::Read(want, versions[0]));
                    return Some((Command::Songs(versions), read));
                }
                None => self.not_a_deck(want),
            }
        }
        None
    }

    /// The change a Go Live waits for does not come: the look before is not what
    /// was asked for, and the message says why.
    fn drop_changed_live(&mut self, item: Option<EntryId>) {
        self.live_entry_on_load.take_if(|id| item == Some(*id));
    }

    fn playlist_refused(&mut self, message: String) {
        match self.dialog == Some(Dialog::Playlist) {
            true => self.playlist_not_saved(message),
            false => self.schedule_message = Some(message),
        }
    }

    /// A file dropped on something else is an item before it, as ever. An item
    /// that left the Schedule meanwhile takes what was meant for it along.
    fn not_a_deck(&mut self, want: Want) {
        let Some(at) = self.schedule.index(want.items()[0]) else {
            return;
        };
        self.drop_changed_live(want.changes());
        match want {
            Want::Add { stored, .. } => {
                if let Some((version, title)) = stored {
                    self.add_entry(at, version, title);
                }
            }
            Want::Free(_) => {}
            Want::Look { .. } => {
                self.themes.message = Some((t!(Msg::LookOnlyWords).into(), true));
            }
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
            (PlaylistJob::Read(want, from), Ok(Reply::Songs(songs))) => {
                self.join(want, from, songs, cx);
            }
            (PlaylistJob::Store(store), Ok(Reply::Imported(stored))) => {
                if let Some((version, song)) = stored.into_iter().next() {
                    self.playlist_stored(*store, version, song.title, cx);
                }
            }
            (job, reply) => {
                let error = match reply {
                    Err(error) => format!("{error:?}"),
                    Ok(_) => return,
                };
                self.drop_changed_live(match &job {
                    PlaylistJob::Read(want, _) => want.changes(),
                    PlaylistJob::Store(store) => store.want.as_ref().and_then(Want::changes),
                });
                self.playlist_refused(t!(Msg::ScheduleStorageFailed, error = error));
            }
        }
    }

    /// `from`: the version of its item that `songs` begins with.
    fn join(&mut self, want: Want, from: Version, songs: Vec<Song>, cx: &mut Context<Self>) {
        if let Want::Add {
            into,
            becomes: Becomes::Background(slide),
            ..
        } = &want
            && self.has_verses(*into)
        {
            let verse = match slide {
                Some(SlidePart::Verse(verse)) => Some(*verse),
                _ => None,
            };
            if let Some(background) = songs.first().and_then(|song| self.file_background(song)) {
                self.change_verses(*into, |look| look.with_background(verse, &background));
            }
            return;
        }
        let decks = songs.iter().all(deck::is_deck);
        let (into, gone, edit) = match &want {
            Want::Free(into) => {
                let song = look::without_theme(&songs[0]);
                if song != songs[0] {
                    let store = Store {
                        into: *into,
                        from,
                        want: Some(want),
                        gone: Vec::new(),
                        edit: false,
                        theme: None,
                    };
                    self.playlists.store = Some((song, store));
                }
                return;
            }
            Want::Edit(id) if !decks => return self.edit_words(*id, cx),
            _ if !decks => return self.change_look(want, from, &songs),
            Want::Look { .. } => return self.not_a_deck(want),
            Want::Edit(id) => {
                if let Some(song) = songs.into_iter().next() {
                    self.open_playlist(*id, from, song, cx);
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
                let store = Store {
                    into,
                    from,
                    want: Some(want),
                    gone,
                    edit,
                    theme: None,
                };
                self.playlists.store = Some((song, store));
            }
            None => {
                self.drop_changed_live(want.changes());
                self.schedule_message = Some(t!(Msg::PlaylistFull, max = deck::MAX_SLIDES));
            }
        }
    }

    /// Another look for Bible verses, made from the one they have.
    fn change_verses(&mut self, id: EntryId, change: impl FnOnce(&ItemTheme) -> ItemTheme) {
        let Some(entry) = self.schedule.get(id) else {
            return;
        };
        let own = entry.theme.clone();
        let library = || self.capturable_theme(resources::VERSES);
        // Not a substitute, which would stay and be saved.
        let Some(look) = own.or_else(|| Some(ItemTheme::new(library()?, false))) else {
            self.drop_changed_live(Some(id));
            self.schedule_message = Some(t!(Msg::ThemesNotRead).into());
            return;
        };
        let look = change(&look);
        self.schedule.set_look(id, look);
        self.dress_verses();
    }

    /// A file or a theme on an item that has words. The library song, other
    /// copies of the item and Live keep what they have.
    fn change_look(&mut self, want: Want, from: Version, songs: &[Song]) {
        let (Want::Add { into, .. } | Want::Look { into, .. }) = &want else {
            return self.not_a_deck(want);
        };
        let (into, song) = (*into, &songs[0]);
        let slide = match &want {
            Want::Look { slide, .. } => *slide,
            Want::Add {
                becomes: Becomes::Background(slide),
                ..
            } => *slide,
            _ => None,
        };
        let slide = match slide {
            Some(SlidePart::Words(section)) => Some(section),
            _ => None,
        };
        if slide.is_some_and(|slide| song.sections.iter().all(|s| s.id != slide)) {
            self.drop_changed_live(Some(into));
            let why = t!(Msg::LookSlideGone).to_owned();
            match want {
                Want::Look { .. } => self.themes.message = Some((why, true)),
                _ => self.media_message = Some(why),
            }
            return;
        }
        let mut follows = None;
        let changed = match &want {
            Want::Look {
                theme, slide: None, ..
            } => {
                follows = Some((**theme).clone());
                look::plain(song)
            }
            Want::Look {
                theme,
                slide: Some(_),
                ..
            } => slide.map_or_else(|| song.clone(), |at| look::with_theme(song, at, theme)),
            Want::Add {
                becomes: Becomes::Background(_),
                ..
            } => {
                let Some(background) = self.file_background(&songs[1]) else {
                    return;
                };
                look::with_background(song, slide, &background)
            }
            _ => match look::with_slide(song, &songs[1]) {
                Some(longer) => longer,
                None => {
                    self.drop_changed_live(Some(into));
                    self.schedule_message = Some(t!(Msg::PlaylistFull, max = deck::MAX_SLIDES));
                    return;
                }
            },
        };
        // Those of the theme and the slide's own can be too many for one slide.
        let mut elements = changed.sections.iter().map(|s| &s.elements);
        if let Some(refused) = elements.find(|elements| !elements.is_valid()) {
            self.drop_changed_live(Some(into));
            let max = sela::element::MAX_ELEMENTS;
            let why = match refused.list.len() > max {
                true => t!(Msg::ElementsFull, max = max),
                false => t!(Msg::SongWouldExceed).into(),
            };
            self.themes.message = Some((why, true));
            return;
        }
        if changed != *song {
            let store = Store {
                into,
                from,
                want: Some(want),
                gone: Vec::new(),
                edit: false,
                theme: follows,
            };
            self.playlists.store = Some((changed, store));
        } else if let Some(theme) = follows {
            self.follow_theme(into, &theme);
        }
    }

    fn follow_theme(&mut self, into: EntryId, theme: &Theme) {
        self.schedule.set_theme(&[into], Some(theme));
        let name = resources::theme_name(theme);
        self.themes.message = Some((t!(Msg::ThemeAppliedItem, name = name, count = 1), false));
    }

    /// The file a song of one picture or video was made from.
    fn file_of(song: &Song) -> Option<MediaFile> {
        let [section] = song.sections.as_slice() else {
            return None;
        };
        match &section.background.as_ref()?.fill {
            Fill::Media(Some(image)) => Some(MediaFile::Image(image.name.clone())),
            Fill::Video { video, .. } => Some(MediaFile::Video(video.name.clone())),
            _ => None,
        }
    }

    pub(crate) fn file_background(&self, song: &Song) -> Option<background::Background> {
        let own = self.media_details.book()?.get(&Self::file_of(song)?);
        let shown = song.sections[0].background.as_ref()?;
        Some(look::as_background(shown, own.aspect, own.repeating))
    }

    fn is_named_after_its_file(&self, song: &Song) -> bool {
        Self::file_of(song)
            .is_some_and(|file| song.title == file.title() || song.title == self.media_title(&file))
    }

    /// The item shows the stored slides from now on. Live keeps what it has.
    fn playlist_stored(
        &mut self,
        store: Store,
        version: Version,
        title: String,
        cx: &mut Context<Self>,
    ) {
        let Store {
            into,
            from,
            want,
            gone,
            edit,
            theme,
        } = store;
        let changes = want.as_ref().and_then(Want::changes);
        let changed = |entry: &sela::schedule::Entry| entry.version != from;
        if self.schedule.get(into).is_none_or(changed) {
            match want {
                // Other words were stored for it meanwhile: they get the change too.
                // One that is gone needs it no more (`not_a_deck`).
                Some(want) => self.playlists.wants.push_front(want),
                None => self.playlist_refused(t!(Msg::ItemGone).into()),
            }
            return;
        }
        // Words somebody typed for it could not be stored any more.
        if crate::song_library::ask_item_editor(Some(into), cx) {
            self.drop_changed_live(changes);
            self.playlist_refused(t!(Msg::ItemEditorWaits).into());
            return;
        }
        if self.dialog == Some(Dialog::Playlist) {
            self.playlists.done = true;
        }
        if !self.schedule.set_version(into, version, title) {
            return;
        }
        crate::song_library::close_item_editors(Some(into), cx);
        if let Some(theme) = theme {
            self.follow_theme(into, &theme);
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
