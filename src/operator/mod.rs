use super::*;
use crate::text_input::TextInput;
use crate::ui::theme::*;
// By name: the window toolkit has two of its own.
use crate::ui::theme::{rgb, rgba};
use gpui::{
    CursorStyle, DragMoveEvent, Empty, Entity, ExternalPaths, Focusable, FontWeight, KeyDownEvent,
    MouseButton, PathPromptOptions, Pixels, Point, Role, ScrollHandle, ScrollStrategy,
    SharedString, Subscription, Task, Toggled, UniformListScrollHandle, anchored, deferred, point,
    uniform_list,
};
use sela::{
    arrangement::{SectionId, VariantId},
    background::{self, Plan},
    delivery::{Epoch, LiveState},
    fonts,
    i18n::{self, Language, Msg},
    images,
    masks::{Layer, Mask, Masks, UnmaskIntent},
    output::{Launch, Refusal, Status, Supervisor},
    playback::Level,
    preparation::{
        PreparationEvent, Preparer,
        cue::{CueEvent, CueJob, CuePreparer, Lane, Ticket},
    },
    scene::{ContentVersion, Extent, PrepareError, PreparedBackground, RendererCapabilities},
    schedule::{EntryId, Pin, Schedule, VersePart},
    schedule_file,
    slides::{self, Sizing, Slide},
    song_order::{SongOrder, SongSort},
    storage::{self, MAX_ITEMS, MediaFile, Reply, Version, Worker},
    t,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

mod alerts;
mod assets;
pub(crate) mod assistant;
mod autosave;
mod bundles;
mod controls;
mod diagnostics;
mod dialogs;
mod frame_log;
mod item_edit;
mod item_slides;
mod item_verses;
mod layout;
mod media_backend;
mod menus;
mod navigation;
mod options;
pub(crate) mod playlist;
mod polling;
mod preview_live;
mod profiles;
mod resources;
mod schedule;
mod schedule_check;
mod schedule_files;
mod slide_images;
mod slider;
pub(super) mod song_import;
mod stage;
mod update_items;
pub(crate) mod video;
mod views;
mod waiting;

use assets::{Assets, PREFLIGHT_DIALOG_W};
pub(super) use autosave::{AutosaveRefused, AutosaveSetup};
pub(super) use controls::{Control, check_box};
use controls::{
    ControlSet, DIALOG_TAB_INDEX, IMAGE_TAB_INDEX, SCHEDULE_TAB_INDEX, SLIDE_TAB_INDEX,
    SONG_TAB_INDEX, mark_disabled,
};
pub(super) use dialogs::{Dialog, Then};
use dialogs::{DismissDialog, ScrollDialogDown, ScrollDialogUp};
pub(crate) use media_backend::MediaLocator;
pub(crate) use menus::{BarMenu, TopMenu};
use menus::{
    BarMenuLeft, BarMenuRight, CutItems, MenuConfirm, MenuDismiss, MenuNext, MenuPrevious,
    OpenEditMenu, OpenFileMenu, OpenHelpMenu, OpenItemMenu, OpenLiveMenu, OpenProfilesMenu,
    OpenSongMenu, OpenViewMenu, PasteItems, SelectAllItems, SongMenu,
};
use menus::{MenuCloseSub, MenuOpenSub};
#[cfg(test)]
pub(super) use menus::{SONG_MENU, SongItem, TOP_MENUS, commands};
pub(crate) use options::Which;
pub(super) use options::{MonitorSlot, SettingsConfig};
use options::{RecentChange, SettingsState};
pub(super) use profiles::{HeldProfiles, ProfileRegistry};
#[cfg(test)]
pub(crate) use resources::WANTED_PICTURES;
use resources::{
    ClearSongSearch, DeleteSongRow, ExtendFirstSongRow, ExtendLastSongRow, ExtendNextSongRow,
    ExtendPreviousSongRow, FirstSongRow, LastSongRow, NextSongRow, PageDownSongRow, PageUpSongRow,
    PreviousSongRow, SelectAllSongRows, SongSearch, SongSelection, TAB_IDS, TABS,
};
#[cfg(test)]
pub(crate) use resources::{MediaUse, ScriptureTab};
pub(crate) use resources::{mark_verses, missing_note, parse_note, read_error, translation_label};
#[cfg(test)]
pub(crate) use schedule_check::Action;
pub(super) use stage::StageLauncher;
#[cfg(test)]
pub(crate) use video::Category;

const POLL: Duration = Duration::from_millis(16);
const LABELS: usize = 8;
const LOGO_TIMEOUT: Duration = Duration::from_secs(5);
/// Background prefetch size while Live output is off, so Preview can warn
/// about a missing image before anything goes live.
const NOMINAL_EXTENT: Extent = Extent {
    width: 1920,
    height: 1080,
};

/// Show-control button state. Lit only once the renderer acknowledged it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Indicator {
    Off,
    /// Requested but not yet acknowledged, or acknowledged but being turned off.
    Pending,
    On,
}

fn layer_name(layer: Layer) -> &'static str {
    t!(match layer {
        Layer::None => Msg::LayerNone,
        Layer::Clear => Msg::LayerClear,
        Layer::Black => Msg::LayerBlack,
        Layer::Logo => Msg::LayerLogo,
    })
}

/// Builds the audience child command for a fresh session epoch.
pub(super) type Launcher = Arc<dyn Fn(Epoch) -> Launch + Send + Sync>;

#[derive(Clone, Copy)]
struct Split(usize);

/// A library song dragged towards the Schedule.
#[derive(Clone)]
struct SongDrag {
    version: Version,
    title: String,
}

/// A row of the Media tab dragged towards the Schedule.
#[derive(Clone)]
pub(crate) struct MediaDrag(MediaFile);

/// A theme dragged onto an item or a slide.
#[derive(Clone)]
pub(crate) struct ThemeDrag(sela::theme::Theme);

/// A schedule entry dragged to a new position.
#[derive(Clone, Copy)]
struct EntryDrag(EntryId);

/// What is dragged, just below the pointer. GPUI draws a drag view as if it
/// were the row it left, so `grabbed`, the pointer's place in that row, is
/// added back; a wide row would otherwise put the label outside the window.
pub(super) struct DragLabel {
    pub(super) text: SharedString,
    pub(super) grabbed: Point<Pixels>,
}

impl Render for DragLabel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.grabbed.x + px(SPACE_M))
            .pt(self.grabbed.y + px(SPACE_M))
            .child(
                div()
                    .debug_selector(|| "drag-label".into())
                    .px_2()
                    .py_1()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(SURFACE))
                    .shadow_md()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(TEXT))
                    .child(self.text.clone()),
            )
    }
}

/// Hover hint with the full text of a status-bar item that truncates in a
/// narrow window (output state, media warning); the accessible name
/// already carries the same text.
pub(super) struct StatusHint(SharedString);

impl StatusHint {
    pub(super) fn builder(
        text: impl Into<SharedString>,
    ) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
        let text = text.into();
        move |_, cx| cx.new(|_| StatusHint(text.clone())).into()
    }
}

impl Render for StatusHint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .debug_selector(|| "status-hint".into())
            .font_family(FONT)
            .max_w(px(360.))
            .px_2()
            .py_1()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE))
            .shadow_md()
            .text_size(px(TEXT_SMALL))
            .text_color(rgb(TEXT))
            .child(self.0.clone())
    }
}

#[derive(Clone)]
pub(super) struct Item {
    pub(super) version: Version,
    /// The schedule entry this was previewed from; `None` for a library song.
    pub(super) entry: Option<EntryId>,
    pub(super) title: String,
    pub(super) slides: Arc<[Slide]>,
    /// Per slide: its page when the section was split by overflow.
    pub(super) pages: Arc<[Option<slides::Page>]>,
    /// Per slide: the part of the song it shows; empty for Bible verses.
    pub(super) sections: Arc<[SectionId]>,
    /// The song's arrangements, for the schedule entry's choice.
    pub(super) arrangements: Arc<[(VariantId, String)]>,
    /// The entry's stored choice these slides were built for.
    pub(super) chosen: Option<VariantId>,
    /// The song's copyright strip (EW8-OBS-063); `None` when the song has no
    /// copyright text. Its text and the slides that draw it follow the
    /// Options › Song copyright settings when each cue is built.
    pub(super) copyright: Option<Arc<slides::CopyrightStrip>>,
    /// Per-slide face resolution, `None` until the background resolver lands.
    /// Until then the current live scene stays and a deferred cue waits.
    pub(super) resolved: Option<Arc<[fonts::Resolved]>>,
    /// The theme the slides were built with (M1-08): its rendered-look key
    /// (0 for the built-in look), whole-value stamp and shown name.
    pub(super) theme_key: u64,
    pub(super) theme_stamp: u64,
    /// The fonts of Options it was built with (`OutputFonts::stamp`).
    pub(super) fonts_stamp: u64,
    /// The same of those its kind uses (`OutputFonts::key`).
    pub(super) fonts_key: u64,
    pub(super) theme_name: String,
    /// The theme in the presentation, which shows in its place (M4-01b).
    pub(super) own_theme: Option<sela::element::Origin>,
    /// The theme is only tried, in place of the look the song has of its own.
    pub(super) tried: bool,
    /// The song named a theme the library no longer has.
    pub(super) theme_missing: bool,
    /// The library's themes were not loaded (or failed to load) when the
    /// item was built: it shows the default look and captured nothing.
    pub(super) theme_unloaded: bool,
    /// What it asked of the library's themes when it was loaded.
    pub(super) wish: sela::theme::Wish,
    /// The Bible verses its slides were made from; `None` for songs.
    pub(super) passage: Option<Passage>,
    /// The slides of Bible verses; empty for songs.
    pub(super) verses: Arc<[VersePart]>,
    /// From a profile opened earlier (M1-12b): `version` names another
    /// document in this library, or none.
    pub(super) foreign: bool,
    /// Its first slide follows the last (Loop Presentation).
    pub(super) looping: bool,
}

/// Bible verses, and what decides how they are shared out over slides besides
/// their theme.
#[derive(Clone)]
pub(super) struct Passage {
    pub(super) snapshot: Arc<sela::scripture::Snapshot>,
    pub(super) laid: Laid,
}

/// Options and output that verses were laid out for.
pub(super) type Laid = (sela::scripture::passage::Options, Extent);

impl Item {
    /// The theme state `Operator::wanted_theme` compares: stamps, notes, and
    /// whether it is only tried.
    pub(super) fn theme_view(&self) -> (u64, u64, bool, bool, bool) {
        (
            self.theme_stamp,
            self.fonts_stamp,
            self.theme_missing,
            self.theme_unloaded,
            self.tried,
        )
    }

    /// The slide with this verse, or the last one that begins before it: verses
    /// may have moved to other slides.
    pub(super) fn slide_of(&self, verse: Option<VersePart>) -> usize {
        let before = |first: &VersePart| Some(*first) <= verse;
        self.verses.iter().rposition(before).unwrap_or(0)
    }

    /// Position of the arrangement these slides follow: the stored choice
    /// when the song has it, else the first.
    pub(super) fn chosen_index(&self) -> usize {
        self.chosen
            .and_then(|id| self.arrangements.iter().position(|(v, _)| *v == id))
            .unwrap_or(0)
    }
}

/// A live cue being prepared off the UI thread.
pub(super) struct PendingCue {
    pub(super) ticket: Ticket,
    pub(super) index: usize,
    pub(super) item: Version,
    pub(super) generation: u64,
    pub(super) sizing: Sizing,
    pub(super) extent: Extent,
    pub(super) label: String,
    pub(super) warning: Option<String>,
    pub(super) given: views::Given,
}

/// What a cue went to the renderer with.
#[derive(Clone, Copy, Debug)]
struct Presented {
    submission: u64,
    slide: usize,
    /// Nothing was left out or replaced.
    clean: bool,
    /// Its background is a video.
    background: bool,
    /// So is one of its elements.
    film: bool,
}

/// A cue held back until fonts or a background land. It is submitted only
/// while it is still the newest request for the same live item and session.
#[derive(Clone, Copy, Debug)]
pub(super) struct DeferredSend {
    pub(super) index: usize,
    pub(super) generation: u64,
    pub(super) item: Version,
    pub(super) session: u64,
    /// Held only because the preparer's live lane was full; retried as soon
    /// as it drains, so rapid presses are never dropped.
    pub(super) busy: bool,
}

pub(crate) enum Request {
    Open,
    ResetSongs,
    RebuildSearch,
    Catalog,
    Search,
    Presentations,
    SavePresentation,
    Song(Version),
    DeleteSong(Version, String),
    /// Reading the songs a schedule file save embeds.
    SaveSchedule(schedule_files::SaveJob),
    /// Resolving an opened schedule file's songs against the library.
    /// With `Opens::Behind` they join the items that are there.
    ImportSchedule(
        PathBuf,
        Vec<schedule_files::OwnParts>,
        schedule_files::Opens,
    ),
    /// Storing the empty presentation of Add Item.
    BlankItem,
    /// Loading the old and new revision of each outdated entry's song;
    /// `versions` names the songs in reply order.
    UpdateScan {
        pairs: Vec<(EntryId, Version, Version)>,
        versions: Vec<Version>,
    },
    /// A song import's duplicate check or commit (`song_import`), for the
    /// import job that asked; a reply for an older job is dropped.
    SongImport(u64),
    /// Loading a restored schedule's songs for the open-time file check
    /// (M1-11b); the schedule document it was for.
    RecoveryCheck(u64),
    /// A theme load or write (M1-08).
    Themes(resources::ThemeJob),
    /// Reading or changing the song collections (M1-04).
    Collections(resources::CollectionJob),
    /// Reading or changing titles and settings of images and videos (M2-06).
    MediaBook(resources::MediaJob),
    /// Storing an image or video as an item.
    MediaItem(MediaFile),
    /// Loading the song of an open item of the Schedule for its slides (M1-09c).
    ItemSlides(EntryId, Version),
    /// Comparing the Schedule with the library; the document it was for.
    ScheduleCheck(schedule_check::Why, u64),
    /// Items of the Schedule go into the library.
    TakeOver,
    /// What shows a file that is about to be deleted.
    MediaUsers(MediaFile),
    /// Reading or changing the alert templates (M3-04).
    AlertTemplates(alerts::TemplateJob),
    /// Reading or storing the slides of a presentation made of media (M4-02).
    Playlist(playlist::PlaylistJob),
}

pub(super) struct Operator {
    pub(super) focus: FocusHandle,
    pub(super) controls: ControlSet,
    pub(super) ratios: [f32; 3],
    pub(super) collapsed: bool,
    pub(super) tab: usize,
    drag: Option<(usize, Point<gpui::Pixels>, f32)>,
    activation: Option<Subscription>,
    pub(super) library_error: Option<String>,
    /// `library_error` came from loading a song, so the next song that loads
    /// ends it. Any other error waits for the song list.
    song_load_failed: bool,
    pub(super) new_menu: bool,
    pub(super) library: Option<PathBuf>,
    pub(super) worker: Option<Worker>,
    pub(super) request: Option<Request>,
    pub(super) catalog_stale: bool,
    pub(super) catalog: Vec<(Version, String)>,
    pub(super) search: SongSearch,
    pub(super) search_input: Entity<TextInput>,
    /// Folders and collections beside the Songs list (M1-04).
    pub(super) collections: resources::CollectionState,
    /// Focus handles by row index, created for rows as they first scroll
    /// into view. Only the active visible row is a tab stop.
    pub(super) song_rows: HashMap<usize, FocusHandle>,
    pub(super) song_scroll: UniformListScrollHandle,
    /// Rows built by the last layout of the virtualized Songs list.
    pub(super) song_visible: Range<usize>,
    pub(super) song_selection: SongSelection,
    /// A keyboard move to this row waits for it to be built before focusing.
    pub(super) song_focus_pending: Option<usize>,
    /// Order of the loaded Songs list; a settings change reloads it.
    pub(super) song_order: SongOrder,
    /// Thumb drag of the Songs scrollbar is in progress.
    pub(super) song_scrolling: bool,
    pub(super) frame_log: Option<frame_log::FrameLog>,
    /// Test probe: slide index and copyright strip text of each cue handed
    /// to the renderer, newest last (songs-browser).
    #[cfg(test)]
    pub(super) presented_footers: Vec<(usize, Option<String>)>,
    slide_rows: Vec<FocusHandle>,
    pub(super) preview_scroll: gpui::ScrollHandle,
    pub(super) live_scroll: gpui::ScrollHandle,
    /// The slide each list last scrolled to (`follow_slide`).
    preview_followed: Option<preview_live::Followed>,
    live_followed: Option<preview_live::Followed>,
    /// The panes of the other two views of the window.
    views: views::Views,
    pub(super) selected_song: Option<Version>,
    pub(super) preview: Option<Item>,
    pub(super) preview_slide: usize,
    pub(super) live: Option<Item>,
    pub(super) live_slide: Option<usize>,
    /// A presentation that something else took the place of, and its slide.
    pub(super) go_back: Option<(Item, usize)>,
    /// The item last handed to the audience supervisor: replaced only when
    /// one of its cues is handed over. `live` already names a newly
    /// requested item while its cue is still preparing (or failed), so the
    /// stage panel is built from this, never from `live` (M3-02).
    pub(super) on_air: Option<Item>,
    /// The slide of `on_air` last handed over. Kept apart from
    /// `live_slide`, which a Go Live of another item clears at once
    /// (SC2-LIVE-01) while the old slide is still on screen.
    pub(super) on_air_slide: Option<usize>,
    launcher: Launcher,
    pub(super) output: Option<Supervisor>,
    pub(crate) output_extent: Option<Extent>,
    labels: VecDeque<(ContentVersion, String)>,
    pub(super) live_message: Option<String>,
    /// Operator mask intent; survives Live output off/on (EW8-OBS-017).
    pub(super) masks: Masks,
    /// Layer handed to this session's supervisor.
    sent_mask: Option<Layer>,
    /// A Live double-click under a mask, armed for exactly one submission
    /// (`request_generation`). Only that submission's successful Applied
    /// receipt lifts the masks; any newer explicit request, mask toggle, item
    /// change or output toggle cancels it, and failure or substitution kills
    /// it, so no other slide is ever revealed.
    pub(super) unmask: UnmaskIntent,
    /// Submission id of the newest explicit operator cue request: unique,
    /// monotonic, never reused across output sessions and independent of
    /// `ContentVersion`. Retries of a deferred or refreshed request reuse it.
    pub(super) request_generation: u64,
    /// The newest presented cue.
    presented: Option<Presented>,
    /// Counts output start/stop cycles; deferred cues never cross one.
    pub(crate) output_session: u64,
    /// The last press of Ctrl+Space, acted on or not.
    switch_pressed: Option<Instant>,
    pub(super) logo: Option<images::Logo>,
    logo_preparer: Option<(RendererCapabilities, Preparer)>,
    logo_requested: Option<ContentVersion>,
    logo_sent: Option<ContentVersion>,
    pub(super) logo_error: Option<String>,
    profile: Option<PathBuf>,
    pub(super) settings: SettingsState,
    image_worker: Option<images::Worker>,
    /// Preflight worker and report, Go Live hold, import notes (M1-11b).
    pub(super) assets: Assets,
    /// File › Import › Songs: worker, staged preview and commit (M1-14).
    pub(super) song_import: song_import::SongImport,
    /// Standalone schedules and profile backups (M1-13).
    pub(super) bundles: bundles::Bundles,
    pub(super) presentations: resources::PresentationsTab,
    pub(super) diagnostics: diagnostics::DiagnosticsView,
    pub(super) images: Vec<sela::videos::Listed>,
    pub(super) selected_image: Option<String>,
    /// The right-click menu of a row of the Media tab.
    pub(super) media_menu: Option<Point<Pixels>>,
    pub(super) media_message: Option<String>,
    /// FFmpeg availability, located once off the UI thread (M2-01).
    pub(super) media_backend: media_backend::MediaBackend,
    /// Not persisted yet.
    pub(super) sizing: Sizing,
    pub(super) size_cap: Option<(Version, Extent, Sizing, Option<u16>)>,
    /// Builds cues on its own thread; created on first use.
    pub(super) cue_preparer: Option<CuePreparer>,
    /// Live cues submitted to cue_preparer, oldest first, bounded by the
    /// preparer's live depth. Their slide and label apply only on landing.
    pub(super) pending_cues: VecDeque<PendingCue>,
    pub(super) schedule: Schedule,
    /// The focused entry: what Preview shows and Go Live applies.
    pub(super) selected_entry: Option<EntryId>,
    /// Multi-selection, drag and update-review state of the Schedule pane.
    pub(super) view: schedule::ScheduleView,
    pub(super) schedule_rows: Vec<FocusHandle>,
    pub(super) schedule_message: Option<String>,
    /// One schedule storage job waiting for the worker.
    queued: Option<(storage::Command, Request)>,
    /// Next step of a schedule file job; goes to the storage worker ahead of
    /// `queued` so a half-finished open or save is never interleaved.
    followup: Option<(storage::Command, Request)>,
    /// Reads and writes `.selaschedule` files off the UI thread.
    file_worker: Option<schedule_file::Worker>,
    file_job: Option<schedule_files::FileJob>,
    /// A native Open or Save dialog is showing.
    file_prompt: Option<Task<()>>,
    /// That dialog is the Save As of a quit's Unsaved prompt: the window
    /// closes once the chosen file is written.
    save_as_quits: bool,
    /// Guarded command that continues once a save from the unsaved prompt
    /// lands; started from `render`, which has the window.
    resume: Option<Then>,
    /// Text of the schedule file error dialog.
    pub(super) file_error: Option<String>,
    /// Window title last handed to the platform.
    pub(crate) window_title: String,
    pub(super) dialog: Option<Dialog>,
    dialog_return: Option<FocusHandle>,
    /// Ancestor of every modal dialog control; Tab wraps inside it.
    pub(super) dialog_scope: FocusHandle,
    pub(super) dialog_message: Option<String>,
    pub(super) item_menu: Option<item_edit::ItemMenu>,
    /// Where keyboard focus returns when the New, Schedule item or image
    /// popup menu closes (SC2-FOCUS-02).
    popup_origin: Option<FocusHandle>,
    /// A pointer press outside the New menu closed it at this position; the
    /// same press on the New button must not reopen it.
    new_menu_closed_at: Option<Point<Pixels>>,
    new_menu_swallow_click: bool,
    pub(super) song_menu: Option<SongMenu>,
    song_menu_focus: FocusHandle,
    /// Open main-menu-bar popup, if any (File/Edit/Live/Profiles/View/Help).
    pub(super) bar_menu: Option<BarMenu>,
    bar_menu_focus: FocusHandle,
    /// Focus to restore when the menu bar closes (EW8-OBS-010 Esc behavior).
    bar_return: Option<FocusHandle>,
    /// `bar_return` is a text field, so Edit's commands are for its text.
    bar_text: bool,
    pub(crate) item_edits: item_edit::ItemEdits,
    /// Set when a label mouse-down opened a menu; the click completing that
    /// same press must not immediately close it again.
    bar_opened_with_mouse: Option<(TopMenu, Instant)>,
    /// Menu-label bounds from the last prepaint; popups anchor below them.
    bar_bounds: Rc<RefCell<Vec<gpui::Bounds<Pixels>>>>,
    /// Songs footer status: text and whether it reports a failure.
    pub(super) song_message: Option<(String, bool)>,
    /// Themes tab state and the library's themes (M1-08).
    pub(super) themes: resources::ThemeState,
    /// A library double-click waiting for its song to load.
    pub(super) live_on_load: Option<Version>,
    /// A PageDown/PageUp to another schedule item waiting for its preview.
    pub(super) live_entry_on_load: Option<EntryId>,
    /// The entry the Schedule moved on to after the last Go Live.
    pub(super) advanced: Option<EntryId>,
    /// Keyboard focus of the Live pane (context `SelaLivePane`).
    pub(super) live_focus: FocusHandle,
    /// Song version whose face resolution is running on a background thread.
    font_job: Option<Version>,
    /// The in-flight resolution task; cleared when its result lands.
    font_task: Option<Task<()>>,
    /// A Go Live/Next/Previous cue deferred until the live item's fonts or
    /// its slide background land.
    pub(super) deferred_send: Option<DeferredSend>,
    /// The newest cue failed to prepare; cleared by the next request.
    pub(super) cue_failed: bool,
    /// Slide backgrounds fitted to the output extent (M1-05h).
    pub(super) backgrounds: images::BackgroundCache,
    /// Pictures among the elements of slides, for the workers that draw them.
    pub(super) pictures: Arc<sela::element::Pictures>,
    /// At most one background job with the image worker, so an import still
    /// finds a free slot in its two-job queue.
    pub(super) background_job: Option<images::BackgroundKey>,
    /// Decoded tile thumbnails by key; `None` marks one that failed to load.
    /// The slides' text as the output draws it, for the tiles.
    pub(super) slide_images: slide_images::SlideImages,
    pub(super) tile_images: Vec<(images::BackgroundKey, Option<Arc<gpui::RenderImage>>)>,
    /// One background catalog scan feeding the shared font store.
    _font_scan: Option<Task<()>>,
    _library_changed: Subscription,
    _search_observer: Subscription,
    pub(super) _search_waker: Option<Task<()>>,
    _poller: Option<Task<()>>,
    _receipt_waker: Option<Task<()>>,
    /// Schedule autosave and recovery (M1-12).
    pub(super) autosave: autosave::AutosaveState,
    /// Scriptures tab state and its provider worker (M4-03/M4-04).
    pub(super) scripture: resources::ScriptureTab,
    /// Stage (Foldback) output session, message and Options draft (M3-01/02).
    pub(super) stage: stage::StageState,
    /// The Alerts panel and what it has on the output (M3-04).
    pub(super) alerts: alerts::AlertsState,
    /// The library's alert templates and their editor (M3-04).
    pub(super) alert_templates: alerts::AlertTemplates,
    /// Profile videos, thumbnails, pin checks and the Live transport (M2).
    pub(super) video: video::VideoState,
    /// How loud the output plays (M2-04), for this run of Sela.
    pub(super) level: Level,
    volume_track: ScrollHandle,
    pub(super) media_items: resources::MediaItems,
    pub(super) media_files: resources::MediaFiles,
    pub(super) media_details: resources::MediaDetails,
    pub(super) media_grid: resources::MediaGrid,
    /// Presentations made of media, and the time of the slide on screen.
    pub(super) playlists: playlist::Playlists,
    pub(super) item_slides: item_slides::ItemSlides,
    pub(super) schedule_check: schedule_check::ScheduleCheck,
    /// The assistant panel and its running turn (M6-01).
    pub(super) assistant: assistant::AssistantState,
    /// The profile list and a switch in progress (M1-12b).
    pub(super) profiles: profiles::ProfilesState,
    /// Kept to build the operator again for another profile.
    config: SettingsConfig,
    /// Which background work has lasted long enough to be named.
    pub(super) waits: waiting::Waits,
}

impl Operator {
    pub(super) fn with_settings(
        library: Option<PathBuf>,
        launcher: Launcher,
        config: SettingsConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::bind_keys(cx);
        let (worker, library_error) = match library.clone().map(Worker::open) {
            Some(Ok(worker)) => (Some(worker), None),
            Some(Err(error)) => (None, Some(storage_message(error))),
            None => (None, None),
        };
        let mut operator = Self::build(library, worker, Vec::new(), launcher, config, cx);
        // Its `Opened` reply is still to come, unlike after a switch.
        if operator.worker.is_some() {
            operator.request = Some(Request::Open);
            operator.catalog_stale = false;
        }
        operator.library_error = library_error;
        operator.load_profiles(cx);
        operator
    }

    /// The operator of one profile. `visited` are the profiles opened earlier
    /// in this run (`sela::profile::find_in`).
    fn build(
        library: Option<PathBuf>,
        worker: Option<Worker>,
        visited: Vec<PathBuf>,
        launcher: Launcher,
        config: SettingsConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        let profile = library
            .as_deref()
            .and_then(Path::parent)
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf);
        let assets = Assets::start(profile.as_deref(), visited.clone());
        let pictures = Arc::new(match profile.clone() {
            Some(profile) => sela::element::Pictures::of(profile, visited.clone()),
            None => Default::default(),
        });
        let bundles = bundles::Bundles::start(profile.as_deref());
        let profile_for_video = profile.clone();
        let autosave = autosave::AutosaveState::start(profile.as_deref(), cx);
        let mut media_message = None;
        let image_worker = profile.clone().and_then(|profile| {
            let worker = images::Worker::start(profile, visited.clone()).ok();
            if worker.is_none() {
                media_message = Some(t!(Msg::ImageWorkerFailed).into());
            }
            worker
        });
        if let Some(worker) = &image_worker {
            // A fresh worker has room for both jobs.
            let _ = worker.submit(images::Job::LoadLogo);
            let _ = worker.submit(images::Job::Scan);
        }
        // One background scan feeds the shared catalog that both this
        // operator's face resolution and the song editor's preview renders
        // use. Whoever opens first scans; a second window sees the catalog.
        let font_scan = if fonts::shared().catalog().is_none() {
            let scan = cx
                .background_executor()
                .spawn(async move { fonts::Catalog::scan_system() });
            Some(cx.spawn(async move |this, cx| {
                let catalog = scan.await;
                fonts::shared().install_catalog(catalog);
                let _ = this.update(cx, |this, cx| this.fonts_scanned(cx));
            }))
        } else {
            None
        };
        // An editor window saved or deleted a song: reload Songs off the UI
        // thread through the storage worker.
        let library_changed =
            cx.observe_global::<crate::song_library::LibraryChanged>(|this, cx| {
                this.catalog_stale = true;
                this.themes.stale = true;
                cx.notify();
            });
        let search_input = cx.new(|cx| {
            TextInput::new(
                "",
                false,
                sela::search::MAX_QUERY_BYTES,
                resources::SEARCH_TAB_INDEX,
                cx,
            )
            .expect("empty text is valid")
        });
        let search_observer = cx.observe(&search_input, |this, _, cx| this.search_text_changed(cx));
        let executor = cx.background_executor().clone();
        let poller = cx.spawn(async move |this, cx| {
            loop {
                executor.timer(POLL).await;
                if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                    break;
                }
            }
        });
        // Renderer receipts poll immediately instead of on the next timer tick.
        let receipt_waker = cx.spawn(async move |this, cx| {
            loop {
                sela::transport::inbound().wait().await;
                if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                    break;
                }
            }
        });
        // For every window, the Song Editor too.
        let this = cx.weak_entity();
        gpui::App::on_action(cx, move |_: &SwitchOutput, cx| {
            let _ = this.update(cx, |this, _| this.switch_output(Instant::now()));
        });
        let assistant = assistant::AssistantState::new(profile.as_deref(), cx);
        let scripture = resources::ScriptureTab::new(cx);
        let schedule_writer = config.schedule_writer.clone();
        let layout = config.initial_layout.unwrap_or_default();
        let media_backend = media_backend::MediaBackend::start(config.media_locator.clone());
        let settings = SettingsState::start(profile.as_deref(), config.clone(), cx);
        Self {
            focus: cx.focus_handle(),
            controls: ControlSet::new(cx),
            ratios: layout.fractions(),
            collapsed: layout.collapsed,
            tab: 0,
            drag: None,
            activation: None,
            library_error: None,
            song_load_failed: false,
            assistant,
            new_menu: false,
            library,
            catalog_stale: worker.is_some(),
            worker,
            request: None,
            catalog: Vec::new(),
            search: SongSearch::default(),
            search_input,
            collections: resources::CollectionState::new(cx),
            song_rows: HashMap::new(),
            song_scroll: UniformListScrollHandle::new(),
            song_visible: 0..0,
            song_selection: SongSelection::default(),
            song_focus_pending: None,
            song_order: SongOrder::default(),
            song_scrolling: false,
            frame_log: frame_log::FrameLog::from_env(),
            #[cfg(test)]
            presented_footers: Vec::new(),
            slide_rows: Vec::new(),
            preview_scroll: gpui::ScrollHandle::new(),
            live_scroll: gpui::ScrollHandle::new(),
            preview_followed: None,
            live_followed: None,
            views: Default::default(),
            selected_song: None,
            preview: None,
            preview_slide: 0,
            live: None,
            live_slide: None,
            go_back: None,
            on_air: None,
            on_air_slide: None,
            launcher,
            output: None,
            output_extent: None,
            labels: VecDeque::with_capacity(LABELS),
            live_message: None,
            masks: Masks::default(),
            sent_mask: None,
            unmask: UnmaskIntent::default(),
            request_generation: 0,
            presented: None,
            output_session: 0,
            switch_pressed: None,
            logo: None,
            logo_preparer: None,
            logo_requested: None,
            logo_sent: None,
            logo_error: None,
            profile,
            settings,
            image_worker,
            assets,
            song_import: Default::default(),
            bundles,
            diagnostics: Default::default(),
            presentations: Default::default(),
            images: Vec::new(),
            selected_image: None,
            media_menu: None,
            media_message,
            media_backend,
            sizing: Sizing::default(),
            size_cap: None,
            cue_preparer: None,
            pending_cues: VecDeque::new(),
            schedule: Schedule::default(),
            selected_entry: None,
            view: Default::default(),
            schedule_rows: Vec::new(),
            schedule_message: None,
            queued: None,
            followup: None,
            file_worker: schedule_file::Worker::start(schedule_writer).ok(),
            file_job: None,
            file_prompt: None,
            save_as_quits: false,
            resume: None,
            file_error: None,
            window_title: String::new(),
            dialog: None,
            dialog_return: None,
            dialog_scope: cx.focus_handle(),
            dialog_message: None,
            item_menu: None,
            popup_origin: None,
            new_menu_closed_at: None,
            new_menu_swallow_click: false,
            song_menu: None,
            song_menu_focus: cx.focus_handle(),
            bar_menu: None,
            bar_menu_focus: cx.focus_handle(),
            bar_return: None,
            bar_text: false,
            item_edits: Default::default(),
            bar_opened_with_mouse: None,
            bar_bounds: Rc::default(),
            song_message: None,
            themes: resources::ThemeState::new(cx),
            live_on_load: None,
            live_entry_on_load: None,
            advanced: None,
            live_focus: cx.focus_handle(),
            font_job: None,
            font_task: None,
            deferred_send: None,
            cue_failed: false,
            backgrounds: images::BackgroundCache::new(images::BACKGROUND_BUDGET),
            pictures,
            background_job: None,
            slide_images: Default::default(),
            tile_images: Vec::new(),
            _font_scan: font_scan,
            _library_changed: library_changed,
            _search_observer: search_observer,
            _search_waker: None,
            _poller: Some(poller),
            _receipt_waker: Some(receipt_waker),
            autosave,
            scripture,
            stage: Default::default(),
            alerts: alerts::AlertsState::new(cx),
            alert_templates: alerts::AlertTemplates::new(cx),
            media_items: resources::MediaItems::start(profile_for_video.clone()),
            media_files: Default::default(),
            media_details: resources::MediaDetails::new(cx),
            media_grid: resources::MediaGrid::new(cx),
            playlists: Default::default(),
            item_slides: Default::default(),
            schedule_check: Default::default(),
            level: Level::default(),
            volume_track: ScrollHandle::new(),
            video: video::VideoState::start(profile_for_video, visited.clone()),
            profiles: profiles::ProfilesState::new(visited),
            config,
            waits: Default::default(),
        }
    }

    /// Once per window, not per profile.
    fn bind_keys(cx: &mut App) {
        // Song row and Songs menu keys, deeper than the `SelaShow` bindings
        // so Up/Down move the menu highlight instead of the schedule.
        cx.bind_keys([
            KeyBinding::new("shift-f10", OpenSongMenu, Some("SelaSongRow")),
            KeyBinding::new("menu", OpenSongMenu, Some("SelaSongRow")),
            KeyBinding::new("shift-f10", OpenSongMenu, Some("SelaPresentationRow")),
            KeyBinding::new("menu", OpenSongMenu, Some("SelaPresentationRow")),
            KeyBinding::new("shift-f10", OpenItemMenu, Some("SelaScheduleRow")),
            KeyBinding::new("menu", OpenItemMenu, Some("SelaScheduleRow")),
            // Ctrl+C stays Clear here, as everywhere outside a text field: it
            // must never miss the screen because of where the focus is.
            KeyBinding::new("ctrl-x", CutItems, Some("SelaScheduleRow")),
            KeyBinding::new("right", MenuOpenSub, Some("SelaScheduleRow")),
            KeyBinding::new("left", MenuCloseSub, Some("SelaScheduleRow")),
            KeyBinding::new("ctrl-v", PasteItems, Some("SelaScheduleRow")),
            KeyBinding::new("ctrl-a", SelectAllItems, Some("SelaScheduleRow")),
            KeyBinding::new("down", NextSongRow, Some("SelaSongRow")),
            KeyBinding::new("up", PreviousSongRow, Some("SelaSongRow")),
            KeyBinding::new("shift-down", ExtendNextSongRow, Some("SelaSongRow")),
            KeyBinding::new("shift-up", ExtendPreviousSongRow, Some("SelaSongRow")),
            KeyBinding::new("home", FirstSongRow, Some("SelaSongRow")),
            KeyBinding::new("ctrl-home", FirstSongRow, Some("SelaSongRow")),
            KeyBinding::new("end", LastSongRow, Some("SelaSongRow")),
            KeyBinding::new("ctrl-end", LastSongRow, Some("SelaSongRow")),
            KeyBinding::new("shift-home", ExtendFirstSongRow, Some("SelaSongRow")),
            KeyBinding::new("shift-end", ExtendLastSongRow, Some("SelaSongRow")),
            // Deeper than the global PageDown (Go Live): in the list it pages.
            KeyBinding::new("pagedown", PageDownSongRow, Some("SelaSongRow")),
            KeyBinding::new("pageup", PageUpSongRow, Some("SelaSongRow")),
            KeyBinding::new("ctrl-a", SelectAllSongRows, Some("SelaSongRow")),
            KeyBinding::new("delete", DeleteSongRow, Some("SelaSongRow")),
            KeyBinding::new("down", MenuNext, Some("SelaSongMenu")),
            KeyBinding::new("up", MenuPrevious, Some("SelaSongMenu")),
            KeyBinding::new("right", MenuOpenSub, Some("SelaSongMenu")),
            KeyBinding::new("left", MenuCloseSub, Some("SelaSongMenu")),
            KeyBinding::new("escape", DismissDialog, Some("SelaDialog")),
            KeyBinding::new("pageup", ScrollDialogUp, Some("SelaDialog")),
            KeyBinding::new("pagedown", ScrollDialogDown, Some("SelaDialog")),
            KeyBinding::new("enter", MenuConfirm, Some("SelaSongMenu")),
            KeyBinding::new("space", MenuConfirm, Some("SelaSongMenu")),
            KeyBinding::new("escape", MenuDismiss, Some("SelaSongMenu")),
            // New, Schedule item and image popups (SC2-FOCUS-02).
            KeyBinding::new("down", MenuNext, Some("SelaPopupMenu")),
            KeyBinding::new("up", MenuPrevious, Some("SelaPopupMenu")),
            KeyBinding::new("right", MenuOpenSub, Some("SelaPopupMenu")),
            KeyBinding::new("left", MenuCloseSub, Some("SelaPopupMenu")),
            KeyBinding::new("escape", MenuDismiss, Some("SelaPopupOpen")),
            KeyBinding::new("escape", ClearSongSearch, Some("SelaSongSearch")),
        ]);
        song_import::bind_keys(cx);
        // Main menu bar (M1-02/M1-03): Alt+mnemonics open the six menus
        // (EW8-OBS-010; Alt+L and Alt+P observed, the rest are first-letter
        // best guesses), also from a text field: Alt+L in the Songs search
        // box opens Live and types nothing (EW8-OBS-083).
        cx.bind_keys([
            KeyBinding::new("alt-f", OpenFileMenu, Some("Sela")),
            KeyBinding::new("alt-e", OpenEditMenu, Some("Sela")),
            KeyBinding::new("alt-l", OpenLiveMenu, Some("Sela")),
            KeyBinding::new("alt-p", OpenProfilesMenu, Some("Sela")),
            KeyBinding::new("alt-v", OpenViewMenu, Some("Sela")),
            KeyBinding::new("alt-h", OpenHelpMenu, Some("Sela")),
            KeyBinding::new("down", MenuNext, Some("SelaMenuBar")),
            KeyBinding::new("up", MenuPrevious, Some("SelaMenuBar")),
            KeyBinding::new("tab", MenuNext, Some("SelaMenuBar")),
            KeyBinding::new("shift-tab", MenuPrevious, Some("SelaMenuBar")),
            KeyBinding::new("right", BarMenuRight, Some("SelaMenuBar")),
            KeyBinding::new("left", BarMenuLeft, Some("SelaMenuBar")),
            KeyBinding::new("enter", MenuConfirm, Some("SelaMenuBar")),
            KeyBinding::new("space", MenuConfirm, Some("SelaMenuBar")),
            KeyBinding::new("escape", MenuDismiss, Some("SelaMenuBar")),
        ]);
        resources::bind_scripture_keys(cx);
        resources::bind_collection_keys(cx);
        resources::bind_media_keys(cx);
        assistant::bind_keys(cx);
        alerts::bind_keys(cx);
        slider::bind_keys(cx);
    }
}

fn storage_message(error: storage::Error) -> String {
    t!(Msg::LibraryUnavailable, error = format!("{error:?}"))
}

fn shown_title(title: &str) -> String {
    if title.trim().is_empty() {
        t!(Msg::Untitled).to_string()
    } else {
        title.to_string()
    }
}

/// Tile caption and accessible name: number, label and, for a split section,
/// which page of how many.
fn slide_caption(index: usize, slide: &Slide, page: Option<slides::Page>) -> String {
    let name = slide_name(index, slide);
    match page {
        Some(page) => t!(
            Msg::SlideCaptionPaged,
            index = index + 1,
            name = name,
            number = page.number,
            count = page.of
        ),
        None => format!("{} · {}", index + 1, name),
    }
}

fn slide_name(index: usize, slide: &Slide) -> String {
    if slide.label.trim().is_empty() {
        t!(Msg::SlideN, index = index + 1)
    } else {
        slide.label.clone()
    }
}
