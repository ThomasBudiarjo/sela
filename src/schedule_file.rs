//! Schedule documents: `.selaschedule` files, like EasyWorship's `.ews`.
//!
//! The file is versioned UTF-8 JSON: `{"format":"sela-schedule","version":4,
//! "title":..,"items":[..]}`. Each item embeds the full pinned song revision
//! (text, arrangement, formats, backgrounds, metadata) next to the source song
//! id and revision, so a file opens against any library. Version 2 adds the
//! item's chosen `arrangement` (a variant id of its embedded song); version 1
//! files still open, with every item on the song's first arrangement. Version 3
//! adds the song's optional `administrator` and `song_number`; older files open
//! with both empty. Version 4 adds the item's theme snapshot (`theme`, hex of
//! `Theme::encode`, and `theme_explicit`, M1-08); older files open without
//! one and take the library theme when first shown. Version 5 adds scripture
//! items (`"kind":"scripture"`): the pinned verses with their translation id,
//! name, language and redistribution flag (M4-04). A file without scripture
//! items is still written as version 4, so a Sela without scripture items
//! opens it; one with them is version 5, which an older Sela refuses as
//! newer. Versions 6 to 8 add videos, their part and volume, and timed slides;
//! version 9 the operator's own title and note of an item (`own_title`, `note`),
//! version 10 themes of scriptures and presentations, on verses and on single
//! slides of them (`theme_verses`), version 11 what stands on a slide besides its
//! words (`elements` of a section), version 12 pictures and videos among them,
//! version 13 those of a theme, version 14 slides of a kind, version 15 masters
//! (`masters` of a song), version 16 slides that loop and masters with a timing,
//! version 17 masters of a theme and a theme in a presentation.
//! Each is written only when the schedule has what it adds. Readers reject a
//! version they do not know instead of guessing. Formats and backgrounds are
//! embedded as hex of their own library codecs (`SlideFormat::encode`,
//! `Background::encode`).
//!
//! All I/O here is blocking. Use `Worker`, which owns a thread, from the UI.
use crate::arrangement::{Occurrence, OccurrenceId, SectionId, Variant, VariantId};
use crate::background::{Background, Fill};
use crate::element::{Elements, Masters};
use crate::format::SlideFormat;
use crate::playback::Clip;
use crate::schedule::{ItemTheme, MAX_REMARK_BYTES, Remarks};
use crate::scripture::{Snapshot, VerseId};
use crate::storage::{Id, MAX_ITEMS, Section, Song, Version};
use crate::theme::{Kind, Theme};
use serde_json::{Map, Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    thread::JoinHandle,
};

pub const FORMAT: &str = "sela-schedule";
/// Newest version this Sela reads and writes.
pub const VERSION: u32 = 17;
/// Version written when the schedule has no scripture items.
pub const SONGS_ONLY_VERSION: u32 = 4;
/// First version with scripture items.
pub const SCRIPTURE_VERSION: u32 = 5;
/// First version whose song snapshots may hold video backgrounds (the
/// background codec's tag 4); written only when one does, so a Sela
/// before video says "newer" instead of "damaged".
pub const VIDEO_VERSION: u32 = 6;
/// First version whose video backgrounds may have a clip (tag 5), written
/// only when one does.
pub const CLIP_VERSION: u32 = 7;
/// First version whose slides may go on by themselves and whose songs may
/// loop (M4-02), written only when one does.
pub const TIMING_VERSION: u32 = 8;
/// First version whose items may have a title and a note of the operator's own
/// (M1-09a), written only when one does.
pub const REMARKS_VERSION: u32 = 9;
/// First version whose verses may have a theme and whose themes may be of
/// another kind than song (M1-08c), written only when one is.
pub const LOOKS_VERSION: u32 = 10;
/// First version whose slides may have elements (`elements` of a section,
/// `element::Elements::encode`).
pub const ELEMENTS_VERSION: u32 = 11;
/// First version whose elements may be pictures and videos.
pub const PICTURES_VERSION: u32 = 12;
/// First version whose themes may have elements, and whose slides may say
/// something of those (`element::Elements::says_theme`).
pub const THEME_ELEMENTS_VERSION: u32 = 13;
/// First version whose slides may be of a kind (M4-01b,
/// `element::Elements::says_kind`).
pub const KINDS_VERSION: u32 = 14;
/// First version whose presentations may have masters of their own
/// (`element::Masters`).
pub const MASTERS_VERSION: u32 = 15;
/// First version whose slides may loop (`timing::Timing::looped`), and whose
/// masters may have a timing.
pub const LOOP_SLIDE_VERSION: u32 = 16;
/// First version whose themes may have masters, and whose presentations may have
/// a theme in them (`element::Masters::theme`).
pub const THEME_MASTERS_VERSION: u32 = 17;
pub const EXTENSION: &str = "selaschedule";
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_TITLE_BYTES: usize = 1024;
/// Slides of one item with a look of their own; each was given by hand.
const MAX_LOOKS: usize = 4096;
const QUEUE: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The library song and revision the item was saved from.
    pub source: Version,
    pub song: Song,
    /// The arrangement this occurrence plays; None is the song's first.
    pub arrangement: Option<VariantId>,
    /// The item's theme snapshot (version 4); `None` takes the library theme
    /// when the item is first shown.
    pub theme: Option<ItemTheme>,
    /// The operator's own title and note (version 9).
    pub remarks: Option<Remarks>,
}

/// A scripture item (version 5) at its place in the schedule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptureItem {
    /// Index in the whole schedule, songs and scripture items together.
    pub position: usize,
    /// The reference shown in the Schedule, such as "John 3:16-18 (KJV)".
    pub title: String,
    pub snapshot: Snapshot,
    /// As `Item::theme` (version 10).
    pub theme: Option<ItemTheme>,
    /// As `Item::remarks`.
    pub remarks: Option<Remarks>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScheduleFile {
    pub title: String,
    /// Song items in schedule order.
    pub items: Vec<Item>,
    /// Scripture items by ascending `position`; the song items fill the
    /// other positions in order.
    pub scripture: Vec<ScriptureItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    NotFound,
    /// The file could not be opened or read (permissions, a folder, ...).
    Unreadable(String),
    TooLarge,
    /// Not UTF-8 JSON, truncated, or not a Sela schedule.
    Corrupt,
    /// Written by a newer Sela (`version` is the file's).
    Newer(u64),
    TooManyItems,
    TitleTooLong,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteError {
    TooLarge,
    Invalid,
    Io(String),
}

/// `path` with the `.selaschedule` extension, added only when missing so a
/// name that already has it is never doubled.
pub fn with_extension(path: &Path) -> PathBuf {
    let has = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION));
    if has {
        return path.to_path_buf();
    }
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".");
    name.push(EXTENSION);
    path.with_file_name(name)
}

/// The file name shown for a schedule.
pub fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

fn id_hex(id: Id) -> String {
    hex(&id.0)
}

fn id_from(value: &Value) -> Option<Id> {
    Some(Id(unhex(value.as_str()?)?.try_into().ok()?))
}

pub fn song_json(song: &Song) -> Value {
    let sections: Vec<Value> = song
        .sections
        .iter()
        .map(|s| {
            let mut section = Map::new();
            section.insert("id".into(), id_hex(s.id.0).into());
            section.insert("label".into(), s.label.clone().into());
            section.insert("lyrics".into(), s.lyrics.clone().into());
            if !s.format.is_default() {
                section.insert("format".into(), hex(&s.format.encode()).into());
            }
            if let Some(background) = &s.background {
                section.insert("background".into(), hex(&background.encode()).into());
            }
            if !s.elements.is_default() {
                section.insert("elements".into(), hex(&s.elements.encode()).into());
            }
            Value::Object(section)
        })
        .collect();
    let variants: Vec<Value> = song
        .variants
        .iter()
        .map(|v| {
            json!({
                "id": id_hex(v.id.0),
                "name": v.name,
                "occurrences": v.occurrences.iter().map(|o| json!({
                    "id": id_hex(o.id.0),
                    "section": id_hex(o.section.0),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut out = Map::new();
    out.insert("title".into(), song.title.clone().into());
    out.insert("authors".into(), song.authors.clone().into());
    out.insert("copyright".into(), song.copyright.clone().into());
    out.insert("license".into(), song.license.clone().into());
    // Written only when set, so a song without them keeps its content hash
    // (`import_hidden`) and its encoding from before version 3.
    if !song.administrator.is_empty() {
        out.insert("administrator".into(), song.administrator.clone().into());
    }
    if !song.song_number.is_empty() {
        out.insert("song_number".into(), song.song_number.clone().into());
    }
    if let Some(master) = &song.master {
        out.insert("master".into(), hex(&master.encode()).into());
    }
    if let Some(masters) = &song.masters {
        out.insert("masters".into(), hex(&masters.encode()).into());
    }
    if song.looping {
        out.insert("looping".into(), true.into());
    }
    out.insert("sections".into(), sections.into());
    out.insert("variants".into(), variants.into());
    Value::Object(out)
}

fn text(value: &Value, key: &str) -> Option<String> {
    Some(value.get(key)?.as_str()?.to_owned())
}

/// Absent is empty (files before version 3); present must be a string.
fn optional_text(value: &Value, key: &str) -> Option<String> {
    match value.get(key) {
        None => Some(String::new()),
        Some(v) => Some(v.as_str()?.to_owned()),
    }
}

pub fn song_from_json(value: &Value) -> Option<Song> {
    let sections = value
        .get("sections")?
        .as_array()?
        .iter()
        .map(|s| {
            Some(Section {
                id: SectionId(id_from(s.get("id")?)?),
                label: text(s, "label")?,
                lyrics: text(s, "lyrics")?,
                format: match s.get("format") {
                    Some(f) => SlideFormat::decode(&unhex(f.as_str()?)?)?,
                    None => SlideFormat::default(),
                },
                background: match s.get("background") {
                    Some(b) => Some(Background::decode(&unhex(b.as_str()?)?)?),
                    None => None,
                },
                elements: match s.get("elements") {
                    Some(e) => Elements::decode(&unhex(e.as_str()?)?)?,
                    None => Elements::default(),
                },
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let variants = value
        .get("variants")?
        .as_array()?
        .iter()
        .map(|v| {
            Some(Variant {
                id: VariantId(id_from(v.get("id")?)?),
                name: text(v, "name")?,
                occurrences: v
                    .get("occurrences")?
                    .as_array()?
                    .iter()
                    .map(|o| {
                        Some(Occurrence {
                            id: OccurrenceId(id_from(o.get("id")?)?),
                            section: SectionId(id_from(o.get("section")?)?),
                        })
                    })
                    .collect::<Option<Vec<_>>>()?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let song = Song {
        title: text(value, "title")?,
        authors: text(value, "authors")?,
        copyright: text(value, "copyright")?,
        license: text(value, "license")?,
        administrator: optional_text(value, "administrator")?,
        song_number: optional_text(value, "song_number")?,
        sections,
        variants,
        master: match value.get("master") {
            Some(m) => Some(Background::decode(&unhex(m.as_str()?)?)?),
            None => None,
        },
        masters: match value.get("masters") {
            Some(m) => Some(Masters::decode(&unhex(m.as_str()?)?)?.into()),
            None => None,
        },
        looping: match value.get("looping") {
            Some(looping) => looping.as_bool()?,
            None => false,
        },
    };
    song.validate().ok()?;
    Some(song)
}

/// A scripture snapshot's fields as JSON members (`translation`, `name`,
/// `language`, `redistributable`, `verses`); autosave revisions reuse it.
pub(crate) fn snapshot_json(snapshot: &Snapshot) -> Map<String, Value> {
    let verses: Vec<Value> = snapshot
        .verses
        .iter()
        .map(|(id, text)| json!([id.key(), text]))
        .collect();
    let mut out = Map::new();
    out.insert("translation".into(), snapshot.translation.clone().into());
    out.insert("name".into(), snapshot.name.clone().into());
    out.insert("language".into(), snapshot.language.clone().into());
    out.insert("redistributable".into(), snapshot.redistributable.into());
    out.insert("verses".into(), verses.into());
    out
}

/// The snapshot `snapshot_json` wrote into `value`; `None` unless valid.
pub(crate) fn snapshot_from_json(value: &Value) -> Option<Snapshot> {
    let verses = value
        .get("verses")?
        .as_array()?
        .iter()
        .map(|verse| match verse.as_array()?.as_slice() {
            [key, text] => Some((VerseId::from_key(key.as_i64()?)?, text.as_str()?.to_owned())),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let snapshot = Snapshot {
        translation: text(value, "translation")?,
        name: text(value, "name")?,
        language: text(value, "language")?,
        redistributable: value.get("redistributable")?.as_bool()?,
        verses,
    };
    snapshot.valid().then_some(snapshot)
}

/// The operator's title and note as JSON members (`own_title`, `note`) of an
/// item; autosave revisions reuse it.
pub(crate) fn remarks_json(remarks: &Remarks) -> Map<String, Value> {
    [
        ("own_title".to_owned(), remarks.title().into()),
        ("note".to_owned(), remarks.note().into()),
    ]
    .into_iter()
    .collect()
}

/// What `remarks_json` wrote into `value`; the outer `None` for a damaged one.
pub(crate) fn remarks_from_json(value: &Value) -> Option<Option<Remarks>> {
    let title = optional_text(value, "own_title")?;
    let note = optional_text(value, "note")?;
    let fits = title.len().max(note.len()) <= MAX_REMARK_BYTES;
    fits.then(|| Remarks::new(&title, &note))
}

/// Whether an older Sela would lose or refuse `look`, on verses or a song.
pub(crate) fn needs_looks(look: &ItemTheme, verses: bool) -> bool {
    verses || look.themes().any(|theme| theme.kind != Kind::Song)
}

/// Whether a theme of `look` has elements.
pub(crate) fn has_elements(look: &ItemTheme) -> bool {
    look.themes().any(|theme| !theme.elements.is_empty())
}

/// Whether a theme of `look` has masters.
pub(crate) fn has_masters(look: &ItemTheme) -> bool {
    look.themes().any(|theme| theme.masters.is_some())
}

/// An item's look as JSON members (`theme`, `theme_explicit`, `theme_verses`);
/// autosave revisions reuse it.
pub(crate) fn theme_json(look: &ItemTheme) -> Map<String, Value> {
    let mut out = Map::new();
    out.insert("theme".into(), hex(&look.theme.encode()).into());
    out.insert("theme_explicit".into(), look.explicit.into());
    if !look.verses.is_empty() {
        let verses = look.verses.iter();
        let verses =
            verses.map(|((verse, part), theme)| json!([verse.key(), part, hex(&theme.encode())]));
        out.insert("theme_verses".into(), verses.collect());
    }
    out
}

/// What `theme_json` wrote into `value`; the outer `None` for a damaged one,
/// which is refused rather than silently restyled.
pub(crate) fn theme_from_json(value: &Value) -> Option<Option<ItemTheme>> {
    let theme = |value: &Value| {
        let text = value.as_str()?;
        (text.len() <= 2 * crate::theme::MAX_ENCODED).then_some(())?;
        Theme::decode(&unhex(text)?)
    };
    let Some(own) = value.get("theme") else {
        return Some(None);
    };
    let explicit = match value.get("theme_explicit") {
        Some(flag) => flag.as_bool()?,
        None => false,
    };
    let mut look = ItemTheme::new(theme(own)?, explicit);
    if let Some(verses) = value.get("theme_verses") {
        let verses = verses.as_array()?;
        (verses.len() <= MAX_LOOKS).then_some(())?;
        for slide in verses {
            let [key, part, own] = slide.as_array()?.as_slice() else {
                return None;
            };
            let verse = VerseId::from_key(key.as_i64()?)?;
            let slide = (verse, u16::try_from(part.as_u64()?).ok()?);
            // As they are written: in order, each once.
            let last = look.verses.last();
            last.is_none_or(|(at, _)| *at < slide).then_some(())?;
            look.verses.push((slide, theme(own)?));
        }
    }
    Some(Some(look))
}

fn scripture_json(item: &ScriptureItem) -> Value {
    let mut value = Map::new();
    value.insert("kind".into(), "scripture".into());
    value.insert("title".into(), item.title.clone().into());
    value.extend(snapshot_json(&item.snapshot));
    value.extend(item.theme.iter().flat_map(theme_json));
    value.extend(item.remarks.iter().flat_map(remarks_json));
    Value::Object(value)
}

fn scripture_from_json(value: &Value, position: usize, version: u64) -> Option<ScriptureItem> {
    let title = text(value, "title")?;
    if title.len() > MAX_TITLE_BYTES {
        return None;
    }
    Some(ScriptureItem {
        position,
        title,
        snapshot: snapshot_from_json(value)?,
        theme: match version >= u64::from(LOOKS_VERSION) {
            true => theme_from_json(value)?,
            false => None,
        },
        remarks: remarks_since(value, version)?,
    })
}

pub fn encode(file: &ScheduleFile) -> Result<Vec<u8>, WriteError> {
    let total = file.items.len() + file.scripture.len();
    let placed = file.scripture.iter().enumerate().all(|(n, item)| {
        item.position < total && (n == 0 || file.scripture[n - 1].position < item.position)
    });
    let scripture_ok = file
        .scripture
        .iter()
        .all(|item| item.snapshot.valid() && item.title.len() <= MAX_TITLE_BYTES);
    if total > MAX_ITEMS || file.title.len() > MAX_TITLE_BYTES || !placed || !scripture_ok {
        return Err(WriteError::Invalid);
    }
    let songs: Vec<String> = file
        .items
        .iter()
        .map(|item| {
            let mut value = Map::new();
            value.insert("kind".into(), "song".into());
            value.insert("song_id".into(), id_hex(item.source.id).into());
            value.insert("revision".into(), item.source.revision.into());
            value.insert("song".into(), song_json(&item.song));
            if let Some(arrangement) = item.arrangement {
                value.insert("arrangement".into(), id_hex(arrangement.0).into());
            }
            value.extend(item.theme.iter().flat_map(theme_json));
            value.extend(item.remarks.iter().flat_map(remarks_json));
            Value::Object(value).to_string()
        })
        .collect();
    let mut songs = songs.into_iter();
    let mut scripture = file.scripture.iter().peekable();
    let items: Vec<String> = (0..total)
        .filter_map(
            |position| match scripture.next_if(|item| item.position == position) {
                Some(item) => Some(scripture_json(item).to_string()),
                None => songs.next(),
            },
        )
        .collect();
    let videos = file.items.iter().flat_map(|item| {
        let theme = item
            .theme
            .as_ref()
            .and_then(|t| t.theme.background.as_ref());
        item.song
            .master
            .iter()
            .chain(
                item.song
                    .sections
                    .iter()
                    .filter_map(|s| s.background.as_ref()),
            )
            .chain(theme)
            .filter_map(|b| match &b.fill {
                Fill::Video { clip, .. } => Some(*clip != Clip::default()),
                _ => None,
            })
    });
    let mut timings = file.items.iter().flat_map(|item| {
        let theme = item.theme.iter().map(|theme| &theme.theme.format);
        let formats = item.song.sections.iter().map(|s| &s.format).chain(theme);
        formats.filter_map(|format| format.timing)
    });
    let mut masters = file.items.iter().filter_map(|i| i.song.masters.as_ref());
    let loops = timings.clone().any(|timing| timing.looped)
        || masters.clone().any(|masters| masters.is_timed());
    let timed = file.items.iter().any(|item| item.song.looping) || timings.next().is_some();
    let songs_remarks = file.items.iter().map(|item| &item.remarks);
    let mut remarks = songs_remarks.chain(file.scripture.iter().map(|item| &item.remarks));
    let verses = file.scripture.iter().map(|item| (&item.theme, true));
    let songs = file.items.iter().map(|item| (&item.theme, false));
    let mut sections = file.items.iter().flat_map(|item| &item.song.sections);
    let mut looks = verses.clone().chain(songs.clone());
    let themed = masters.clone().any(|masters| masters.theme().is_some())
        || looks
            .clone()
            .any(|(look, _)| look.as_ref().is_some_and(has_masters));
    let version = if themed {
        THEME_MASTERS_VERSION
    } else if loops {
        LOOP_SLIDE_VERSION
    } else if masters.next().is_some() {
        MASTERS_VERSION
    } else if sections.clone().any(|s| s.elements.says_kind()) {
        KINDS_VERSION
    } else if looks.any(|(look, _)| look.as_ref().is_some_and(has_elements))
        || sections.clone().any(|s| s.elements.says_theme())
    {
        THEME_ELEMENTS_VERSION
    } else if sections
        .clone()
        .any(|s| s.elements.list.iter().any(|e| e.file().is_some()))
    {
        PICTURES_VERSION
    } else if sections.any(|section| !section.elements.is_empty()) {
        ELEMENTS_VERSION
    } else if verses
        .chain(songs)
        .any(|(look, verses)| look.as_ref().is_some_and(|look| needs_looks(look, verses)))
    {
        LOOKS_VERSION
    } else if remarks.any(Option::is_some) {
        REMARKS_VERSION
    } else if timed {
        TIMING_VERSION
    } else if let Some(clip) = videos.max() {
        if clip { CLIP_VERSION } else { VIDEO_VERSION }
    } else if file.scripture.is_empty() {
        SONGS_ONLY_VERSION
    } else {
        SCRIPTURE_VERSION
    };
    let title = Value::from(file.title.clone()).to_string();
    let out = format!(
        "{{\"format\":\"{FORMAT}\",\"version\":{version},\"title\":{title},\"items\":[{}]}}\n",
        items.join(",")
    );
    if out.len() > MAX_FILE_BYTES {
        return Err(WriteError::TooLarge);
    }
    Ok(out.into_bytes())
}

/// Parses a schedule document. `bytes` must already be bounded by the caller
/// (`read` does); the checks below keep a hostile file from reaching the
/// library.
pub fn decode(bytes: &[u8]) -> Result<ScheduleFile, ReadError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ReadError::TooLarge);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| ReadError::Corrupt)?;
    let object = value.as_object().ok_or(ReadError::Corrupt)?;
    if object.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(ReadError::Corrupt);
    }
    let version = object
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(ReadError::Corrupt)?;
    if version > u64::from(VERSION) {
        return Err(ReadError::Newer(version));
    }
    if version == 0 {
        return Err(ReadError::Corrupt);
    }
    let title = object
        .get("title")
        .and_then(Value::as_str)
        .ok_or(ReadError::Corrupt)?;
    if title.len() > MAX_TITLE_BYTES {
        return Err(ReadError::TitleTooLong);
    }
    let items = object
        .get("items")
        .and_then(Value::as_array)
        .ok_or(ReadError::Corrupt)?;
    if items.len() > MAX_ITEMS {
        return Err(ReadError::TooManyItems);
    }
    let mut scripture = Vec::new();
    let mut songs = Vec::new();
    for (position, item) in items.iter().enumerate() {
        let kind = item.get("kind").and_then(Value::as_str);
        if version >= u64::from(SCRIPTURE_VERSION) && kind == Some("scripture") {
            scripture.push(scripture_from_json(item, position, version).ok_or(ReadError::Corrupt)?);
        } else {
            songs.push(song_item(item, version).ok_or(ReadError::Corrupt)?);
        }
    }
    Ok(ScheduleFile {
        title: title.to_owned(),
        items: songs,
        scripture,
    })
}

fn song_item(item: &Value, version: u64) -> Option<Item> {
    if item.get("kind")?.as_str()? != "song" {
        return None;
    }
    let revision = item.get("revision")?.as_i64().filter(|r| *r > 0)?;
    let song = song_from_json(item.get("song")?)?;
    // A choice the embedded song does not have is dropped, not an error.
    let arrangement = match item.get("arrangement").filter(|_| version >= 2) {
        Some(value) => Some(VariantId(id_from(value)?)),
        None => None,
    }
    .filter(|id| song.variants.iter().any(|v| v.id == *id));
    // Version 4: the item's theme snapshot (M1-08). A damaged theme makes the
    // file corrupt rather than silently restyling it.
    let theme = match version {
        4.. => theme_from_json(item)?,
        _ => None,
    };
    Some(Item {
        source: Version {
            id: id_from(item.get("song_id")?)?,
            revision,
        },
        song,
        arrangement,
        theme,
        remarks: remarks_since(item, version)?,
    })
}

/// An older file cannot have them; whatever it says is ignored.
fn remarks_since(item: &Value, version: u64) -> Option<Option<Remarks>> {
    if version < u64::from(REMARKS_VERSION) {
        return Some(None);
    }
    remarks_from_json(item)
}

fn read_error(error: &io::Error) -> ReadError {
    if error.kind() == io::ErrorKind::NotFound {
        ReadError::NotFound
    } else {
        ReadError::Unreadable(error.to_string())
    }
}

/// Reads at most `MAX_FILE_BYTES + 1` bytes: a larger file is refused without
/// loading it.
pub fn read(path: &Path) -> Result<ScheduleFile, ReadError> {
    let file = fs::File::open(path).map_err(|e| read_error(&e))?;
    let metadata = file.metadata().map_err(|e| read_error(&e))?;
    if !metadata.is_file() {
        return Err(ReadError::Unreadable("not a file".into()));
    }
    if metadata.len() > MAX_FILE_BYTES as u64 {
        return Err(ReadError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| read_error(&e))?;
    decode(&bytes)
}

/// Writes `bytes` to a temporary file beside `path`, syncs it, then replaces
/// `path`. A failure at any step removes the temporary file and leaves the
/// previous `path` byte-identical.
pub fn write_atomic_with(
    path: &Path,
    bytes: &[u8],
    write: impl FnOnce(&mut fs::File, &[u8]) -> io::Result<()>,
    replace: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|m| m.permissions().readonly()) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the file is read-only",
        ));
    }
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    let temp = path.with_file_name(name);
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        write(&mut file, bytes)?;
        file.sync_all()?;
        drop(file);
        replace(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_with(
        path,
        bytes,
        |file, bytes| file.write_all(bytes),
        |from, to| fs::rename(from, to),
    )
}

pub type Writer = Arc<dyn Fn(&Path, &[u8]) -> io::Result<()> + Send + Sync>;

pub fn default_writer() -> Writer {
    Arc::new(write_atomic)
}

enum Job {
    Read(PathBuf),
    Write(PathBuf, Box<ScheduleFile>),
}

#[derive(Debug)]
pub enum Reply {
    Read(PathBuf, Result<ScheduleFile, ReadError>),
    Written(PathBuf, Result<(), WriteError>),
}

/// Reads and writes schedule files on its own thread; replies are polled.
pub struct Worker {
    jobs: Option<SyncSender<Job>>,
    replies: Receiver<Reply>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(writer: Writer) -> io::Result<Self> {
        let (jobs, job_rx) = mpsc::sync_channel::<Job>(QUEUE);
        let (reply_tx, replies) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("sela-schedule-file".into())
            .spawn(move || {
                for job in job_rx {
                    let reply = match job {
                        Job::Read(path) => {
                            let result = read(&path);
                            Reply::Read(path, result)
                        }
                        Job::Write(path, file) => {
                            let result = encode(&file).and_then(|bytes| {
                                writer(&path, &bytes).map_err(|e| WriteError::Io(e.to_string()))
                            });
                            Reply::Written(path, result)
                        }
                    };
                    let _ = reply_tx.send(reply);
                }
            })?;
        Ok(Self {
            jobs: Some(jobs),
            replies,
            thread: Some(thread),
        })
    }

    /// `false` when the queue is full or the thread is gone.
    pub fn read(&self, path: PathBuf) -> bool {
        self.submit(Job::Read(path))
    }

    pub fn write(&self, path: PathBuf, file: ScheduleFile) -> bool {
        self.submit(Job::Write(path, Box::new(file)))
    }

    fn submit(&self, job: Job) -> bool {
        matches!(
            self.jobs.as_ref().map(|jobs| jobs.try_send(job)),
            Some(Ok(()))
        )
    }

    pub fn poll(&self) -> Option<Reply> {
        self.replies.try_recv().ok()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Queued writes still finish; the handle is detached so a slow disk
        // never delays the UI thread.
        self.jobs = None;
        self.thread.take();
    }
}

#[cfg(test)]
mod tests;
