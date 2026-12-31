//! Images and videos of the Media tab on their own: in Preview, on Live and in
//! the Schedule (M2-06, SRC-07, EW8-OBS-098). A file, with the title and settings it
//! has by then, becomes a hidden song of one slide without text, like a slide of a presentation, so schedules, bundles,
//! autosave and the file checks need no kind of their own. Its bytes are read
//! and its song is stored off the UI thread; what the operator asked for follows.

use super::*;
use crate::operator::playlist::{Becomes, Want as Playlist};
use sela::{
    background::{Aspect, Background, Fill},
    format::SlideFormat,
    storage::{MediaBook, MediaProperties, Section, Song},
    videos::{self, Lookups},
};

/// What a file is wanted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MediaUse {
    Preview,
    Live,
    /// Into the Schedule before this row.
    Add(usize),
    /// Into this item.
    Join(EntryId, Becomes),
    /// Behind the words of a new theme (Copy to Theme).
    Theme(sela::theme::Kind),
}

impl MediaUse {
    fn shows(self) -> bool {
        matches!(self, Self::Preview | Self::Live)
    }

    /// A double-click goes straight to Live, as in Songs.
    pub(crate) fn clicked(event: &gpui::ClickEvent) -> Self {
        if event.click_count() >= 2 {
            Self::Live
        } else {
            Self::Preview
        }
    }
}

struct Want {
    file: MediaFile,
    to: MediaUse,
    /// What was selected when it was asked for. Preview and Live give way to a
    /// newer selection.
    over: (Option<Version>, Option<EntryId>),
}

pub(crate) struct MediaItems {
    reader: Option<Lookups<(MediaFile, MediaProperties), Result<Song, String>>>,
    wants: Vec<Want>,
    /// Read, waiting for the library.
    read: Vec<(MediaFile, Song)>,
}

impl MediaItems {
    pub(crate) fn start(profile: Option<PathBuf>) -> Self {
        let reader = profile.and_then(|profile| {
            Lookups::start_with("sela-media-items", move |(file, own)| {
                song(&profile, file, own)
            })
            .ok()
        });
        Self {
            reader,
            wants: Vec::new(),
            read: Vec::new(),
        }
    }

    /// The next file for the library.
    pub(crate) fn take_read(&mut self) -> Option<(MediaFile, Song)> {
        (!self.read.is_empty()).then(|| self.read.remove(0))
    }

    /// Something newer goes live: the file comes to Preview only.
    pub(crate) fn stay_off_live(&mut self) {
        let mut wants = self.wants.iter_mut();
        if let Some(want) = wants.find(|want| want.to == MediaUse::Live) {
            want.to = MediaUse::Preview;
        }
    }

    /// Something newer was chosen for Preview, be it what it shows already.
    pub(crate) fn forget_shown(&mut self) {
        self.wants.retain(|want| !want.to.shows());
    }

    pub(crate) fn going_live(&self) -> bool {
        self.wants.iter().any(|want| want.to == MediaUse::Live)
    }

    /// A file that becomes an item of the Schedule.
    pub(crate) fn adding(&self) -> bool {
        let mut wants = self.wants.iter();
        wants.any(|want| matches!(want.to, MediaUse::Add(_)))
    }

    fn forget(&mut self, file: &MediaFile) {
        self.wants.retain(|want| want.file != *file);
    }

    fn ask(&self, book: &MediaBook) {
        if let Some(reader) = &self.reader {
            let mut files: Vec<(MediaFile, MediaProperties)> = Vec::new();
            for Want { file, .. } in &self.wants {
                let read = self.read.iter().any(|(read, _)| read == file);
                if !read && !files.iter().any(|(asked, _)| asked == file) {
                    files.push((file.clone(), book.get(file)));
                }
            }
            reader.want(files);
        }
    }
}

/// Auto is the whole picture on black, and a video that plays once, as for a
/// foreground in EW (EW8-OBS-098). Blocking: worker threads only.
fn song(profile: &Path, file: &MediaFile, own: &MediaProperties) -> Result<Song, String> {
    let fill = match file {
        MediaFile::Image(name) => Fill::Media(Some(
            images::image_ref(profile, name).map_err(|e| e.to_string())?,
        )),
        MediaFile::Video(name) => Fill::Video {
            video: videos::video_ref(profile, name).map_err(|e| e.message())?,
            repeat: own.repeating.unwrap_or(false),
            clip: own.clip,
        },
    };
    Ok(Song {
        masters: Default::default(),
        title: own.title_of(file).to_owned(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        sections: vec![Section {
            elements: Default::default(),
            // The same file gives the same song, so it is stored once.
            id: sela::deck::MEDIA_SLIDE,
            label: String::new(),
            lyrics: String::new(),
            format: SlideFormat::default(),
            background: Some(Background {
                fill,
                aspect: own.aspect.unwrap_or(Aspect::Maintain),
            }),
        }],
        variants: Vec::new(),
        master: None,
        looping: false,
    })
}

impl Operator {
    pub(crate) fn want_media(&mut self, file: MediaFile, to: MediaUse) {
        if to.shows() {
            self.unmask.cancel();
            self.media_items.forget_shown();
        }
        // It takes its place among what changes items now, though its file is
        // still to be read: the last one dropped wins.
        if let MediaUse::Join(into, becomes) = to {
            self.want_playlist(Playlist::Add {
                into,
                file: file.clone(),
                stored: None,
                becomes,
            });
        }
        let over = (self.selected_song, self.selected_entry);
        self.media_items.wants.push(Want { file, to, over });
        self.ask_items();
    }

    fn ask_items(&self) {
        // Until the library has said what the files are set to, they wait.
        if let Some(book) = self.media_details.book() {
            self.media_items.ask(book);
        }
    }

    /// Titles or settings changed: what was read with the old ones is read
    /// again.
    pub(crate) fn ask_media(&mut self) {
        self.media_items.read.clear();
        self.ask_items();
    }

    /// The selected row of the Media tab.
    pub(crate) fn selected_media(&self) -> Option<MediaFile> {
        match self.video.category {
            super::super::video::Category::Videos => {
                self.video.selected.clone().map(MediaFile::Video)
            }
            super::super::video::Category::Images => {
                self.selected_image.clone().map(MediaFile::Image)
            }
        }
    }

    pub(crate) fn add_media(&mut self) {
        match self.selected_media() {
            Some(file) => self.want_media(file, MediaUse::Add(usize::MAX)),
            None => self.schedule_message = Some(t!(Msg::SelectMediaFirst).into()),
        }
    }

    /// Of the footer under both lists.
    pub(crate) fn media_add_button(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let label = t!(Msg::AddToSchedule);
        self.button(Control::AddToSchedule, "add-to-schedule", label, cx)
            .when(self.selected_media().is_none(), |d| {
                mark_disabled(d).text_color(rgb(DISABLED))
            })
    }

    /// Go Live right after a click on a row: Preview still shows the item before
    /// it, which must not go on screen. True when it waits for the row's file.
    pub(crate) fn go_live_with_media(&mut self) -> bool {
        let now = (self.selected_song, self.selected_entry);
        let mut wants = self.media_items.wants.iter_mut();
        let shown = |want: &&mut Want| matches!(want.to, MediaUse::Preview | MediaUse::Live);
        let want = wants.find(|want| shown(want) && want.over == now);
        want.map(|want| want.to = MediaUse::Live).is_some()
    }

    pub(crate) fn poll_media_items(&mut self) -> bool {
        let importing = self.next_import();
        let reader = self.media_items.reader.as_ref();
        let Some(((file, own), read)) = reader.and_then(Lookups::poll) else {
            return importing;
        };
        if self
            .media_details
            .book()
            .is_none_or(|book| book.get(&file) != own)
        {
            self.ask_items();
            return importing;
        }
        match read {
            Ok(song) => self.media_items.read.push((file, song)),
            Err(error) => self.media_failed(&file, error),
        }
        true
    }

    fn media_failed(&mut self, file: &MediaFile, error: String) {
        self.media_items.forget(file);
        self.playlist_file_failed(file);
        self.media_message = Some(t!(
            Msg::MediaNotUsable,
            name = self.media_title(file),
            error = error
        ));
    }

    /// The library's answer: the file has a version now.
    pub(crate) fn media_stored(
        &mut self,
        file: MediaFile,
        reply: Result<Vec<(Version, Song)>, storage::Error>,
    ) {
        let stored = match reply {
            Ok(songs) => songs.into_iter().next(),
            Err(error) => return self.media_failed(&file, storage_message(error)),
        };
        let now = (self.selected_song, self.selected_entry);
        let (due, wants) = std::mem::take(&mut self.media_items.wants)
            .into_iter()
            .partition(|want| want.file == file);
        self.media_items.wants = wants;
        for Want { to, over, .. } in due {
            let Some((version, song)) = &stored else {
                return;
            };
            let version = *version;
            match to {
                MediaUse::Add(at) => {
                    self.add_entry(at, version, self.media_title(&file).to_owned());
                }
                MediaUse::Join(..) => {
                    let title = self.media_title(&file).to_owned();
                    self.playlist_file_stored(&file, version, &title);
                }
                MediaUse::Theme(kind) => {
                    let title = self.media_title(&file).to_owned();
                    self.theme_from_media(&title, kind, song);
                }
                _ if over != now => {}
                MediaUse::Preview => {
                    self.song_selection.clear();
                    self.focus_song(version);
                }
                MediaUse::Live => {
                    self.song_selection.clear();
                    self.version_to_live(version);
                }
            }
        }
    }
}
