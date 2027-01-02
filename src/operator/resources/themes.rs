//! Themes tab (M1-08): the library's themes for songs, scriptures and
//! presentations (M1-08c) with rendered thumbnails and their warnings, the
//! default of each kind, and applying a theme to the selected song or schedule
//! items. The Themes tab exists in EasyWorship
//! 8.0.49 (EW8-OBS-010); its content is unobserved, so this layout is a
//! best guess (docs/reference-observations.md, "Themes — UNOBSERVED best
//! guesses"). "Set as Default" follows EW8-OBS-019 ("Set As Default Song
//! Theme"). Nothing here changes Live: a themed item reaches the audience
//! only through the next Go Live.
use super::*;
use crate::{operator::controls::chrome_button, operator::playlist::Want, song_library::ThemeList};
use sela::{
    look,
    scene::Part,
    schedule::ItemTheme,
    theme::{self, Kind, Theme, ThemeId, ThemeSet, Wish},
};

/// Focus band of the tab's buttons and rows, after the image rows.
const THEME_TAB_INDEX: isize = 2400;
/// The kinds beside the list come before it.
const KIND_TAB_INDEX: isize = THEME_TAB_INDEX - 3;
const ROW_TAB_INDEX: isize = 2500;
/// Thumbnail size shown in a row (the render is 160x90).
/// How long a theme load that failed on a lock held by another connection
/// (or a full worker queue) waits before it is tried again.
pub(crate) const THEME_RETRY: Duration = Duration::from_secs(2);
const THUMB_W: f32 = 96.;
const THUMB_H: f32 = 54.;

/// The tab's footer commands, in keyboard order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThemeAction {
    New,
    Edit,
    Duplicate,
    Delete,
    SetDefault,
    ApplySong,
    ApplyItem,
    ItemSongTheme,
}

impl ThemeAction {
    pub(crate) const ALL: [ThemeAction; 8] = [
        Self::New,
        Self::Edit,
        Self::Duplicate,
        Self::Delete,
        Self::SetDefault,
        Self::ApplySong,
        Self::ApplyItem,
        Self::ItemSongTheme,
    ];

    /// Stable element and accessibility id, the same in every language.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::New => "theme-new",
            Self::Edit => "theme-edit",
            Self::Duplicate => "theme-duplicate",
            Self::Delete => "theme-delete",
            Self::SetDefault => "theme-set-default",
            Self::ApplySong => "theme-apply-song",
            Self::ApplyItem => "theme-apply-item",
            Self::ItemSongTheme => "theme-item-song-theme",
        }
    }

    fn label(self, confirming: bool) -> &'static str {
        t!(match self {
            Self::New => Msg::ThemeNew,
            Self::Edit => Msg::ThemeEdit,
            Self::Duplicate => Msg::ThemeDuplicate,
            Self::Delete if confirming => Msg::ThemeConfirmDelete,
            Self::Delete => Msg::ThemeDelete,
            Self::SetDefault => Msg::ThemeSetDefault,
            Self::ApplySong => Msg::ThemeApplySong,
            Self::ApplyItem => Msg::ThemeApplyItem,
            Self::ItemSongTheme => Msg::ThemeItemSongTheme,
        })
    }
}

/// Bible verses follow the default theme for scriptures.
pub(crate) const VERSES: Wish = Wish {
    kind: Kind::Scripture,
    theme: None,
};

/// What a theme storage reply completes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ThemeJob {
    Load,
    Saved(String),
    /// Made of a file (Copy to Theme).
    FromMedia(String),
    Deleted(String),
    Default(Kind, String),
    AppliedSong {
        name: String,
        count: usize,
        songs: Vec<storage::Id>,
        theme: ThemeId,
    },
}

/// One rendered row thumbnail and the theme's warnings at an output size.
pub(crate) struct ThemeThumb {
    pub(crate) image: Option<Arc<gpui::RenderImage>>,
    pub(crate) warnings: Vec<String>,
    language: Language,
}

pub(crate) struct ThemeState {
    pub(crate) set: ThemeSet,
    /// A reply has filled `set` at least once.
    pub(crate) loaded: bool,
    /// The last load failed: `set` may not be the library's (it can be
    /// empty), so no schedule entry captures a snapshot from it.
    pub(crate) failed: bool,
    /// The editors do not know of `set` yet (`ThemeList`).
    unshared: bool,
    /// The library may have changed: reload when the worker is free.
    pub(crate) stale: bool,
    /// A load failed on a transient lock or a full queue: reload at this
    /// time (one retry pending at a time, see `THEME_RETRY`).
    pub(crate) retry_at: Option<Instant>,
    /// One write waiting for the storage worker.
    job: Option<(storage::Command, ThemeJob)>,
    /// The kind the list shows.
    pub(crate) kind: Kind,
    /// Highlighted row; `ThemeId::BUILT_IN` is the built-in row.
    pub(crate) selected: ThemeId,
    pub(crate) message: Option<(String, bool)>,
    /// A theme tried on a library song in Preview, by that song's revision. The
    /// library does not know of it.
    pub(crate) composed: Option<(Version, Theme)>,
    /// Delete was pressed once for this theme; the next press deletes.
    pub(crate) confirm_delete: Option<ThemeId>,
    /// By theme stamp and output extent; pruned to the listed themes.
    pub(crate) thumbs: HashMap<(u64, u32, u32), ThemeThumb>,
    thumb_task: Option<Task<()>>,
    rows: Vec<FocusHandle>,
    buttons: Vec<FocusHandle>,
    kinds: [FocusHandle; 3],
    /// An opened schedule file's theme snapshots, waiting for its songs to
    /// resolve against the library.
    pub(crate) opening: Option<(PathBuf, Vec<Option<ItemTheme>>)>,
}

impl ThemeState {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            set: ThemeSet::default(),
            loaded: false,
            failed: false,
            unshared: false,
            stale: true,
            retry_at: None,
            job: None,
            kind: Kind::Song,
            selected: ThemeId::BUILT_IN,
            message: None,
            composed: None,
            confirm_delete: None,
            thumbs: HashMap::new(),
            thumb_task: None,
            opening: None,
            rows: Vec::new(),
            kinds: std::array::from_fn(|i| {
                cx.focus_handle()
                    .tab_index(KIND_TAB_INDEX + i as isize)
                    .tab_stop(true)
            }),
            buttons: (0..ThemeAction::ALL.len())
                .map(|i| {
                    cx.focus_handle()
                        .tab_index(THEME_TAB_INDEX + i as isize)
                        .tab_stop(true)
                })
                .collect(),
        }
    }

    /// The built-in row first, then the library's themes of the kind by name.
    pub(crate) fn rows(&self) -> Vec<Theme> {
        let own = self.set.themes.iter().filter(|t| t.kind == self.kind);
        std::iter::once(Theme::built_in())
            .chain(own.cloned())
            .collect()
    }

    /// The rows as their pictures have them: Sela's own theme is one of every
    /// kind, and each kind has other samples.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = Theme> {
        let kind = self.kind;
        let rows = self.rows().into_iter();
        rows.map(move |theme| Theme { kind, ..theme })
    }

    pub(crate) fn selected_theme(&self) -> Option<Theme> {
        if self.selected == ThemeId::BUILT_IN {
            return Some(Theme::built_in());
        }
        self.set.get(self.selected).cloned()
    }

    /// `set` is the library's theme set, so a schedule entry may freeze its
    /// song's theme from it.
    pub(crate) fn trusted(&self) -> bool {
        self.loaded && !self.failed
    }

    pub(crate) fn composed_for(&self, version: Version) -> Option<&Theme> {
        let (song, theme) = self.composed.as_ref()?;
        (*song == version).then_some(theme)
    }

    /// The id of the kind's default theme as rows show it.
    fn default_id(&self) -> ThemeId {
        self.set.defaults[self.kind.index()]
            .filter(|id| self.set.get(*id).is_some())
            .unwrap_or(ThemeId::BUILT_IN)
    }
}

/// A theme's name as the operator reads it (the built-in name is localized).
pub(crate) fn theme_name(theme: &Theme) -> String {
    if theme.is_built_in() {
        t!(Msg::ThemeBuiltIn).to_string()
    } else {
        theme.name.clone()
    }
}

impl Operator {
    /// The next theme storage command, ahead of a Songs reload: a queued
    /// write, else a reload when the library may have changed.
    pub(crate) fn take_theme_job(&mut self) -> Option<(storage::Command, Request)> {
        if let Some((command, job)) = self.themes.job.take() {
            return Some((command, Request::Themes(job)));
        }
        if self.themes.retry_at.is_some_and(|at| Instant::now() >= at) {
            self.themes.retry_at = None;
            self.themes.stale = true;
        }
        if self.themes.stale {
            self.themes.stale = false;
            return Some((storage::Command::Themes, Request::Themes(ThemeJob::Load)));
        }
        None
    }

    /// A theme reply landed: show the new set and say what changed. A failed
    /// write leaves the previous set and reports the error.
    pub(crate) fn themes_replied(
        &mut self,
        job: ThemeJob,
        result: Result<ThemeSet, storage::Error>,
    ) {
        let from_media = matches!(job, ThemeJob::FromMedia(_));
        match result {
            Ok(set) => {
                self.themes.set = set;
                self.themes.unshared = true;
                self.themes.loaded = true;
                self.themes.failed = false;
                self.themes.retry_at = None;
                if self.themes.selected != ThemeId::BUILT_IN
                    && self.themes.set.get(self.themes.selected).is_none()
                {
                    self.themes.selected = ThemeId::BUILT_IN;
                }
                self.themes.message = match job {
                    ThemeJob::Load => self.themes.message.take(),
                    ThemeJob::FromMedia(name) => {
                        self.media_message = Some(t!(Msg::ThemeFromMedia, name = name));
                        Some((t!(Msg::ThemeSavedNamed, name = name), false))
                    }
                    ThemeJob::Saved(name) => Some((t!(Msg::ThemeSavedNamed, name = name), false)),
                    ThemeJob::Deleted(name) => Some((t!(Msg::ThemeDeleted, name = name), false)),
                    ThemeJob::Default(kind, name) => {
                        let said = match kind {
                            Kind::Song => Msg::ThemeDefaultSet,
                            Kind::Scripture => Msg::ThemeDefaultScripture,
                            Kind::Presentation => Msg::ThemeDefaultPresentation,
                        };
                        Some((t!(said, name = name), false))
                    }
                    ThemeJob::AppliedSong {
                        name,
                        count,
                        songs,
                        theme,
                    } => {
                        // A preview of a restyled song follows its new
                        // theme: a library song reloads with it, and so does
                        // a schedule entry without a snapshot (which then
                        // captures it). Entries with snapshots keep them
                        // (`wanted_theme` ignores `wish` for them) and
                        // Live keeps its scene.
                        if let Some(item) = self
                            .preview
                            .as_mut()
                            .filter(|item| songs.contains(&item.version.id))
                        {
                            item.wish.theme = Some(theme);
                        }
                        self.themes
                            .composed
                            .take_if(|(song, _)| songs.contains(&song.id));
                        // A presentation with a theme in it has a new revision.
                        self.catalog_stale = true;
                        Some((t!(Msg::ThemeAppliedSong, name = name, count = count), false))
                    }
                };
            }
            Err(storage::Error::Missing) if matches!(job, ThemeJob::AppliedSong { .. }) => {
                // A selected song was deleted meanwhile: nothing changed. (A
                // deleted theme is `Reply::ThemeGone`, see `theme_gone`.)
                self.catalog_stale = true;
                self.themes.message = Some((t!(Msg::ThemeSongGone).into(), true));
            }
            Err(error) if job == ThemeJob::Load => self.theme_load_failed(error),
            Err(storage::Error::Budget) => {
                self.themes.message = Some((t!(Msg::ThemeLimit, max = theme::MAX_THEMES), true));
            }
            Err(error) => {
                self.themes.message = Some((
                    t!(Msg::ThemeStorageFailed, error = format!("{error:?}")),
                    true,
                ));
            }
        }
        if let Some((why, true)) = self.themes.message.as_ref().filter(|_| from_media) {
            self.media_message = Some(why.clone());
        }
    }

    /// A theme load failed. Without the library's themes, entries show the
    /// default look with a note and capture nothing (see `themed_item`). A
    /// lock held by another connection (an editor window's write, another
    /// instance) or a full worker queue passes, so the load is retried
    /// after `THEME_RETRY`; corrupt or unreadable themes wait for the next
    /// library change.
    pub(crate) fn theme_load_failed(&mut self, error: storage::Error) {
        self.themes.failed = true;
        let transient = matches!(error, storage::Error::Locked | storage::Error::Busy);
        if transient {
            self.themes.retry_at = Some(Instant::now() + THEME_RETRY);
        }
        let error = format!("{error:?}");
        self.themes.message = Some((
            if transient {
                t!(Msg::ThemeLoadRetrying, error = error)
            } else {
                t!(Msg::ThemeStorageFailed, error = error)
            },
            true,
        ));
    }

    /// Apply to Song named a theme deleted through another connection: no
    /// song changed. The list drops the theme and the operator is told.
    pub(crate) fn theme_gone(&mut self, job: ThemeJob, set: ThemeSet) {
        let name = match &job {
            ThemeJob::AppliedSong { name, .. } => Some(name.clone()),
            _ => None,
        };
        self.themes_replied(ThemeJob::Load, Ok(set));
        self.themes.message = Some((
            match name {
                Some(name) => t!(Msg::ThemeGoneApply, name = name),
                None => t!(Msg::ThemeSongGone).into(),
            },
            true,
        ));
    }

    pub(crate) fn share_themes(&mut self, cx: &mut App) {
        if std::mem::take(&mut self.themes.unshared) {
            cx.set_global(ThemeList::of(&self.themes.set));
        }
    }

    fn queue_theme(&mut self, command: storage::Command, job: ThemeJob) {
        if !self.theme_job_refused() {
            self.themes.job = Some((command, job));
        }
    }

    /// Whether no theme change can be queued now; the message says why.
    fn theme_job_refused(&mut self) -> bool {
        let busy = self.themes.job.is_some() || matches!(self.request, Some(Request::Themes(_)));
        let why = match self.worker {
            None => Msg::NoLibraryOpen,
            Some(_) if busy => Msg::ThemeBusy,
            Some(_) => return false,
        };
        self.themes.message = Some((t!(why).into(), true));
        true
    }

    /// The theme a library song or a passage renders with now.
    pub(crate) fn library_theme(&self, wish: Wish) -> theme::Resolution {
        self.themes.set.resolve(wish)
    }

    /// The library theme a schedule entry without a snapshot may freeze
    /// now: `None` while the library's themes are not loaded (or failed to
    /// load) and when the song names a theme the library no longer has, so
    /// a substitute look is shown with its note but never captured or saved.
    pub(crate) fn capturable_theme(&self, wish: Wish) -> Option<Theme> {
        let resolution = self.library_theme(wish);
        (self.themes.trusted() && resolution.missing.is_none()).then_some(resolution.theme)
    }

    /// What an item without its own snapshot renders with: the library
    /// theme and its notes (missing song theme, themes not loaded).
    fn library_view(&self, wish: Wish) -> (Theme, bool, bool) {
        let resolution = self.library_theme(wish);
        (
            resolution.theme,
            resolution.missing.is_some(),
            !self.themes.trusted(),
        )
    }

    /// Preview item for a loaded song: its schedule entry's theme snapshot
    /// (captured from the library on first show when it can be, see
    /// `capturable_theme`), else the library theme with its notes.
    pub(crate) fn themed_item(
        &mut self,
        version: Version,
        song: &storage::Song,
        wish: Wish,
    ) -> Item {
        let entry = self.selected_entry;
        if let Some((entry, theme)) = entry.zip(self.capturable_theme(wish)) {
            self.schedule.capture_theme(entry, &theme);
        }
        self.themed_entry(entry, version, song, wish)
    }

    /// The song as `entry` of the Schedule shows it, or as a library song.
    pub(crate) fn themed_entry(
        &self,
        entry: Option<EntryId>,
        version: Version,
        song: &storage::Song,
        wish: Wish,
    ) -> Item {
        let snapshot = entry.and_then(|entry| self.schedule.get(entry)?.theme.clone());
        let tried = self.themes.composed_for(version).cloned();
        let tried = tried.filter(|_| entry.is_none());
        // As on an item, it replaces the look the song has of its own.
        let bare = tried.as_ref().map(|_| look::plain(song));
        let song = bare.as_ref().unwrap_or(song);
        let (applied, missing, unloaded) = match snapshot.map(|s| s.theme).or(tried) {
            Some(theme) => (theme, false, false),
            None => self.library_view(wish),
        };
        let chosen = schedule::entry_arrangement(&self.schedule, entry);
        let themed = theme::apply(song, &applied);
        let mut projection = slides::project(&themed, chosen);
        let fonts = &self.settings.current.fonts;
        // A presentation has fonts of its own in EasyWorship's Options.
        let kind = match sela::deck::is_presentation(song) {
            true => {
                fonts.dress_presentation(&mut projection.slides);
                Kind::Presentation
            }
            false => {
                fonts.dress(&mut projection);
                Kind::Song
            }
        };
        Item {
            version,
            entry,
            title: song.title.clone(),
            slides: projection.slides.into(),
            pages: projection.pages.into(),
            sections: projection.sections.into(),
            arrangements: song
                .variants
                .iter()
                .map(|v| (v.id, v.name.clone()))
                .collect(),
            chosen,
            copyright: theme::copyright_of(song, &applied).map(std::sync::Arc::new),
            resolved: None,
            theme_key: applied.key(),
            theme_stamp: applied.stamp(),
            fonts_stamp: fonts.stamp(),
            fonts_key: fonts.key(kind),
            theme_name: theme_name(&applied),
            own_theme: song.masters().theme().cloned(),
            tried: bare.is_some(),
            theme_missing: missing,
            theme_unloaded: unloaded,
            wish,
            passage: None,
            verses: Arc::default(),
            foreign: false,
            looping: song.looping,
        }
    }

    /// What these Bible verses look like now: as their item has it, as a theme
    /// tried on them, or as the library's default for verses, which may not be
    /// known.
    pub(crate) fn verse_look(&self, version: Version, entry: Option<EntryId>) -> (ItemTheme, bool) {
        let own = entry.and_then(|id| self.schedule.get(id)?.theme.clone());
        let tried = self.themes.composed_for(version);
        let tried = tried.filter(|_| entry.is_none());
        match own.or_else(|| Some(ItemTheme::new(tried?.clone(), true))) {
            Some(look) => (look, false),
            None => {
                let (theme, _, unloaded) = self.library_view(VERSES);
                (ItemTheme::new(theme, false), unloaded)
            }
        }
    }

    /// Gives Bible verses their look and their slides.
    pub(crate) fn dress(&self, item: &mut Item) {
        if let Some(passage) = &item.passage {
            *item = self.verse_item(passage.snapshot.clone(), item.entry);
        }
    }

    pub(crate) fn wanted_layout(&self) -> Laid {
        (self.settings.current.scripture.clone(), self.slide_extent())
    }

    /// Verses in Preview and in the Schedule follow their item, the library's
    /// default and a theme tried on them. Those in Preview keep what they show,
    /// as songs do (`themed_item`).
    pub(crate) fn dress_verses(&mut self) {
        let shown = self.preview.as_ref().filter(|item| !item.foreign);
        let entry = shown.filter(|item| !item.verses.is_empty());
        if let Some(id) = entry.and_then(|item| item.entry) {
            self.capture_verses(|entry| entry == id);
        }
        if let Some(mut item) = self.preview.take() {
            if !item.foreign && self.is_undressed(&item) {
                let at = item.verses.get(self.preview_slide).copied();
                self.dress(&mut item);
                self.preview_slide = item.slide_of(at);
                self.scripture.resolve_soon();
            }
            self.preview = Some(item);
        }
        self.dress_item_slides();
    }

    pub(crate) fn is_undressed(&self, item: &Item) -> bool {
        item.passage.as_ref().is_some_and(|passage| {
            let (options, output) = &passage.laid;
            *options != self.settings.current.scripture
                || *output != self.slide_extent()
                || item.theme_view() != self.wanted_theme(item)
        })
    }

    /// Items with verses that have no look yet keep the default one from now on.
    pub(crate) fn capture_verses(&mut self, which: impl Fn(EntryId) -> bool) {
        let bare: Vec<EntryId> = self
            .schedule
            .entries()
            .iter()
            .filter(|e| e.scripture.is_some() && e.theme.is_none() && which(e.id))
            .map(|e| e.id)
            .collect();
        if bare.is_empty() {
            return;
        }
        if let Some(theme) = self.capturable_theme(VERSES) {
            for id in bare {
                self.schedule.capture_theme(id, &theme);
            }
        }
    }

    /// A theme is tried on what Preview shows from the library only; what was
    /// said about it goes with it.
    pub(crate) fn end_tried_theme(&mut self) {
        let verses = self.preview.as_ref().filter(|p| !p.verses.is_empty());
        let shown = self.selected_song.or(verses.map(|item| item.version));
        let shown = shown.filter(|_| self.selected_entry.is_none());
        let ended = self
            .themes
            .composed
            .take_if(|(song, _)| shown != Some(*song));
        if let Some((_, theme)) = ended {
            let said = t!(Msg::ThemeInPreviewOnly, name = theme_name(&theme));
            self.themes.message.take_if(|(message, _)| *message == said);
        }
    }

    /// The theme the previewed item should show now, as `Item::theme_view`
    /// compares it: whole-value stamp (so a rename or another theme of the
    /// same look also rebuilds the name, label and badge), the stamp of the
    /// fonts of Options, both notes, and whether it is only tried. A library
    /// song follows the library; an entry keeps its snapshot.
    pub(crate) fn wanted_theme(&self, item: &Item) -> (u64, u64, bool, bool, bool) {
        let fonts = self.settings.current.fonts.stamp();
        let own = match item.entry {
            Some(id) => self.schedule.get(id).and_then(|e| e.theme.as_ref()),
            None => None,
        };
        let tried = self.themes.composed_for(item.version);
        let tried = tried.filter(|_| item.entry.is_none());
        match own.map(ItemTheme::stamp).or(tried.map(Theme::stamp)) {
            Some(stamp) => (stamp, fonts, false, false, tried.is_some()),
            None => {
                let (theme, missing, unloaded) = self.library_view(item.wish);
                (theme.stamp(), fonts, missing, unloaded, false)
            }
        }
    }

    /// "Theme: name" under Preview for an item with a theme of its own
    /// look (the built-in look stays unlabelled, as before themes).
    pub(crate) fn theme_label(&self) -> Option<String> {
        let item = self.preview.as_ref()?;
        let name = match &item.own_theme {
            Some(own) => (own.id != ThemeId::BUILT_IN).then_some(&own.name)?,
            None => (item.theme_key != 0).then_some(&item.theme_name)?,
        };
        Some(t!(Msg::ThemeUsing, name = name))
    }

    /// Theme notes for the Preview pane: a missing song theme and faces
    /// that fall back to the bundled font, so no substitution is silent.
    pub(crate) fn theme_notes(&self) -> Vec<String> {
        let Some(item) = &self.preview else {
            return Vec::new();
        };
        let mut notes = Vec::new();
        if item.own_theme.is_some() {
            // No other shows on it.
        } else if item.theme_unloaded {
            notes.push(t!(Msg::ThemeUnavailable).to_string());
        } else if item.theme_missing {
            notes.push(t!(Msg::ThemeMissing).to_string());
        }
        if let (Some(resolved), Some(slide)) = (
            item.resolved
                .as_ref()
                .and_then(|r| r.get(self.preview_slide)),
            item.slides.get(self.preview_slide),
        ) {
            let parts = Part::ALL
                .into_iter()
                .filter(|part| *part != Part::Words || !slide.text.trim().is_empty())
                .map(|part| (resolved.part(part), slide.part_format(part)));
            let boxes = slide.elements.list.iter().zip(resolved.boxes());
            let boxes = boxes
                .filter(|(element, _)| !element.words.trim().is_empty())
                .map(|(element, face)| (face, Some(element.format.clone())));
            for (face, format) in parts.chain(boxes) {
                let format = format.filter(|_| face.warning().is_some());
                if let Some(name) = format.and_then(|format| format.font) {
                    let note = match face.lacks_letters() {
                        true => t!(Msg::ThemeWarnLetters, name = name),
                        false => t!(Msg::ThemeWarnFont, name = name),
                    };
                    if !notes.contains(&note) {
                        notes.push(note);
                    }
                }
            }
        }
        // The strip's face is looked up with the cue: here only whether there is one.
        let strip = &self.settings.current.copyright;
        if let Some(name) = strip.font.font.as_deref()
            && strip.display
            && item.copyright.is_some()
            && let Some(catalog) = sela::fonts::shared().catalog()
            && !catalog.has(name)
        {
            let note = t!(Msg::ThemeWarnFont, name = name);
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        notes
    }

    pub(crate) fn theme_action(
        &mut self,
        action: ThemeAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if action != ThemeAction::Delete {
            self.themes.confirm_delete = None;
        }
        let selected = self.themes.selected_theme();
        match action {
            ThemeAction::New => {
                let theme = Theme {
                    kind: self.themes.kind,
                    ..Theme::new(t!(Msg::ThemeNewName))
                };
                self.open_theme_editor(theme, false, cx);
            }
            ThemeAction::Edit => match selected {
                Some(theme) if theme.is_built_in() => {
                    self.themes.message = Some((t!(Msg::ThemeBuiltInReadOnly).into(), true));
                }
                Some(theme) => self.open_theme_editor(theme, true, cx),
                None => self.themes.message = Some((t!(Msg::ThemeSelectTheme).into(), true)),
            },
            ThemeAction::Duplicate => {
                if let Some(theme) = selected {
                    let name = t!(Msg::ThemeCopyName, name = theme_name(&theme));
                    let copy = Theme {
                        id: ThemeId::allocate(),
                        kind: self.themes.kind,
                        name: truncate_name(&name),
                        ..theme
                    };
                    self.themes.selected = copy.id;
                    self.queue_theme(
                        storage::Command::SaveTheme(copy.clone()),
                        ThemeJob::Saved(copy.name),
                    );
                }
            }
            ThemeAction::Delete => match selected {
                Some(theme) if theme.is_built_in() => {
                    self.themes.message = Some((t!(Msg::ThemeBuiltInReadOnly).into(), true));
                }
                Some(theme) if self.themes.confirm_delete == Some(theme.id) => {
                    self.themes.confirm_delete = None;
                    self.queue_theme(
                        storage::Command::DeleteTheme(theme.id),
                        ThemeJob::Deleted(theme.name),
                    );
                }
                Some(theme) => {
                    self.themes.confirm_delete = Some(theme.id);
                    self.themes.message =
                        Some((t!(Msg::ThemeDeleteHint, name = theme_name(&theme)), false));
                }
                None => self.themes.message = Some((t!(Msg::ThemeSelectTheme).into(), true)),
            },
            ThemeAction::SetDefault => {
                if let Some(theme) = selected {
                    let id = (!theme.is_built_in()).then_some(theme.id);
                    self.queue_theme(
                        storage::Command::SetDefaultTheme(self.themes.kind, id),
                        ThemeJob::Default(self.themes.kind, theme_name(&theme)),
                    );
                }
            }
            ThemeAction::ApplySong => {
                let mut songs: Vec<storage::Id> = self
                    .selected_songs()
                    .into_iter()
                    .map(|(v, _)| v.id)
                    .collect();
                if songs.is_empty()
                    && self.selected_entry.is_none()
                    && let Some(song) = self.selected_song
                {
                    songs.push(song.id);
                }
                match (selected, songs.is_empty()) {
                    (_, true) => {
                        self.themes.message = Some((t!(Msg::ThemeSelectSong).into(), true));
                    }
                    (Some(_), false) if songs.len() > storage::MAX_SONG_THEME_BATCH => {
                        self.themes.message = Some((
                            t!(Msg::ThemeTooManySongs, max = storage::MAX_SONG_THEME_BATCH),
                            true,
                        ));
                    }
                    // Before any editor closes for it.
                    (Some(_), false) if self.theme_job_refused() => {}
                    (Some(_), false)
                        if crate::song_library::ask_presentation_editors(&songs, &[], cx) =>
                    {
                        let why = t!(Msg::PresentationEditorWaits).into();
                        self.themes.message = Some((why, true));
                    }
                    (Some(theme), false) => {
                        let count = songs.len();
                        self.queue_theme(
                            storage::Command::SetSongTheme(songs.clone(), Some(theme.id)),
                            ThemeJob::AppliedSong {
                                name: theme_name(&theme),
                                count,
                                songs,
                                theme: theme.id,
                            },
                        );
                    }
                    (None, false) => {}
                }
            }
            ThemeAction::ApplyItem | ThemeAction::ItemSongTheme => {
                let mut ids = self.selected_ids();
                if ids.is_empty() {
                    ids.extend(self.selected_entry);
                }
                if ids.is_empty() {
                    self.themes.message = Some((t!(Msg::ThemeSelectItem).into(), true));
                } else if action == ThemeAction::ApplyItem {
                    if crate::song_library::ask_presentation_editors(&[], &ids, cx) {
                        self.themes.message = Some((t!(Msg::ItemEditorWaits).into(), true));
                    } else if let Some(theme) = selected {
                        let count = self.schedule.set_theme(&ids, Some(&theme));
                        // One that is in a presentation would show instead. That of
                        // Preview goes first: Go Live waits for it.
                        ids.sort_by_key(|id| Some(*id) != self.selected_entry);
                        for id in ids {
                            if !self.has_verses(id) {
                                self.want_playlist(Want::Free(id));
                            }
                        }
                        self.themes.message = Some((
                            t!(
                                Msg::ThemeAppliedItem,
                                name = theme_name(&theme),
                                count = count
                            ),
                            false,
                        ));
                    }
                } else {
                    let count = self.schedule.set_theme(&ids, None);
                    self.themes.message = Some((t!(Msg::ThemeItemCleared, count = count), false));
                }
            }
        }
        let _ = window;
        cx.notify();
    }

    /// Test hook: Apply to Song, as its button runs it.
    #[cfg(test)]
    pub(crate) fn probe_apply_to_song(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.theme_action(ThemeAction::ApplySong, window, cx);
    }

    /// `stored`: `theme` is a library theme (Edit), not a new one.
    fn open_theme_editor(&mut self, theme: Theme, stored: bool, cx: &mut Context<Self>) {
        let opened = self
            .library
            .clone()
            .or_else(crate::song_library::default_path)
            .ok_or_else(|| t!(Msg::NoUserDataDir).to_string())
            .and_then(|path| crate::song_library::open_theme(path, theme, stored, cx));
        if let Err(error) = opened {
            self.themes.message = Some((error, true));
        }
    }

    /// Renders the next missing row thumbnail off the UI thread, one at a
    /// time, at the current output size (aspect warnings depend on it).
    /// `window` is the operator window, which paints the thumbnails: GPUI
    /// leases it out of `App` while it renders, so only `window` can release
    /// its atlas sprites (`App::drop_image` skips the window being updated).
    pub(crate) fn ensure_theme_thumbs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.themes.thumb_task.is_some() || self.tab != 4 || self.collapsed {
            return;
        }
        let extent = self.background_extent();
        self.prune_theme_thumbs(extent, window, cx);
        let Some(theme) = self.themes.drawn().find(|t| {
            !self
                .themes
                .thumbs
                .contains_key(&(t.stamp(), extent.width, extent.height))
        }) else {
            return;
        };
        let profile = self.profile.clone();
        let key = (theme.stamp(), extent.width, extent.height);
        let language = sela::i18n::language();
        let render = cx.background_executor().spawn(async move {
            crate::song_library::theme_preview(&theme, profile.as_deref(), extent, language)
        });
        self.themes.thumb_task = Some(cx.spawn(async move |this, cx| {
            let (image, warnings) = render.await;
            let thumb = ThemeThumb {
                image,
                warnings,
                language,
            };
            let _ = this.update(cx, |this, cx| {
                this.themes.thumb_task = None;
                // Outside any window update: `None` reaches every window.
                if let Some(old) = this
                    .themes
                    .thumbs
                    .insert(key, thumb)
                    .and_then(|old| old.image)
                {
                    cx.drop_image(old, None);
                }
                cx.notify();
            });
        }));
    }

    /// Keeps only the listed themes' thumbnails at the current output size and
    /// in the current language,
    /// so the cache holds at most one per row, and releases each dropped
    /// image's atlas sprite in every window, the operator window included.
    fn prune_theme_thumbs(&mut self, extent: Extent, window: &mut Window, cx: &mut Context<Self>) {
        let stamps: HashSet<u64> = self.themes.drawn().map(|t| t.stamp()).collect();
        let stale: Vec<_> = self
            .themes
            .thumbs
            .iter()
            .filter(|((stamp, w, h), thumb)| {
                !stamps.contains(stamp)
                    || (*w, *h) != (extent.width, extent.height)
                    || thumb.language != sela::i18n::language()
            })
            .map(|(key, _)| *key)
            .collect();
        for key in stale {
            if let Some(image) = self.themes.thumbs.remove(&key).and_then(|t| t.image) {
                cx.drop_image(image, Some(window));
            }
        }
    }

    /// Copy to Theme (EW8 Media tab): a theme with this behind its words. The
    /// Themes tab shows it when it is opened.
    pub(crate) fn theme_from_media(&mut self, title: &str, kind: Kind, song: &storage::Song) {
        let Some(background) = self.file_background(song) else {
            return;
        };
        let theme = Theme {
            kind,
            background: Some(background),
            ..Theme::new(&truncate_name(title))
        };
        let (id, name) = (theme.id, theme.name.clone());
        let busy = self.themes.job.is_some();
        self.themes.message = None;
        self.queue_theme(
            storage::Command::SaveTheme(theme),
            ThemeJob::FromMedia(name),
        );
        if self.themes.job.is_some() && !busy {
            (self.themes.kind, self.themes.selected) = (kind, id);
        }
        // Else why not; whether it was stored is said once it is.
        self.media_message = self.themes.message.as_ref().map(|(why, _)| why.clone());
    }

    pub(crate) fn show_themes_of(&mut self, kind: Kind) {
        if self.themes.kind != kind {
            self.themes.kind = kind;
            self.themes.selected = self.themes.default_id();
            self.themes.confirm_delete = None;
            self.themes.message = None;
        }
    }

    /// The three kinds of themes, beside their list.
    pub(crate) fn theme_kinds(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let kinds = Kind::ALL.into_iter().map(|kind| {
            let (id, label) = match kind {
                Kind::Song => ("theme-kind-songs", Msg::TabSongs),
                Kind::Scripture => ("theme-kind-scriptures", Msg::TabScriptures),
                Kind::Presentation => ("theme-kind-presentations", Msg::TabPresentations),
            };
            let active = self.themes.kind == kind;
            let handle = &self.themes.kinds[kind.index()];
            chrome_button(id, t!(label))
                .role(Role::Tab)
                .aria_label(t!(label))
                .aria_selected(active)
                .accessibility_id(id)
                .track_focus(handle)
                .key_context("SelaControl")
                .w_full()
                .justify_start()
                .when(active, |d| {
                    d.bg(rgb(SURFACE))
                        .text_color(rgb(TEXT))
                        .font_weight(FontWeight::MEDIUM)
                })
                .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
                .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                    window.prevent_default();
                    this.show_themes_of(kind);
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, event, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        return;
                    }
                    this.themes.kinds[kind.index()].focus(window, cx);
                    this.show_themes_of(kind);
                    cx.notify();
                }))
        });
        div()
            .id("theme-kinds")
            .role(Role::TabList)
            .aria_label(t!(Msg::TabThemes))
            .accessibility_id("theme-kinds")
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(
                div()
                    .px_1()
                    .text_size(px(TEXT_SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::TabThemes)),
            )
            .children(kinds)
            .into_any_element()
    }

    /// The Themes tab list: one row per theme with its thumbnail, name,
    /// badges and warnings.
    pub(crate) fn theme_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let rows = self.themes.rows();
        let drawn: Vec<u64> = self.themes.drawn().map(|t| t.stamp()).collect();
        while self.themes.rows.len() < rows.len() {
            let index = self.themes.rows.len() as isize;
            self.themes.rows.push(
                cx.focus_handle()
                    .tab_index(ROW_TAB_INDEX + index)
                    .tab_stop(true),
            );
        }
        self.ensure_theme_thumbs(window, cx);
        let extent = self.background_extent();
        let default = self.themes.default_id();
        let previewed = self.preview.as_ref();
        let previewed = previewed.filter(|item| item.own_theme.is_none());
        let previewed = previewed.map(|item| item.theme_stamp);
        div()
            .id("theme-list")
            .role(Role::List)
            .aria_label(t!(Msg::TabThemes))
            .accessibility_id("theme-list")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .children(rows.into_iter().enumerate().map(|(index, theme)| {
                let id = theme.id;
                let (dragged, drag) = (theme.clone(), ThemeDrag(theme.clone()));
                let selected = self.themes.selected == id;
                let name = theme_name(&theme);
                let thumb = self
                    .themes
                    .thumbs
                    .get(&(drawn[index], extent.width, extent.height));
                let mut badges = Vec::new();
                if id == default {
                    badges.push(t!(Msg::ThemeDefaultBadge).to_string());
                }
                if previewed == Some(theme.stamp()) {
                    badges.push(t!(Msg::ThemeInPreview).to_string());
                }
                let warnings = thumb.map(|t| t.warnings.clone()).unwrap_or_default();
                let mut label = name.clone();
                for badge in &badges {
                    label.push_str(" · ");
                    label.push_str(badge);
                }
                for warning in &warnings {
                    label.push_str(" · ");
                    label.push_str(warning);
                }
                let select = move |this: &mut Self| {
                    if this.themes.selected != id {
                        this.themes.confirm_delete = None;
                    }
                    this.themes.selected = id;
                };
                div()
                    .id(("theme", index))
                    .debug_selector(move || format!("theme-{index}"))
                    .role(Role::ListItem)
                    .aria_label(label)
                    .aria_selected(selected)
                    .accessibility_id(format!("theme-{index}"))
                    .track_focus(&self.themes.rows[index])
                    .key_context("SelaControl")
                    .flex_shrink_0()
                    .px_3()
                    .py_1()
                    .flex()
                    .items_center()
                    .gap_3()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .cursor_pointer()
                    .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                    .on_drag(drag, {
                        let text = SharedString::from(name.clone());
                        move |_, grabbed, _, cx| {
                            let text = text.clone();
                            cx.new(|_| DragLabel { text, grabbed })
                        }
                    })
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        window.prevent_default();
                        select(this);
                        cx.notify();
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                return;
                            }
                            this.themes.rows[index].focus(window, cx);
                            select(this);
                            this.compose(&dragged, event.click_count() >= 2);
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .w(px(THUMB_W))
                            .h(px(THUMB_H))
                            .flex_shrink_0()
                            .rounded(px(RADIUS_SMALL))
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .bg(rgb(BLACK))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(TEXT_TILE))
                            .text_color(rgb(SLIDE_TEXT))
                            .map(|d| match thumb.and_then(|t| t.image.clone()) {
                                Some(image) => d.child(gpui::img(image).size_full()),
                                None if thumb.is_some() => d.child(t!(Msg::SlideRejectedNote)),
                                None => d,
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().truncate().child(name))
                                    .children(badges.into_iter().map(|badge| {
                                        div()
                                            .px_1()
                                            .rounded(px(RADIUS_SMALL))
                                            .border_1()
                                            .border_color(rgb(BORDER))
                                            .text_size(px(TEXT_CAPTION))
                                            .text_color(rgb(MUTED))
                                            .child(badge)
                                    })),
                            )
                            .children(warnings.into_iter().map(|warning| {
                                div()
                                    .truncate()
                                    .text_size(px(TEXT_CAPTION))
                                    .text_color(rgb(WARNING))
                                    .child(warning)
                            })),
                    )
            }))
            .into_any_element()
    }

    fn theme_button(
        &self,
        index: usize,
        action: ThemeAction,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let confirming = action == ThemeAction::Delete && self.themes.confirm_delete.is_some();
        let label = action.label(confirming);
        let button = chrome_button(action.id(), label)
            .role(Role::Button)
            .aria_label(label)
            .accessibility_id(action.id())
            .track_focus(&self.themes.buttons[index])
            .key_context("SelaControl")
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                if this.themes.buttons[index].is_focused(window) {
                    window.prevent_default();
                    this.theme_action(action, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, event, window, cx| {
                if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                    return;
                }
                this.themes.buttons[index].focus(window, cx);
                this.theme_action(action, window, cx);
            }));
        if enabled {
            button
        } else {
            mark_disabled(button).text_color(rgb(DISABLED))
        }
    }

    /// The Themes tab footer: commands and the last outcome.
    pub(crate) fn theme_footer(&self, cx: &mut Context<Self>) -> gpui::Div {
        let library = self.themes.selected != ThemeId::BUILT_IN;
        let entry = self.selected_entry.is_some() || !self.selected_ids().is_empty();
        let song = self.selected_song.is_some() && self.selected_entry.is_none();
        div()
            .debug_selector(|| "theme-footer".into())
            .h(px(STATUS_BAR_H))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_1()
            .border_t_1()
            .border_color(rgb(BORDER))
            .children(ThemeAction::ALL.iter().enumerate().map(|(index, &action)| {
                let enabled = match action {
                    ThemeAction::Edit | ThemeAction::Delete => library,
                    ThemeAction::ApplySong => song || !self.selected_songs().is_empty(),
                    ThemeAction::ApplyItem | ThemeAction::ItemSongTheme => entry,
                    _ => true,
                };
                self.theme_button(index, action, enabled, cx)
            }))
            .children(self.themes.message.clone().map(|(message, failed)| {
                div()
                    .id("theme-message")
                    .debug_selector(|| "theme-message".into())
                    .role(Role::Status)
                    .aria_label(message.clone())
                    .accessibility_id("theme-message")
                    .px_2()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(if failed { ERROR } else { MUTED }))
                    .truncate()
                    .child(message)
            }))
    }
}

/// `name` cut to the theme name limit at a character boundary.
fn truncate_name(name: &str) -> String {
    let mut end = name.len().min(theme::MAX_NAME);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].trim().to_owned()
}

#[cfg(test)]
impl Operator {
    /// Stands in for a connected output of another size.
    pub(crate) fn probe_output_extent(&mut self, extent: Extent) {
        self.output_extent = Some(extent);
    }
}
