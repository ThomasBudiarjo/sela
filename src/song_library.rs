//! Provisional native authoring window. All durable I/O belongs to storage::Worker.
//! Layout and Words behavior follow EW8-OBS-021..026; see docs/song-library.md.
use crate::operator::playlist::timing_text;
use crate::ui::{
    theme::{self, rgb, rgba},
    wait::Wait,
};
use crate::{
    ActivateControl, FocusNext, FocusPrevious, Quit,
    text_input::{self, Redo, TextInput, Undo},
};
use gpui::{prelude::*, *};
use sela::arrangement::{MAX_OCCURRENCES, Occurrence, OccurrenceId, SectionId};
use sela::arrangement_edit;
use sela::background::{Aspect, ImageRef, Plan, plan};
use sela::element::{Elements, SlideKind};
use sela::i18n::Msg;
use sela::images::Substitute;
use sela::labels::{Label, Labels, SCRIPTURE};
use sela::scene::{ContentVersion, Extent, PreparedBackground, RendererCapabilities};
use sela::schedule::EntryId;
use sela::storage::{Command, Error, Id, Reply, Section, Song, Version, Worker};
use sela::t;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    ops::Range,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

mod canvas;
mod element_pane;
mod format_pane;
mod master_mode;
pub(crate) use format_pane::palette;
mod presentation_mode;
mod theme_list;
mod theme_mode;
mod times_pane;
mod verse_pane;
pub(crate) use presentation_mode::blank_presentation;
pub(crate) use presentation_mode::open_presentation;
use presentation_mode::{cell_text, set_cell_text};
pub(crate) use theme_list::ThemeList;
#[cfg(test)]
pub(crate) use theme_mode::{
    COPYRIGHT as THEME_COPYRIGHT, MARGINS_DEFAULT as THEME_MARGINS_DEFAULT, RESET as THEME_RESET,
};
pub(crate) use theme_mode::{open_theme, theme_preview};
pub(crate) use verse_pane::ScriptureUse;

actions!(
    song_library,
    [Save, SplitSection, SelectAllSlides, CancelPrompt]
);

/// Call after `text_input::bind_keys`: at equal context depth the later
/// binding wins, so Ctrl+A in a Words cell selects every slide
/// (EW8-OBS-034) while other fields keep their own Select All.
pub fn bind_keys(cx: &mut App) {
    format_pane::bind_keys(cx);
    canvas::bind_keys(cx);
    cx.bind_keys([KeyBinding::new("escape", CancelPrompt, Some("SongPrompt"))]);
    for modifier in ["ctrl", "cmd"] {
        let keys = format!("{modifier}-a");
        cx.bind_keys([
            KeyBinding::new(&keys, SelectAllSlides, Some("SongWords > SelaTextInput")),
            KeyBinding::new(&keys, SelectAllSlides, Some("SongWords")),
        ]);
    }
}

pub fn default_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    base.map(|p| p.join("sela/library.sqlite"))
}

/// Bumped whenever an editor window commits a save or a delete, so other
/// windows (the operator's Songs list) reload their catalog from storage.
#[derive(Default)]
pub struct LibraryChanged(pub u64);

impl Global for LibraryChanged {}

/// What the operator calls the images and videos of the profile (M2-06).
#[derive(Default)]
pub struct MediaTitles(pub Arc<sela::storage::MediaBook>);

impl Global for MediaTitles {}

fn library_changed(cx: &mut App) {
    cx.default_global::<LibraryChanged>().0 += 1;
}

/// Song editor windows whose close prompt is open. The prompt is modal for
/// the whole app (VAL-FOCUS-001): while any is listed the operator window
/// takes no pointer or key input, so the audience cannot change behind it.
/// A closed window leaves the list however it closed, so a lost editor can
/// never keep the operator (and Black) blocked.
#[derive(Default)]
pub struct EditorPromptOpen {
    windows: Vec<WindowId>,
    watching: bool,
}

impl Global for EditorPromptOpen {}

pub fn editor_prompt_open(cx: &App) -> bool {
    cx.try_global::<EditorPromptOpen>()
        .is_some_and(|open| !open.windows.is_empty())
}

fn set_editor_prompt(window: WindowId, open: bool, cx: &mut App) {
    let watch = {
        let prompts = cx.default_global::<EditorPromptOpen>();
        prompts.windows.retain(|w| *w != window);
        if open {
            prompts.windows.push(window);
        }
        !std::mem::replace(&mut prompts.watching, true)
    };
    if watch {
        cx.on_window_closed(|cx, closed| {
            if editor_prompt_was_open(closed, cx) {
                set_editor_prompt(closed, false, cx);
            }
        })
        .detach();
    }
}

fn editor_prompt_was_open(window: WindowId, cx: &App) -> bool {
    cx.try_global::<EditorPromptOpen>()
        .is_some_and(|open| open.windows.contains(&window))
}

pub fn open(path: PathBuf, cx: &mut App) -> Result<(), String> {
    open_song(path, None, cx)
}

/// Gives an item of the Schedule the song stored for it, which it had as the
/// first version and has as the second from now on. False: the item is gone or
/// changed meanwhile. Without a second version it only asks that.
pub type Stored = Box<dyn Fn(Version, Option<Version>, &Song, &mut App) -> bool>;

/// Edit Item…: `version` as `item` of the Schedule shows it. OK stores a copy
/// that Songs never lists; the library song stays as it is (M1-09a).
pub fn open_item(
    path: PathBuf,
    item: EntryId,
    version: Version,
    stored: Stored,
    cx: &mut App,
) -> Result<(), String> {
    open_window(path, Some(version), Some((item, stored)), false, cx)
}

/// The Schedule they belong to ends, or `only` this item changed: what is typed
/// in them from now on could not be stored. One with words nobody stored keeps
/// them.
pub fn close_item_editors(only: Option<EntryId>, cx: &mut App) {
    close_editors(|library| library.edits_item(only), cx);
}

fn close_editors(which: impl Fn(&Library) -> bool, cx: &mut App) {
    let editors = cx.windows().into_iter();
    for editor in editors.filter_map(|w| w.downcast::<Library>()) {
        let _ = editor.update(cx, |library, window, cx| {
            if which(library) {
                library.commit_delay(cx);
                if !library.dirty(cx) {
                    window.remove_window();
                }
            }
        });
    }
}

/// Words in an item's editor (of `only` this one) that are not stored yet,
/// which only the open Schedule can take: that editor comes forward and asks
/// about them. True while there are any.
pub fn ask_item_editor(only: Option<EntryId>, cx: &mut App) -> bool {
    ask_editor(|library| library.edits_item(only), cx)
}

/// The theme in these presentations of the library, or of these items, is about
/// to be taken out, and their editors could not store what they have any more.
/// One with words nobody stored asks about them, and this is true; the others
/// close.
pub fn ask_presentation_editors(
    songs: &[sela::storage::Id],
    items: &[EntryId],
    cx: &mut App,
) -> bool {
    let waits = ask_editor(|library| library.edits_themed(songs, items), cx);
    if !waits {
        close_editors(|library| library.edits_themed(songs, items), cx);
    }
    waits
}

fn ask_editor(which: impl Fn(&Library) -> bool, cx: &mut App) -> bool {
    let editors = cx.windows().into_iter();
    editors
        .filter_map(|w| w.downcast::<Library>())
        .any(|editor| {
            editor
                .update(cx, |library, window, cx| {
                    let waits = which(library) && (!library.commit_delay(cx) || library.dirty(cx));
                    if waits {
                        library.may_close_in(window, cx);
                        window.activate_window();
                    }
                    waits
                })
                .unwrap_or(false)
        })
}

/// Opens an editor window; with `version`, it loads that saved revision once
/// its own storage worker has opened the library (never on the UI thread).
pub fn open_song(path: PathBuf, version: Option<Version>, cx: &mut App) -> Result<(), String> {
    open_window(path, version, None, false, cx)
}

fn open_window(
    path: PathBuf,
    version: Option<Version>,
    item: Option<(EntryId, Stored)>,
    presentation: bool,
    cx: &mut App,
) -> Result<(), String> {
    let bounds = Bounds::centered(None, size(px(1180.), px(740.)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(760.), px(460.))),
            titlebar: Some(TitlebarOptions {
                title: Some(window_title("", item.is_some(), presentation).into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        |window, cx| {
            let window_id = window.window_handle().window_id();
            let view = cx.new(|cx| {
                let mut library = Library::new(path, cx);
                library.window = Some(window_id);
                library.open_version = version;
                library.item = item;
                if presentation {
                    let song = theme_list::new_presentation(cx);
                    library.begin(song, None, cx);
                }
                library
            });
            let weak = view.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                weak.update(cx, |view, cx| view.may_close_in(window, cx))
                    .unwrap_or(true)
            });
            // EW8-OBS-023: a new song starts with the caret in slide 1's label.
            view.update(cx, |view, cx| view.focus_cell(0, 0, 0, window, cx));
            view
        },
    )
    .map_err(|_| "Cannot open song library window".to_string())?;
    Ok(())
}

fn window_title(title: &str, item: bool, presentation: bool) -> String {
    let title = title.trim();
    let title = if title.is_empty() {
        t!(Msg::Untitled)
    } else {
        title
    };
    if item {
        t!(Msg::ItemEditorTitle, title = title)
    } else if presentation {
        t!(Msg::PresentationEditorTitle, title = title)
    } else {
        t!(Msg::EditorWindowTitle, title = title)
    }
}

#[allow(clippy::large_enum_variant)]
enum Pending {
    Open,
    Catalog,
    Load(Version),
    Save(Song),
    Delete,
    /// A theme save from the theme editor (M1-08); the draft it saved.
    SaveTheme(Song),
}

fn blank() -> Song {
    Song {
        masters: Default::default(),
        title: String::new(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        variants: Vec::new(),
        sections: vec![Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: String::new(),
            lyrics: String::new(),
            format: Default::default(),
            background: None,
        }],
        master: None,
        looping: false,
    }
}

const HISTORY_LIMIT: usize = 64;
const HISTORY_BYTES: usize = 8 * 1024 * 1024;
/// The close prompt's Yes button; it tabs before No (10) and Cancel (11).
const YES: usize = 29;
const LABEL: usize = 0;
const LYRICS: usize = 1;
/// Preview raster size. The audience fits text per extent, so this matches
/// the live layout proportionally at a quarter of 1080p's pixels.
const PREVIEW: Extent = Extent {
    width: 1280,
    height: 720,
};
/// Layouts tab canvas text (EW shows sample lyrics there, EW8-OBS-043).
fn layout_sample() -> &'static str {
    t!(Msg::LayoutSample)
}
/// EW8-OBS-024: the Slides tab narrows the left pane to a thumbnail column.
const SLIDES_PANE: f32 = 264.;
const ARRANGEMENT_PANE: f32 = 340.;
const THUMBNAIL_WIDTH: f32 = 204.;
const THUMBNAIL_SCALE: u32 = 4;
/// Slides-tab thumbnail raster: 225 KiB each, at most one per slide (128)
/// plus one landing render, so the cache stays under 30 MiB.
const THUMBNAIL: Extent = Extent {
    width: PREVIEW.width / THUMBNAIL_SCALE,
    height: PREVIEW.height / THUMBNAIL_SCALE,
};

#[derive(Clone)]
struct Document {
    song: Song,
    section: usize,
}
impl Document {
    fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.song.title.len()
            + self.song.authors.len()
            + self.song.copyright.len()
            + self.song.license.len()
            + self.song.administrator.len()
            + self.song.song_number.len()
            + self
                .song
                .variants
                .iter()
                .map(|v| {
                    std::mem::size_of_val(v)
                        + v.name.len()
                        + v.occurrences.len() * std::mem::size_of::<sela::arrangement::Occurrence>()
                })
                .sum::<usize>()
            + self
                .song
                .masters
                .as_ref()
                .map_or(0, |masters| masters.bytes())
            + self
                .song
                .sections
                .iter()
                .map(|s| {
                    std::mem::size_of::<Section>()
                        + s.label.len()
                        + s.lyrics.len()
                        + s.format.font.as_ref().map_or(0, String::len)
                        + s.elements.bytes()
                        + s.background
                            .as_ref()
                            .and_then(|b| b.image_ref())
                            .map_or(0, |i| i.name.len())
                })
                .sum::<usize>()
    }
}
#[derive(Default)]
struct History {
    undo: Vec<Document>,
    redo: Vec<Document>,
    /// Counts what was recorded.
    records: u64,
}
impl History {
    fn trim(&mut self) {
        while self.undo.len() + self.redo.len() > HISTORY_LIMIT
            || self
                .undo
                .iter()
                .chain(&self.redo)
                .map(Document::bytes)
                .sum::<usize>()
                > HISTORY_BYTES
        {
            if !self.undo.is_empty() {
                self.undo.remove(0);
            } else if !self.redo.is_empty() {
                self.redo.remove(0);
            } else {
                break;
            }
        }
    }
    fn record(&mut self, before: Document) {
        self.redo.clear();
        self.undo.push(before);
        self.records += 1;
        self.trim();
    }
    fn step(&mut self, current: Document, redo: bool) -> Option<Document> {
        let next = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        }?;
        if redo {
            self.undo.push(current);
        } else {
            self.redo.push(current);
        }
        self.trim();
        Some(next)
    }
}

/// Colors of a label: EW8-OBS-024 hues as the ink over light tints, and the other
/// way around in the dark interface, unless the table of labels has its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kind {
    pub(crate) ink: theme::Color,
    pub(crate) bar: theme::Color,
    pub(crate) border: theme::Color,
}

/// Sela's own colors for a row of the table. Names it does not know have the Verse
/// hue, as observed.
fn own_kind(name: &str) -> Kind {
    let name: String = name.split(['-', ' ']).collect();
    match name.to_lowercase().as_str() {
        "chorus" | "prechorus" => Kind {
            ink: theme::color(0x5b3146, 0xf2c8da),
            bar: theme::color(0xf3e5eb, 0x42293a),
            border: theme::color(0xdbbccb, 0x633a4f),
        },
        "bridge" | "tag" => Kind {
            ink: theme::color(0x511c51, 0xeec6ee),
            bar: theme::color(0xf0e2f0, 0x3d263f),
            border: theme::color(0xd5b6d5, 0x5a3a5d),
        },
        "end" | "ending" | "<scripture>" => Kind {
            ink: theme::color(0x511c1c, 0xf4c8c5),
            bar: theme::color(0xf4e2e2, 0x45292a),
            border: theme::color(0xdbb8b8, 0x653b3b),
        },
        "intro" | "introduction" => Kind {
            ink: theme::color(0x315b46, 0xbfe7d1),
            bar: theme::color(0xe1f1e8, 0x23392f),
            border: theme::color(0xb5d8c5, 0x345645),
        },
        "<empty>" => Kind {
            ink: theme::MUTED,
            bar: theme::HOVER,
            border: theme::BORDER,
        },
        _ => Kind {
            ink: theme::color(0x314686, 0xc3cffa),
            bar: theme::color(0xe3e8f5, 0x2a3350),
            border: theme::color(0xb7c2e3, 0x3b4770),
        },
    }
}

/// The colors of a row of the table. Over a color of its own, text without one is
/// black or white, whichever is easier to read.
pub(crate) fn row_kind(row: &Label) -> Kind {
    let mut kind = own_kind(&row.name);
    let both = |[r, g, b]: [u8; 3]| {
        let color = u32::from_be_bytes([0, r, g, b]);
        theme::color(color, color)
    };
    if let Some(fill) = row.colors[0] {
        (kind.bar, kind.border) = (both(fill), both(fill));
        kind.ink = both(theme::ink_on(fill));
    }
    if let Some(ink) = row.colors[1] {
        kind.ink = both(ink);
    }
    kind
}

thread_local! {
    /// The table in use; all windows are drawn on one thread.
    static LABELS: RefCell<Labels> = RefCell::default();
}

/// Chooses the table whose colors all windows show; the caller repaints them.
pub(crate) fn set_labels(labels: Labels) {
    LABELS.set(labels);
}

pub(crate) fn kind(label: &str) -> Kind {
    LABELS.with_borrow(|labels| row_kind(labels.row(label)))
}

/// The colors of the label of a slide; that of Bible verses is their reference.
pub(crate) fn slide_kind(slide: &sela::slides::Slide) -> Kind {
    match slide.is_scripture() {
        true => LABELS.with_borrow(|labels| row_kind(labels.special(SCRIPTURE))),
        false => kind(&slide.label),
    }
}

/// EW8-OBS-022: a labeled slide starts a group; unlabeled slides join the
/// preceding one. Sela derives groups from labels only, so an unlabeled first
/// slide still forms the first group.
fn groups<'a>(labels: impl IntoIterator<Item = &'a str>) -> Vec<Range<usize>> {
    let mut groups: Vec<Range<usize>> = Vec::new();
    for (i, label) in labels.into_iter().enumerate() {
        match groups.last_mut() {
            Some(group) if label.is_empty() => group.end = i + 1,
            _ => groups.push(i..i + 1),
        }
    }
    groups
}

/// Renders one slide exactly as the audience preparer would, off the UI
/// thread: resolved faces (installed, or the bundled fallback), fitted size,
/// styled layers over the cue background. The image is `None` when the
/// audience would reject the text (overflow, missing glyph, unfittable fixed
/// size); the warning is set when a named family fell back to the bundled
/// face.
fn render_preview(slide: &sela::slides::Slide, backdrops: &Backdrops) -> Preview {
    let resolved = slide.faces(|format| sela::fonts::shared().resolve(format));
    let (background, substituted) = backdrops.prepare(slide);
    let raster = pixels(slide, &resolved, background, backdrops);
    let faces = std::iter::once(&resolved).chain(resolved.boxes());
    let left_out = raster.as_ref().and_then(|raster| raster.missing.first());
    let left_out = left_out.map(|name| sela::element::left_out(name));
    let warning = [substituted.as_deref(), left_out.as_deref()]
        .into_iter()
        .chain(faces.map(|face| face.warning()))
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    Preview {
        key: slide_key(slide),
        fitted: raster.as_ref().and_then(|raster| raster.fitted),
        sizes: sela::element::paint::sizes(&slide.elements, &resolved),
        image: raster.and_then(|raster| image_from(&raster.bgra, PREVIEW)),
        warning: (!warning.is_empty()).then_some(warning),
    }
}

/// The preview raster box-filtered down by `THUMBNAIL_SCALE`, so thumbnails
/// keep the audience proportions (the text inset is fixed in pixels, so
/// fitting at thumbnail size directly would lay out differently).
fn render_thumbnail(
    slide: &sela::slides::Slide,
    backdrops: &Backdrops,
) -> Option<Arc<RenderImage>> {
    let resolved = slide.faces(|format| sela::fonts::shared().resolve(format));
    let (background, _) = backdrops.prepare(slide);
    let bgra = pixels(slide, &resolved, background, backdrops)?.bgra;
    let (scale, width) = (THUMBNAIL_SCALE as usize, PREVIEW.width as usize);
    let n = (scale * scale) as u32;
    let mut small = Vec::with_capacity(bgra.len() / (scale * scale));
    for y in 0..THUMBNAIL.height as usize {
        for x in 0..THUMBNAIL.width as usize {
            let mut sums = [0u32; 4];
            for dy in 0..scale {
                let row = ((y * scale + dy) * width + x * scale) * 4;
                for pixel in bgra[row..row + scale * 4].as_chunks::<4>().0 {
                    for (sum, byte) in sums.iter_mut().zip(pixel) {
                        *sum += u32::from(*byte);
                    }
                }
            }
            small.extend(sums.map(|sum| ((sum + n / 2) / n) as u8));
        }
    }
    image_from(&small, THUMBNAIL)
}

/// Editor backgrounds fitted at `PREVIEW` size, by image and aspect. Four
/// entries (about 14 MiB) cover a song alternating a few images without
/// decoding again per thumbnail.
const BACKDROPS: usize = 4;

type Backdrop = ((ImageRef, Aspect), Arc<[u8]>);

/// Background preparation for previews and thumbnails, shared by their
/// background tasks; the UI thread never locks it.
/// A video's first frame at the preview size, by video and aspect.
type Poster = ((sela::background::VideoRef, Aspect), Arc<[u8]>);

struct Backdrops {
    profile: Option<PathBuf>,
    /// Least recently fitted first.
    fitted: Mutex<VecDeque<Backdrop>>,
    /// Video posters (first frames) at the preview size, same bound.
    posters: Mutex<VecDeque<Poster>>,
    /// Those that are elements of a slide.
    pictures: sela::element::Pictures,
}

impl Backdrops {
    fn new(profile: Option<PathBuf>) -> Self {
        Self {
            pictures: match profile.clone() {
                Some(profile) => sela::element::Pictures::of(profile, Vec::new()),
                None => Default::default(),
            },
            profile,
            fitted: Mutex::new(VecDeque::new()),
            posters: Mutex::new(VecDeque::new()),
        }
    }

    /// A video background previews as its first frame (the audience plays
    /// it); black with the substitution warning when it cannot be read.
    fn poster(
        &self,
        video: &sela::background::VideoRef,
        aspect: Aspect,
    ) -> (PreparedBackground, Option<String>) {
        let key = (video.clone(), aspect);
        let cached = {
            let posters = self.posters.lock().unwrap_or_else(|e| e.into_inner());
            posters
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone())
        };
        let poster = match cached {
            Some(rgba) => Ok(rgba),
            None => self
                .profile
                .as_deref()
                .ok_or(sela::videos::Substitute::Missing)
                .and_then(|profile| {
                    sela::videos::poster(
                        profile,
                        sela::videos::tools().as_ref(),
                        video,
                        aspect,
                        PREVIEW,
                        Duration::ZERO,
                    )
                })
                .inspect(|rgba| {
                    let mut posters = self.posters.lock().unwrap_or_else(|e| e.into_inner());
                    posters.retain(|(k, _)| *k != key);
                    posters.push_back((key.clone(), rgba.clone()));
                    while posters.len() > BACKDROPS {
                        posters.pop_front();
                    }
                }),
        };
        match poster {
            Ok(rgba) => (
                PreparedBackground::Image {
                    version: sela::videos::poster_version(video, aspect),
                    extent: PREVIEW,
                    rgba,
                },
                None,
            ),
            Err(why) => (
                sela::slides::color_background(sela::background::BLACK),
                Some(why.warning(&video.name)),
            ),
        }
    }

    /// The slide's prepared background, and the substitution warning when its
    /// image cannot be shown (black, as the audience would). Reads and
    /// decodes files: off the UI thread only.
    fn prepare(&self, slide: &sela::slides::Slide) -> (PreparedBackground, Option<String>) {
        let (image, aspect) = match plan(slide.background.as_ref()) {
            Plan::Color(rgb) => return (sela::slides::color_background(rgb), None),
            Plan::Image(image, aspect) => (image, aspect),
            Plan::Video(video, aspect, ..) => return self.poster(video, aspect),
        };
        let key = (image.clone(), aspect);
        let cached = {
            let fitted = self.fitted.lock().unwrap_or_else(|e| e.into_inner());
            fitted
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone())
        };
        let fitted = match cached {
            Some(rgba) => Ok(rgba),
            None => self
                .profile
                .as_deref()
                .ok_or(Substitute::Missing)
                .and_then(|profile| {
                    sela::images::fitted_background(profile, image, aspect, PREVIEW)
                })
                .inspect(|rgba| {
                    let mut fitted = self.fitted.lock().unwrap_or_else(|e| e.into_inner());
                    fitted.retain(|(k, _)| *k != key);
                    fitted.push_back((key.clone(), rgba.clone()));
                    while fitted.len() > BACKDROPS {
                        fitted.pop_front();
                    }
                }),
        };
        match fitted {
            Ok(rgba) => (
                PreparedBackground::Image {
                    version: sela::images::background_version(image, aspect),
                    extent: PREVIEW,
                    rgba,
                },
                None,
            ),
            Err(why) => (
                sela::slides::color_background(sela::background::BLACK),
                Some(why.warning(&image.name)),
            ),
        }
    }
}

/// One slide's preview pixels, as BGRA: the cue's fill, outline and shadow
/// coverage layers blended in linear light over the background color or
/// fitted image, the CPU twin of the audience compositor's shader.
fn pixels(
    slide: &sela::slides::Slide,
    resolved: &sela::fonts::Resolved,
    background: PreparedBackground,
    backdrops: &Backdrops,
) -> Option<Raster> {
    let cue = sela::slides::cue_with_footer(
        ContentVersion { id: 0, revision: 0 },
        slide,
        None,
        resolved,
        PREVIEW,
        RendererCapabilities {
            max_texture_dimension: 4096,
        },
        None,
        background,
    )
    .ok()?;
    let go = std::sync::atomic::AtomicBool::new(false);
    let pictures = &backdrops.pictures;
    let play = sela::element::paint::Play::Still;
    let drawn = sela::slides::with_elements(cue, slide, resolved, pictures, &play, &go);
    let (cue, missing) = drawn.ok()?;
    let coverage = sela::text::layers(&cue).ok()?.coverage();
    let blend = crate::audience::compositor::Blend::of(&cue);
    let fitted = cue.text().map(|text| {
        (f32::from(text.font_size()) * sela::slides::REFERENCE_HEIGHT as f32
            / PREVIEW.height as f32)
            .round() as u16
    });
    let width = PREVIEW.width;
    let bgra = match *cue.background() {
        PreparedBackground::Color(background) => {
            crate::audience::compositor::blend_pixels(background, &coverage, &blend, width)
        }
        PreparedBackground::Image { ref rgba, .. } => {
            crate::audience::compositor::blend_over(rgba, &coverage, &blend, width)?
        }
        // Previews receive posters as images; a video cue never comes here.
        PreparedBackground::Video { .. } => return None,
    };
    Some(Raster {
        bgra,
        fitted,
        missing,
    })
}

struct Raster {
    bgra: Vec<u8>,
    /// The laid-out font size in 1080-reference px, `None` without text.
    fitted: Option<u16>,
    /// Files among the elements that could not be shown.
    missing: sela::element::paint::Missing,
}

type SlideKey = (
    String,
    sela::format::SlideFormat,
    Option<sela::background::Background>,
    sela::element::Elements,
);

/// Preview and thumbnail cache key: two slides with the same text but
/// different formats, backgrounds or elements render differently.
fn slide_key(slide: &sela::slides::Slide) -> SlideKey {
    (
        slide.text.clone(),
        slide.format.clone(),
        slide.background.clone(),
        slide.elements.clone(),
    )
}

fn image_from(bgra: &[u8], extent: Extent) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(extent.width, extent.height, bgra.to_vec())?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AllKey {
    Copy,
    Cut,
    Paste,
    Delete,
    Enter,
}

#[derive(Clone, Copy)]
enum Nav {
    Up,
    Down,
    Enter,
    Back,
}

/// One finished preview: the slide it rendered (text + format key), its
/// raster (`None` when the audience would reject the slide) and the fallback
/// warning from face resolution, if any.
struct Preview {
    key: SlideKey,
    /// Laid-out size in 1080-reference px, the start of "Do not auto size
    /// text" (EW8-OBS-028).
    fitted: Option<u16>,
    /// The same for the words of each element.
    sizes: Vec<Option<u16>>,
    image: Option<Arc<RenderImage>>,
    warning: Option<String>,
}

pub(crate) struct Library {
    focus: FocusHandle,
    /// Title, authors, copyright, license, administrator, song number.
    fields: [Entity<TextInput>; 6],
    field_edits: [u64; 6],
    /// Label and lyrics cell per section; always parallel to `draft.sections`.
    cells: Vec<[Entity<TextInput>; 2]>,
    buttons: [FocusHandle; 42],
    subscriptions: Vec<Subscription>,
    focus_lost: Option<Subscription>,
    task: Option<Task<()>>,
    worker: Option<Worker>,
    pending: Option<Pending>,
    catalog: Vec<(Version, String)>,
    row_focus: Vec<FocusHandle>,
    cursor: Option<Id>,
    version: Option<Version>,
    draft: Song,
    baseline: Song,
    history: History,
    section: usize,
    status: String,
    /// True while `status` is a draft rejection that the next edit replaces
    /// (`clear_rejection`); survives translation because it is not a string.
    status_is_rejection: bool,
    /// Names a load or save that takes long.
    wait: Wait,
    /// Written only by `set_confirm_close`, which keeps `EditorPromptOpen`.
    confirm_close: bool,
    /// The editor's own window, set by `open_song`; `None` in tests that
    /// build a `Library` without one.
    window: Option<WindowId>,
    /// Focus scope of the close prompt, and where focus returns on Cancel.
    prompt_scope: FocusHandle,
    prompt_return: Option<FocusHandle>,
    confirm_delete: bool,
    inspector: bool,
    show_catalog: bool,
    slides: bool,
    close_after_save: bool,
    committed_close: bool,
    section_focus: [FocusHandle; 128],
    words_scroll: ScrollHandle,
    /// Latest finished preview (`None` image = rejected).
    preview: Option<Preview>,
    /// At most one raster in flight; a newer slide starts when it lands.
    preview_task: Option<Task<()>>,
    /// Slides-tab thumbnails by slide key (text + format, `None` =
    /// rejected), pruned to the current slides.
    thumbnails: HashMap<SlideKey, Option<Arc<RenderImage>>>,
    /// The key of the last thumbnail of a slide or master, which stays in its
    /// place until a newer one is there.
    pictures: HashMap<SectionId, SlideKey>,
    /// One thumbnail renders at a time, in slide order.
    thumbnail_task: Option<Task<()>>,
    /// Slide background images from the library's profile folder.
    backdrops: Arc<Backdrops>,
    title: String,
    /// The toolbar's Format toggle docks the pane right of the preview.
    format: bool,
    pane: format_pane::Pane,
    canvas: canvas::Canvas,
    tiles: theme_list::Tiles,
    lookup: verse_pane::Lookup,
    /// Ctrl+A whole-song selection: every cell's text is selected, format
    /// changes apply to every slide and typing replaces the song text.
    all: bool,
    /// The cell holding the caret when `all` began; leaving it ends `all`.
    all_focus: Option<(usize, usize)>,
    /// Edit Slide Layouts: the Layouts tab shows sample text over the song
    /// master, and the Slide pane edits the master (EW8-OBS-043).
    layouts: bool,
    /// The master shown there in a presentation (`master_mode`); `None` is the
    /// Master.
    master: Option<SlideKind>,
    /// A saved revision to load once the catalog has loaded (Edit Song…).
    open_version: Option<Version>,
    /// The Arrangement tab. It is a Slides-mode pane (`slides` stays true, so
    /// no word cells exist) that edits arrangement `variant`; `entry` is the
    /// selected reference in it.
    arrangement: bool,
    variant: usize,
    entry: Option<usize>,
    entry_focus: Vec<FocusHandle>,
    /// Theme mode (M1-08): this window edits a theme, not a song.
    theme: Option<theme_mode::ThemeEdit>,
    /// This window edits a presentation (`presentation_mode`).
    presentation: bool,
    /// This window edits an item of the Schedule, not the library's song.
    item: Option<(EntryId, Stored)>,
}

impl Library {
    /// Whether an item of the Schedule is edited here: any, or `only` this one.
    fn edits_item(&self, only: Option<EntryId>) -> bool {
        let edited = self.item.as_ref().map(|(id, _)| *id);
        edited.is_some() && only.is_none_or(|only| edited == Some(only))
    }

    /// Whether one of these has a stored theme in it and is edited here.
    fn edits_themed(&self, songs: &[sela::storage::Id], items: &[EntryId]) -> bool {
        // What is still being read may have one.
        let reads = match &self.pending {
            Some(Pending::Load(version)) => Some(*version),
            _ => self.open_version,
        };
        (reads.is_some() || self.baseline.masters().theme().is_some())
            && match &self.item {
                Some((item, _)) => items.contains(item),
                None => reads
                    .or(self.version)
                    .is_some_and(|v| songs.contains(&v.id)),
            }
    }

    fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        // Provisional document shortcuts, scoped to this window; field actions bubble.
        for modifier in ["ctrl", "cmd"] {
            cx.bind_keys([
                KeyBinding::new(&format!("{modifier}-z"), Undo, Some("SongLibrary")),
                KeyBinding::new(&format!("{modifier}-shift-z"), Redo, Some("SongLibrary")),
            ]);
        }
        let fields = std::array::from_fn(|i| {
            let owner = cx.weak_entity();
            cx.new(|cx| {
                let mut input = TextInput::new(
                    "",
                    false,
                    [1024, 4096, 4096, 4096, 1024, 64][i],
                    20 + i as isize,
                    cx,
                )
                .expect("empty text is valid");
                if i == 0 {
                    input.set_placeholder(t!(Msg::TitlePlaceholder));
                }
                input.use_document_history(move |text, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.field_edit(i, text);
                        cx.notify();
                    });
                });
                input
            })
        });
        // The profile is the library's folder, as for the operator.
        let profile = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(PathBuf::from);
        let (worker, pending, status, status_is_rejection) = match Worker::open(path) {
            Ok(worker) => (Some(worker), Some(Pending::Open), String::new(), false),
            Err(e) => (
                None,
                None,
                error_message(e).into(),
                matches!(e, Error::Invalid),
            ),
        };
        let initial = blank();
        let mut this = Self {
            focus: cx.focus_handle(),
            fields,
            field_edits: [0; 6],
            cells: Vec::new(),
            buttons: std::array::from_fn(|i| {
                cx.focus_handle().tab_stop(true).tab_index(if i == YES {
                    10
                } else if i == theme_mode::MARGINS_DEFAULT {
                    theme_mode::MARGINS_DEFAULT_TAB
                } else if i == canvas::VERSES {
                    // Beside Text, which is painted first.
                    canvas::TEXT as isize + 1
                } else if i == master_mode::MASTERS {
                    // Beside Slides, which is painted first.
                    18
                } else if matches!(i, times_pane::ANIMATE | times_pane::PRESENTATION) {
                    // The same beside Format.
                    19
                } else {
                    i as isize + 1
                })
            }),
            subscriptions: Vec::new(),
            focus_lost: None,
            task: None,
            worker,
            pending,
            catalog: Vec::new(),
            row_focus: Vec::new(),
            cursor: None,
            version: None,
            draft: initial.clone(),
            baseline: initial,
            history: History::default(),
            section: 0,
            status,
            status_is_rejection,
            wait: Wait::default(),
            confirm_close: false,
            window: None,
            prompt_scope: cx.focus_handle(),
            prompt_return: None,
            confirm_delete: false,
            inspector: false,
            show_catalog: false,
            slides: false,
            close_after_save: false,
            committed_close: false,
            section_focus: std::array::from_fn(|i| {
                cx.focus_handle().tab_stop(true).tab_index(300 + i as isize)
            }),
            words_scroll: ScrollHandle::new(),
            preview: None,
            preview_task: None,
            thumbnails: HashMap::new(),
            pictures: HashMap::new(),
            thumbnail_task: None,
            backdrops: Arc::new(Backdrops::new(profile)),
            title: String::new(),
            format: false,
            pane: format_pane::Pane::new(cx),
            canvas: canvas::Canvas::new(cx),
            tiles: Default::default(),
            lookup: verse_pane::Lookup::new(cx),
            all: false,
            all_focus: None,
            layouts: false,
            master: None,
            open_version: None,
            arrangement: false,
            variant: 0,
            entry: None,
            entry_focus: Vec::new(),
            theme: None,
            presentation: false,
            item: None,
        };
        this.load_fields(cx);
        this.sync_input_lock(cx);
        for (index, field) in this.fields.iter().enumerate() {
            this.subscriptions
                .push(cx.observe(field, move |this, field, cx| {
                    let count = field.read(cx).edit_count();
                    if this.field_edits[index] != count {
                        this.field_edits[index] = count;
                        cx.notify();
                    }
                }));
        }
        let executor = cx.background_executor().clone();
        this.task = Some(cx.spawn(async move |this, cx| {
            loop {
                executor.timer(Duration::from_millis(40)).await;
                if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                    break;
                }
            }
        }));
        // One background scan feeds the shared catalog that this editor's
        // preview renders resolve against; the operator scans too, and
        // whichever window opens first wins.
        if sela::fonts::shared().catalog().is_none() {
            let scan = cx
                .background_executor()
                .spawn(async move { sela::fonts::Catalog::scan_system() });
            cx.spawn(async move |this, cx| {
                let catalog = scan.await;
                sela::fonts::shared().install_catalog(catalog);
                let _ = this.update(cx, |this, cx| this.fonts_scanned(cx));
            })
            .detach();
        }
        this
    }

    /// In a presentation both are words of a text box, which can have lines.
    fn cell(
        index: usize,
        locked: bool,
        presentation: bool,
        cx: &mut Context<Self>,
    ) -> [Entity<TextInput>; 2] {
        let label = match presentation {
            true => sela::element::MAX_WORDS,
            false => 256,
        };
        std::array::from_fn(|part| {
            let owner = cx.weak_entity();
            cx.new(|cx| {
                let mut input = TextInput::new(
                    "",
                    part == LYRICS || presentation,
                    [label, 256 * 1024][part],
                    400 + (2 * index + part) as isize,
                    cx,
                )
                .expect("empty text is valid");
                input.set_flow(part == LABEL);
                // EW8-OBS-022 placeholders.
                input.set_placeholder([t!(Msg::LabelPlaceholder), t!(Msg::SongPlaceholder)][part]);
                input.set_read_only(locked);
                let typing = owner.clone();
                input.use_document_history(move |text, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.cell_edit(index, part, text);
                        cx.notify();
                    });
                });
                // During a whole-song selection, typing over the selection
                // replaces the song text (owner-reported EW behavior). The
                // replacement reloads cells, so it runs after this one.
                let me = cx.entity_id();
                input.intercept_typing(move |text, composing, whole, window, cx| {
                    let Some(this) = typing.upgrade() else {
                        return false;
                    };
                    let (all, removed) = {
                        let this = this.read(cx);
                        let cells = this.cells.iter().flatten();
                        (this.all, !cells.map(Entity::entity_id).any(|id| id == me))
                    };
                    if !all && !removed {
                        return false;
                    }
                    let (owner, text) = (typing.clone(), text.to_owned());
                    window.defer(cx, move |w, cx| {
                        if removed {
                            // The platform keeps sending keys to a removed
                            // cell until the next paint; they belong to the
                            // cell that has focus now. A composition restarts
                            // there, so its updates are dropped.
                            let target = owner.upgrade().filter(|_| !composing).and_then(|this| {
                                let this = this.read(cx);
                                let (i, p) = this.focused_cell(w, cx)?;
                                Some(this.cells[i][p].clone())
                            });
                            if let Some(cell) = target {
                                cell.update(cx, |c, cx| {
                                    c.replace_text_in_range(None, &text, w, cx)
                                });
                            }
                            return;
                        }
                        let _ = owner.update(cx, |this, cx| {
                            if !whole {
                                this.exit_all(cx);
                            } else if composing {
                                // The IME keeps composing into the emptied
                                // first slide; its commit is the next step.
                                this.replace_all("", w, cx);
                            } else {
                                this.replace_all(&text, w, cx);
                            }
                        });
                    });
                    removed || whole
                });
                input
            })
        })
    }

    fn current(&self, cx: &App) -> Song {
        let mut song = self.draft.clone();
        song.title = self.fields[0].read(cx).text().into();
        song.authors = self.fields[1].read(cx).text().into();
        song.copyright = self.fields[2].read(cx).text().into();
        song.license = self.fields[3].read(cx).text().into();
        song.administrator = self.fields[4].read(cx).text().into();
        song.song_number = self.fields[5].read(cx).text().into();
        for (section, cell) in song.sections.iter_mut().zip(&self.cells) {
            for (part, cell) in cell.iter().enumerate() {
                set_cell_text(section, part, cell.read(cx).text());
            }
        }
        song
    }
    fn dirty(&self, cx: &App) -> bool {
        self.current(cx) != self.baseline
    }
    fn locked(&self) -> bool {
        self.pending.is_some() || self.committed_close
    }
    /// Every status write goes through `set_status` or `reject_status` so
    /// this check never matches on the (translated) message text.
    fn clear_rejection(&mut self) {
        if self.status_is_rejection {
            self.set_status(t!(Msg::DraftChanged));
        }
    }
    fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
        self.status_is_rejection = false;
    }
    /// A draft rejection (refused or invalid input); the next edit clears it.
    fn reject_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
        self.status_is_rejection = true;
    }
    /// A storage failure rejects the draft only when the draft was invalid.
    fn storage_error(&mut self, e: Error) {
        self.status_is_rejection = matches!(e, Error::Invalid);
        self.status = error_message(e).into();
    }
    // Called synchronously by the field. Never read the borrowed field here.
    fn field_edit(&mut self, index: usize, text: &str) {
        let mut song = self.draft.clone();
        *[
            &mut song.title,
            &mut song.authors,
            &mut song.copyright,
            &mut song.license,
            &mut song.administrator,
            &mut song.song_number,
        ][index] = text.into();
        self.clear_rejection();
        self.record(song);
    }
    // Called synchronously by the cell. Never read the borrowed cell here.
    fn cell_edit(&mut self, index: usize, part: usize, text: &str) {
        let mut song = self.draft.clone();
        let Some(section) = song.sections.get_mut(index) else {
            return;
        };
        set_cell_text(section, part, text);
        self.section = index;
        self.clear_rejection();
        self.record(song);
    }
    fn record(&mut self, song: Song) {
        if song != self.draft {
            self.history.record(Document {
                song: self.draft.clone(),
                section: self.section,
            });
            self.draft = song;
            self.confirm_delete = false;
        }
    }
    fn history(&mut self, redo: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        self.drag_end(cx);
        // Not on the slide this one goes to.
        self.lookup.no_enter();
        self.exit_all(cx);
        self.record(self.current(cx));
        if let Some(next) = self.history.step(
            Document {
                song: self.draft.clone(),
                section: self.section,
            },
            redo,
        ) {
            let focused = self.focused_cell(window, cx);
            let thumbnail = self.section_focus.iter().position(|f| f.is_focused(window));
            // Undo and Redo keep the keys: the next press is one of them too.
            let on_button = self.buttons[5..=6].iter().any(|b| b.is_focused(window));
            let element = self.element().cloned();
            let before = std::mem::replace(&mut self.draft, next.song);
            self.section = next.section;
            // Nothing changes on a slide that is not shown.
            let to_slide = self.on_masters()
                && !self.follow_master(&before)
                && before.sections != self.draft.sections;
            self.layouts &= !to_slide;
            self.choose_again(element);
            self.confirm_delete = false;
            self.load_fields(cx);
            self.pane.reload();
            self.pane.times.forget();
            // The caret follows the restored slide instead of staying in a
            // cell that now holds a different slide.
            if self.on_masters() {
                if thumbnail.is_some() {
                    self.focus_master(window, cx);
                }
            } else if (to_slide && !on_button)
                || focused.is_some_and(|(i, _)| i != self.section)
                || thumbnail.is_some_and(|i| i != self.section)
            {
                let index = self.section;
                self.focus_cell(index, LYRICS, usize::MAX, window, cx);
            }
            self.set_status(if redo {
                t!(Msg::DocumentRedone)
            } else {
                t!(Msg::DocumentUndone)
            });
            cx.notify();
        }
    }
    fn set_confirm_close(&mut self, open: bool, cx: &mut App) {
        if self.confirm_close != open {
            self.confirm_close = open;
            if let Some(window) = self.window {
                set_editor_prompt(window, open, cx);
            }
        }
    }
    fn may_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.pending.is_some() {
            self.set_status(t!(Msg::WaitPendingClose));
            cx.notify();
            return false;
        }
        // What is typed as a delay is not in the draft yet.
        if !self.commit_delay(cx) {
            return false;
        }
        if self.dirty(cx) {
            self.set_confirm_close(true, cx);
            self.set_status(t!(Msg::UnsavedChanges));
            cx.notify();
            return false;
        }
        true
    }
    /// may_close plus the prompt's focus: the non-destructive Cancel, so Enter
    /// never discards by accident.
    fn may_close_in(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let allowed = self.may_close(cx);
        if !allowed && self.confirm_close {
            if self.prompt_return.is_none() {
                self.prompt_return = window.focused(cx);
            }
            self.buttons[11].focus(window, cx);
        }
        allowed
    }
    fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.may_close_in(window, cx) {
            window.remove_window();
        }
    }
    fn cancel_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.confirm_close {
            return;
        }
        self.set_confirm_close(false, cx);
        self.confirm_delete = false;
        self.set_status(t!(Msg::ContinueEditing));
        match self.prompt_return.take() {
            Some(handle) => handle.focus(window, cx),
            None => self.focus.focus(window, cx),
        }
    }
    /// Tab/Shift+Tab inside the close prompt wraps among its buttons.
    fn trap_prompt_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The editor's own tab stops outnumber any hop budget, so step over
        // the prompt's three buttons directly.
        const ORDER: [usize; 3] = [YES, 10, 11];
        let at = ORDER
            .iter()
            .position(|i| self.buttons[*i].is_focused(window));
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => ORDER.len() - 1,
            (Some(i), true) => (i + 1) % ORDER.len(),
            (Some(i), false) => (i + ORDER.len() - 1) % ORDER.len(),
        };
        self.buttons[ORDER[next]].focus(window, cx);
    }
    fn may_replace(&mut self, cx: &mut Context<Self>) -> bool {
        if self.locked() {
            return false;
        }
        if self.dirty(cx) {
            self.set_status(t!(Msg::SaveOrDiscardSongs));
            cx.notify();
            return false;
        }
        true
    }
    /// Brings every input in line with `draft`. Cells stay index-parallel to
    /// sections; an unchanged input keeps its caret.
    fn load_fields(&mut self, cx: &mut Context<Self>) {
        fn load(input: &Entity<TextInput>, value: &str, cx: &mut App) {
            if input.read(cx).text() != value || input.read(cx).error().is_some() {
                let caret = input.read(cx).selection().end;
                input.update(cx, |input, cx| {
                    input.set_text(value, cx).expect("validated editable song");
                    input.set_cursor(caret, cx);
                });
            }
        }
        for (field, value) in self.fields.iter().zip([
            &self.draft.title,
            &self.draft.authors,
            &self.draft.copyright,
            &self.draft.license,
            &self.draft.administrator,
            &self.draft.song_number,
        ]) {
            load(field, value, cx);
        }
        let locked = self.locked();
        self.cells.truncate(self.draft.sections.len());
        while self.cells.len() < self.draft.sections.len() {
            let cell = Self::cell(self.cells.len(), locked, self.presentation, cx);
            self.cells.push(cell);
        }
        for (cell, section) in self.cells.iter().zip(&self.draft.sections) {
            for (part, cell) in cell.iter().enumerate() {
                load(cell, cell_text(section, part), cx);
            }
        }
        if self.presentation {
            self.name_cells(cx);
        }
        self.section = self
            .section
            .min(self.draft.sections.len().saturating_sub(1));
    }
    fn begin(&mut self, song: Song, version: Option<Version>, cx: &mut Context<Self>) {
        self.exit_all(cx);
        self.layouts = false;
        self.master = None;
        self.pane.drag = None;
        self.pane.reload();
        self.pane.times.forget();
        self.set_chosen(None);
        // Not on a slide of another song.
        self.lookup.no_enter();
        self.canvas.nudged = None;
        // An item of the Schedule tells by its slides what it is.
        let kinds =
            song.masters.is_some() || song.sections.iter().any(|s| s.elements.kind.is_some());
        if kinds && !self.presentation {
            self.presentation = true;
            self.cells.clear();
        }
        self.draft = song.clone();
        self.baseline = song;
        self.history = History::default();
        self.version = version;
        self.section = 0;
        self.variant = 0;
        self.entry = None;
        self.confirm_delete = false;
        self.set_confirm_close(false, cx);
        self.load_fields(cx);
        cx.notify();
    }
    fn sync_input_lock(&self, cx: &mut Context<Self>) {
        let locked = self.locked();
        for field in self.fields.iter().chain(self.cells.iter().flatten()) {
            field.update(cx, |f, _| f.set_read_only(locked));
        }
        // Unlocking leaves disabled pane fields to the next `sync_pane`.
        if locked {
            for field in self.pane.inputs() {
                field.update(cx, |f, _| f.set_read_only(true));
            }
        }
    }
    fn submit(&mut self, command: Command, pending: Pending, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        let result = self
            .worker
            .as_mut()
            .ok_or(Error::Closed)
            .and_then(|w| w.submit(command));
        match result {
            Ok(_) => {
                // What was refused during a save is still to be read after it.
                if !(self.status_is_rejection && matches!(pending, Pending::Catalog)) {
                    self.set_status("");
                }
                self.pending = Some(pending);
            }
            Err(e) => self.storage_error(e),
        }
        self.sync_input_lock(cx);
        cx.notify();
    }
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.submit(Command::Catalog(self.cursor), Pending::Catalog, cx);
    }
    fn select(&mut self, version: Version, cx: &mut Context<Self>) {
        if self.may_replace(cx) {
            self.submit(Command::Song(version), Pending::Load(version), cx);
        }
    }
    fn poll(&mut self, cx: &mut Context<Self>) {
        self.poll_lookup(cx);
        if self.wait.follow(self.pending.is_some(), Instant::now()) {
            cx.notify();
        }
        let Some(reply) = self.worker.as_mut().and_then(Worker::poll) else {
            return;
        };
        let pending = self.pending.take();
        match (pending, reply) {
            (Some(Pending::Open), Ok(Reply::Opened)) => self.refresh(cx),
            (Some(Pending::Catalog), Ok(Reply::Catalog(items))) => {
                self.row_focus = (0..items.len())
                    .map(|i| cx.focus_handle().tab_stop(true).tab_index(100 + i as isize))
                    .collect();
                self.catalog = items;
                if !self.status_is_rejection {
                    self.set_status(t!(Msg::LibraryReady));
                }
                if let Some(version) = self.open_version.take() {
                    self.select(version, cx);
                }
            }
            (Some(Pending::Load(v)), Ok(Reply::Song(song))) => {
                // Storage can retain documents outside this provisional field policy.
                // Never partially load or silently alter such a document.
                if editable(&song) {
                    self.begin(song, Some(v), cx);
                    self.set_status(t!(Msg::LoadedRevision));
                } else {
                    self.set_status(t!(Msg::SongExceedsLimits));
                }
            }
            (Some(Pending::Save(song)), Ok(Reply::Saved(v))) => {
                // Save/duplicate advance only the durable baseline and identity.
                self.baseline = song;
                self.version = Some(v);
                self.confirm_delete = false;
                self.set_confirm_close(false, cx);
                self.cursor = None;
                library_changed(cx);
                if self.close_after_save {
                    self.committed_close = !self.dirty(cx);
                    self.close_after_save = false;
                    if !self.committed_close {
                        self.set_status(t!(Msg::SavedEditsRemain));
                    }
                } else {
                    self.refresh(cx);
                }
            }
            (Some(Pending::Save(song)), Ok(Reply::Imported(stored))) => {
                let to = stored.first().map(|(version, _)| *version);
                let kept = self.version.zip(to).zip(self.item.as_ref());
                if kept.is_some_and(|((from, to), (_, stored))| stored(from, Some(to), &song, cx)) {
                    self.baseline = song;
                    self.version = to;
                    self.set_confirm_close(false, cx);
                    self.committed_close = self.close_after_save && !self.dirty(cx);
                } else {
                    self.reject_status(t!(Msg::ItemGone));
                }
                self.close_after_save = false;
            }
            (Some(Pending::SaveTheme(song)), Ok(Reply::Themes(_))) => {
                if let Some(edit) = &mut self.theme {
                    edit.stored = true;
                }
                self.baseline = song;
                self.set_confirm_close(false, cx);
                self.set_status(t!(Msg::ThemeSavedStatus));
                library_changed(cx);
                if self.close_after_save {
                    self.committed_close = !self.dirty(cx);
                    self.close_after_save = false;
                    if !self.committed_close {
                        self.set_status(t!(Msg::SavedEditsRemain));
                    }
                }
            }
            (Some(Pending::Delete), Ok(Reply::Deleted)) => {
                library_changed(cx);
                self.begin(blank(), None, cx);
                self.cursor = None;
                self.refresh(cx);
            }
            (Some(Pending::SaveTheme(_)), Err(Error::Missing)) => {
                // Deleted in the operator while this editor was open: not
                // re-inserted (`Repository::update_theme`). The edits stay
                // and the next OK saves them as a new theme under a fresh
                // id, so songs that named the deleted theme are not
                // silently restyled by it.
                self.close_after_save = false;
                if let Some(edit) = &mut self.theme {
                    edit.id = sela::theme::ThemeId::allocate();
                    edit.stored = false;
                }
                self.reject_status(t!(Msg::ThemeDeletedElsewhere));
            }
            (_, Err(e)) => {
                self.close_after_save = false;
                self.storage_error(e);
            }
            _ => self.set_status(t!(Msg::UnexpectedReply)),
        }
        self.sync_input_lock(cx);
        cx.notify();
    }
    fn action(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        self.record(self.current(cx));
        if !self.commit_delay(cx) && matches!(index, 1 | 2 | 15) {
            // Saved it would be the time from before, without a word.
            return;
        }
        if self.theme_button_action(index, window, cx) {
            cx.notify();
            return;
        }
        match index {
            12 => {
                self.inspector = !self.inspector;
                self.show_catalog = false;
            }
            13 => self.show_catalog = !self.show_catalog,
            theme_mode::SHOW_THEMED => self.toggle_themed(cx),
            master_mode::MASTERS => {
                self.arrangement = false;
                self.show_master(None, window, cx);
            }
            presentation_mode::KINDS => self.open_menu(format_pane::Menu::Kinds, window, cx),
            canvas::TEXT => self.add_text(window, cx),
            canvas::SHAPE => self.open_menu(format_pane::Menu::Shapes, window, cx),
            canvas::MEDIA => self.open_menu(format_pane::Menu::Insert, window, cx),
            canvas::VERSES if verse_pane::scripture_options(cx).is_some() => {
                self.open_menu(format_pane::Menu::Verses, window, cx)
            }
            18 | times_pane::ANIMATE | times_pane::PRESENTATION => {
                self.toggle_page(times_pane::Page::of(index));
            }
            // EW8-OBS-036: back to Words ends the whole-song selection.
            14 => {
                self.exit_all(cx);
                self.layouts = false;
                self.slides = false;
                self.arrangement = false;
            }
            17 => {
                self.layouts = false;
                self.slides = true;
                self.arrangement = false;
            }
            20 => {
                self.exit_all(cx);
                self.layouts = false;
                self.slides = true;
                self.arrangement = true;
            }
            21..=28 => self.arrangement_action(index, cx),
            19 => {
                self.arrangement = false;
                self.edit_layouts(false, window, cx);
            }
            15 => {
                self.action(1, window, cx);
                self.close_after_save = matches!(self.pending, Some(Pending::Save(_)));
            }
            16 => self.request_close(window, cx),
            0 if self.may_replace(cx) => {
                self.begin(blank(), None, cx);
                self.set_status(t!(Msg::NewSongNotSaved));
                self.focus_cell(0, LABEL, 0, window, cx);
            }
            1 | 2 => {
                let song = self.current(cx);
                if self.item.is_some() && self.version.is_none() {
                    // Saved without its revision it would be a library song.
                    self.reject_status(t!(Msg::ItemNotLoaded));
                } else if let Some((_, stored)) = &self.item
                    && self.version.is_some_and(|v| !stored(v, None, &song, cx))
                {
                    // Stored for nobody it would only stay in the library.
                    self.reject_status(t!(Msg::ItemGone));
                } else if self
                    .fields
                    .iter()
                    .chain(self.cells.iter().flatten())
                    .any(|field| field.read(cx).error().is_some())
                {
                    self.reject_status(t!(Msg::InputRejected));
                } else if !sela::storage::song_number_ok(&song.song_number) {
                    self.reject_status(t!(Msg::SongNumberInvalid));
                } else if song.administrator.len() > sela::storage::MAX_ADMINISTRATOR {
                    self.reject_status(t!(Msg::AdministratorTooLong));
                } else if song.sections.iter().any(|s| !s.elements.is_valid()) {
                    self.reject_status(t!(Msg::ElementRefused));
                } else if song.validate().is_err() {
                    self.reject_status(t!(Msg::TitleRequired));
                } else {
                    let previous = if index == 2 { None } else { self.version };
                    let command = match (&self.item, self.version) {
                        // The revision it has stays its own when nothing
                        // changed (`Repository::import_hidden`).
                        (Some(_), Some(version)) => Command::ImportItem(version, song.clone()),
                        _ if self.presentation && previous.is_none() => {
                            Command::SavePresentation(song.clone())
                        }
                        _ => Command::SaveSong(previous, song.clone()),
                    };
                    self.submit(command, Pending::Save(song), cx);
                }
            }
            3 if self.version.is_some() && !self.dirty(cx) => {
                if self.confirm_delete {
                    self.submit(
                        Command::DeleteSong(self.version.unwrap()),
                        Pending::Delete,
                        cx,
                    );
                } else {
                    self.confirm_delete = true;
                    self.set_status(t!(Msg::ConfirmDeleteHint));
                }
            }
            4 => {
                self.begin(self.baseline.clone(), self.version, cx);
                self.set_status(t!(Msg::EditsDiscarded));
            }
            5 | 6 => self.history(index == 6, window, cx),
            // A presentation has these masters and no others.
            7 | 8 if self.on_masters() => {}
            7 | 8 => self.restructure(index == 7, window, cx),
            9 if self.may_replace(cx) => {
                self.cursor = if self.catalog.len() == 128 {
                    self.catalog.last().map(|(v, _)| v.id)
                } else {
                    None
                };
                self.refresh(cx);
            }
            10 if self.confirm_close => {
                self.set_confirm_close(false, cx);
                window.remove_window();
            }
            YES if self.confirm_close => {
                self.set_confirm_close(false, cx);
                self.action(15, window, cx);
                self.prompt_return = None;
            }
            11 => self.cancel_prompt(window, cx),
            _ => self.set_status(t!(Msg::SaveBeforeDelete)),
        }
        cx.notify();
    }

    /// The arrangement the tab edits, clamped to what the draft has.
    fn active_variant(&self) -> usize {
        self.variant
            .min(self.draft.variants.len().saturating_sub(1))
    }

    /// One arrangement change (button 21..=28): applied whole to a copy,
    /// refused when the copy would not validate, one undo step.
    fn arrangement_action(&mut self, index: usize, cx: &mut Context<Self>) {
        self.exit_all(cx);
        let song = self.current(cx);
        let mut candidate = song.clone();
        let variant = self.active_variant();
        let mut next_variant = variant;
        let mut next_entry = self.entry;
        let entries = song
            .variants
            .get(variant)
            .map_or(song.sections.len(), |v| v.occurrences.len());
        let needs_entry = matches!(index, 26..=28);
        if needs_entry && self.entry.is_none_or(|e| e >= entries) {
            self.set_status(t!(Msg::ArrangementNothingSelected));
            return;
        }
        let changed = match index {
            21 => {
                arrangement_edit::ensure_variant(&mut candidate);
                arrangement_edit::new_variant(&mut candidate, Some(variant)).is_some_and(|i| {
                    next_variant = i;
                    next_entry = None;
                    true
                })
            }
            22 => {
                next_entry = None;
                arrangement_edit::delete_variant(&mut candidate, variant)
            }
            23 => arrangement_edit::make_active(&mut candidate, variant).is_some_and(|i| {
                next_variant = i;
                true
            }),
            24 => {
                next_variant = (variant + 1) % song.variants.len().max(1);
                next_entry = None;
                next_variant != variant
            }
            25 => {
                arrangement_edit::ensure_variant(&mut candidate);
                let at = self.entry.map_or(usize::MAX, |e| e + 1);
                let appended = at.min(candidate.variants[variant].occurrences.len());
                next_entry = Some(appended);
                arrangement_edit::insert(&mut candidate, variant, at, self.section)
            }
            26 | 27 => {
                arrangement_edit::ensure_variant(&mut candidate);
                let from = self.entry.unwrap_or(0);
                let to = if index == 26 {
                    from.saturating_sub(1)
                } else {
                    from + 1
                };
                next_entry = Some(to);
                arrangement_edit::move_to(&mut candidate, variant, from, to)
            }
            _ => {
                arrangement_edit::ensure_variant(&mut candidate);
                let at = self.entry.unwrap_or(0);
                next_entry = at.checked_sub(1).or(Some(0));
                arrangement_edit::remove(&mut candidate, variant, at)
            }
        };
        if index == 24 {
            if changed {
                self.variant = next_variant;
                self.entry = None;
            }
            return;
        }
        if !changed || !valid_draft(&candidate) {
            self.set_status(t!(Msg::ArrangementRefused));
            return;
        }
        self.history.record(Document {
            song,
            section: self.section,
        });
        self.confirm_delete = false;
        self.draft = candidate;
        self.variant = next_variant;
        self.entry = next_entry;
        self.set_status(t!(Msg::ArrangementChanged));
    }

    /// `+` appends an empty unlabeled slide and puts the caret in its label
    /// (EW8-OBS-023); `−` removes the current slide (Sela control, no EW
    /// counterpart observed). Atomic and one undo step.
    fn restructure(&mut self, add: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.exit_all(cx);
        let song = self.current(cx);
        let mut candidate = song.clone();
        let mut section = self.section;
        if add {
            if candidate.sections.len() >= 128 {
                self.set_status(t!(Msg::TooManySlides));
                cx.notify();
                return;
            }
            let mut format = sela::format::SlideFormat::default();
            let (at, elements) = match self.presentation {
                // UNOBSERVED best guess: after the slide shown (PP-ED-10).
                true => {
                    let kind = SlideKind::TitleContent;
                    format.timing = candidate.masters().timing(Some(kind));
                    let at = (section + 1).min(candidate.sections.len());
                    (at, candidate.masters().slide(kind))
                }
                false => (candidate.sections.len(), Elements::default()),
            };
            let new = Section {
                elements,
                id: SectionId::allocate(),
                label: String::new(),
                lyrics: String::new(),
                format,
                background: None,
            };
            candidate.sections.insert(at, new);
            section = at;
        } else {
            if candidate.sections.is_empty() {
                return;
            }
            candidate.sections.remove(section);
            section = section.min(candidate.sections.len().saturating_sub(1));
        }
        if let Some(why) = refused(&candidate, Msg::SlideInUse) {
            self.set_status(why);
            cx.notify();
            return;
        }
        self.history.record(Document {
            song,
            section: self.section,
        });
        self.confirm_delete = false;
        self.draft = candidate;
        self.section = section;
        self.load_fields(cx);
        if add {
            self.focus_cell(section, LABEL, 0, window, cx);
        }
    }

    /// Ctrl+Enter in the lyrics: the text from the caret on becomes a new
    /// unlabeled slide right after this one, the newline just before the
    /// caret is dropped and the caret moves to the new slide's start
    /// (EW8-OBS-023). Arrangements get the new section after every
    /// occurrence of the split one, so no lyrics leave the output. One undo
    /// step restores the original.
    fn split_section(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        if self.on_masters() {
            return;
        }
        if self.presentation {
            // Its title and its words are not one text to cut.
            return self.restructure(true, window, cx);
        }
        self.exit_all(cx);
        let Some(index) = self
            .focused_cell(window, cx)
            .filter(|(_, part)| *part == LYRICS && !self.slides)
            .map(|(i, _)| i)
        else {
            self.set_status(t!(Msg::CursorInLyrics));
            cx.notify();
            return;
        };
        let at = self.cells[index][LYRICS].read(cx).selection().start;
        let song = self.current(cx);
        self.record(song.clone());
        let section = &song.sections[index];
        let (head, tail) = section.lyrics.split_at(at);
        let head = head
            .strip_suffix('\n')
            .map_or(head, |h| h.strip_suffix('\r').unwrap_or(h));
        let new = Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: String::new(),
            lyrics: tail.into(),
            format: Default::default(),
            background: None,
        };
        let mut candidate = song.clone();
        candidate.sections[index].lyrics = head.into();
        candidate.sections.insert(index + 1, new.clone());
        for variant in &mut candidate.variants {
            let mut occurrences = Vec::with_capacity(variant.occurrences.len() + 1);
            for occurrence in &variant.occurrences {
                occurrences.push(*occurrence);
                if occurrence.section == section.id {
                    occurrences.push(Occurrence {
                        id: OccurrenceId(SectionId::allocate().0),
                        section: new.id,
                    });
                }
            }
            variant.occurrences = occurrences;
        }
        if !valid_draft(&candidate) {
            self.set_status(t!(Msg::SplitExceedsLimits));
            cx.notify();
            return;
        }
        self.history.record(Document {
            song,
            section: index,
        });
        self.confirm_delete = false;
        self.draft = candidate;
        self.section = index + 1;
        self.load_fields(cx);
        self.focus_cell(index + 1, LYRICS, 0, window, cx);
        self.set_status(t!(Msg::SlideSplit));
        cx.notify();
    }

    /// Backspace at the start of an unlabeled slide joins it to the previous
    /// slide, the inverse of Ctrl+Enter. Provisional: EW's merge is unobserved.
    /// Its occurrences leave every arrangement; one undo step restores them.
    fn merge(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.exit_all(cx);
        let song = self.current(cx);
        self.record(song.clone());
        let mut candidate = song.clone();
        let removed = candidate.sections.remove(index);
        let previous = &mut candidate.sections[index - 1];
        let caret = previous.lyrics.len();
        if !removed.lyrics.is_empty() {
            if !previous.lyrics.is_empty() {
                previous.lyrics.push('\n');
            }
            previous.lyrics.push_str(&removed.lyrics);
        }
        // The look is that of the slide that stays, also what a theme put on it.
        previous.elements.join(removed.elements.undressed());
        for variant in &mut candidate.variants {
            variant.occurrences.retain(|o| o.section != removed.id);
        }
        let videos = candidate.sections[index - 1].elements.videos();
        if videos > 1 || !valid_draft(&candidate) || !editable(&candidate) {
            self.set_status(match videos {
                0 | 1 => t!(Msg::JoinExceedsLimits),
                _ => t!(Msg::ElementOneVideo),
            });
            cx.notify();
            return;
        }
        self.history.record(Document {
            song,
            section: index,
        });
        self.confirm_delete = false;
        self.draft = candidate;
        self.section = index - 1;
        self.load_fields(cx);
        self.focus_cell(index - 1, LYRICS, caret, window, cx);
        self.set_status(t!(Msg::SlidesJoined));
        cx.notify();
    }

    /// Ctrl+A in Words or Slides: every label and lyrics cell selected, the
    /// caret at the end of the last slide (EW8-OBS-034); format changes then
    /// apply to every slide (EW8-OBS-035).
    fn select_all_slides(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.presentation {
            // Each box has a look of its own: only the words of this one.
            if let Some((index, part)) = self.focused_cell(window, cx) {
                self.cells[index][part].update(cx, |cell, cx| cell.select_all(cx));
            }
            return;
        }
        if self.locked() || self.layouts || self.cells.is_empty() {
            return;
        }
        // EW shows the Slide pane while every slide is selected
        // (EW8-OBS-035); Sela keeps the Text tab reachable so text formats
        // still apply to every slide (owner-reported).
        self.pane.tab = format_pane::Tab::Slide;
        self.pane.menu = None;
        let last = self.cells.len() - 1;
        if !self.slides {
            self.focus_cell(last, LYRICS, usize::MAX, window, cx);
        }
        for cell in self.cells.iter().flatten() {
            cell.update(cx, |c, cx| c.select_all(cx));
        }
        self.all = true;
        self.all_focus = (!self.slides).then_some((last, LYRICS));
        self.set_status(t!(Msg::AllSlidesSelected));
        cx.notify();
    }

    /// Ends the whole-song selection; cells still wholly selected collapse
    /// to their end, a cell the operator already moved in keeps its caret.
    fn exit_all(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.all) {
            return;
        }
        self.all_focus = None;
        for cell in self.cells.iter().flatten() {
            let (selection, len) = {
                let c = cell.read(cx);
                (c.selection(), c.text().len())
            };
            if len > 0 && selection == (0..len) {
                cell.update(cx, |c, cx| c.set_cursor(len, cx));
            }
        }
        cx.notify();
    }

    /// The song as plain text: each slide's label line (if any) above its
    /// lyrics, slides separated by a blank line.
    fn song_text(&self, cx: &App) -> String {
        self.current(cx)
            .sections
            .iter()
            .map(|s| match s.label.as_str() {
                "" => s.lyrics.clone(),
                label => format!("{label}\n{}", s.lyrics),
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// Typing, pasting or deleting over the whole-song selection: the song
    /// becomes one unlabeled slide holding `text`, keeping slide 1's
    /// identity, look and elements; arrangements keep only that slide. One undo
    /// step restores the original. EW's exact result is unobserved.
    fn replace_all(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() || !self.all {
            return;
        }
        self.exit_all(cx);
        let song = self.current(cx);
        let kept = song.sections.first().cloned();
        let mut kept = kept.unwrap_or_else(|| blank().sections.remove(0));
        let id = kept.id;
        kept.label.clear();
        kept.lyrics = text.into();
        let mut candidate = song.clone();
        candidate.sections = vec![kept];
        for variant in &mut candidate.variants {
            variant.occurrences.retain(|o| o.section == id);
        }
        if !valid_draft(&candidate) || !editable(&candidate) {
            self.set_status(t!(Msg::TextTooBig));
            cx.notify();
            return;
        }
        self.history.record(Document {
            song,
            section: self.section,
        });
        self.confirm_delete = false;
        self.draft = candidate;
        self.section = 0;
        self.load_fields(cx);
        self.pane.reload();
        self.focus_cell(0, LYRICS, usize::MAX, window, cx);
        self.set_status(t!(Msg::SongTextReplaced));
        cx.notify();
    }

    /// Key edits a cell would apply to its own selection apply to the whole
    /// song instead while it is selected; otherwise they reach the cell.
    fn all_key(&mut self, edit: AllKey, window: &mut Window, cx: &mut Context<Self>) {
        if !self.all || self.locked() {
            return;
        }
        cx.stop_propagation();
        let text = match edit {
            AllKey::Copy | AllKey::Cut => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.song_text(cx)));
                if edit == AllKey::Copy {
                    return;
                }
                String::new()
            }
            AllKey::Delete => String::new(),
            AllKey::Enter => "\n".into(),
            AllKey::Paste => match cx.read_from_clipboard().and_then(|c| c.text()) {
                Some(text) => text,
                None => return,
            },
        };
        self.replace_all(&text, window, cx);
    }

    /// Cell-to-cell movement for keys the cell did not consume. Down/Up cross
    /// label and lyrics (EW8-OBS-023); Enter in a label goes to its lyrics
    /// (provisional, EW8-OBS-026).
    fn navigate(
        &mut self,
        index: usize,
        part: usize,
        nav: Nav,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.locked() || index >= self.cells.len() {
            return;
        }
        if self.presentation {
            return self.step_cell((index, part), nav, w, cx);
        }
        let unlabeled = self.cells[index][LABEL].read(cx).text().is_empty();
        match (part, nav) {
            (LABEL, Nav::Down | Nav::Enter) => self.focus_cell(index, LYRICS, 0, w, cx),
            (LABEL, Nav::Up) if index > 0 => self.focus_cell(index - 1, LYRICS, usize::MAX, w, cx),
            (LYRICS, Nav::Up) => self.focus_cell(index, LABEL, usize::MAX, w, cx),
            (LYRICS, Nav::Down) if index + 1 < self.cells.len() => {
                self.focus_cell(index + 1, LABEL, 0, w, cx)
            }
            (_, Nav::Back) if index > 0 && unlabeled => self.merge(index, w, cx),
            (LYRICS, Nav::Back) => self.focus_cell(index, LABEL, usize::MAX, w, cx),
            _ => {}
        }
    }

    fn focused_cell(&self, window: &Window, cx: &App) -> Option<(usize, usize)> {
        self.cells.iter().enumerate().find_map(|(i, cell)| {
            cell.iter()
                .position(|c| c.read(cx).focus_handle(cx).is_focused(window))
                .map(|part| (i, part))
        })
    }

    /// Caret at `byte` (clamped) in one cell; that slide becomes current. In
    /// the Slides tab the cells are not rendered, so its thumbnail takes focus
    /// instead and shortcuts keep reaching the editor.
    fn focus_cell(
        &mut self,
        index: usize,
        part: usize,
        byte: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = [part, LABEL, LYRICS].into_iter();
        let shown = shown
            .filter(|_| self.presentation)
            .find(|part| self.cell_shown(index, *part));
        let part = shown.unwrap_or(part);
        let Some(cell) = self.cells.get(index).map(|c| c[part].clone()) else {
            return;
        };
        cell.update(cx, |c, cx| c.set_cursor(byte, cx));
        // A slide without a box in Words has only its number.
        if self.slides || (self.presentation && shown.is_none()) {
            self.section_focus[index].focus(window, cx);
            self.section = index;
            cx.notify();
            return;
        }
        cell.read(cx).focus_handle(cx).focus(window, cx);
        self.section = index;
        let group = (1..=index)
            .filter(|i| self.presentation || !self.cells[*i][LABEL].read(cx).text().is_empty())
            .count();
        self.words_scroll.scroll_to_item(group);
        cx.notify();
    }

    /// The cell that had the keys is gone, with another document or with a box
    /// that was removed.
    fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.presentation {
            return;
        }
        if self.on_masters() {
            self.focus_master(window, cx);
        } else if self.cells.is_empty() {
            self.focus.focus(window, cx);
        } else {
            self.focus_cell(self.section, LABEL, 0, window, cx);
        }
    }

    fn select_section(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() || index >= self.draft.sections.len() {
            return;
        }
        // An undo of it goes to the slide it is for.
        self.commit_delay(cx);
        self.exit_all(cx);
        if self.slides {
            self.section = index;
            cx.notify();
        } else {
            self.focus_cell(index, LYRICS, usize::MAX, window, cx);
        }
    }

    /// The current slide as the audience would show it: the caret cell's text
    /// with the section's stored format and resolved background. Overflow is
    /// shown as the audience gets it: page one here, with the footer counting
    /// the pages.
    pub(crate) fn preview_slide(&self, cx: &App) -> Option<sela::slides::Slide> {
        if self.on_masters() {
            return Some(self.master_slide(self.master));
        }
        if self.layouts {
            return Some(sela::slides::section_slide(
                &Section {
                    elements: Default::default(),
                    id: SectionId(Id([0; 16])),
                    label: String::new(),
                    lyrics: layout_sample().into(),
                    format: Default::default(),
                    background: None,
                },
                self.draft.master.as_ref(),
            ));
        }
        self.audience_pages(cx).into_iter().next()
    }

    /// The caret cell's section as audience slides, one per page.
    pub(crate) fn audience_pages(&self, cx: &App) -> Vec<sela::slides::Slide> {
        let Some(cell) = self.cells.get(self.section) else {
            return Vec::new();
        };
        let stored = self.draft.sections.get(self.section);
        let mut section = Section {
            elements: stored.map_or_else(Default::default, |s| s.elements.clone()),
            id: SectionId(Id([0; 16])),
            label: String::new(),
            lyrics: stored.map_or_else(String::new, |s| s.lyrics.clone()),
            format: stored.map_or_else(Default::default, |s| s.format.clone()),
            background: stored.and_then(|s| s.background.clone()),
        };
        set_cell_text(&mut section, LYRICS, cell[LYRICS].read(cx).text());
        let section = self.draft.laid_section(&section);
        sela::slides::section_pages(&section, self.draft.master.as_ref())
    }

    /// Latest-wins preview preparation off the UI thread.
    fn ensure_preview(&mut self, cx: &mut Context<Self>) {
        let Some(slide) = self.preview_slide(cx) else {
            return;
        };
        let key = slide_key(&slide);
        if self.preview_task.is_some() || self.preview.as_ref().is_some_and(|p| p.key == key) {
            return;
        }
        let backdrops = self.backdrops.clone();
        let raster = cx
            .background_executor()
            .spawn(async move { render_preview(&slide, &backdrops) });
        self.preview_task = Some(cx.spawn(async move |this, cx| {
            let preview = raster.await;
            let _ = this.update(cx, |this, cx| {
                this.preview_task = None;
                if let Some(Preview {
                    image: Some(old), ..
                }) = this.preview.replace(preview)
                {
                    cx.drop_image(old, None);
                }
                cx.notify();
            });
        }));
    }

    /// The shared catalog landed: previews rendered with the bundled fallback
    /// are stale, so drop them and render again with resolved faces.
    fn fonts_scanned(&mut self, cx: &mut Context<Self>) {
        if let Some(Preview {
            image: Some(old), ..
        }) = self.preview.take()
        {
            cx.drop_image(old, None);
        }
        self.preview = None;
        self.thumbnails.retain(|_, image| {
            if let Some(old) = image.take() {
                cx.drop_image(old, None);
            }
            false
        });
        self.forget_tiles(cx);
        if !self.locked() {
            self.ensure_preview(cx);
            self.ensure_thumbnails(cx);
        }
        cx.notify();
    }
    /// Fills the Slides-tab thumbnail cache off the UI thread, one slide at a
    /// time, and drops thumbnails whose key no longer appears in the draft.
    fn ensure_thumbnails(&mut self, cx: &mut Context<Self>) {
        let seen = (self.slides || self.on_masters()) && !self.locked();
        if self.thumbnails.is_empty() && !seen {
            return;
        }
        let slides = self.pictured();
        let keys: Vec<_> = slides.iter().map(|(_, slide)| slide_key(slide)).collect();
        for ((id, _), key) in slides.iter().zip(&keys) {
            if self.thumbnails.contains_key(key) && self.pictures.get(id) != Some(key) {
                self.pictures.insert(*id, key.clone());
            }
        }
        self.pictures
            .retain(|id, _| slides.iter().any(|(slide, _)| slide == id));
        let last: Vec<_> = self.pictures.values().collect();
        let stale: Vec<_> = self
            .thumbnails
            .keys()
            .filter(|k| !keys.contains(k) && !last.contains(k))
            .cloned()
            .collect();
        for key in stale {
            if let Some(Some(old)) = self.thumbnails.remove(&key) {
                cx.drop_image(old, None);
            }
        }
        if !seen || self.thumbnail_task.is_some() {
            return;
        }
        let mut missing = slides.into_iter().zip(keys);
        let Some(((_, slide), key)) = missing.find(|(_, key)| !self.thumbnails.contains_key(key))
        else {
            return;
        };
        let backdrops = self.backdrops.clone();
        let raster = cx
            .background_executor()
            .spawn(async move { render_thumbnail(&slide, &backdrops) });
        self.thumbnail_task = Some(cx.spawn(async move |this, cx| {
            let image = raster.await;
            let _ = this.update(cx, |this, cx| {
                this.thumbnail_task = None;
                if let Some(Some(old)) = this.thumbnails.insert(key, image) {
                    cx.drop_image(old, None);
                }
                cx.notify();
            });
        }));
    }

    /// The Layouts tab list: the theme selector stands for the song until
    /// themes exist (M1-08), and the one layout card is the Master
    /// (EW8-OBS-043), shown with the master's thumbnail.
    fn layout_list(&self) -> Div {
        let master = sela::slides::section_slide(
            &Section {
                elements: Default::default(),
                id: SectionId(Id([0; 16])),
                label: String::new(),
                lyrics: layout_sample().into(),
                format: Default::default(),
                background: None,
            },
            self.draft.master.as_ref(),
        );
        let thumbnail = self
            .preview
            .as_ref()
            .filter(|p| p.key == slide_key(&master))
            .and_then(|p| p.image.clone());
        div()
            .flex_1()
            .min_h_0()
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .px_1()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(t!(Msg::SongMasterNote)),
            )
            .child(
                div()
                    .debug_selector(|| "layout-master".into())
                    .w(px(THUMBNAIL_WIDTH))
                    .rounded(px(4.))
                    .overflow_hidden()
                    .border_2()
                    .border_color(rgb(theme::ACCENT))
                    .child(
                        div()
                            .h(px(THUMBNAIL_WIDTH * 9. / 16.))
                            .bg(rgb(theme::BLACK))
                            .children(thumbnail.map(|t| img(t).size_full())),
                    )
                    .child(
                        div()
                            .h(px(24.))
                            .px_2()
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .bg(rgb(theme::FOCUS_BG))
                            .text_color(rgb(theme::FOCUS_TEXT))
                            .child(t!(Msg::SongMaster)),
                    ),
            )
    }

    /// Of a slide or master as it is now, or else as it was before.
    fn thumbnail(
        &self,
        id: SectionId,
        slide: &sela::slides::Slide,
    ) -> Option<&Option<Arc<RenderImage>>> {
        let now = self.thumbnails.get(&slide_key(slide));
        now.or_else(|| self.thumbnails.get(self.pictures.get(&id)?))
    }

    fn thumbnail_row(&self, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let section = &self.draft.sections[index];
        let selected = self.all || index == self.section;
        let labeled = !section.label.is_empty();
        let kind = kind(&section.label);
        let slide = sela::slides::section_slide(
            &self.draft.laid_section(section),
            self.draft.master.as_ref(),
        );
        let thumbnail = self.thumbnail(section.id, &slide);
        div()
            .id(("draft-section", index))
            .track_focus(&self.section_focus[index])
            .key_context("SelaControl")
            .flex_shrink_0()
            .flex()
            .gap_1()
            .p_1()
            .border_2()
            .rounded(px(theme::RADIUS_PANEL))
            .border_color(rgb(if selected {
                theme::ACCENT
            } else {
                theme::SURFACE
            }))
            .when(selected, |d| d.bg(rgb(theme::SELECTED_ROW)))
            .focus_visible(|d| d.border_color(rgb(theme::ACCENT)))
            .cursor_pointer()
            .on_action(cx.listener(move |s, _: &ActivateControl, w, cx| {
                w.prevent_default();
                s.select_section(index, w, cx);
            }))
            .on_click(cx.listener(move |s, event, w, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    return;
                }
                s.section_focus[index].focus(w, cx);
                s.select_section(index, w, cx);
            }))
            .child(
                div()
                    .w(px(20.))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .text_size(px(12.))
                    .text_color(rgb(if selected {
                        theme::FOCUS_TEXT
                    } else {
                        theme::MUTED
                    }))
                    .child((index + 1).to_string()),
            )
            .child(
                div()
                    .w(px(THUMBNAIL_WIDTH))
                    .flex_shrink_0()
                    .rounded(px(4.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(kind.border))
                    .child(
                        div()
                            .relative()
                            .h(px(THUMBNAIL_WIDTH * 9. / 16.))
                            .bg(rgb(theme::BLACK))
                            .children(
                                thumbnail
                                    .and_then(|t| t.clone())
                                    .map(|t| img(t).size_full()),
                            )
                            .when(matches!(thumbnail, Some(None)), |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .p_2()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(11.))
                                        .text_color(rgb(theme::INACTIVE))
                                        .child(t!(Msg::CannotBeShown)),
                                )
                            }),
                    )
                    // EW8-OBS-024 caption bar: label-kind fill, or grey
                    // italic "Slide N" when unlabeled. The time of a slide that has
                    // one is at its end.
                    .child(
                        div()
                            .h(px(24.))
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .text_size(px(12.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .bg(rgb(kind.bar))
                            .text_color(rgb(kind.ink))
                            .map(|d| match labeled {
                                true => d.child(section.label.clone()),
                                false => d.italic().child(t!(Msg::SlideN, index = index + 1)),
                            })
                            .children(section.format.timing.map(|timing| {
                                div()
                                    .debug_selector(move || format!("slide-time-{index}"))
                                    .flex_shrink_0()
                                    .text_size(px(11.))
                                    .not_italic()
                                    .child(timing_text(Some(timing)))
                            })),
                    ),
            )
    }

    fn section_name(&self, id: SectionId) -> String {
        match self.draft.sections.iter().position(|s| s.id == id) {
            Some(i) => match self.draft.sections[i].label.as_str() {
                "" => t!(Msg::SlideN, index = i + 1).to_owned(),
                label => label.to_owned(),
            },
            None => "?".into(),
        }
    }

    /// The Arrangement tab: the active arrangement's ordered references (the
    /// stored slide order stands in while the song has none) and the slides
    /// to pick from.
    fn arrangement_panel(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let variant = self.active_variant();
        let current = self.draft.variants.get(variant);
        let names: Vec<String> = match current {
            Some(v) => v
                .occurrences
                .iter()
                .map(|o| self.section_name(o.section))
                .collect(),
            None => self
                .draft
                .sections
                .iter()
                .map(|s| self.section_name(s.id))
                .collect(),
        };
        let title = t!(
            Msg::ArrangementTitle,
            name = current.map_or("", |v| v.name.as_str()),
            active = if variant == 0 && current.is_some() {
                t!(Msg::ArrangementActiveMark)
            } else {
                ""
            }
        );
        let button = |index: usize, label: &'static str, cx: &mut Context<Self>| {
            self.framed(index, label, true, cx)
        };
        div()
            .id("arrangement-pane")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .child(div().id("arrangement-title").child(title))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(button(21, t!(Msg::ArrangementNew), cx))
                    .child(button(22, t!(Msg::ArrangementDelete), cx))
                    .child(button(23, t!(Msg::ArrangementMakeActive), cx))
                    .child(button(24, t!(Msg::ArrangementNext), cx)),
            )
            .child(
                div()
                    .id("arrangement-entries")
                    .debug_selector(|| "arrangement-entries".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .bg(rgb(theme::FIELD))
                    .children(names.iter().enumerate().map(|(i, name)| {
                        let selected = self.entry == Some(i);
                        div()
                            .id(("arrangement-entry", i))
                            .debug_selector(move || format!("arrangement-entry-{i}"))
                            .track_focus(&self.entry_focus[i])
                            .key_context("SelaControl")
                            .px_2()
                            .py_1()
                            .cursor_pointer()
                            .when(selected, |d| d.bg(rgb(theme::SELECTED_ROW)))
                            .focus_visible(|d| d.bg(rgb(theme::FOCUS_BG)))
                            .on_action(cx.listener(move |s, _: &ActivateControl, w, cx| {
                                w.prevent_default();
                                s.entry = Some(i);
                                cx.notify();
                            }))
                            .on_click(cx.listener(move |s, e, w, cx| {
                                if matches!(e, ClickEvent::Keyboard(_)) {
                                    return;
                                }
                                s.entry_focus[i].focus(w, cx);
                                s.entry = Some(i);
                                cx.notify();
                            }))
                            .child(t!(Msg::ArrangementRow, number = i + 1, name = name))
                    }))
                    .when(names.is_empty(), |d| {
                        d.child(div().p_2().child(t!(Msg::ArrangementEmpty)))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(button(26, t!(Msg::ArrangementUp), cx))
                    .child(button(27, t!(Msg::ArrangementDown), cx))
                    .child(button(28, t!(Msg::ArrangementRemove), cx))
                    .child(button(25, t!(Msg::ArrangementAdd), cx)),
            )
            .child(
                div()
                    .id("arrangement-slides")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .bg(rgb(theme::FIELD))
                    .children(self.draft.sections.iter().enumerate().map(|(i, s)| {
                        div()
                            .id(("arrangement-slide", i))
                            .track_focus(&self.section_focus[i])
                            .key_context("SelaControl")
                            .px_2()
                            .py_1()
                            .cursor_pointer()
                            .when(i == self.section, |d| d.bg(rgb(theme::SELECTED_ROW)))
                            .focus_visible(|d| d.bg(rgb(theme::FOCUS_BG)))
                            .on_action(cx.listener(move |s, _: &ActivateControl, w, cx| {
                                w.prevent_default();
                                s.select_section(i, w, cx);
                            }))
                            .on_click(cx.listener(move |s, e, w, cx| {
                                if matches!(e, ClickEvent::Keyboard(_)) {
                                    return;
                                }
                                s.section_focus[i].focus(w, cx);
                                s.select_section(i, w, cx);
                            }))
                            .child(t!(
                                Msg::ArrangementRow,
                                number = i + 1,
                                name = self.section_name(s.id)
                            ))
                    })),
            )
    }

    fn control(
        &self,
        index: usize,
        label: &str,
        enabled: bool,
        filled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !enabled {
            return inert(label).into_any_element();
        }
        div()
            .id(("library-button", index))
            // Stable automation id and name (M1-08 theme editor scripts).
            .role(Role::Button)
            .aria_label(label.to_owned())
            .accessibility_id(format!("editor-button-{index}"))
            .track_focus(&self.buttons[index])
            .key_context("SelaControl")
            .flex_shrink_0()
            .px_2()
            .py_1()
            .rounded(px(4.))
            .text_size(px(12.))
            .cursor_pointer()
            .map(|d| {
                if filled {
                    // The row's wrapper gives the fill; the ring is inside it.
                    d.w_full()
                        .flex()
                        .justify_center()
                        .border_1()
                        .border_color(rgb(theme::ACCENT))
                        .hover(|d| d.bg(rgb(theme::ACCENT_HOVER)))
                        .focus_visible(|d| d.border_color(rgb(theme::FOCUS_BG)))
                } else {
                    d.hover(|d| d.bg(rgb(theme::HOVER)))
                        .focus_visible(|d| d.bg(rgb(theme::FOCUS_BG)))
                }
            })
            .on_action(cx.listener(move |s, _: &ActivateControl, w, cx| {
                w.prevent_default();
                s.action(index, w, cx);
            }))
            .on_click(cx.listener(move |s, e, w, cx| {
                if matches!(e, ClickEvent::Keyboard(_)) {
                    return;
                }
                if let ClickEvent::Mouse(click) = e {
                    s.pane.click_at = Some(click.down.position);
                }
                s.buttons[index].focus(w, cx);
                s.action(index, w, cx);
                s.pane.click_at = None;
            }))
            .child(label.to_owned())
            .into_any_element()
    }
    fn button(&self, index: usize, label: &str, cx: &mut Context<Self>) -> AnyElement {
        self.control(index, label, true, false, cx)
    }
    fn framed(&self, index: usize, label: &str, enabled: bool, cx: &mut Context<Self>) -> Div {
        div()
            .flex_shrink_0()
            .min_w(px(76.))
            .border_1()
            .rounded(px(4.))
            .border_color(rgb(if enabled {
                theme::FIELD_BORDER
            } else {
                theme::BORDER
            }))
            .bg(rgb(theme::FIELD))
            .flex()
            .justify_center()
            .child(self.control(index, label, enabled, false, cx))
    }

    /// The one filled button of a row: what finishes the work.
    fn primary(&self, index: usize, label: &str, cx: &mut Context<Self>) -> Div {
        div()
            .flex_shrink_0()
            .min_w(px(76.))
            .flex()
            .justify_center()
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::ACCENT))
            .text_color(rgb(theme::ON_FILL))
            .font_weight(FontWeight::MEDIUM)
            .child(self.control(index, label, true, true, cx))
    }

    /// During a whole-song selection, cell edit keys act on the song (they
    /// are captured before the focused cell sees them) and caret movement or
    /// a click ends the selection.
    fn whole_song_keys(&self, list: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        fn edit<A: Action>(
            list: Stateful<Div>,
            key: AllKey,
            cx: &mut Context<Library>,
        ) -> Stateful<Div> {
            list.capture_action(cx.listener(move |s, _: &A, w, cx| s.all_key(key, w, cx)))
        }
        fn exit<A: Action>(list: Stateful<Div>, cx: &mut Context<Library>) -> Stateful<Div> {
            list.capture_action(cx.listener(|s, _: &A, _, cx| s.exit_all(cx)))
        }
        let list = edit::<text_input::Copy>(list, AllKey::Copy, cx);
        let list = edit::<text_input::Cut>(list, AllKey::Cut, cx);
        let list = edit::<text_input::Paste>(list, AllKey::Paste, cx);
        let list = edit::<text_input::Delete>(list, AllKey::Delete, cx);
        let list = edit::<text_input::Backspace>(list, AllKey::Delete, cx);
        let list = edit::<text_input::Enter>(list, AllKey::Enter, cx);
        let list = exit::<text_input::Left>(list, cx);
        let list = exit::<text_input::Right>(list, cx);
        let list = exit::<text_input::Up>(list, cx);
        let list = exit::<text_input::Down>(list, cx);
        let list = exit::<text_input::SelectLeft>(list, cx);
        let list = exit::<text_input::SelectRight>(list, cx);
        let list = exit::<text_input::SelectUp>(list, cx);
        let list = exit::<text_input::SelectDown>(list, cx);
        let list = exit::<text_input::Home>(list, cx);
        let list = exit::<text_input::End>(list, cx);
        list.capture_any_mouse_down(cx.listener(|s, _, _, cx| s.exit_all(cx)))
    }

    fn slide_row(&self, index: usize, kind: Kind, cx: &mut Context<Self>) -> Div {
        let selected = self.all || index == self.section;
        let labeled = !self.cells[index][LABEL].read(cx).text().is_empty();
        self.cells[index][LABEL].update(cx, |label, _| label.set_ink(kind.ink));
        let nav = |part: usize, cx: &mut Context<Self>| {
            div()
                .on_action(cx.listener(move |s, _: &text_input::Up, w, cx| {
                    s.navigate(index, part, Nav::Up, w, cx)
                }))
                .on_action(cx.listener(move |s, _: &text_input::Down, w, cx| {
                    s.navigate(index, part, Nav::Down, w, cx)
                }))
                .on_action(cx.listener(move |s, _: &text_input::Enter, w, cx| {
                    s.navigate(index, part, Nav::Enter, w, cx)
                }))
                .on_action(cx.listener(move |s, _: &text_input::Backspace, w, cx| {
                    s.navigate(index, part, Nav::Back, w, cx)
                }))
        };
        div()
            .flex()
            .when(index > 0, |d| d.mt(px(1.)))
            .child(
                div()
                    .id(("slide-number", index))
                    .w(px(30.))
                    .flex_shrink_0()
                    .pt(px(2.))
                    .pr(px(6.))
                    .flex()
                    .justify_end()
                    .text_size(px(12.))
                    .text_color(rgb(if selected {
                        theme::FOCUS_TEXT
                    } else {
                        theme::MUTED
                    }))
                    .bg(rgb(if selected {
                        theme::SELECTED_ROW
                    } else {
                        theme::CHROME
                    }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, w, cx| s.select_section(index, w, cx)))
                    .child((index + 1).to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        nav(LABEL, cx)
                            .px_1()
                            .when(labeled, |d| {
                                d.bg(rgb(kind.bar)).border_l_2().border_color(rgb(kind.ink))
                            })
                            .child(self.cells[index][LABEL].clone()),
                    )
                    .child(
                        nav(LYRICS, cx)
                            .px_1()
                            .pb_1()
                            .child(self.cells[index][LYRICS].clone()),
                    ),
            )
    }
}

/// Lets the operator's tests read and drive an editor window it opened.
#[cfg(test)]
impl Library {
    /// The loaded revision, the current document and whether storage is busy.
    pub(crate) fn probe(&self, cx: &App) -> (Option<Version>, Song, bool) {
        (self.version, self.current(cx), self.pending.is_some())
    }
    pub(crate) fn probe_poll(&mut self, cx: &mut Context<Self>) {
        self.poll(cx);
    }
    pub(crate) fn probe_title_field(&self) -> Entity<TextInput> {
        self.fields[0].clone()
    }
    pub(crate) fn probe_delay_field(&self) -> Entity<TextInput> {
        self.pane.times.delay.clone()
    }
    /// The footer Apply button: saves without closing.
    pub(crate) fn probe_apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.action(1, window, cx);
    }
}

/// Visible but unavailable control (EW8-OBS-021 layout, not yet implemented).
fn inert(label: &str) -> Div {
    div()
        .flex_shrink_0()
        .px_2()
        .py_1()
        .text_size(px(12.))
        .text_color(rgb(theme::FAINT))
        .child(label.to_owned())
}

/// Saved songs need a title; a draft only needs to fit while authoring.
fn valid_draft(song: &Song) -> bool {
    let mut bounded = song.clone();
    if bounded.title.trim().is_empty() {
        bounded.title = "Untitled".into();
    }
    bounded.validate().is_ok()
}

/// Why a draft cannot be kept, if it cannot; `other` when not for its elements.
fn refused(song: &Song, other: Msg) -> Option<String> {
    let masters = [None].into_iter().chain(SlideKind::ALL.map(Some));
    let masters = masters.map(|kind| song.masters().elements(kind));
    let slides = song.sections.iter().map(|section| &section.elements);
    let mut all = slides.chain(masters);
    if let Some(elements) = all.find(|elements| !elements.is_valid()) {
        let max = sela::element::MAX_ELEMENTS;
        return Some(if elements.list.len() > max {
            t!(Msg::ElementsFull, max = max)
        } else if elements.videos() > 1 {
            t!(Msg::ElementOneVideo).into()
        } else {
            t!(Msg::ElementRefused).into()
        });
    }
    (!valid_draft(song)).then(|| t!(other).into())
}

fn editable(song: &Song) -> bool {
    [
        &song.title,
        &song.authors,
        &song.copyright,
        &song.license,
        &song.administrator,
        &song.song_number,
    ]
    .iter()
    .all(|s| !s.contains(['\r', '\n']))
        && song.sections.iter().all(|s| {
            !s.label.contains(['\r', '\n'])
                && s.lyrics.bytes().filter(|b| *b == b'\n').count() < 4096
        })
}

fn error_message(e: Error) -> &'static str {
    match e {
        Error::Conflict => t!(Msg::StorageConflict),
        Error::Locked => t!(Msg::StorageLocked),
        Error::Full => t!(Msg::StorageFull),
        Error::Unsupported => t!(Msg::StorageUnsupported),
        Error::Corrupt => t!(Msg::StorageCorrupt),
        Error::Io => t!(Msg::StorageIo),
        Error::Invalid => t!(Msg::StorageInvalid),
        Error::Missing => t!(Msg::StorageMissing),
        Error::Exists => t!(Msg::StorageExists),
        _ => t!(Msg::StorageUnavailable),
    }
}

impl Render for Library {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.committed_close {
            window.remove_window();
        }
        if self.focus_lost.is_none() {
            self.focus_lost = Some(cx.on_focus_lost(window, Self::restore_focus));
        }
        let cell = self.focused_cell(window, cx).filter(|_| !self.slides);
        self.canvas.quiet = self.presentation && cell.is_some();
        if let Some(cell) = cell {
            if !self.presentation || self.section != cell.0 {
                self.choose_element(None, cx);
            }
            if self.section != cell.0 {
                self.commit_delay(cx);
            }
            self.section = cell.0;
            if self.presentation {
                // Format is for the box whose words are typed.
                self.choose_element(self.cell_element(cell), cx);
            }
            // Moving into another cell ends the whole-song selection; focus
            // leaving the cells (the Format pane) keeps it.
            if self.all && Some(cell) != self.all_focus {
                self.exit_all(cx);
            }
        }
        let title = self.fields[0].read(cx).text().to_owned();
        if title != self.title {
            window.set_window_title(&if self.theme.is_some() {
                theme_mode::theme_window_title(&title)
            } else {
                window_title(&title, self.item.is_some(), self.presentation)
            });
            self.title = title;
        }
        self.sync_theme(window, cx);
        self.sync_canvas(window, cx);
        let themed = self.theme.is_some();
        // One document, and no list of others to go to.
        let single = themed || self.item.is_some() || self.presentation;
        self.ensure_preview(cx);
        self.ensure_thumbnails(cx);
        self.ensure_tiles(cx);
        let busy = self.pending.is_some();
        let dirty = self.dirty(cx);
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let catalog_width = if self.show_catalog { 220. } else { 0. };
        while self.entry_focus.len() < MAX_OCCURRENCES {
            let handle = cx
                .focus_handle()
                .tab_stop(true)
                .tab_index(600 + self.entry_focus.len() as isize);
            self.entry_focus.push(handle);
        }
        let show_format = self.format && !self.show_catalog;
        let format_width = if show_format { format_pane::WIDTH } else { 0. };
        let words_width = if self.arrangement {
            ARRANGEMENT_PANE
        } else if self.slides || self.on_masters() {
            SLIDES_PANE
        } else {
            let words = ((width - catalog_width) * 0.34).max(330.);
            match show_format {
                // In a small window the slide needs the room more.
                true => words.min((width - format_width - 276.).max(200.)),
                false => words,
            }
        };
        let pane = (width - catalog_width - words_width - format_width - 48.).max(88.);
        let slide_width = pane.min((height - 238.).max(90.) * 16. / 9.);
        let labels: Vec<String> = self
            .cells
            .iter()
            .map(|c| c[LABEL].read(cx).text().to_owned())
            .collect();
        let groups = groups(labels.iter().map(String::as_str));
        let empty = |s: sela::slides::Slide| s.text.is_empty() && s.elements.is_empty();
        let empty = !self.presentation && self.preview_slide(cx).is_some_and(empty);
        // The master of a song has none of its own yet (THO-1005).
        let elements = !self.layouts || self.presentation;
        let pages = if self.layouts {
            1
        } else {
            self.audience_pages(cx).len()
        };
        let rejected = self.preview.as_ref().is_some_and(|p| p.image.is_none());
        let image = self.preview.as_ref().and_then(|p| p.image.clone());
        let format_pane = show_format.then(|| self.open_page(window, cx));
        div()
            .key_context("Sela SongLibrary")
            .track_focus(&self.focus)
            .on_action(cx.listener(|s, _: &Quit, w, cx| s.request_close(w, cx)))
            .on_action(cx.listener(|_, _: &FocusNext, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|s, _: &Save, w, cx| s.action(1, w, cx)))
            .on_action(cx.listener(|s, _: &SplitSection, w, cx| s.split_section(w, cx)))
            .on_action(cx.listener(|s, _: &Undo, w, cx| s.history(false, w, cx)))
            .on_action(cx.listener(|s, _: &Redo, w, cx| s.history(true, w, cx)))
            .on_action(cx.listener(|s, _: &SelectAllSlides, w, cx| s.select_all_slides(w, cx)))
            // A slider or dial drag follows the pointer anywhere in the
            // window and ends on release, even outside it.
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    s.drag_to(e.position, e.modifiers.shift, cx);
                } else {
                    s.drag_end(cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, cx| s.drag_end(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, cx| s.drag_end(cx)))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(theme::CHROME))
            .text_color(rgb(theme::TEXT))
            .font_family(theme::FONT)
            .text_size(px(13.))
            // EW8-OBS-021 toolbar: Title and document tools at left, insert
            // groups, then Format/Animate/Presentation at right.
            .child(
                div()
                    .id("editor-toolbar")
                    .overflow_x_scroll()
                    .h(px(76.))
                    .flex_shrink_0()
                    .px_3()
                    .flex()
                    .items_center()
                    .gap_1()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .w(px(250.))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(self.fields[0].clone())
                            .child(
                                div()
                                    .flex()
                                    .when(!single, |d| {
                                        d.child(self.button(0, t!(Msg::EditorNew), cx))
                                    })
                                    .child(self.button(5, t!(Msg::EditorUndo), cx))
                                    .child(self.button(6, t!(Msg::EditorRedo), cx)),
                            ),
                    )
                    .child(div().w(px(1.)).h(px(40.)).mx_2().bg(rgb(theme::BORDER)))
                    .when(self.presentation, |d| d.child(self.kind_button(cx)))
                    .child(self.control(canvas::TEXT, t!(Msg::EditorText), elements, false, cx))
                    .child(self.verse_button(elements, cx))
                    .child(self.shape_button(elements, cx))
                    .child(self.media_button(elements, cx))
                    .child(div().flex_1())
                    .child(self.page_button(18, Msg::EditorFormat, true, cx))
                    // The master of a song has no time, nor has a theme (THO-1006).
                    .children(
                        [
                            (times_pane::ANIMATE, Msg::EditorAnimate),
                            (times_pane::PRESENTATION, Msg::EditorPresentation),
                        ]
                        .map(|(index, name)| {
                            let enabled = !themed && (!self.layouts || self.presentation);
                            self.page_button(index, name, enabled, cx)
                        }),
                    )
                    .when(!self.presentation, |d| {
                        d.child(div().w(px(1.)).h(px(40.)).mx_2().bg(rgb(theme::BORDER)))
                    })
                    .when(!single, |d| {
                        d.child(self.button(13, t!(Msg::EditorLibrary), cx))
                    })
                    // It has the fields of a song.
                    .when(!themed && !self.presentation, |d| {
                        d.child(self.button(12, t!(Msg::EditorInspector), cx))
                    }),
            )
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child({
                        let saved = if dirty {
                            t!(Msg::EditorUnsaved)
                        } else {
                            t!(Msg::UnchangedStatus)
                        };
                        let status = if self.wait.slow() {
                            t!(Msg::LoadingOrSaving)
                        } else {
                            self.status.as_str()
                        };
                        if status.is_empty() {
                            saved.to_owned()
                        } else {
                            t!(Msg::StatusLine, dirty = saved, status = status)
                        }
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .when(self.show_catalog, |d| {
                        d.child(
                            div()
                                .w(px(catalog_width))
                                .flex_shrink_0()
                                .border_r_1()
                                .border_color(rgb(theme::BORDER))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .p_3()
                                        .text_color(rgb(theme::MUTED))
                                        .child(t!(Msg::SavedSongsHeader)),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .flex()
                                        .flex_wrap()
                                        .child(self.button(2, t!(Msg::EditorDuplicate), cx))
                                        .child(self.button(
                                            3,
                                            if self.confirm_delete {
                                                t!(Msg::EditorConfirmDelete)
                                            } else {
                                                t!(Msg::EditorDelete)
                                            },
                                            cx,
                                        ))
                                        .child(self.button(4, t!(Msg::DiscardEdits), cx)),
                                )
                                .child(
                                    div()
                                        .id("library-list")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .children(self.catalog.iter().enumerate().map(
                                            |(i, (version, title))| {
                                                let version = *version;
                                                div()
                                                    .id(("song-row", i))
                                                    .track_focus(&self.row_focus[i])
                                                    .key_context("SelaControl")
                                                    .px_3()
                                                    .py_2()
                                                    .cursor_pointer()
                                                    .bg(rgb(if self.version == Some(version) {
                                                        theme::SELECTED_ROW
                                                    } else {
                                                        theme::CHROME
                                                    }))
                                                    .hover(|d| d.bg(rgb(theme::HOVER)))
                                                    .focus_visible(|d| d.bg(rgb(theme::FOCUS_BG)))
                                                    .on_action(cx.listener(
                                                        move |s, _: &ActivateControl, w, cx| {
                                                            w.prevent_default();
                                                            s.select(version, cx);
                                                        },
                                                    ))
                                                    .on_click(cx.listener(
                                                        move |s, event, w, cx| {
                                                            if matches!(
                                                                event,
                                                                ClickEvent::Keyboard(_)
                                                            ) {
                                                                return;
                                                            }
                                                            s.row_focus[i].focus(w, cx);
                                                            s.select(version, cx);
                                                        },
                                                    ))
                                                    .child(title.clone())
                                            },
                                        )),
                                )
                                .child(self.button(
                                    9,
                                    if self.catalog.len() == 128 {
                                        t!(Msg::NextPage)
                                    } else {
                                        t!(Msg::RefreshFirstPage)
                                    },
                                    cx,
                                )),
                        )
                    })
                    .child(
                        div()
                            .w(px(words_width))
                            .flex_shrink_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .bg(rgb(theme::SURFACE))
                            .child(
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .items_end()
                                    .h(px(theme::PANE_HEADER_H))
                                    .px_2()
                                    .border_b_1()
                                    .border_color(rgb(theme::BORDER))
                                    .children(
                                        [
                                            (
                                                14,
                                                match self.presentation {
                                                    true => t!(Msg::PresentationWords),
                                                    false => t!(Msg::EditorWords),
                                                },
                                                !self.slides && !self.layouts,
                                            ),
                                            (
                                                17,
                                                t!(Msg::EditorSlides),
                                                self.slides && !self.layouts && !self.arrangement,
                                            ),
                                            (
                                                20,
                                                t!(Msg::EditorArrangement),
                                                self.arrangement && !self.layouts,
                                            ),
                                            (
                                                master_mode::MASTERS,
                                                t!(Msg::EditorMasters),
                                                self.layouts,
                                            ),
                                        ]
                                        .into_iter()
                                        .filter(|(index, _, _)| match *index {
                                            // Of a theme these are all there is.
                                            14 | 17 => !(themed && self.presentation),
                                            20 => !(themed || self.presentation),
                                            master_mode::MASTERS => self.presentation,
                                            _ => true,
                                        })
                                        .map(
                                            |(index, label, active)| {
                                                div()
                                                    .border_b_2()
                                                    .border_color(rgb(if active {
                                                        theme::ACCENT
                                                    } else {
                                                        theme::SURFACE
                                                    }))
                                                    .child(self.button(index, label, cx))
                                            },
                                        ),
                                    )
                                    // EW8-OBS-043: "Layouts ⊗" beside Words and Slides.
                                    .when(self.layouts && !self.presentation, |d| {
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .border_b_2()
                                                .border_color(rgb(theme::ACCENT))
                                                .child(
                                                    div()
                                                        .px_2()
                                                        .text_size(px(12.))
                                                        .child(t!(Msg::EditorLayouts)),
                                                )
                                                .child(self.button(19, "⊗", cx)),
                                        )
                                    }),
                            )
                            .child(if self.on_masters() {
                                self.master_list(cx).into_any_element()
                            } else if self.layouts {
                                self.layout_list().into_any_element()
                            } else if self.arrangement {
                                self.arrangement_panel(cx).into_any_element()
                            } else if self.slides {
                                div()
                                    .id("slide-list")
                                    .key_context("SongWords")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .p_2()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .children(
                                        (0..self.draft.sections.len())
                                            .map(|i| self.thumbnail_row(i, cx)),
                                    )
                                    .into_any_element()
                            } else {
                                self.whole_song_keys(div().id("words").key_context("SongWords"), cx)
                                    .track_scroll(&self.words_scroll)
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .p_2()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .when(self.presentation, |d| {
                                        d.children(
                                            (0..self.cells.len())
                                                .map(|i| self.presentation_row(i, cx)),
                                        )
                                    })
                                    .children(groups.iter().filter(|_| !self.presentation).map(
                                        |group| {
                                            let label = &labels[group.start];
                                            let kind = kind(label);
                                            div()
                                                .flex_shrink_0()
                                                .border_1()
                                                .rounded(px(4.))
                                                .overflow_hidden()
                                                .bg(rgb(theme::FIELD))
                                                .border_color(rgb(kind.border))
                                                .children(
                                                    group
                                                        .clone()
                                                        .map(|i| self.slide_row(i, kind, cx)),
                                                )
                                        },
                                    ))
                                    .into_any_element()
                            })
                            .child(
                                div()
                                    .h(px(34.))
                                    .flex_shrink_0()
                                    .px_2()
                                    .flex()
                                    .items_center()
                                    .border_t_1()
                                    .border_color(rgb(theme::BORDER))
                                    .when(!themed && !self.on_masters(), |d| {
                                        d.child(self.button(7, "+", cx))
                                            .child(self.button(8, "−", cx))
                                    })
                                    .when(themed && !self.presentation, |d| {
                                        d.child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(rgb(theme::MUTED))
                                                .child(t!(Msg::ThemeSampleHint)),
                                        )
                                    }),
                            ),
                    )
                    .when(!self.show_catalog, |d| {
                        d.child(
                            div()
                                .id("draft-preview")
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .bg(rgb(theme::CANVAS))
                                .border_l_1()
                                .border_color(rgb(theme::BORDER))
                                .when(!self.inspector, |d| {
                                    d.child(
                                        self.stage(cx)
                                            .flex_1()
                                            .min_h_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .id("slide-preview")
                                                    .relative()
                                                    .w(px(slide_width))
                                                    .h(px(slide_width * 9. / 16.))
                                                    .bg(rgb(theme::BLACK))
                                                    .children(
                                                        image.map(|image| img(image).size_full()),
                                                    )
                                                    .when(empty || rejected, |d| {
                                                        d.child(
                                                            div()
                                                                .absolute()
                                                                .inset_0()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .p_4()
                                                                .text_color(rgb(theme::INACTIVE))
                                                                .child(if rejected {
                                                                    t!(Msg::SlideRejectedNote)
                                                                } else {
                                                                    // EW8-OBS-023 empty-slide hint.
                                                                    t!(Msg::EmptySlideHint)
                                                                }),
                                                        )
                                                    })
                                                    .children(self.box_hints(slide_width))
                                                    .child(self.slide_place())
                                                    .children(self.words_field(slide_width)),
                                            )
                                            .child(self.outlines()),
                                    )
                                    .child(
                                        div()
                                            .h(px(26.))
                                            .flex_shrink_0()
                                            .px_3()
                                            .flex()
                                            .items_center()
                                            .text_size(px(11.))
                                            .text_color(rgb(theme::MUTED))
                                            .gap_1()
                                            .child(
                                                if let Some(kind) = self.master
                                                    && self.layouts
                                                {
                                                    let name = presentation_mode::kind_name(kind);
                                                    t!(Msg::KindFooter, name = name)
                                                } else if self.layouts {
                                                    t!(Msg::MasterLayoutFooter).to_owned()
                                                } else {
                                                    t!(
                                                        Msg::SlideFooter,
                                                        index = (self.section + 1)
                                                            .min(self.cells.len()),
                                                        count = self.cells.len()
                                                    )
                                                },
                                            )
                                            .children((pages > 1).then(|| {
                                                div()
                                                    .id("split-badge")
                                                    .debug_selector(|| "split-badge".into())
                                                    .text_color(rgb(theme::WARNING))
                                                    .child(t!(Msg::SlideSplitBadge, count = pages))
                                            }))
                                            // A named family that fell back to
                                            // the bundled face (M1-05g2b).
                                            .children(
                                                self.preview
                                                    .as_ref()
                                                    .and_then(|p| p.warning.clone())
                                                    .map(|warning| {
                                                        div()
                                                            .text_color(rgb(theme::WARNING))
                                                            .child(warning)
                                                    }),
                                            ),
                                    )
                                })
                                .when(self.inspector, |d| {
                                    d.child(
                                        div().p_4().child(t!(Msg::InspectorHeader)).children(
                                            [
                                                t!(Msg::InspectorAuthors),
                                                t!(Msg::InspectorCopyright),
                                                t!(Msg::InspectorLicense),
                                                t!(Msg::InspectorAdministrator),
                                                t!(Msg::InspectorSongNumber),
                                            ]
                                            .iter()
                                            .enumerate()
                                            .map(
                                                |(i, label)| {
                                                    div()
                                                        .mt_3()
                                                        .child(*label)
                                                        .child(self.fields[i + 1].clone())
                                                },
                                            ),
                                        ),
                                    )
                                }),
                        )
                    })
                    .children(format_pane),
            )
            // EW8-OBS-021 footer.
            .child(
                div()
                    .h(px(46.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .when(!single, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_size(px(12.))
                                .text_color(rgb(theme::FAINT))
                                .child(
                                    div()
                                        .size(px(13.))
                                        .border_1()
                                        .rounded(px(2.))
                                        .border_color(rgb(theme::BORDER)),
                                )
                                .child(t!(Msg::ApplyToSchedule)),
                        )
                    })
                    .when(themed, |d| {
                        let warnings = self
                            .theme
                            .as_ref()
                            .map(|t| t.warnings.join(" · "))
                            .unwrap_or_default();
                        d.child(self.framed(theme_mode::RESET, t!(Msg::ThemeReset), true, cx))
                            .child(
                                div()
                                    .id("theme-warnings")
                                    .debug_selector(|| "theme-warnings".into())
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme::WARNING))
                                    .child(warnings),
                            )
                    })
                    .child(div().flex_1())
                    .child(self.framed(1, t!(Msg::EditorApply), dirty, cx))
                    .child(self.primary(15, t!(Msg::EditorOk), cx))
                    .child(self.framed(16, t!(Msg::EditorCancel), true, cx)),
            )
            // The document stays in view while it loads or saves; until then
            // nothing in it takes input (`locked`).
            .when(busy, |d| {
                // Verses that are dropped now are refused with a reason.
                let refuse = cx.listener(|s, _: &verse_pane::VerseDrag, _, cx| {
                    s.refuse_verses(t!(Msg::CollectionBusy).into(), cx);
                });
                d.child(div().occlude().absolute().size_full().on_drop(refuse))
            })
            .when(self.confirm_close && !busy, |d| {
                d.child(self.close_prompt(cx))
            })
    }
}

/// The close prompt's question. Yes saves and closes and No discards
/// (EW8-OBS-012: "Would you like to save changes before closing?"), so the
/// question asks whether to save; "Close without saving?" inverted both
/// answers, also for screen readers that announce it (SC2-I18N-02).
const CLOSE_PROMPT_QUESTION: Msg = Msg::SaveBeforeClosing;

impl Library {
    /// The Yes/No/Cancel close prompt (EW8-OBS-012): a full-window backdrop
    /// that keeps the pointer from the editor behind it, with Tab wrapping
    /// among its three buttons and Esc acting as Cancel.
    fn close_prompt(&self, cx: &mut Context<Self>) -> AnyElement {
        let button = |index: usize, id: &'static str, label: &str, cx: &mut Context<Self>| {
            if index == YES {
                self.primary(index, label, cx)
            } else {
                self.framed(index, label, true, cx)
            }
            .debug_selector(move || id.into())
        };
        div()
            .debug_selector(|| "close-prompt".into())
            .occlude()
            .bg(rgba(theme::SCRIM))
            .absolute()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .track_focus(&self.prompt_scope)
            .key_context("SongPrompt")
            .on_action(cx.listener(|s, _: &CancelPrompt, w, cx| {
                s.cancel_prompt(w, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &FocusNext, w, cx| s.trap_prompt_focus(true, w, cx)))
            .on_action(cx.listener(|s, _: &FocusPrevious, w, cx| s.trap_prompt_focus(false, w, cx)))
            // Document commands bound on the editor root stop here.
            .on_action(|_: &Undo, _, _| {})
            .on_action(|_: &Redo, _, _| {})
            .on_action(|_: &Save, _, _| {})
            .on_action(|_: &SplitSection, _, _| {})
            .on_action(|_: &SelectAllSlides, _, _| {})
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, window, _| window.prevent_default()),
            )
            .child(
                div()
                    .id("close-prompt-panel")
                    .debug_selector(|| "close-prompt-panel".into())
                    // Announced as a dialog with its question (SC2-A11Y-01).
                    .role(Role::Dialog)
                    .aria_label(t!(CLOSE_PROMPT_QUESTION))
                    .aria_description(t!(Msg::UnsavedChanges))
                    .accessibility_id("close-prompt")
                    .w(px(380.))
                    .max_w_full()
                    .p(px(theme::SPACE_L))
                    .flex()
                    .flex_col()
                    .gap(px(theme::DIALOG_GAP))
                    .rounded(px(theme::RADIUS_PANEL))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .bg(rgb(theme::SURFACE))
                    .shadow_md()
                    .child(
                        div()
                            .text_size(px(theme::TEXT_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!(CLOSE_PROMPT_QUESTION)),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SMALL))
                            .text_color(rgb(theme::MUTED))
                            .child(t!(Msg::UnsavedChanges)),
                    )
                    .child(
                        div()
                            .mt_2()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(button(YES, "close-prompt-yes", t!(Msg::ConfirmYes), cx))
                            .child(button(10, "close-prompt-no", t!(Msg::ButtonNo), cx))
                            .child(button(11, "close-prompt-cancel", t!(Msg::ButtonCancel), cx)),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use sela::storage::Repository;

    pub(super) fn fixture(
        cx: &mut TestAppContext,
        path: PathBuf,
    ) -> (VisualTestContext, Entity<Library>) {
        let window = cx.update(|cx| {
            crate::bind_operator_keys(cx);
            cx.open_window(Default::default(), |window, cx| {
                let view = cx.new(|cx| Library::new(path, cx));
                view.read(cx).focus.clone().focus(window, cx);
                view
            })
            .unwrap()
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        let view = window.root(&mut cx).unwrap();
        wait(&mut cx, &view);
        (cx, view)
    }
    pub(super) fn wait(cx: &mut VisualTestContext, view: &Entity<Library>) {
        let start = std::time::Instant::now();
        while view.read_with(cx, |v, _| v.pending.is_some()) {
            cx.update(|_, cx| view.update(cx, |v, cx| v.poll(cx)));
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn input(cx: &VisualTestContext, view: &Entity<Library>, index: usize) -> Entity<TextInput> {
        view.read_with(cx, |v, _| v.fields[index].clone())
    }
    fn cell(
        cx: &VisualTestContext,
        view: &Entity<Library>,
        index: usize,
        part: usize,
    ) -> Entity<TextInput> {
        view.read_with(cx, |v, _| v.cells[index][part].clone())
    }
    fn show_inspector(cx: &mut VisualTestContext, view: &Entity<Library>, index: usize) {
        if (1..=5).contains(&index) {
            cx.update(|_, cx| {
                view.update(cx, |v, cx| {
                    v.inspector = true;
                    v.show_catalog = false;
                    cx.notify();
                })
            });
            cx.run_until_parked();
        }
    }
    /// Programmatic load: bypasses the document callback, like a late reload.
    fn field(cx: &mut VisualTestContext, view: &Entity<Library>, index: usize, text: &str) {
        show_inspector(cx, view, index);
        let input = input(cx, view, index);
        cx.update(|w, cx| {
            input.update(cx, |f, cx| f.set_text(text, cx)).unwrap();
            input.read(cx).focus_handle(cx).focus(w, cx);
        });
    }
    /// Native replacement of the whole text, as typing would report it.
    fn replace(cx: &mut VisualTestContext, input: Entity<TextInput>, text: &str) {
        cx.update(|w, cx| {
            input.update(cx, |f, cx| {
                let end = f.text().encode_utf16().count();
                f.replace_text_in_range(Some(0..end), text, w, cx);
                f.focus_handle(cx).focus(w, cx);
            })
        });
    }
    fn edit(cx: &mut VisualTestContext, view: &Entity<Library>, index: usize, text: &str) {
        show_inspector(cx, view, index);
        let input = input(cx, view, index);
        replace(cx, input, text);
    }
    fn type_cell(
        cx: &mut VisualTestContext,
        view: &Entity<Library>,
        index: usize,
        part: usize,
        text: &str,
    ) {
        let input = cell(cx, view, index, part);
        replace(cx, input, text);
    }
    pub(super) fn caret(
        cx: &mut VisualTestContext,
        view: &Entity<Library>,
        index: usize,
        part: usize,
        byte: usize,
    ) {
        cx.update(|w, cx| view.update(cx, |v, cx| v.focus_cell(index, part, byte, w, cx)));
        cx.run_until_parked();
    }
    pub(super) fn focused(
        cx: &mut VisualTestContext,
        view: &Entity<Library>,
    ) -> Option<(usize, usize)> {
        cx.update(|w, cx| view.read(cx).focused_cell(w, cx))
    }
    pub(super) fn action(cx: &mut VisualTestContext, view: &Entity<Library>, index: usize) {
        cx.update(|w, cx| view.update(cx, |v, cx| v.action(index, w, cx)));
    }

    #[gpui::test]
    fn persisted_ids_and_arrangements_survive_editor_save_duplicate_and_undo(
        cx: &mut TestAppContext,
    ) {
        use sela::arrangement::{Occurrence, OccurrenceId, Variant, VariantId};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut original = blank();
        original.title = "Duplicate labels".into();
        original.sections[0].label = "Verse 1".into();
        original.sections[0].lyrics = "First original".into();
        original.sections.push(Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: original.sections[0].label.clone(),
            lyrics: "Chorus asymmetric\r\n".into(),
            format: Default::default(),
            background: None,
        });
        original.variants = vec![Variant {
            id: VariantId(Id([5; 16])),
            name: "Retained".into(),
            occurrences: [0, 1, 1]
                .into_iter()
                .enumerate()
                .map(|(i, n)| Occurrence {
                    id: OccurrenceId(Id([i as u8; 16])),
                    section: original.sections[n].id,
                })
                .collect(),
        }];
        let first = Repository::open(&path)
            .unwrap()
            .save_song(None, original.clone())
            .unwrap();
        let (mut cx, view) = fixture(cx, path.clone());
        cx.update(|_, cx| view.update(cx, |v, cx| v.select(first, cx)));
        wait(&mut cx, &view);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), original);
        type_cell(&mut cx, &view, 0, LYRICS, "First edited");
        let edited = view.read_with(&cx, |v, cx| v.current(cx));
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let second = view.read_with(&cx, |v, _| v.version.unwrap());
        assert_eq!(
            Repository::open(&path).unwrap().song(second).unwrap(),
            edited
        );
        cx.update(|w, cx| view.read(cx).buttons[8].clone().focus(w, cx));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), original);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), edited);
        let count = view.read_with(&cx, |v, _| v.history.undo.len());
        action(&mut cx, &view, 8); // referenced slide cannot be removed
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), edited);
        assert_eq!(view.read_with(&cx, |v, _| v.history.undo.len()), count);
        action(&mut cx, &view, 7);
        let added = view.read_with(&cx, |v, cx| v.current(cx));
        assert!(!edited.sections.iter().any(|s| s.id == added.sections[2].id));
        assert_eq!(added.sections[2].label, "", "EW appends an unlabeled slide");
        assert_eq!(focused(&mut cx, &view), Some((2, LABEL)));
        cx.update(|w, cx| view.read(cx).buttons[8].clone().focus(w, cx));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), edited);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), added);
        assert_eq!(view.read_with(&cx, |v, _| v.section), 2);
        action(&mut cx, &view, 8); // unreferenced new slide can be removed
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), edited);
        action(&mut cx, &view, 2);
        wait(&mut cx, &view);
        let duplicate = view.read_with(&cx, |v, _| v.version.unwrap());
        assert_ne!(duplicate.id, first.id);
        let repo = Repository::open(&path).unwrap();
        assert_eq!(repo.song(duplicate).unwrap(), edited);
        assert_eq!(repo.song(first).unwrap(), original);
    }

    #[gpui::test]
    fn ctrl_enter_splits_without_label_and_backspace_joins(cx: &mut TestAppContext) {
        use sela::arrangement::{Variant, VariantId};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut original = blank();
        original.title = "Split hymn".into();
        original.sections[0].label = "Verse 1".into();
        original.sections[0].lyrics = "Line one\r\nLine two\nLine three".into();
        original.sections.push(Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: "Chorus".into(),
            lyrics: "Refrain".into(),
            format: Default::default(),
            background: None,
        });
        let (verse, chorus) = (original.sections[0].id, original.sections[1].id);
        original.variants = vec![Variant {
            id: VariantId(Id([5; 16])),
            name: "Sunday".into(),
            occurrences: [verse, chorus, verse]
                .into_iter()
                .enumerate()
                .map(|(i, section)| Occurrence {
                    id: OccurrenceId(Id([i as u8 + 1; 16])),
                    section,
                })
                .collect(),
        }];
        let first = Repository::open(&path)
            .unwrap()
            .save_song(None, original.clone())
            .unwrap();
        let (mut cx, view) = fixture(cx, path.clone());
        cx.update(|_, cx| view.update(cx, |v, cx| v.select(first, cx)));
        wait(&mut cx, &view);

        // Outside the lyrics (title, a label) Ctrl+Enter changes nothing.
        field(&mut cx, &view, 0, "Split hymn");
        cx.simulate_keystrokes("ctrl-enter");
        caret(&mut cx, &view, 0, LABEL, 0);
        cx.simulate_keystrokes("ctrl-enter");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), original);
        assert!(view.read_with(&cx, |v, _| v.status.contains("cursor in the lyrics")));

        // Caret at the start of "Line two".
        caret(&mut cx, &view, 0, LYRICS, 10);
        cx.simulate_keystrokes("ctrl-enter");
        let split = view.read_with(&cx, |v, cx| v.current(cx));
        let labels: Vec<_> = split.sections.iter().map(|s| s.label.as_str()).collect();
        let lyrics: Vec<_> = split.sections.iter().map(|s| s.lyrics.as_str()).collect();
        assert_eq!(labels, ["Verse 1", "", "Chorus"]);
        assert_eq!(lyrics, ["Line one", "Line two\nLine three", "Refrain"]);
        let new = split.sections[1].id;
        assert!(![verse, chorus].contains(&new));
        let order: Vec<_> = split.variants[0]
            .occurrences
            .iter()
            .map(|o| o.section)
            .collect();
        assert_eq!(order, [verse, new, chorus, verse, new]);
        assert_eq!(
            sela::slides::slides(&split)
                .iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>(),
            [
                "Line one",
                "Line two\nLine three",
                "Refrain",
                "Line one",
                "Line two\nLine three"
            ]
        );
        assert_eq!(view.read_with(&cx, |v, _| v.section), 1);
        assert_eq!(focused(&mut cx, &view), Some((1, LYRICS)));
        assert_eq!(
            cell(&cx, &view, 1, LYRICS).read_with(&cx, |c, _| c.selection()),
            0..0
        );
        // The unlabeled slide joins Verse 1's group; Chorus starts its own.
        assert_eq!(groups(labels.iter().copied()), [0..2, 2..3]);

        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), original);
        assert_eq!(view.read_with(&cx, |v, _| v.section), 0);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), split);
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let saved = view.read_with(&cx, |v, _| v.version.unwrap());
        assert_eq!(Repository::open(&path).unwrap().song(saved).unwrap(), split);

        // Backspace at the start of the unlabeled slide joins it back.
        caret(&mut cx, &view, 1, LYRICS, 0);
        cx.simulate_keystrokes("backspace");
        let joined = view.read_with(&cx, |v, cx| v.current(cx));
        assert_eq!(joined.sections.len(), 2);
        assert_eq!(joined.sections[0].lyrics, "Line one\nLine two\nLine three");
        assert_eq!(joined.variants, original.variants);
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        assert_eq!(
            cell(&cx, &view, 0, LYRICS).read_with(&cx, |c, _| c.selection()),
            8..8
        );
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), split);
        // A labeled slide is never joined; Backspace only leaves its lyrics.
        caret(&mut cx, &view, 2, LYRICS, 0);
        cx.simulate_keystrokes("backspace");
        assert_eq!(focused(&mut cx, &view), Some((2, LABEL)));
        cx.simulate_keystrokes("home backspace");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), split);

        // At the 128-section limit nothing is split and no undo step is added.
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                let mut full = v.current(cx);
                full.variants.clear();
                while full.sections.len() < 128 {
                    full.sections.push(Section {
                        elements: Default::default(),
                        id: SectionId::allocate(),
                        label: "Filler".into(),
                        lyrics: String::new(),
                        format: Default::default(),
                        background: None,
                    });
                }
                v.begin(full, None, cx);
            })
        });
        let full = view.read_with(&cx, |v, cx| v.current(cx));
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.simulate_keystrokes("ctrl-enter");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), full);
        assert!(view.read_with(&cx, |v, _| v.history.undo.is_empty()
            && v.status.contains("limits")));
    }

    #[gpui::test]
    fn words_cells_navigate_and_new_song_focuses_first_label(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        action(&mut cx, &view, 0);
        cx.run_until_parked();
        assert_eq!(focused(&mut cx, &view), Some((0, LABEL)));
        cx.simulate_input("Verse 1");
        cx.simulate_keystrokes("enter");
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        cx.simulate_input("Line one");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("Line two");
        // Enter is a line break, not a split (EW8-OBS-023).
        cx.simulate_keystrokes("enter enter");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx).sections.len()), 1);
        cx.simulate_input("after blank");
        cx.simulate_keystrokes("ctrl-enter");
        cx.simulate_input("Second");
        cx.simulate_keystrokes("up");
        assert_eq!(focused(&mut cx, &view), Some((1, LABEL)));
        cx.simulate_input("Chorus");
        cx.simulate_keystrokes("up");
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        cx.simulate_keystrokes("down");
        assert_eq!(focused(&mut cx, &view), Some((1, LABEL)));
        cx.simulate_keystrokes("down");
        assert_eq!(focused(&mut cx, &view), Some((1, LYRICS)));
        let song = view.read_with(&cx, |v, cx| v.current(cx));
        let parts: Vec<_> = song
            .sections
            .iter()
            .map(|s| (s.label.as_str(), s.lyrics.as_str()))
            .collect();
        assert_eq!(
            parts,
            [
                ("Verse 1", "Line one\nLine two\n\nafter blank"),
                ("Chorus", "Second")
            ]
        );
        assert_eq!(view.read_with(&cx, |v, _| v.section), 1);
        cx.simulate_keystrokes("ctrl-z");
        let label = view.read_with(&cx, |v, cx| v.current(cx).sections[1].label.clone());
        assert!(label.len() < 6 && "Chorus".starts_with(&label));
        // Title lives in the toolbar and names the window.
        edit(&mut cx, &view, 0, "Amazing");
        cx.run_until_parked();
        assert_eq!(view.read_with(&cx, |v, _| v.title.clone()), "Amazing");
    }

    #[test]
    fn label_kinds_and_groups_follow_observed_palette() {
        assert_eq!(kind("Verse 2"), kind("etsaer"));
        assert_eq!(kind("Chorus"), kind("Pre-Chorus"));
        assert_eq!(kind("Bridge"), kind("tag"));
        assert_ne!(kind("Chorus"), kind("Verse"));
        assert_ne!(kind("Bridge"), kind("Chorus"));
        assert_ne!(kind("Ending"), kind("Intro"));
        assert_ne!(kind(""), kind("etsaer"));
        assert_eq!(kind("Ending").ink, theme::color(0x511c1c, 0xf4c8c5));
        assert_eq!(kind("Intro").ink, theme::color(0x315b46, 0xbfe7d1));
        assert_eq!(groups(["", "", "Chorus", "", "Tag"]), [0..2, 2..4, 4..5]);
        assert_eq!(groups(["Verse", "Chorus"]), [0..1, 1..2]);
        assert!(groups([]).is_empty());
    }

    fn slide(text: &str) -> sela::slides::Slide {
        sela::slides::Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: text.into(),
            format: Default::default(),
            background: None,
        }
    }

    #[test]
    fn preview_matches_audience_raster_and_rejects_unshowable_text() {
        let ink = |image: &RenderImage, channel: usize| {
            image
                .as_bytes(0)
                .unwrap()
                .chunks(4)
                .filter(|p| p[channel] > 128)
                .count()
        };
        let blank = render_preview(&slide(""), &Backdrops::new(None))
            .image
            .unwrap();
        assert_eq!(ink(&blank, 0), 0);
        let text = render_preview(&slide("Amazing grace\nhow sweet"), &Backdrops::new(None))
            .image
            .unwrap();
        let size = text.size(0);
        assert_eq!((size.width.0, size.height.0), (1280, 720));
        assert!(ink(&text, 0) > 1000);
        // Styled previews blend the format's color: yellow text has green
        // and red ink but no blue.
        let styled = sela::slides::Slide {
            format: sela::format::SlideFormat {
                bold: Some(true),
                color: Some([255, 255, 0]),
                ..Default::default()
            },
            ..slide("Amazing grace\nhow sweet")
        };
        let yellow = render_preview(&styled, &Backdrops::new(None))
            .image
            .unwrap();
        assert_eq!(ink(&yellow, 0), 0, "yellow fill has no blue");
        assert!(ink(&yellow, 1) > 1000, "yellow fill has green");
        assert!(
            render_preview(&slide("\u{e000}"), &Backdrops::new(None))
                .image
                .is_none(),
            "missing glyph"
        );
        // The fitted size is reported in 1080-reference px; a fixed size
        // round-trips through the 720-high preview.
        assert_eq!(
            render_preview(&slide(""), &Backdrops::new(None)).fitted,
            None
        );
        let fitted = render_preview(&slide("Amazing grace\nhow sweet"), &Backdrops::new(None))
            .fitted
            .unwrap();
        assert!(fitted > 40, "{fitted}");
        let fixed = sela::slides::Slide {
            format: sela::format::SlideFormat {
                size: Some(sela::format::Size::Fixed(78)),
                ..Default::default()
            },
            ..slide("Amazing grace")
        };
        assert_eq!(
            render_preview(&fixed, &Backdrops::new(None)).fitted,
            Some(78)
        );
    }

    #[gpui::test]
    fn preview_follows_the_caret_slide_off_thread(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        type_cell(&mut cx, &view, 0, LYRICS, "First slide");
        action(&mut cx, &view, 7);
        type_cell(&mut cx, &view, 1, LYRICS, "");
        cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_preview(cx)));
        cx.run_until_parked();
        assert!(view.read_with(&cx, |v, _| {
            v.preview
                .as_ref()
                .is_some_and(|p| p.key.0.is_empty() && p.image.is_some())
        }));
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_preview(cx)));
        cx.run_until_parked();
        assert!(view.read_with(&cx, |v, _| {
            v.preview_task.is_none()
                && v.preview
                    .as_ref()
                    .is_some_and(|p| p.key.0 == "First slide" && p.image.is_some())
        }));
        type_cell(&mut cx, &view, 0, LYRICS, "\u{e000}");
        cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_preview(cx)));
        cx.run_until_parked();
        assert!(view.read_with(&cx, |v, _| {
            v.preview.as_ref().is_some_and(|p| p.image.is_none())
        }));
    }

    #[gpui::test]
    fn preview_warns_when_the_named_family_falls_back(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut repository = Repository::open(&path).unwrap();
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Fallback Hymn".into(),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections: vec![Section {
                        elements: Default::default(),
                        id: SectionId::allocate(),
                        label: "Verse 1".into(),
                        lyrics: "Falling back line".into(),
                        format: sela::format::SlideFormat {
                            font: Some("Sela Missing Family".into()),
                            ..Default::default()
                        },
                        background: None,
                    }],
                    master: None,
                    looping: false,
                },
            )
            .unwrap();
        let (mut cx, view) = fixture(cx, path);
        let version = view.read_with(&cx, |v, _| v.catalog[0].0);
        cx.update(|_, cx| view.update(cx, |v, cx| v.select(version, cx)));
        wait(&mut cx, &view);
        cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_preview(cx)));
        cx.run_until_parked();
        // The bundled fallback still renders, and the warning names the
        // family and the fallback (M1-05g2b).
        assert!(view.read_with(&cx, |v, _| {
            v.preview.as_ref().is_some_and(|p| {
                p.image.is_some()
                    && p.warning.as_deref().is_some_and(|w| {
                        w.contains("Sela Missing Family") && w.contains("DejaVu Sans")
                    })
            })
        }));
    }

    /// A solid PNG in the profile's images folder, pinned by hash.
    fn profile_image(
        profile: &std::path::Path,
        name: &str,
        width: u32,
        height: u32,
        rgb: [u8; 3],
    ) -> ImageRef {
        use sha2::Digest;
        let images = sela::images::images_dir(profile);
        std::fs::create_dir_all(&images).unwrap();
        let [r, g, b] = rgb;
        image::RgbaImage::from_pixel(width, height, image::Rgba([r, g, b, 255]))
            .save(images.join(name))
            .unwrap();
        let bytes = std::fs::read(images.join(name)).unwrap();
        ImageRef {
            name: name.into(),
            sha256: sha2::Sha256::digest(&bytes).into(),
        }
    }

    /// RGB at (x, y) of a BGRA preview raster.
    fn rgb_at(image: &RenderImage, x: usize, y: usize) -> [u8; 3] {
        let bytes = image.as_bytes(0).unwrap();
        let at = (y * PREVIEW.width as usize + x) * 4;
        [bytes[at + 2], bytes[at + 1], bytes[at]]
    }

    #[test]
    fn preview_composites_over_the_fitted_image_or_substitutes_black() {
        use sela::background::Background;
        let dir = tempfile::tempdir().unwrap();
        let blue = [30, 110, 210];
        // 4:1, so Maintain letterboxes top and bottom on the 16:9 preview.
        let wide = profile_image(dir.path(), "wide.png", 400, 100, blue);
        let backdrops = Backdrops::new(Some(dir.path().into()));
        let with = |background| sela::slides::Slide {
            background: Some(background),
            ..slide("Amazing grace")
        };
        let zoom = render_preview(&with(Background::image(wide.clone())), &backdrops);
        assert_eq!(zoom.warning, None);
        let image = zoom.image.unwrap();
        assert_eq!(rgb_at(&image, 2, 2), blue, "Zoom covers the corner");
        assert!(
            image
                .as_bytes(0)
                .unwrap()
                .chunks(4)
                .any(|p| p[..3] == [255; 3]),
            "white text over the image"
        );
        let maintain = Background {
            aspect: Aspect::Maintain,
            ..Background::image(wide.clone())
        };
        let image = render_preview(&with(maintain), &backdrops).image.unwrap();
        assert_eq!(rgb_at(&image, 2, 2), [0; 3], "black bar");
        assert_eq!(rgb_at(&image, 2, 360), blue, "image between the bars");
        assert_eq!(backdrops.fitted.lock().unwrap().len(), 2);

        let missing = ImageRef {
            name: "gone.png".into(),
            ..wide.clone()
        };
        let preview = render_preview(&with(Background::image(missing)), &backdrops);
        assert_eq!(rgb_at(&preview.image.unwrap(), 2, 2), [0; 3]);
        assert_eq!(
            preview.warning.as_deref(),
            Some("Background image ‘gone.png’ is missing; showing black")
        );
        let red = render_preview(&with(Background::color([200, 0, 0])), &backdrops);
        assert_eq!(rgb_at(&red.image.unwrap(), 2, 2), [200, 0, 0]);
        // Without a profile folder no image can be found.
        let none = render_preview(&with(Background::image(wide)), &Backdrops::new(None));
        assert!(none.warning.unwrap().contains("is missing"));
        // Thumbnails composite over the same background.
        let thumbnail = render_thumbnail(&with(Background::color(blue)), &backdrops).unwrap();
        assert_eq!(
            thumbnail.as_bytes(0).unwrap()[..3],
            [blue[2], blue[1], blue[0]]
        );
    }

    #[test]
    fn editor_backdrops_keep_at_most_four_fitted_images() {
        let dir = tempfile::tempdir().unwrap();
        let backdrops = Backdrops::new(Some(dir.path().into()));
        for n in 0..6u8 {
            let image = profile_image(dir.path(), &format!("{n}.png"), 16, 9, [n, n, n]);
            let slide = sela::slides::Slide {
                background: Some(sela::background::Background::image(image)),
                ..slide("")
            };
            assert_eq!(backdrops.prepare(&slide).1, None);
        }
        let fitted = backdrops.fitted.lock().unwrap();
        assert_eq!(fitted.len(), BACKDROPS);
        assert_eq!(fitted.front().unwrap().0.0.name, "2.png", "oldest evicted");
        assert!(fitted.iter().all(|(_, rgba)| rgba.len() == 1280 * 720 * 4));
    }

    #[test]
    fn thumbnail_is_the_preview_box_filtered() {
        let text = slide("Amazing grace\nhow sweet the sound");
        let (full, small) = (
            render_preview(&text, &Backdrops::new(None)).image.unwrap(),
            render_thumbnail(&text, &Backdrops::new(None)).unwrap(),
        );
        let size = small.size(0);
        assert_eq!((size.width.0, size.height.0), (320, 180));
        let sum = |image: &RenderImage| {
            image
                .as_bytes(0)
                .unwrap()
                .chunks(4)
                .map(|p| u64::from(p[1]))
                .sum::<u64>()
        };
        let (full, small) = (sum(&full), sum(&small) * 16);
        assert!(small > 0);
        assert!(full.abs_diff(small) * 200 < full, "{full} vs {small}");
        assert!(render_thumbnail(&slide("\u{e000}"), &Backdrops::new(None)).is_none());
    }

    #[gpui::test]
    fn slides_tab_thumbnails_render_off_thread_and_prune_edits(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        type_cell(&mut cx, &view, 0, LYRICS, "First");
        action(&mut cx, &view, 7);
        type_cell(&mut cx, &view, 1, LYRICS, "Second");
        let fill = |cx: &mut VisualTestContext| {
            for _ in 0..4 {
                cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_thumbnails(cx)));
                cx.run_until_parked();
            }
        };
        let keys = |cx: &mut VisualTestContext| {
            view.read_with(cx, |v, _| {
                let mut keys: Vec<_> = v
                    .thumbnails
                    .iter()
                    .map(|(k, i)| (k.0.clone(), i.is_some()))
                    .collect();
                keys.sort();
                keys
            })
        };
        fill(&mut cx);
        assert!(keys(&mut cx).is_empty(), "Words tab renders no thumbnails");
        action(&mut cx, &view, 17);
        fill(&mut cx);
        assert_eq!(
            keys(&mut cx),
            [("First".into(), true), ("Second".into(), true)]
        );
        cx.simulate_keystrokes("tab");
        action(&mut cx, &view, 14);
        type_cell(&mut cx, &view, 0, LYRICS, "\u{e000}");
        fill(&mut cx);
        // The last one of each slide stays until the tab draws the new one.
        assert_eq!(
            keys(&mut cx),
            [("First".into(), true), ("Second".into(), true)]
        );
        assert!(view.read_with(&cx, |v, _| v.thumbnail_task.is_none()));
        action(&mut cx, &view, 17);
        fill(&mut cx);
        assert_eq!(
            keys(&mut cx),
            [("Second".into(), true), ("\u{e000}".into(), false)]
        );
        // + in the Slides tab focuses the new thumbnail, so Ctrl+Z still
        // reaches the editor.
        action(&mut cx, &view, 7);
        assert!(cx.update(|w, cx| view.read(cx).section_focus[2].is_focused(w)));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, _| v.draft.sections.len()), 2);
        assert!(cx.update(|w, cx| {
            let v = view.read(cx);
            v.section == 0 && v.section_focus[0].is_focused(w)
        }));
    }

    #[gpui::test]
    fn editor_modes_section_selection_and_ok_failure_retain_document(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        assert!(view.read_with(&cx, |v, _| !v.inspector && !v.show_catalog && !v.slides));
        action(&mut cx, &view, 15);
        assert!(view.read_with(&cx, |v, _| v.pending.is_none()
            && !v.committed_close
            && !v.close_after_save
            && v.status.contains("title")));
        edit(&mut cx, &view, 0, "Original mode fixture");
        type_cell(&mut cx, &view, 0, LYRICS, "Asymmetric first line");
        action(&mut cx, &view, 7);
        type_cell(&mut cx, &view, 1, LYRICS, "Distinct second section");
        let count = view.read_with(&cx, |v, _| v.history.undo.len());
        action(&mut cx, &view, 17);
        action(&mut cx, &view, 12);
        action(&mut cx, &view, 13);
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(0, w, cx)));
        assert_eq!(view.read_with(&cx, |v, _| v.section), 0);
        assert_eq!(view.read_with(&cx, |v, _| v.history.undo.len()), count);
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).sections[0].lyrics.clone()),
            "Asymmetric first line"
        );
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let mut other = Repository::open(&path).unwrap();
        let mut song = other.song(version).unwrap();
        song.title = "Other writer".into();
        other.save_song(Some(version), song).unwrap();
        edit(&mut cx, &view, 0, "Retained conflict draft");
        action(&mut cx, &view, 15);
        assert!(view.read_with(&cx, |v, _| v.close_after_save && !v.committed_close));
        action(&mut cx, &view, 16);
        assert!(view.read_with(&cx, |v, _| v.pending.is_some()));
        wait(&mut cx, &view);
        assert!(view.read_with(&cx, |v, cx| !v.committed_close
            && !v.close_after_save
            && v.dirty(cx)
            && v.status.starts_with("Changed elsewhere")
            && v.current(cx).title == "Retained conflict draft"));
    }

    #[gpui::test]
    fn pending_operations_reject_native_edits_before_redraw(cx: &mut TestAppContext) {
        for operation in ["ok", "load", "delete", "failed-save"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("library.sqlite");
            let mut repo = Repository::open(&path).unwrap();
            let mut original = blank();
            original.title = "Original".into();
            original.sections[0].lyrics = "Original verse".into();
            let first = repo.save_song(None, original.clone()).unwrap();
            let mut other = original.clone();
            other.title = "Different load target".into();
            let second = repo.save_song(None, other.clone()).unwrap();
            let (mut cx, view) = fixture(cx, path);
            cx.update(|_, cx| view.update(cx, |v, cx| v.select(first, cx)));
            wait(&mut cx, &view);
            if operation == "failed-save" {
                repo.save_song(Some(first), other.clone()).unwrap();
            }
            let input = cell(&cx, &view, 0, LYRICS);
            // One update: no redraw can detach the old input handler between
            // submission and the direct native replacement/preedit callbacks.
            cx.update(|w, cx| {
                view.update(cx, |v, cx| match operation {
                    "load" => v.select(second, cx),
                    "delete" => {
                        v.action(3, w, cx);
                        v.action(3, w, cx);
                    }
                    _ => v.action(15, w, cx),
                });
                let history = view.read(cx).history.undo.len();
                let edits = input.read(cx).edit_count();
                input.update(cx, |f, cx| {
                    f.replace_text_in_range(Some(0..0), "Late commit", w, cx);
                    f.replace_and_mark_text_in_range(Some(0..0), "Late preedit", Some(0..2), w, cx);
                });
                assert_eq!(input.read(cx).text(), "Original verse", "{operation}");
                assert_eq!(input.read(cx).edit_count(), edits);
                assert_eq!(view.read(cx).history.undo.len(), history);
                let deadline = std::time::Instant::now() + Duration::from_secs(5);
                while view.read(cx).pending.is_some() {
                    view.update(cx, |v, cx| v.poll(cx));
                    assert!(std::time::Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(1));
                }
                let expected = match operation {
                    "load" => other.clone(),
                    "delete" => view.read(cx).baseline.clone(),
                    _ => original.clone(),
                };
                assert_eq!(view.read(cx).current(cx), expected);
                assert_eq!(view.read(cx).committed_close, operation == "ok");
                // Completion-to-close also has no redraw yet. Other terminal
                // replies, including storage errors, must re-enable editing.
                let input = view.read(cx).cells[0][LYRICS].clone();
                input.update(cx, |f, cx| {
                    f.replace_text_in_range(Some(0..0), "After", w, cx)
                });
                if operation == "ok" {
                    view.update(cx, |v, cx| {
                        v.history(false, w, cx);
                        v.action(7, w, cx);
                    });
                    assert_eq!(view.read(cx).current(cx), original);
                    assert_eq!(repo.song(view.read(cx).version.unwrap()).unwrap(), original);
                } else {
                    assert!(input.read(cx).text().starts_with("After"));
                    assert!(view.read(cx).dirty(cx));
                }
            });
        }
    }

    #[gpui::test]
    fn ok_requires_current_document_to_match_saved_snapshot(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        edit(&mut cx, &view, 0, "Submitted title");
        cx.update(|w, cx| {
            view.update(cx, |v, cx| v.action(15, w, cx));
            // Deliberately bypass the native input lock via programmatic load:
            // auto-close still must independently compare with the saved snapshot.
            let title = view.read(cx).fields[0].clone();
            title
                .update(cx, |f, cx| f.set_text("Newer title", cx))
                .unwrap();
        });
        wait(&mut cx, &view);
        assert!(view.read_with(&cx, |v, cx| !v.committed_close
            && !v.close_after_save
            && v.dirty(cx)
            && v.baseline.title == "Submitted title"
            && v.current(cx).title == "Newer title"));
        edit(&mut cx, &view, 0, "Still editable");
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).title),
            "Still editable"
        );
    }

    #[gpui::test]
    fn blank_title_slide_selection_preserves_draft_but_cannot_save(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        edit(&mut cx, &view, 0, "   ");
        type_cell(&mut cx, &view, 0, LYRICS, "First section");
        action(&mut cx, &view, 7);
        type_cell(&mut cx, &view, 1, LYRICS, "Second section");
        let draft = view.read_with(&cx, |v, cx| v.current(cx));
        let count = view.read_with(&cx, |v, _| v.history.undo.len());
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(0, w, cx)));
        assert_eq!(view.read_with(&cx, |v, _| v.section), 0);
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), draft);
        assert_eq!(view.read_with(&cx, |v, _| v.history.undo.len()), count);
        action(&mut cx, &view, 15);
        assert!(view.read_with(&cx, |v, _| v.pending.is_none()
            && !v.committed_close
            && v.version.is_none()
            && v.status.contains("title")));
    }

    #[gpui::test]
    fn chronological_document_history_across_cells_and_structures(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        edit(&mut cx, &view, 0, "Café 😀");
        type_cell(&mut cx, &view, 0, LYRICS, "First e\u{301}\r\n\n");
        let first = view.read_with(&cx, |v, cx| v.current(cx));
        action(&mut cx, &view, 7);
        type_cell(&mut cx, &view, 1, LABEL, "Chorus B");
        type_cell(&mut cx, &view, 1, LYRICS, "Second asymmetric 😀\nlast");
        let two = view.read_with(&cx, |v, cx| v.current(cx));
        let count = view.read_with(&cx, |v, _| v.history.undo.len());
        // Caret moves and slide selection are not document steps.
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.simulate_keystrokes("right shift-right");
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(1, w, cx)));
        assert_eq!(view.read_with(&cx, |v, _| v.history.undo.len()), count);
        type_cell(&mut cx, &view, 0, LYRICS, "First changed");
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(0, w, cx)));
        action(&mut cx, &view, 8);
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).sections[0].clone()),
            two.sections[1]
        );
        // Toolbar Undo/Redo and the shortcut resolve the same document history.
        cx.update(|w, cx| view.read(cx).buttons[8].clone().focus(w, cx));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx).sections.len()), 2);
        action(&mut cx, &view, 5);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), two);
        assert_eq!(
            view.read_with(&cx, |v, _| v.section),
            0,
            "slide of the undone edit"
        );
        action(&mut cx, &view, 6);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx).sections.len()), 1);
        cx.simulate_keystrokes("ctrl-z ctrl-z ctrl-z ctrl-z ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), first);
        edit(&mut cx, &view, 1, "Branch author");
        assert!(view.read_with(&cx, |v, _| v.history.redo.is_empty()));
        cx.simulate_keystrokes("ctrl-z");
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).authors),
            "Branch author"
        );
        action(&mut cx, &view, 4);
        assert!(view.read_with(&cx, |v, _| v.history.undo.is_empty()
            && v.history.redo.is_empty()));
    }

    #[gpui::test]
    fn save_duplicate_undo_keep_baseline_version_and_failed_save_history(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        edit(&mut cx, &view, 0, "Saved title");
        type_cell(&mut cx, &view, 0, LYRICS, "Saved lyrics");
        action(&mut cx, &view, 1);
        // Busy undo cannot modify an in-flight payload.
        cx.simulate_keystrokes("ctrl-z");
        wait(&mut cx, &view);
        let saved = view.read_with(&cx, |v, _| v.version.unwrap());
        cx.simulate_keystrokes("ctrl-z");
        assert!(view.read_with(&cx, |v, cx| v.dirty(cx)
            && v.version == Some(saved)
            && v.baseline.sections[0].lyrics == "Saved lyrics"));
        cx.update(|_, cx| view.update(cx, |v, cx| assert!(!v.may_close(cx))));
        cx.simulate_keystrokes("ctrl-shift-z");
        assert!(!view.read_with(&cx, |v, cx| v.dirty(cx)));
        // Saving from an undone position must preserve the future branch.
        cx.simulate_keystrokes("ctrl-z");
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let undone_saved = view.read_with(&cx, |v, _| v.version.unwrap());
        assert_eq!(view.read_with(&cx, |v, _| v.history.redo.len()), 1);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert!(view.read_with(&cx, |v, cx| v.dirty(cx) && v.version == Some(undone_saved)));
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        action(&mut cx, &view, 2);
        wait(&mut cx, &view);
        let duplicate = view.read_with(&cx, |v, _| v.version.unwrap());
        assert_ne!(duplicate.id, saved.id);
        cx.simulate_keystrokes("ctrl-z");
        assert!(view.read_with(&cx, |v, cx| v.dirty(cx) && v.version == Some(duplicate)));
        cx.simulate_keystrokes("ctrl-shift-z");
        let mut other = Repository::open(&path).unwrap();
        let baseline = other.song(duplicate).unwrap();
        other.save_song(Some(duplicate), baseline.clone()).unwrap();
        type_cell(&mut cx, &view, 0, LYRICS, "Conflict draft");
        let before = view.read_with(&cx, |v, _| v.history.undo.len());
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        assert_eq!(view.read_with(&cx, |v, _| v.history.undo.len()), before);
        assert!(
            view.read_with(&cx, |v, _| v.status.starts_with("Changed elsewhere")
                && v.baseline == baseline
                && v.version == Some(duplicate))
        );
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), baseline);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).sections[0].lyrics.clone()),
            "Conflict draft"
        );
        // Validation failures retain both stacks too.
        edit(&mut cx, &view, 0, "");
        action(&mut cx, &view, 1);
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).title),
            "Saved title"
        );
        action(&mut cx, &view, 4);
        cx.update(|_, cx| view.update(cx, |v, cx| v.select(saved, cx)));
        wait(&mut cx, &view);
        assert!(view.read_with(&cx, |v, _| v.history.undo.is_empty()
            && v.history.redo.is_empty()));
        edit(&mut cx, &view, 1, "New boundary");
        cx.simulate_keystrokes("ctrl-z");
        action(&mut cx, &view, 0);
        assert!(view.read_with(&cx, |v, cx| v.current(cx) == v.baseline
            && v.current(cx).title.is_empty()
            && v.current(cx).sections.len() == 1
            && v.current(cx).sections[0].lyrics.is_empty()
            && v.current(cx).sections[0].id != baseline.sections[0].id
            && v.history.undo.is_empty()
            && v.history.redo.is_empty()
            && v.version.is_none()));
    }

    #[test]
    fn combined_history_count_and_byte_budget() {
        let mut history = History::default();
        for n in 0..100 {
            let mut song = blank();
            song.title = n.to_string();
            history.record(Document { song, section: 0 });
        }
        assert_eq!(history.undo.len(), HISTORY_LIMIT);
        assert_eq!(history.undo[0].song.title, "36");
        let mut song = blank();
        song.sections[0].lyrics = "😀".repeat(64 * 1024);
        for _ in 0..100 {
            history.record(Document {
                song: song.clone(),
                section: 0,
            });
        }
        assert!(history.undo.len() < HISTORY_LIMIT);
        assert!(history.undo.iter().map(Document::bytes).sum::<usize>() <= HISTORY_BYTES);
        for _ in 0..100 {
            history.step(
                Document {
                    song: song.clone(),
                    section: 0,
                },
                false,
            );
        }
        assert!(history.undo.is_empty());
        assert!(history.redo.iter().map(Document::bytes).sum::<usize>() <= HISTORY_BYTES);
        history.record(Document {
            song: blank(),
            section: 0,
        });
        assert!(history.redo.is_empty());
    }

    #[gpui::test]
    fn structural_limits_zero_sections_and_unavailable_save_are_atomic(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().to_path_buf()); // DB open fails, not a writable file.
        edit(&mut cx, &view, 0, "T");
        type_cell(&mut cx, &view, 0, LYRICS, "Retain me 😀");
        let original = view.read_with(&cx, |v, cx| v.current(cx));
        let count = view.read_with(&cx, |v, _| v.history.undo.len());
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        assert_eq!(view.read_with(&cx, |v, _| v.history.undo.len()), count);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), original);
        cx.simulate_keystrokes("ctrl-z ctrl-shift-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), original);
        cx.update(|w, cx| view.read(cx).buttons[8].clone().focus(w, cx));
        action(&mut cx, &view, 8);
        assert!(
            view.read_with(&cx, |v, cx| v.current(cx).sections.is_empty()
                && v.cells.is_empty())
        );
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), original);
        cx.simulate_keystrokes("ctrl-shift-z");
        action(&mut cx, &view, 7);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx).sections.len()), 1);

        let mut full = blank();
        full.title = "T".into();
        full.sections[0].lyrics = "x".repeat(256 * 1024 - 32);
        full.validate().unwrap();
        cx.update(|_, cx| view.update(cx, |v, cx| v.begin(full.clone(), None, cx)));
        edit(&mut cx, &view, 1, "a");
        cx.simulate_keystrokes("ctrl-z");
        let redo = view.read_with(&cx, |v, _| v.history.redo.len());
        action(&mut cx, &view, 7);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), full);
        assert_eq!(view.read_with(&cx, |v, _| v.history.redo.len()), redo);
        assert_eq!(view.read_with(&cx, |v, _| v.section), 0);
        // A rejected native edit must not become an undo entry or truncate redo.
        edit(&mut cx, &view, 0, &"😀".repeat(257));
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), full);
        assert_eq!(view.read_with(&cx, |v, _| v.history.redo.len()), redo);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx).authors), "a");

        let mut many = blank();
        many.title = "128 sections".into();
        many.sections = (0..128)
            .map(|n| Section {
                elements: Default::default(),
                id: SectionId::allocate(),
                label: n.to_string(),
                lyrics: format!("unique {n}"),
                format: Default::default(),
                background: None,
            })
            .collect();
        cx.update(|_, cx| view.update(cx, |v, cx| v.begin(many.clone(), None, cx)));
        edit(&mut cx, &view, 0, "Changed");
        cx.simulate_keystrokes("ctrl-z");
        action(&mut cx, &view, 7);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), many);
        assert_eq!(view.read_with(&cx, |v, _| v.history.redo.len()), 1);
    }

    #[gpui::test]
    fn save_reopen_sections_duplicate_and_close_guard(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        edit(&mut cx, &view, 0, "Original Café");
        edit(&mut cx, &view, 1, "Original author");
        type_cell(&mut cx, &view, 0, LYRICS, "First\r\nline e\u{301}\n");
        action(&mut cx, &view, 7);
        type_cell(&mut cx, &view, 1, LABEL, "Chorus");
        type_cell(&mut cx, &view, 1, LYRICS, "Different second section");
        cx.simulate_keystrokes("ctrl-s");
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                assert!(!v.may_close(cx), "pending save must not be abandoned")
            })
        });
        wait(&mut cx, &view);
        let first = view.read_with(&cx, |v, cx| {
            assert!(!v.dirty(cx));
            v.version.unwrap()
        });
        let repo = Repository::open(&path).unwrap();
        let saved = repo.song(first).unwrap();
        assert_eq!(saved.title, "Original Café");
        assert_eq!(
            saved.sections,
            vec![
                Section {
                    elements: Default::default(),
                    id: saved.sections[0].id,
                    label: String::new(),
                    lyrics: "First\r\nline e\u{301}\n".into(),
                    format: Default::default(),
                    background: None,
                },
                Section {
                    elements: Default::default(),
                    id: saved.sections[1].id,
                    label: "Chorus".into(),
                    lyrics: "Different second section".into(),
                    format: Default::default(),
                    background: None,
                },
            ]
        );
        edit(&mut cx, &view, 0, "Unsaved");
        cx.simulate_keystrokes("ctrl-q");
        assert!(view.read_with(&cx, |v, _| v.confirm_close));
        action(&mut cx, &view, 0);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx).title), "Unsaved");
        action(&mut cx, &view, 4);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), saved);
        action(&mut cx, &view, 2);
        wait(&mut cx, &view);
        let duplicate = view.read_with(&cx, |v, _| v.version.unwrap());
        assert_ne!(first.id, duplicate.id);
        assert_eq!(repo.song(duplicate).unwrap(), saved);
        action(&mut cx, &view, 3);
        assert_eq!(
            repo.catalog(None).unwrap().len(),
            2,
            "delete requires confirmation"
        );
        action(&mut cx, &view, 3);
        wait(&mut cx, &view);
        assert_eq!(repo.heads(false, None).unwrap(), vec![first]);
        assert_eq!(
            repo.song(duplicate).unwrap(),
            saved,
            "historical content retained"
        );
        assert!(view.read_with(&cx, |v, _| v.history.undo.is_empty()
            && v.history.redo.is_empty()));
    }

    #[gpui::test]
    fn stale_write_and_invalid_load_keep_the_editable_draft(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        field(&mut cx, &view, 0, "Shared original");
        cx.simulate_keystrokes("ctrl-s");
        wait(&mut cx, &view);
        let original = view.read_with(&cx, |v, _| v.version.unwrap());
        let mut other = Repository::open(&path).unwrap();
        let mut latest = other.song(original).unwrap();
        latest.title = "Other writer".into();
        let newer = other.save_song(Some(original), latest.clone()).unwrap();
        field(&mut cx, &view, 0, "My unsaved edit");
        cx.simulate_keystrokes("ctrl-s");
        wait(&mut cx, &view);
        assert!(view.read_with(&cx, |v, cx| v.dirty(cx)
            && v.status.starts_with("Changed elsewhere")));
        assert_eq!(other.song(newer).unwrap(), latest);
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).title),
            "My unsaved edit"
        );
        action(&mut cx, &view, 4);
        edit(&mut cx, &view, 1, "Future author");
        cx.simulate_keystrokes("ctrl-z");
        latest.authors = "metadata\nnot supported by this editor".into();
        let incompatible = other.save_song(None, latest).unwrap();
        cx.update(|_, cx| view.update(cx, |v, cx| v.select(incompatible, cx)));
        wait(&mut cx, &view);
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).title),
            "Shared original"
        );
        assert!(view.read_with(&cx, |v, _| v.status.contains("Original unchanged")));
        assert_eq!(view.read_with(&cx, |v, _| v.history.redo.len()), 1);
        // Pending load hid fields; restore a rendered contextual focus explicitly.
        cx.update(|w, cx| view.read(cx).focus.clone().focus(w, cx));
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(
            view.read_with(&cx, |v, cx| v.current(cx).authors),
            "Future author"
        );
    }

    /// Two slides, the caret in slide 1's lyrics, the Format pane open.
    fn format_fixture(
        cx: &mut TestAppContext,
        path: PathBuf,
    ) -> (VisualTestContext, Entity<Library>) {
        let (mut cx, view) = fixture(cx, path);
        cx.simulate_resize(size(px(1400.), px(900.)));
        field(&mut cx, &view, 0, "Formatted");
        type_cell(&mut cx, &view, 0, LYRICS, "One");
        action(&mut cx, &view, 7);
        type_cell(&mut cx, &view, 1, LYRICS, "Two");
        caret(&mut cx, &view, 0, LYRICS, 0);
        action(&mut cx, &view, 18);
        cx.run_until_parked();
        (cx, view)
    }
    pub(super) fn click(cx: &mut VisualTestContext, selector: &str) {
        let bounds = cx
            .debug_bounds(Box::leak(selector.to_owned().into_boxed_str()))
            .unwrap_or_else(|| panic!("{selector} is not rendered"));
        cx.simulate_click(bounds.center(), Default::default());
        cx.run_until_parked();
    }
    fn formats(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<sela::format::SlideFormat> {
        view.read_with(cx, |v, _| {
            v.draft.sections.iter().map(|s| s.format.clone()).collect()
        })
    }
    fn undo_len(cx: &VisualTestContext, view: &Entity<Library>) -> usize {
        view.read_with(cx, |v, _| v.history.undo.len())
    }

    #[gpui::test]
    fn format_pane_applies_to_the_caret_slide_as_one_undo_step(cx: &mut TestAppContext) {
        use format_pane::OUTLINE;
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = format_fixture(cx, dir.path().join("library.sqlite"));
        let count = undo_len(&cx, &view);
        click(&mut cx, "format-Bold");
        let f = formats(&cx, &view);
        assert_eq!((f[0].bold, f[1].bold), (Some(true), None));
        assert_eq!(undo_len(&cx, &view), count + 1);
        // Pane buttons keep the caret in Words (EW8-OBS-035).
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(formats(&cx, &view)[0].bold, None);
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(formats(&cx, &view)[0].bold, Some(true));

        click(&mut cx, "format-OutlineType");
        assert!(view.read_with(&cx, |v, _| v.pane.menu.is_some()));
        // Center and Inner are listed but unavailable.
        click(&mut cx, "format-menu-2");
        assert_eq!(formats(&cx, &view)[0].outline, None);
        click(&mut cx, "format-menu-1");
        assert_eq!(formats(&cx, &view)[0].outline, Some(OUTLINE));
        assert!(view.read_with(&cx, |v, _| v.pane.menu.is_none()));
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));

        // The pane follows the caret slide.
        caret(&mut cx, &view, 1, LYRICS, 0);
        click(&mut cx, "format-Right");
        let f = formats(&cx, &view);
        assert_eq!(
            (f[0].align, f[1].align),
            (None, Some(sela::format::Align::Right))
        );
        assert_eq!(f[1].bold, None);

        // Nothing applies while storage work is pending.
        view.update(&mut cx, |v, _| v.pending = Some(Pending::Catalog));
        let before = formats(&cx, &view);
        cx.update(|_, cx| view.update(cx, |v, cx| v.toggle_style(format_pane::Ctl::Bold, cx)));
        assert_eq!(formats(&cx, &view), before);
    }

    #[gpui::test]
    fn menus_open_by_keyboard_and_a_dismissing_click_does_not_reopen(cx: &mut TestAppContext) {
        use sela::format::Size;
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = format_fixture(cx, dir.path().join("library.sqlite"));
        let fitted = view
            .read_with(&cx, |v, cx| v.fitted(cx))
            .expect("preview landed");
        click(&mut cx, "format-Size");
        // Auto is checked; Up then Enter picks "Do not auto size text",
        // which starts from the fitted size (EW8-OBS-028).
        cx.simulate_keystrokes("up enter");
        assert_eq!(formats(&cx, &view)[0].size, Some(Size::Fixed(fitted)));
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        click(&mut cx, "format-Size");
        cx.simulate_keystrokes("escape");
        assert!(view.read_with(&cx, |v, _| v.pane.menu.is_none()));
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        click(&mut cx, "format-Size");
        click(&mut cx, "format-Size");
        assert!(view.read_with(&cx, |v, _| v.pane.menu.is_none()));
        click(&mut cx, "format-SizeUp");
        assert_eq!(
            formats(&cx, &view)[0].size,
            Some(Size::Fixed(fitted + format_pane::SIZE_STEP))
        );
    }

    #[gpui::test]
    fn number_fields_refuse_invalid_values_and_hex_sets_the_color(cx: &mut TestAppContext) {
        use sela::format::Size;
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = format_fixture(cx, dir.path().join("library.sqlite"));
        cx.update(|w, cx| view.update(cx, |v, cx| v.choose(format_pane::Menu::Size, 0, w, cx)));
        cx.run_until_parked();
        let size = formats(&cx, &view)[0].size;
        let field = view.read_with(&cx, |v, _| v.pane.nums[0].clone());
        let count = undo_len(&cx, &view);
        for bad in ["9999", "0", "big"] {
            replace(&mut cx, field.clone(), bad);
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            assert_eq!(formats(&cx, &view)[0].size, size, "{bad}");
            assert!(view.read_with(&cx, |v, _| v.status.starts_with("Size must be")));
            let Some(Size::Fixed(n)) = size else {
                unreachable!()
            };
            assert_eq!(
                field.read_with(&cx, |f, _| f.text().to_owned()),
                n.to_string()
            );
        }
        assert_eq!(undo_len(&cx, &view), count);
        replace(&mut cx, field.clone(), "40");
        cx.simulate_keystrokes("enter");
        assert_eq!(formats(&cx, &view)[0].size, Some(Size::Fixed(40)));
        // Up in the field steps the value.
        cx.simulate_keystrokes("up");
        assert_eq!(formats(&cx, &view)[0].size, Some(Size::Fixed(41)));
        assert_eq!(undo_len(&cx, &view), count + 2);

        caret(&mut cx, &view, 0, LYRICS, 0);
        click(&mut cx, "format-Color");
        let hex = view.read_with(&cx, |v, _| v.pane.hex.clone());
        assert_eq!(hex.read_with(&cx, |f, _| f.text().to_owned()), "#FFFFFF");
        replace(&mut cx, hex.clone(), "#12345g");
        cx.simulate_keystrokes("enter");
        assert_eq!(formats(&cx, &view)[0].color, None);
        assert!(view.read_with(&cx, |v, _| v.status.starts_with("Enter a color")));
        replace(&mut cx, hex, "#ff0000");
        cx.simulate_keystrokes("enter");
        assert_eq!(formats(&cx, &view)[0].color, Some([255, 0, 0]));
        assert!(view.read_with(&cx, |v, _| v.pane.menu.is_none()));
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
    }

    #[gpui::test]
    fn slider_and_dial_drags_are_one_undo_step_and_save_round_trips(cx: &mut TestAppContext) {
        use format_pane::{OUTLINE, SHADOW};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = format_fixture(cx, path.clone());
        // Disabled until Outline is on: a press changes nothing.
        let track = cx.debug_bounds("format-slider-OutlineSize").unwrap();
        cx.simulate_mouse_down(track.center(), MouseButton::Left, Default::default());
        cx.simulate_mouse_up(track.center(), MouseButton::Left, Default::default());
        assert_eq!(formats(&cx, &view)[0].outline, None);
        click(&mut cx, "format-OutlineType");
        click(&mut cx, "format-menu-1");
        let count = undo_len(&cx, &view);
        let track = cx.debug_bounds("format-slider-OutlineSize").unwrap();
        let y = track.center().y;
        cx.simulate_mouse_down(
            point(track.left(), y),
            MouseButton::Left,
            Default::default(),
        );
        assert_eq!(formats(&cx, &view)[0].outline.unwrap().size, 1);
        cx.simulate_mouse_move(track.center(), Some(MouseButton::Left), Default::default());
        cx.simulate_mouse_move(
            point(track.right() + px(80.), y),
            Some(MouseButton::Left),
            Default::default(),
        );
        assert_eq!(formats(&cx, &view)[0].outline.unwrap().size, 50, "clamped");
        cx.simulate_mouse_up(
            point(track.right() + px(80.), y),
            MouseButton::Left,
            Default::default(),
        );
        cx.run_until_parked();
        assert_eq!(
            undo_len(&cx, &view),
            count + 1,
            "one step for the whole drag"
        );
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(formats(&cx, &view)[0].outline, Some(OUTLINE));
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(formats(&cx, &view)[0].outline.unwrap().size, 50);

        click(&mut cx, "format-ShadowMode");
        click(&mut cx, "format-menu-1");
        assert_eq!(formats(&cx, &view)[0].shadow, Some(SHADOW));
        let dial = cx.debug_bounds("format-dial").unwrap();
        let up = point(dial.center().x, dial.top());
        cx.simulate_mouse_down(up, MouseButton::Left, Default::default());
        cx.simulate_mouse_up(up, MouseButton::Left, Default::default());
        cx.run_until_parked();
        assert_eq!(formats(&cx, &view)[0].shadow.unwrap().angle, 90);

        cx.simulate_keystrokes("ctrl-s");
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let saved = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(
            saved
                .sections
                .iter()
                .map(|s| s.format.clone())
                .collect::<Vec<_>>(),
            formats(&cx, &view)
        );
        assert_eq!(saved.sections[1].format, Default::default());
    }

    fn all(cx: &VisualTestContext, view: &Entity<Library>) -> bool {
        view.read_with(cx, |v, _| v.all)
    }
    fn lyrics(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<(String, String)> {
        view.read_with(cx, |v, cx| {
            v.current(cx)
                .sections
                .into_iter()
                .map(|s| (s.label, s.lyrics))
                .collect()
        })
    }
    fn wholly_selected(cx: &VisualTestContext, view: &Entity<Library>) -> bool {
        view.read_with(cx, |v, cx| {
            v.cells.iter().flatten().all(|c| {
                let c = c.read(cx);
                c.selection() == (0..c.text().len())
            })
        })
    }

    #[gpui::test]
    fn ctrl_a_selects_every_slide_and_formats_apply_to_all_in_one_step(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = format_fixture(cx, dir.path().join("library.sqlite"));
        // In a metadata field Ctrl+A stays a field selection.
        field(&mut cx, &view, 0, "Formatted");
        cx.simulate_keystrokes("ctrl-a");
        assert!(!all(&cx, &view));
        caret(&mut cx, &view, 0, LYRICS, 0);

        cx.simulate_keystrokes("ctrl-a");
        cx.run_until_parked();
        assert!(all(&cx, &view));
        assert!(wholly_selected(&cx, &view));
        // EW8-OBS-034: the caret ends in the last slide.
        assert_eq!(focused(&mut cx, &view), Some((1, LYRICS)));
        // EW8-OBS-035: the pane turns to the Slide tab; Text stays reachable.
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane.tab),
            format_pane::Tab::Slide
        );
        click(&mut cx, "format-TabText");
        assert!(all(&cx, &view), "the tab click keeps the selection");
        let count = undo_len(&cx, &view);
        click(&mut cx, "format-Bold");
        let f = formats(&cx, &view);
        assert_eq!((f[0].bold, f[1].bold), (Some(true), Some(true)));
        assert_eq!(undo_len(&cx, &view), count + 1);
        assert!(all(&cx, &view), "pane clicks keep the selection");
        assert_eq!(lyrics(&cx, &view).len(), 2);
        cx.simulate_keystrokes("ctrl-z");
        let f = formats(&cx, &view);
        assert_eq!((f[0].bold, f[1].bold), (None, None));
        assert!(!all(&cx, &view));

        // Slides tab: the thumbnail list takes Ctrl+A too; Words ends it
        // (EW8-OBS-036).
        action(&mut cx, &view, 17);
        let thumbnail = view.read_with(&cx, |v, _| v.section_focus[0].clone());
        cx.update(|w, cx| thumbnail.focus(w, cx));
        cx.simulate_keystrokes("ctrl-a");
        assert!(all(&cx, &view));
        click(&mut cx, "format-TabText");
        click(&mut cx, "format-Italic");
        let f = formats(&cx, &view);
        assert_eq!((f[0].italic, f[1].italic), (Some(true), Some(true)));
        action(&mut cx, &view, 14);
        assert!(!all(&cx, &view));
        click(&mut cx, "format-Underline");
        let f = formats(&cx, &view);
        assert_eq!(
            f.iter().filter(|f| f.underline == Some(true)).count(),
            1,
            "only the caret slide again"
        );
    }

    #[gpui::test]
    fn typing_over_the_whole_song_replaces_it_as_one_undo_step(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = format_fixture(cx, dir.path().join("library.sqlite"));
        type_cell(&mut cx, &view, 0, LABEL, "Verse 1");
        caret(&mut cx, &view, 0, LYRICS, 0);
        click(&mut cx, "format-Bold");
        let original = lyrics(&cx, &view);
        let first = view.read_with(&cx, |v, _| v.draft.sections[0].id);

        cx.simulate_keystrokes("ctrl-a ctrl-c");
        assert!(all(&cx, &view), "Copy keeps the selection");
        assert_eq!(
            cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text())),
            Some("Verse 1\nOne\n\nTwo".to_owned())
        );
        assert_eq!(lyrics(&cx, &view), original);

        let count = undo_len(&cx, &view);
        cx.simulate_input("N");
        cx.run_until_parked();
        assert_eq!(lyrics(&cx, &view), [(String::new(), "N".to_owned())]);
        view.read_with(&cx, |v, _| {
            assert_eq!(v.draft.sections[0].id, first);
            assert_eq!(v.draft.sections[0].format.bold, Some(true));
        });
        assert!(!all(&cx, &view));
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        assert_eq!(undo_len(&cx, &view), count + 1);
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(lyrics(&cx, &view), original);
        cx.simulate_keystrokes("ctrl-shift-z");
        cx.simulate_input("e");
        assert_eq!(lyrics(&cx, &view)[0].1, "Ne", "typing continues normally");
        // Keys the platform still sends to slide 2's removed cell before
        // the next paint reach the focused cell.
        cx.simulate_keystrokes("ctrl-z ctrl-z ctrl-a");
        let removed = cell(&cx, &view, 1, LYRICS);
        for text in ["N", "ew"] {
            cx.update(|w, cx| {
                removed.update(cx, |c, cx| c.replace_text_in_range(None, text, w, cx))
            });
        }
        cx.run_until_parked();
        assert_eq!(lyrics(&cx, &view), [(String::new(), "New".to_owned())]);
        for _ in 0..4 {
            if lyrics(&cx, &view).len() == 1 {
                cx.simulate_keystrokes("ctrl-z");
            }
        }
        assert_eq!(lyrics(&cx, &view), original);

        cx.simulate_keystrokes("ctrl-a backspace");
        cx.run_until_parked();
        assert_eq!(lyrics(&cx, &view), [(String::new(), String::new())]);
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(lyrics(&cx, &view), original);

        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("A\nB".into())));
        cx.simulate_keystrokes("ctrl-a ctrl-v");
        cx.run_until_parked();
        assert_eq!(lyrics(&cx, &view), [(String::new(), "A\nB".to_owned())]);
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(lyrics(&cx, &view), original);

        // Caret movement or another cell ends the selection without edits.
        cx.simulate_keystrokes("ctrl-a left");
        assert!(!all(&cx, &view));
        assert!(!wholly_selected(&cx, &view));
        cx.simulate_input("x");
        assert_eq!(lyrics(&cx, &view).len(), 2);
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(lyrics(&cx, &view), original);
        cx.simulate_keystrokes("ctrl-a");
        caret(&mut cx, &view, 0, LYRICS, 0);
        assert!(!all(&cx, &view));
        cx.simulate_keystrokes("enter");
        assert_eq!(lyrics(&cx, &view)[0].1, "\nOne");

        // Nothing applies while storage work is pending.
        cx.simulate_keystrokes("ctrl-z ctrl-a");
        view.update(&mut cx, |v, _| v.pending = Some(Pending::Catalog));
        cx.update(|w, cx| view.update(cx, |v, cx| v.replace_all("gone", w, cx)));
        assert_eq!(lyrics(&cx, &view), original);
    }

    fn backgrounds(
        cx: &VisualTestContext,
        view: &Entity<Library>,
    ) -> Vec<Option<sela::background::Background>> {
        view.read_with(cx, |v, _| {
            v.draft
                .sections
                .iter()
                .map(|s| s.background.clone())
                .collect()
        })
    }
    fn master(
        cx: &VisualTestContext,
        view: &Entity<Library>,
    ) -> Option<sela::background::Background> {
        view.read_with(cx, |v, _| v.draft.master.clone())
    }
    /// Picks a Fill ▾ row by its label.
    fn fill(cx: &mut VisualTestContext, view: &Entity<Library>, label: &str) {
        click(cx, "format-Fill");
        let row = view
            .read_with(cx, |v, cx| v.menu_rows(format_pane::Menu::Fill, cx))
            .iter()
            .position(|r| r.0 == label)
            .unwrap_or_else(|| panic!("no {label} row"));
        click(cx, &format!("format-menu-{row}"));
    }

    /// video-playback: Select Media… › Videos sets a video Media Fill that
    /// repeats, the Slide pane's Repeating turns it off as one undo step,
    /// and the song saves it (EW8-OBS-032, EW8-OBS-039, SRC-10).
    #[gpui::test]
    fn select_media_videos_sets_a_repeating_video_fill_that_saves(cx: &mut TestAppContext) {
        use sela::background::{Background, Fill};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let videos = sela::videos::videos_dir(dir.path());
        std::fs::create_dir_all(&videos).unwrap();
        std::fs::write(videos.join("Waves.mp4"), b"original wave clip bytes").unwrap();
        let pinned = sela::videos::video_ref(dir.path(), "Waves.mp4").unwrap();
        let (mut cx, view) = format_fixture(cx, path.clone());
        click(&mut cx, "format-TabSlide");
        fill(&mut cx, &view, "Media Fill");
        let count = undo_len(&cx, &view);
        click(&mut cx, "format-SelectMedia");
        cx.run_until_parked();
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane.media.names.clone()),
            Some(Ok(vec!["Waves.mp4".to_owned()]))
        );
        let rows = view.read_with(&cx, |v, cx| v.menu_rows(format_pane::Menu::Media, cx));
        assert_eq!(rows[0].0, "Waves", "named without the extension");
        // Right and Left switch the category from the keyboard.
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane.media.kind),
            format_pane::MediaKind::Images
        );
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane.media.names.clone()),
            Some(Ok(Vec::new()))
        );
        cx.simulate_keystrokes("left");
        cx.run_until_parked();
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane.media.names.clone()),
            Some(Ok(vec!["Waves.mp4".to_owned()]))
        );
        click(&mut cx, "media-item-0");
        cx.run_until_parked();
        assert_eq!(
            backgrounds(&cx, &view)[0],
            Some(Background::video(pinned.clone()))
        );
        assert!(matches!(
            backgrounds(&cx, &view)[0].as_ref().map(|b| &b.fill),
            Some(Fill::Video { repeat: true, .. })
        ));
        assert_eq!(undo_len(&cx, &view), count + 1);
        // The pane names it and offers Repeating for a video.
        cx.run_until_parked();
        assert!(cx.debug_bounds("format-repeat").is_some());
        click(&mut cx, "format-repeat");
        assert!(matches!(
            backgrounds(&cx, &view)[0].as_ref().map(|b| &b.fill),
            Some(Fill::Video { repeat: false, .. })
        ));
        assert_eq!(undo_len(&cx, &view), count + 2);
        // Media Fill again keeps the chosen video (EW keeps the current media).
        fill(&mut cx, &view, "Media Fill");
        assert!(matches!(
            backgrounds(&cx, &view)[0].as_ref().map(|b| &b.fill),
            Some(Fill::Video { repeat: false, .. })
        ));
        cx.simulate_keystrokes("ctrl-s");
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let saved = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(saved.sections[0].background, backgrounds(&cx, &view)[0]);
        assert_eq!(
            saved.sections[0]
                .background
                .as_ref()
                .and_then(|b| b.video_ref().cloned()),
            Some(pinned)
        );
    }

    #[gpui::test]
    fn slide_tab_sets_color_image_and_aspect_as_undo_steps(cx: &mut TestAppContext) {
        use sela::background::{Background, Fill};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let sky = profile_image(dir.path(), "Sky.png", 160, 90, [40, 90, 200]);
        let (mut cx, view) = format_fixture(cx, path.clone());
        click(&mut cx, "format-TabSlide");
        assert_eq!(backgrounds(&cx, &view), [None, None]);
        let rows = view.read_with(&cx, |v, cx| v.menu_rows(format_pane::Menu::Fill, cx));
        assert_eq!(
            rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
            [
                "Master",
                "None",
                "Color Fill",
                "Gradient Fill",
                "Media Fill"
            ]
        );
        assert!(rows[0].2, "a new slide follows the master");
        assert!(!rows[3].1, "Gradient Fill is listed but unavailable");
        assert!(cx.debug_bounds("format-master-note").is_some());

        let count = undo_len(&cx, &view);
        fill(&mut cx, &view, "Color Fill");
        assert_eq!(
            backgrounds(&cx, &view),
            [Some(Background::color(format_pane::COLOR_FILL)), None],
            "EW's first Color Fill is blue, on the caret slide only"
        );
        assert_eq!(undo_len(&cx, &view), count + 1);
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        click(&mut cx, "format-BackgroundColor");
        let hex = view.read_with(&cx, |v, _| v.pane.hex.clone());
        assert_eq!(hex.read_with(&cx, |f, _| f.text().to_owned()), "#0000FF");
        replace(&mut cx, hex, "#00ff00");
        cx.simulate_keystrokes("enter");
        assert_eq!(
            backgrounds(&cx, &view)[0],
            Some(Background::color([0, 255, 0]))
        );

        // Media Fill starts without an image (EW8-OBS-038).
        fill(&mut cx, &view, "Media Fill");
        assert_eq!(
            backgrounds(&cx, &view)[0].as_ref().map(|b| b.fill.clone()),
            Some(Fill::Media(None))
        );
        click(&mut cx, "format-SelectMedia");
        cx.run_until_parked();
        // EW8-OBS-039: the picker opens on Videos (empty here); Images is
        // the next category.
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane.media.names.clone()),
            Some(Ok(Vec::new()))
        );
        click(&mut cx, "media-images");
        cx.run_until_parked();
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane.media.names.clone()),
            Some(Ok(vec!["Sky.png".to_owned()]))
        );
        assert!(
            view.read_with(&cx, |v, _| v
                .pane
                .media
                .thumbs
                .get("Sky.png")
                .is_some_and(Option::is_some)),
            "thumbnail decoded off the UI thread"
        );
        click(&mut cx, "media-item-0");
        cx.run_until_parked();
        assert_eq!(
            backgrounds(&cx, &view)[0],
            Some(Background::image(sky.clone()))
        );
        assert!(
            view.read_with(&cx, |v, _| v.pane.menu.is_none()),
            "one click chooses and closes"
        );

        click(&mut cx, "format-Aspect");
        click(&mut cx, "format-menu-0");
        assert_eq!(
            backgrounds(&cx, &view)[0].as_ref().map(|b| b.aspect),
            Some(Aspect::Maintain)
        );
        // Choosing an image again resets the aspect to Zoom.
        click(&mut cx, "format-SelectMedia");
        cx.run_until_parked();
        click(&mut cx, "media-item-0");
        cx.run_until_parked();
        assert_eq!(
            backgrounds(&cx, &view)[0],
            Some(Background::image(sky.clone()))
        );
        assert_eq!(undo_len(&cx, &view), count + 6);

        cx.simulate_keystrokes("ctrl-z ctrl-z");
        assert_eq!(
            backgrounds(&cx, &view)[0]
                .as_ref()
                .map(|b| (b.image_ref().cloned(), b.aspect)),
            Some((Some(sky.clone()), Aspect::Zoom)),
            "undo restores the image chosen before Maintain"
        );
        cx.simulate_keystrokes("ctrl-shift-z");
        assert_eq!(
            backgrounds(&cx, &view)[0].as_ref().map(|b| b.aspect),
            Some(Aspect::Maintain)
        );
        fill(&mut cx, &view, "Master");
        assert_eq!(backgrounds(&cx, &view), [None, None]);
        cx.simulate_keystrokes("ctrl-z");

        // Import… copies the file into the profile and sets it.
        let source = dir.path().join("Dawn.png");
        image::RgbaImage::from_pixel(32, 18, image::Rgba([220, 120, 40, 255]))
            .save(&source)
            .unwrap();
        click(&mut cx, "format-SelectMedia");
        cx.run_until_parked();
        click(&mut cx, "media-import");
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|_| Some(vec![source.clone()]));
        cx.run_until_parked();
        let dawn = backgrounds(&cx, &view)[0]
            .clone()
            .and_then(|b| b.image_ref().cloned());
        assert_eq!(dawn.as_ref().map(|i| i.name.as_str()), Some("Dawn.png"));
        assert!(
            sela::images::images_dir(dir.path())
                .join("Dawn.png")
                .is_file()
        );

        cx.simulate_keystrokes("ctrl-s");
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let saved = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(
            saved
                .sections
                .iter()
                .map(|s| s.background.clone())
                .collect::<Vec<_>>(),
            backgrounds(&cx, &view)
        );
    }

    /// Select All while a picture is read makes it no picture of all slides.
    #[gpui::test]
    fn a_background_read_late_is_only_for_the_slides_it_was_chosen_for(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let folder = sela::images::images_dir(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        let red = image::RgbaImage::from_pixel(16, 9, image::Rgba([255, 0, 0, 255]));
        red.save(folder.join("A.png")).unwrap();
        let (mut cx, view) = format_fixture(cx, dir.path().join("library.sqlite"));
        action(&mut cx, &view, 17);
        cx.run_until_parked();
        for all in [true, false] {
            let open = |v: &mut Library, w: &mut Window, cx: &mut Context<Library>| {
                v.open_menu(format_pane::Menu::Media, w, cx)
            };
            cx.update(|w, cx| view.update(cx, |v, cx| open(v, w, cx)));
            cx.run_until_parked();
            view.update(&mut cx, |v, cx| {
                v.media_category(format_pane::MediaKind::Images, cx)
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                view.update(cx, |v, cx| {
                    v.choose(format_pane::Menu::Media, 0, w, cx);
                    if all {
                        v.select_all_slides(w, cx);
                    }
                })
            });
            cx.run_until_parked();
            let set: Vec<_> = backgrounds(&cx, &view)
                .iter()
                .map(Option::is_some)
                .collect();
            assert_eq!(set, [!all, false]);
            view.update(&mut cx, |v, cx| v.exit_all(cx));
        }
    }

    /// video-playback review: Select Media… › Videos › Import runs one
    /// import at a time, says so in the status line, turns the row into
    /// Cancel import (which reaches the copy), and an editor that closes
    /// cancels its copy (the import's guard is dropped with the pane).
    #[gpui::test]
    fn select_media_video_import_is_one_at_a_time_shown_and_cancellable(cx: &mut TestAppContext) {
        use format_pane::{MediaImport, MediaKind};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        std::fs::create_dir_all(sela::videos::videos_dir(dir.path())).unwrap();
        let source = dir.path().join("Clip.mp4");
        std::fs::write(&source, b"a long video, as far as this test knows").unwrap();
        let (mut cx, view) = format_fixture(cx, path);
        click(&mut cx, "format-TabSlide");
        fill(&mut cx, &view, "Media Fill");
        click(&mut cx, "format-SelectMedia");
        // Started, not yet run: the background thread has not been polled.
        view.update(&mut cx, |v, cx| {
            v.start_media_import(MediaKind::Videos, source.clone(), v.background_target(), cx)
        });
        let flag = view.read_with(&cx, |v, cx| {
            assert_eq!(v.status, "Importing Clip.mp4…");
            let rows = v.menu_rows(format_pane::Menu::Media, cx);
            assert_eq!(rows.last().unwrap().0, "Cancel import");
            assert!(rows.last().unwrap().1, "Cancel import is enabled");
            v.pane.media.importing.as_ref().unwrap().flag()
        });
        // One at a time: a second import is refused, the first one stays.
        let other = dir.path().join("Other.mp4");
        view.update(&mut cx, |v, cx| {
            v.start_media_import(MediaKind::Videos, other, v.background_target(), cx)
        });
        view.read_with(&cx, |v, _| {
            assert_eq!(v.status, sela::t!(sela::i18n::Msg::ImportBusy));
            assert_eq!(v.pane.media.importing.as_ref().unwrap().name, "Clip.mp4");
        });
        // The row now cancels instead of prompting for another file.
        cx.update(|window, cx| {
            view.update(cx, |v, cx| {
                v.import_media(v.background_target(), window, cx)
            })
        });
        assert!(!cx.did_prompt_for_paths());
        assert!(flag.load(std::sync::atomic::Ordering::Acquire));
        view.read_with(&cx, |v, cx| {
            assert_eq!(v.status, "Cancelling import…");
            let rows = v.menu_rows(format_pane::Menu::Media, cx);
            assert!(!rows.last().unwrap().1, "Cancel is spent");
        });
        // The job ends (refused or cancelled) and Import… is back.
        cx.run_until_parked();
        view.read_with(&cx, |v, cx| {
            assert!(v.pane.media.importing.is_none());
            assert_ne!(v.status, "Importing Clip.mp4…");
            let rows = v.menu_rows(format_pane::Menu::Media, cx);
            assert_eq!(rows.last().unwrap().0, "Import…");
        });
        assert!(
            !sela::videos::videos_dir(dir.path())
                .join("Clip.mp4")
                .exists()
        );
        // Dropping the guard (the editor closed) cancels the copy.
        let guard = MediaImport::new("Clip.mp4", MediaKind::Videos);
        let flag = guard.flag();
        assert!(!flag.load(std::sync::atomic::Ordering::Acquire));
        drop(guard);
        assert!(flag.load(std::sync::atomic::Ordering::Acquire));
    }

    /// video-playback review round 2: closing the editor window while its
    /// Select Media… video import runs releases the editor and with it the
    /// import's guard, which cancels the copy (the flag the copy polls).
    #[gpui::test]
    fn closing_the_editor_during_a_select_media_import_cancels_it(cx: &mut TestAppContext) {
        use format_pane::MediaKind;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        std::fs::create_dir_all(sela::videos::videos_dir(dir.path())).unwrap();
        let source = dir.path().join("Clip.mp4");
        std::fs::write(&source, b"a long video, as far as this test knows").unwrap();
        let (mut cx, view) = format_fixture(cx, path);
        click(&mut cx, "format-TabSlide");
        fill(&mut cx, &view, "Media Fill");
        click(&mut cx, "format-SelectMedia");
        view.update(&mut cx, |v, cx| {
            v.start_media_import(MediaKind::Videos, source, v.background_target(), cx)
        });
        let flag = view.read_with(&cx, |v, _| v.pane.media.importing.as_ref().unwrap().flag());
        assert!(!flag.load(std::sync::atomic::Ordering::Acquire));
        let weak = view.downgrade();
        drop(view);
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        assert!(weak.upgrade().is_none(), "nothing keeps the closed editor");
        assert!(
            flag.load(std::sync::atomic::Ordering::Acquire),
            "the closed editor's import is cancelled"
        );
    }

    /// With the pinned development FFmpeg: a cancelled Select Media… video
    /// import stops before copying and leaves no file.
    #[test]
    fn a_cancelled_select_media_video_import_leaves_no_file() {
        use format_pane::{MediaImportError, MediaKind, import_media_file};
        let Ok(found) = sela::media::ffmpeg::locate() else {
            let message = "SKIPPED a_cancelled_select_media_video_import_leaves_no_file: no FFmpeg";
            assert!(
                std::env::var_os("SELA_REQUIRE_FFMPEG").is_none_or(|v| v != "1"),
                "{message}"
            );
            eprintln!("{message}");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("Loop.mkv");
        let status = std::process::Command::new(&found.ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
            .args([
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=160x90:rate=10:duration=1",
            ])
            .args(["-c:v", "ffv1"])
            .arg(&clip)
            .status()
            .unwrap();
        assert!(status.success());
        let tools = sela::media::decode::Tools::from(&found);
        let profile = dir.path().join("profile");
        let cancel = std::sync::atomic::AtomicBool::new(true);
        assert_eq!(
            import_media_file(
                MediaKind::Videos,
                &profile,
                &clip,
                Some(tools.clone()),
                &cancel
            ),
            Err(MediaImportError::Cancelled)
        );
        assert_eq!(sela::videos::list(&profile).unwrap(), Vec::<String>::new());
        // Not cancelled, the same call imports it.
        cancel.store(false, std::sync::atomic::Ordering::Release);
        assert_eq!(
            import_media_file(MediaKind::Videos, &profile, &clip, Some(tools), &cancel),
            Ok("Loop.mkv".to_owned())
        );
    }

    #[gpui::test]
    fn ctrl_a_and_the_master_reach_slides_and_cancel_discards(cx: &mut TestAppContext) {
        use sela::background::Background;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = format_fixture(cx, path.clone());
        click(&mut cx, "format-TabSlide");
        fill(&mut cx, &view, "Color Fill");
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.simulate_keystrokes("ctrl-a");
        // Different backgrounds show blank (EW8-OBS-042).
        assert_eq!(
            view.read_with(&cx, |v, _| v.pane_background()),
            format_pane::Shown::Mixed
        );
        assert!(
            view.read_with(&cx, |v, cx| v.menu_rows(format_pane::Menu::Fill, cx))
                .iter()
                .all(|r| !r.2)
        );
        let count = undo_len(&cx, &view);
        fill(&mut cx, &view, "Color Fill");
        let blue = Some(Background::color(format_pane::COLOR_FILL));
        assert_eq!(backgrounds(&cx, &view), [blue.clone(), blue.clone()]);
        assert_eq!(undo_len(&cx, &view), count + 1, "one step for every slide");
        assert!(all(&cx, &view));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(backgrounds(&cx, &view), [blue.clone(), None]);

        // Edit Slide Layouts edits the master; slides without their own
        // background follow it (EW8-OBS-043, owner decision).
        click(&mut cx, "format-EditLayouts");
        assert!(view.read_with(&cx, |v, _| v.layouts));
        assert!(cx.debug_bounds("layout-master").is_some());
        assert!(
            cx.debug_bounds("format-TabText").is_none(),
            "Slide pane alone"
        );
        let rows = view.read_with(&cx, |v, cx| v.menu_rows(format_pane::Menu::Fill, cx));
        assert_eq!(rows[0].0, "None", "no Master row on the master");
        assert!(rows[0].2);
        let count = undo_len(&cx, &view);
        fill(&mut cx, &view, "Color Fill");
        click(&mut cx, "format-BackgroundColor");
        let hex = view.read_with(&cx, |v, _| v.pane.hex.clone());
        replace(&mut cx, hex, "#802040");
        cx.simulate_keystrokes("enter");
        let wine = Some(Background::color([0x80, 0x20, 0x40]));
        assert_eq!(master(&cx, &view), wine);
        assert_eq!(backgrounds(&cx, &view), [blue.clone(), None]);
        assert_eq!(undo_len(&cx, &view), count + 2);
        view.read_with(&cx, |v, cx| {
            let preview = v.preview_slide(cx).unwrap();
            assert_eq!(preview.text, layout_sample());
            assert_eq!(preview.background, wine);
            let slides: Vec<_> = v
                .draft
                .sections
                .iter()
                .map(|s| sela::slides::section_slide(s, v.draft.master.as_ref()).background)
                .collect();
            assert_eq!(slides, [blue.clone(), wine.clone()]);
        });
        cx.update(|w, cx| view.update(cx, |v, cx| v.action(19, w, cx)));
        assert!(!view.read_with(&cx, |v, _| v.layouts));
        caret(&mut cx, &view, 1, LYRICS, 0);
        cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_preview(cx)));
        cx.run_until_parked();
        assert!(cx.debug_bounds("format-master-note").is_some());
        assert_eq!(
            view.read_with(&cx, |v, cx| v.preview_slide(cx).unwrap().background),
            wine
        );
        // Choosing None on the master is the same as no master.
        click(&mut cx, "format-EditLayouts");
        fill(&mut cx, &view, "None");
        assert_eq!(master(&cx, &view), None);
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(master(&cx, &view), wine);
        action(&mut cx, &view, 14);
        assert!(
            !view.read_with(&cx, |v, _| v.layouts),
            "Words closes Layouts"
        );

        // Cancel asks before discarding; nothing reaches the library.
        cx.update(|w, cx| view.update(cx, |v, cx| v.action(16, w, cx)));
        assert!(view.read_with(&cx, |v, _| v.confirm_close));
        assert!(
            Repository::open(&path)
                .unwrap()
                .catalog(None)
                .unwrap()
                .is_empty()
        );
    }

    #[gpui::test]
    fn a_changed_slide_image_previews_black_with_the_warning(cx: &mut TestAppContext) {
        use sela::background::Background;
        let dir = tempfile::tempdir().unwrap();
        let mut sky = profile_image(dir.path(), "Sky.png", 160, 90, [40, 90, 200]);
        sky.sha256[0] ^= 1;
        let (mut cx, view) = format_fixture(cx, dir.path().join("library.sqlite"));
        click(&mut cx, "format-TabSlide");
        cx.update(|_, cx| {
            view.update(cx, |v, cx| v.choose_image(sky.clone(), cx));
        });
        cx.run_until_parked();
        assert_eq!(backgrounds(&cx, &view)[0], Some(Background::image(sky)));
        cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_preview(cx)));
        cx.run_until_parked();
        let (warning, corner) = view.read_with(&cx, |v, _| {
            let p = v.preview.as_ref().unwrap();
            (p.warning.clone(), p.image.as_ref().map(|i| rgb_at(i, 2, 2)))
        });
        assert_eq!(
            warning.as_deref(),
            Some("Background image ‘Sky.png’ changed since it was chosen; showing black")
        );
        assert_eq!(corner, Some([0; 3]));
        assert_eq!(
            cx.debug_bounds("format-media-name").map(|_| ()),
            Some(()),
            "the pane still names the image"
        );
    }

    fn arrangement_song() -> Song {
        let mut song = blank();
        song.title = "Arranged".into();
        song.sections[0].label = "Verse".into();
        song.sections[0].lyrics = "v".into();
        for (label, lyrics) in [("Chorus", "c"), ("Bridge", "b")] {
            song.sections.push(Section {
                elements: Default::default(),
                id: SectionId::allocate(),
                label: label.into(),
                lyrics: lyrics.into(),
                format: Default::default(),
                background: None,
            });
        }
        song
    }
    fn sequence(cx: &VisualTestContext, view: &Entity<Library>, variant: usize) -> Vec<String> {
        view.read_with(cx, |v, _| {
            let song = &v.draft;
            song.variants[variant]
                .occurrences
                .iter()
                .map(|o| {
                    song.sections
                        .iter()
                        .find(|s| s.id == o.section)
                        .unwrap()
                        .lyrics
                        .clone()
                })
                .collect()
        })
    }
    fn pick(cx: &mut VisualTestContext, view: &Entity<Library>, section: usize, entry: usize) {
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.section = section;
                v.entry = Some(entry);
                cx.notify();
            })
        });
    }

    #[gpui::test]
    fn arrangement_tab_adds_removes_and_reorders_references_and_persists(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let first = Repository::open(&path)
            .unwrap()
            .save_song(None, arrangement_song())
            .unwrap();
        let (mut cx, view) = fixture(cx, path.clone());
        cx.simulate_resize(size(px(1400.), px(900.)));
        cx.update(|_, cx| view.update(cx, |v, cx| v.select(first, cx)));
        wait(&mut cx, &view);
        action(&mut cx, &view, 20);
        cx.run_until_parked();
        assert!(view.read_with(&cx, |v, _| v.arrangement));
        assert!(cx.debug_bounds("arrangement-entries").is_some());

        // The song has no arrangement yet: the first edit starts one from the
        // stored order, then repeats the chorus at the end.
        pick(&mut cx, &view, 1, 2);
        action(&mut cx, &view, 25);
        assert_eq!(
            sequence(&cx, &view, 0),
            ["v", "c", "b", "c"].map(String::from)
        );
        // Move the repeated chorus up by two, then drop the verse.
        action(&mut cx, &view, 26);
        action(&mut cx, &view, 26);
        assert_eq!(
            sequence(&cx, &view, 0),
            ["v", "c", "c", "b"].map(String::from)
        );
        pick(&mut cx, &view, 0, 0);
        action(&mut cx, &view, 28);
        assert_eq!(sequence(&cx, &view, 0), ["c", "c", "b"].map(String::from));
        pick(&mut cx, &view, 0, 0);
        action(&mut cx, &view, 27);
        assert_eq!(sequence(&cx, &view, 0), ["c", "c", "b"].map(String::from));
        pick(&mut cx, &view, 0, 2);
        action(&mut cx, &view, 26);
        assert_eq!(sequence(&cx, &view, 0), ["c", "b", "c"].map(String::from));

        let ids: Vec<_> = view.read_with(&cx, |v, _| {
            v.draft.variants[0]
                .occurrences
                .iter()
                .map(|o| o.id)
                .collect()
        });
        assert_eq!(
            ids.iter()
                .map(|i| i.0.0)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            3,
            "repeated slides are distinct references"
        );

        // Without a selected reference, move/remove are refused untouched.
        let before = view.read_with(&cx, |v, cx| v.current(cx));
        cx.update(|_, cx| view.update(cx, |v, _| v.entry = None));
        action(&mut cx, &view, 28);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), before);

        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        assert_ne!(version, first, "saving writes a new revision");
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(stored, before);
        assert_eq!(stored.variants[0].occurrences.len(), 3);

        // One undo step per change; the active arrangement is the first.
        cx.update(|w, cx| view.read(cx).buttons[8].clone().focus(w, cx));
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(sequence(&cx, &view, 0), ["c", "c", "b"].map(String::from));
    }

    #[gpui::test]
    fn arrangements_can_be_created_chosen_activated_and_deleted(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        cx.simulate_resize(size(px(1400.), px(900.)));
        cx.update(|_, cx| view.update(cx, |v, cx| v.begin(arrangement_song(), None, cx)));
        action(&mut cx, &view, 20);
        action(&mut cx, &view, 21);
        assert_eq!(
            view.read_with(&cx, |v, _| (v.draft.variants.len(), v.variant)),
            (2, 1)
        );
        pick(&mut cx, &view, 0, 0);
        action(&mut cx, &view, 28);
        assert_eq!(sequence(&cx, &view, 1), ["c", "b"].map(String::from));
        assert_eq!(sequence(&cx, &view, 0), ["v", "c", "b"].map(String::from));
        action(&mut cx, &view, 23);
        assert_eq!(sequence(&cx, &view, 0), ["c", "b"].map(String::from));
        assert_eq!(view.read_with(&cx, |v, _| v.variant), 0);
        action(&mut cx, &view, 24);
        assert_eq!(view.read_with(&cx, |v, _| v.variant), 1);
        action(&mut cx, &view, 22);
        assert_eq!(view.read_with(&cx, |v, _| v.draft.variants.len()), 1);
        assert_eq!(sequence(&cx, &view, 0), ["c", "b"].map(String::from));
    }

    #[gpui::test]
    fn long_text_shows_page_one_and_a_split_badge(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        cx.simulate_resize(size(px(1400.), px(900.)));
        field(&mut cx, &view, 0, "Long");
        let lines: Vec<String> = (1..=40).map(|n| format!("Line {n}")).collect();
        type_cell(&mut cx, &view, 0, LYRICS, &lines.join("\n"));
        cx.run_until_parked();
        assert!(cx.debug_bounds("split-badge").is_some());
        let shown = cx.update(|_, cx| view.read(cx).preview_slide(cx).unwrap().text);
        let pages = sela::slides::paginate(&lines.join("\n"));
        assert!(pages.len() > 1);
        assert_eq!(shown, pages[0]);
        type_cell(&mut cx, &view, 0, LYRICS, "Short");
        cx.run_until_parked();
        assert!(cx.debug_bounds("split-badge").is_none());
    }

    #[gpui::test]
    fn administrator_and_song_number_save_reload_and_reject_invalid_values(
        cx: &mut TestAppContext,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        cx.simulate_resize(size(px(1400.), px(900.)));
        edit(&mut cx, &view, 0, "Meta song");
        edit(&mut cx, &view, 1, "A. Writer");
        edit(&mut cx, &view, 2, "(c) 2020 Owner");
        edit(&mut cx, &view, 4, "Acme Music");
        edit(&mut cx, &view, 5, "12x");
        action(&mut cx, &view, 1);
        assert_eq!(
            view.read_with(&cx, |v, _| (v.version, v.status.clone())),
            (None, t!(Msg::SongNumberInvalid).to_owned()),
            "a non-numeric song number is refused with a message"
        );
        assert!(view.read_with(&cx, |v, _| v.status_is_rejection));
        assert!(
            Repository::open(&path)
                .unwrap()
                .catalog(None)
                .unwrap()
                .is_empty()
        );
        edit(&mut cx, &view, 5, "1234567890123");
        action(&mut cx, &view, 1);
        assert_eq!(
            view.read_with(&cx, |v, _| v.status.clone()),
            t!(Msg::SongNumberInvalid)
        );
        edit(&mut cx, &view, 5, "7654321");
        edit(&mut cx, &view, 4, &"a".repeat(300));
        action(&mut cx, &view, 1);
        assert_eq!(
            view.read_with(&cx, |v, _| v.status.clone()),
            t!(Msg::AdministratorTooLong)
        );
        assert!(
            Repository::open(&path)
                .unwrap()
                .catalog(None)
                .unwrap()
                .is_empty()
        );
        edit(&mut cx, &view, 4, "Acme Music");
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let saved = view.read_with(&cx, |v, _| v.version.unwrap());
        let song = Repository::open(&path).unwrap().song(saved).unwrap();
        assert_eq!(song.administrator, "Acme Music");
        assert_eq!(song.song_number, "7654321");
        assert_eq!(song.copyright, "(c) 2020 Owner");
        // Reload into a fresh draft: the inputs show the stored values.
        action(&mut cx, &view, 0);
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx).song_number), "");
        cx.update(|_, cx| view.update(cx, |v, cx| v.select(saved, cx)));
        wait(&mut cx, &view);
        assert_eq!(
            input(&cx, &view, 4).read_with(&cx, |f, _| f.text().to_owned()),
            "Acme Music"
        );
        assert_eq!(
            input(&cx, &view, 5).read_with(&cx, |f, _| f.text().to_owned()),
            "7654321"
        );
        assert!(!view.read_with(&cx, |v, cx| v.dirty(cx)));
    }

    /// SC2-I18N-02: the question matches its answers (Yes saves, No discards).
    #[test]
    fn the_close_prompt_asks_whether_to_save() {
        assert_eq!(
            CLOSE_PROMPT_QUESTION.english(),
            "Save changes before closing?"
        );
        assert_eq!(
            CLOSE_PROMPT_QUESTION.indonesian(),
            "Simpan perubahan sebelum menutup?"
        );
    }

    #[gpui::test]
    fn the_close_prompt_is_a_modal_that_traps_focus_and_blocks_the_editor(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        cx.simulate_resize(size(px(1400.), px(900.)));
        edit(&mut cx, &view, 0, "Draft title");
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.simulate_keystrokes("ctrl-q");
        cx.run_until_parked();
        assert!(view.read_with(&cx, |v, _| v.confirm_close));
        assert!(cx.debug_bounds("close-prompt").is_some());
        let in_prompt = |cx: &mut VisualTestContext| {
            cx.update(|w, cx| view.read(cx).prompt_scope.contains_focused(w, cx))
        };
        let on = |cx: &mut VisualTestContext, index: usize| {
            cx.update(|w, cx| view.read(cx).buttons[index].is_focused(w))
        };
        assert!(
            on(&mut cx, 11),
            "Cancel is the default so Enter never discards"
        );
        // Tab and Shift+Tab wrap among Yes, No and Cancel only.
        let mut seen = Vec::new();
        for _ in 0..7 {
            cx.simulate_keystrokes("tab");
            assert!(in_prompt(&mut cx), "Tab left the prompt");
            seen.push([YES, 10, 11].map(|i| on(&mut cx, i)));
        }
        assert!(seen.iter().all(|s| s.iter().filter(|b| **b).count() == 1));
        for index in [YES, 10, 11] {
            assert!(
                seen.iter()
                    .any(|s| s[[YES, 10, 11].iter().position(|i| *i == index).unwrap()])
            );
        }
        for _ in 0..4 {
            cx.simulate_keystrokes("shift-tab");
            assert!(in_prompt(&mut cx), "Shift+Tab left the prompt");
        }
        // Typing, show shortcuts and clicks on the editor behind do nothing.
        let before = view.read_with(&cx, |v, cx| v.current(cx));
        for keys in ["x", "ctrl-b", "pagedown", "ctrl-z", "ctrl-s"] {
            cx.simulate_keystrokes(keys);
        }
        cx.simulate_click(point(px(60.), px(40.)), Default::default());
        cx.simulate_click(point(px(700.), px(400.)), Default::default());
        cx.run_until_parked();
        assert!(in_prompt(&mut cx), "a click behind the prompt took focus");
        assert!(view.read_with(&cx, |v, _| v.confirm_close && v.pending.is_none()));
        assert_eq!(view.read_with(&cx, |v, cx| v.current(cx)), before);
        // Esc is Cancel and focus returns to the lyrics cell it came from.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!view.read_with(&cx, |v, _| v.confirm_close));
        assert!(cx.debug_bounds("close-prompt").is_none());
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        // No discards and closes the window; Yes saves first.
        cx.simulate_keystrokes("ctrl-q");
        cx.run_until_parked();
        action(&mut cx, &view, YES);
        wait(&mut cx, &view);
        assert!(view.read_with(&cx, |v, _| v.version.is_some() && !v.confirm_close));
    }
}
