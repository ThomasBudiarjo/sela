//! Song and theme tools, run on the assistant's thread over its own library
//! connection. A song is replaced as a new revision, so schedules and Live
//! keep what they hold, as with an edit in the Song Editor.
use super::{Tool, http::Transport, web};
use crate::{
    arrangement::SectionId,
    background::{Background, Fill},
    element::{Element, Elements},
    format::{Align, Margins, Outline, Shadow, Size, SlideFormat, VAlign},
    song_order::SongOrder,
    storage::{Error, Id, Repository, Section, Song, Version},
    theme::{Kind, Theme, ThemeId},
};
use serde_json::{Map, Value, json};
use std::{collections::HashMap, path::PathBuf, time::Duration};

pub fn tools() -> Vec<Tool> {
    let format = json!({ "type": "object", "description":
        "Text look. Only the fields given change; null returns a field to the theme's.",
        "properties": {
            "font": { "type": ["string", "null"], "description": "An installed font family" },
            "bold": { "type": ["boolean", "null"] },
            "italic": { "type": ["boolean", "null"] },
            "underline": { "type": ["boolean", "null"] },
            "size": { "type": ["string", "null"], "description":
                "\"auto\" fits the text to the slide, or points from 1 to 288" },
            "color": { "type": ["string", "null"], "description": "#rrggbb" },
            "align": { "type": ["string", "null"], "description": "left, center or right" },
            "valign": { "type": ["string", "null"], "description": "top, middle or bottom" },
            "outline": { "type": ["boolean", "null"] },
            "shadow": { "type": ["boolean", "null"] },
            "margins": { "type": ["object", "null"], "description": "Points on a 1080-high slide",
                "properties": { "left": { "type": "integer" }, "right": { "type": "integer" },
                    "top": { "type": "integer" }, "bottom": { "type": "integer" } } } } });
    let ids = json!({ "type": "array", "items": { "type": "string" } });
    let background = json!({ "type": ["string", "null"], "description":
        "A color as #rrggbb, \"black\", or null to follow the song or theme" });
    let object = |properties: Value, required: &[&str]| json!({ "type": "object", "properties": properties, "required": required });
    let tool = |name, description: &str, schema| Tool {
        name,
        description: description.into(),
        schema,
    };
    let kinds = json!({ "type": "string", "enum": KINDS });
    vec![
        tool(
            "search_songs",
            "Finds songs in the library by title, lyrics, label, author or number. An empty \
             query lists the library by title, 100 at a time from `offset`.",
            object(
                json!({ "query": { "type": "string" }, "offset": { "type": "integer" } }),
                &["query"],
            ),
        ),
        tool(
            "get_song",
            "A song's fields, slides (label, lyrics, format, background) and theme.",
            object(json!({ "song_id": { "type": "string" } }), &["song_id"]),
        ),
        tool(
            "save_song",
            "Creates a song, or changes the one named by song_id. When changing, fields left \
             out stay as they are, and `slides`, if given, replaces every slide. Each entry of \
             `slides` is one slide on the screen; a label such as \"Verse 1\" or \"Chorus\" \
             starts a group and following slides of that group have an empty label. Text boxes, \
             shapes, pictures and videos, `elements` in get_song, cannot be changed here; they stay \
             on the slide with the same lyrics, or else on the one in the same place.",
            object(
                json!({
                    "song_id": { "type": "string" },
                    "title": { "type": "string" },
                    "authors": { "type": "string" },
                    "copyright": { "type": "string" },
                    "administrator": { "type": "string" },
                    "song_number": { "type": "string", "description": "CCLI number, digits" },
                    "background": background,
                    "slides": { "type": "array", "items": object(json!({
                        "label": { "type": "string" },
                        "lyrics": { "type": "string", "description": "Lines separated by \\n" },
                        "format": format,
                        "background": background }), &["lyrics"]) }
                }),
                &[],
            ),
        ),
        tool(
            "import_lyrics",
            "Saves a search_lyrics result as a new song without retyping it: one label per \
             stanza, repeated stanzas as Chorus, and at most `lines_per_slide` lines (default \
             4) on a slide.",
            object(
                json!({
                    "lyrics_id": { "type": "integer" },
                    "title": { "type": "string" },
                    "authors": { "type": "string" },
                    "lines_per_slide": { "type": "integer" }
                }),
                &["lyrics_id"],
            ),
        ),
        tool(
            "format_songs",
            "Changes the text look or background of whole songs, or of the slides numbered in \
             `slides` (from 1).",
            object(
                json!({ "song_ids": ids, "slides": { "type": "array",
                    "items": { "type": "integer" } }, "format": format, "background": background }),
                &["song_ids"],
            ),
        ),
        tool(
            "delete_songs",
            "Deletes songs from the library. This cannot be undone; schedules that use them \
             keep their copy.",
            object(json!({ "song_ids": ids }), &["song_ids"]),
        ),
        tool(
            "list_themes",
            "The library's themes, what each is for (`kind`), and which one is the default for songs, \
             scriptures or presentations without their own. The `elements` of a theme are on every \
             slide, except those with `theme_elements` false in get_song; neither can be changed \
             here.",
            object(json!({}), &[]),
        ),
        tool(
            "save_theme",
            "Creates a theme, or changes the one named by theme_id. A theme sets the look of \
             every song that uses it, so prefer it to formatting many songs one by one. `kind` \
             is what a new theme is for, a song unless it says otherwise; it cannot change.",
            object(
                json!({ "theme_id": { "type": "string" }, "name": { "type": "string" },
                    "format": format, "background": background,
                    "show_copyright": { "type": "boolean" }, "kind": kinds }),
                &[],
            ),
        ),
        tool(
            "delete_theme",
            "Deletes a theme; its songs return to the default theme.",
            object(json!({ "theme_id": { "type": "string" } }), &["theme_id"]),
        ),
        tool(
            "set_theme",
            "Applies a theme to songs, or makes it the default of its kind when song_ids is left \
             out: a scripture theme then shows every Bible verse. A null theme_id removes the \
             choice, for the default the one of `kind`.",
            object(
                json!({ "theme_id": { "type": ["string", "null"] }, "song_ids": ids, "kind": kinds }),
                &["theme_id"],
            ),
        ),
    ]
}

pub struct Library {
    path: PathBuf,
    open: Option<Repository>,
}

type Outcome = Result<Value, String>;

fn problem(error: Error) -> String {
    match error {
        Error::Invalid => "Sela refused it: a field is too long, empty or not allowed".into(),
        Error::Missing => "no such song or theme".into(),
        Error::Conflict => "it changed meanwhile; read it again".into(),
        Error::Locked => "the library is busy; try again".into(),
        other => format!("the library failed: {other:?}"),
    }
}

pub fn hex(bytes: &[u8; 16]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<[u8; 16]> {
    let text = text.trim();
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    let mut out = [0; 16];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

fn color(text: &str) -> Result<[u8; 3], String> {
    let digits = text.trim().trim_start_matches('#');
    match u32::from_str_radix(digits, 16) {
        Ok(rgb) if digits.len() == 6 => {
            let [_, r, g, b] = rgb.to_be_bytes();
            Ok([r, g, b])
        }
        _ => Err(format!("{text:?} is not a color like #ffcc00")),
    }
}

fn show_color(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// `Some(None)` clears, `None` leaves alone.
fn background(input: &Value) -> Result<Option<Option<Background>>, String> {
    match input {
        Value::String(text) if text.eq_ignore_ascii_case("black") => {
            Ok(Some(Some(Background::color([0; 3]))))
        }
        Value::String(text) => Ok(Some(Some(Background::color(color(text)?)))),
        Value::Null => Ok(Some(None)),
        _ => Err("a background is a color or null".into()),
    }
}

fn show_elements(elements: &Elements) -> Value {
    let shown = |e: &Element| match (e.image(), e.video()) {
        (Some(image), _) => json!({ "picture": image.name }),
        (_, Some(video)) => json!({ "video": video.name }),
        _ => json!({ "shape": format!("{:?}", e.shape), "words": e.words }),
    };
    elements.list.iter().map(shown).collect()
}

fn show_background(background: &Background) -> Value {
    match &background.fill {
        Fill::None => "black".into(),
        Fill::Color(rgb) => show_color(*rgb).into(),
        Fill::Media(image) => {
            json!({ "image": image.as_ref().map(|image| image.name.clone()) })
        }
        Fill::Video { video, .. } => json!({ "video": video.name }),
    }
}

/// The look an outline or shadow gets when it is only switched on (the
/// values of the observed EasyWorship default theme, EW8-OBS-029).
const OUTLINE: Outline = Outline {
    enabled: true,
    color: [0; 3],
    size: 7,
    opacity: 100,
    edge: crate::format::LineEdge::OUTER,
};
const SHADOW: Shadow = Shadow {
    enabled: true,
    color: [0; 3],
    angle: 315,
    offset: 18,
    blur: 9,
    opacity: 90,
};

fn apply_format(format: &mut SlideFormat, input: &Value) -> Result<(), String> {
    let Some(fields) = input.as_object() else {
        return Err("format must be an object".into());
    };
    let flag = |v: &Value| match v {
        Value::Null => Ok(None),
        Value::Bool(on) => Ok(Some(*on)),
        other => Err(format!("{other} is not true, false or null")),
    };
    let word = |v: &Value| v.as_str().map(|s| s.trim().to_ascii_lowercase());
    for (name, value) in fields {
        match name.as_str() {
            "font" => format.font = value.as_str().map(str::to_owned),
            "bold" => format.bold = flag(value)?,
            "italic" => format.italic = flag(value)?,
            "underline" => format.underline = flag(value)?,
            "color" => format.color = value.as_str().map(color).transpose()?,
            "size" => {
                let number = value
                    .as_u64()
                    .or_else(|| word(value).and_then(|w| w.trim_end_matches("pt").parse().ok()));
                format.size = match (value, number) {
                    (Value::Null, _) => None,
                    (_, Some(n)) => Some(Size::Fixed(u16::try_from(n).unwrap_or(u16::MAX))),
                    _ if word(value).as_deref() == Some("auto") => Some(Size::Auto),
                    _ => return Err("size is \"auto\" or a number of points".into()),
                }
            }
            "align" => {
                format.align = match word(value).as_deref() {
                    None => None,
                    Some("left") => Some(Align::Left),
                    Some("center") => Some(Align::Center),
                    Some("right") => Some(Align::Right),
                    Some(other) => return Err(format!("{other:?} is not an alignment")),
                }
            }
            "valign" => {
                format.valign = match word(value).as_deref() {
                    None => None,
                    Some("top") => Some(VAlign::Top),
                    Some("middle" | "center") => Some(VAlign::Middle),
                    Some("bottom") => Some(VAlign::Bottom),
                    Some(other) => return Err(format!("{other:?} is not an alignment")),
                }
            }
            "outline" => {
                format.outline = flag(value)?.map(|enabled| Outline {
                    enabled,
                    ..format.outline.unwrap_or(OUTLINE)
                })
            }
            "shadow" => {
                format.shadow = flag(value)?.map(|enabled| Shadow {
                    enabled,
                    ..format.shadow.unwrap_or(SHADOW)
                })
            }
            "margins" => {
                let old = format.margins.unwrap_or(Margins {
                    left: 0,
                    right: 0,
                    top: 0,
                    bottom: 0,
                });
                let side = |name: &str, old: u16| {
                    value[name]
                        .as_u64()
                        .map_or(old, |n| u16::try_from(n).unwrap_or(u16::MAX))
                };
                format.margins = value.is_object().then(|| Margins {
                    left: side("left", old.left),
                    right: side("right", old.right),
                    top: side("top", old.top),
                    bottom: side("bottom", old.bottom),
                });
            }
            other => return Err(format!("unknown format field {other:?}")),
        }
    }
    if format.is_valid() {
        Ok(())
    } else {
        Err("a format value is out of range".into())
    }
}

fn show_format(format: &SlideFormat) -> Value {
    let mut out = Map::new();
    let mut put = |name: &str, value: Option<Value>| {
        if let Some(value) = value {
            out.insert(name.into(), value);
        }
    };
    put("font", format.font.clone().map(Value::from));
    put("bold", format.bold.map(Value::from));
    put("italic", format.italic.map(Value::from));
    put("underline", format.underline.map(Value::from));
    put(
        "size",
        format.size.map(|size| match size {
            Size::Auto => "auto".into(),
            Size::Fixed(points) => points.into(),
        }),
    );
    put("color", format.color.map(|c| show_color(c).into()));
    put(
        "align",
        format.align.map(|a| format!("{a:?}").to_lowercase().into()),
    );
    put(
        "valign",
        format
            .valign
            .map(|a| format!("{a:?}").to_lowercase().into()),
    );
    put("outline", format.outline.map(|o| o.enabled.into()));
    put("shadow", format.shadow.map(|s| s.enabled.into()));
    put(
        "margins",
        format
            .margins
            .map(|m| json!({ "left": m.left, "right": m.right, "top": m.top, "bottom": m.bottom })),
    );
    out.into()
}

/// Which old slide each new one is made from: the one with the same words, or
/// else the one in the same place.
fn sources(new: &[String], old: &[Section]) -> Vec<Option<usize>> {
    let mut from = vec![None; new.len()];
    let old: Vec<_> = old.iter().map(|s| tidy(&s.lyrics)).collect();
    let same = |lyrics: &String, at: usize| old[at] == *lyrics;
    // In its place first, so that slides with equal words keep their own.
    type Fits<'a> = &'a dyn Fn(usize, &String, usize) -> bool;
    let rules: [Fits; 3] = [
        &|i, lyrics, at| i == at && same(lyrics, at),
        &|_, lyrics, at| same(lyrics, at),
        &|i, _, at| i == at,
    ];
    for fits in rules {
        for (i, lyrics) in new.iter().enumerate() {
            if from[i].is_none() {
                from[i] =
                    (0..old.len()).find(|at| !from.contains(&Some(*at)) && fits(i, lyrics, *at));
            }
        }
    }
    from
}

fn tidy(lyrics: &str) -> String {
    let lyrics = lyrics.replace("\r\n", "\n");
    lyrics.trim_matches('\n').to_owned()
}

fn slides(input: &Value, old: &[Section]) -> Result<Vec<Section>, String> {
    let list = input.as_array().ok_or("slides must be a list")?;
    let mut words = Vec::new();
    for slide in list {
        let lyrics = slide["lyrics"].as_str();
        words.push(tidy(lyrics.ok_or("every slide needs lyrics")?));
    }
    let sources = sources(&words, old);
    let mut out = Vec::new();
    for (i, (slide, lyrics)) in list.iter().zip(words).enumerate() {
        // Slides keep their identity by position, so arrangements that name
        // them still do.
        let kept = old.get(i);
        // The look goes with the elements. A slide that is new here looks like
        // the one that was in its place, without the elements that moved on.
        let source = sources[i].map(|at| &old[at]);
        let look = source.or(kept);
        let mut section = Section {
            elements: source.map(|s| s.elements.clone()).unwrap_or_default(),
            id: kept.map_or_else(SectionId::allocate, |s| s.id),
            label: slide["label"].as_str().unwrap_or("").trim().to_owned(),
            lyrics,
            format: look.map(|s| s.format.clone()).unwrap_or_default(),
            background: look.and_then(|s| s.background.clone()),
        };
        if let Some(format) = slide.get("format") {
            apply_format(&mut section.format, format)?;
        }
        if let Some(value) = slide.get("background")
            && let Some(changed) = background(value)?
        {
            section.background = changed;
        }
        out.push(section);
    }
    Ok(out)
}

/// Lyrics text as slides: stanzas at blank lines, the first repeated stanza
/// as Chorus, the others numbered verses, long stanzas over several slides.
pub fn split_lyrics(text: &str, lines_per_slide: usize) -> Vec<(String, String)> {
    let per_slide = lines_per_slide.clamp(1, 12);
    let mut stanzas: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.lines().map(str::trim) {
        match stanzas.last_mut() {
            Some(last) if !line.is_empty() => last.push(line),
            Some(last) if !last.is_empty() => stanzas.push(Vec::new()),
            _ => {}
        }
    }
    stanzas.retain(|s| !s.is_empty());
    let key = |s: &[&str]| s.join("\n").to_lowercase();
    let mut count: HashMap<String, usize> = HashMap::new();
    for stanza in &stanzas {
        *count.entry(key(stanza)).or_default() += 1;
    }
    let chorus = stanzas.iter().map(|s| key(s)).find(|k| count[k] > 1);
    let mut verses: HashMap<String, usize> = HashMap::new();
    let mut out = Vec::new();
    for stanza in &stanzas {
        let k = key(stanza);
        let mut label = if Some(&k) == chorus.as_ref() {
            "Chorus".to_owned()
        } else {
            let next = verses.len() + 1;
            format!("Verse {}", verses.entry(k).or_insert(next))
        };
        // Even slides: 6 lines at 4 a slide are 3 and 3, not 4 and 2.
        let parts = stanza.len().div_ceil(per_slide);
        for part in stanza.chunks(stanza.len().div_ceil(parts)) {
            out.push((std::mem::take(&mut label), part.join("\n")));
        }
    }
    out
}

fn text<'a>(input: &'a Value, name: &str) -> Option<&'a str> {
    input[name].as_str()
}

fn required<'a>(input: &'a Value, name: &str) -> Result<&'a str, String> {
    text(input, name).ok_or_else(|| format!("{name} is missing"))
}

impl Library {
    pub fn new(path: PathBuf) -> Self {
        Self { path, open: None }
    }

    /// Runs `work` on the library, waiting a little for another writer.
    fn with<T>(
        &mut self,
        mut work: impl FnMut(&mut Repository) -> Result<T, Error>,
    ) -> Result<T, String> {
        for attempt in 0.. {
            let result = match &mut self.open {
                Some(open) => work(open),
                None => Repository::open(&self.path).and_then(|open| {
                    let open = self.open.insert(open);
                    work(open)
                }),
            };
            match result {
                Err(Error::Locked) if attempt < 20 => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                other => return other.map_err(problem),
            }
        }
        unreachable!()
    }

    fn heads(&mut self) -> Result<Vec<(Version, String)>, String> {
        self.with(|db| db.library(SongOrder::default()))
    }

    /// The current version of each song named in `input[name]`.
    fn versions(&mut self, input: &Value, name: &str) -> Result<Vec<Version>, String> {
        let ids = input[name]
            .as_array()
            .ok_or_else(|| format!("{name} must be a list of song ids"))?;
        let heads = self.heads()?;
        ids.iter()
            .map(|id| {
                let id = id.as_str().unwrap_or("");
                unhex(id)
                    .and_then(|id| heads.iter().find(|(v, _)| v.id == Id(id)))
                    .map(|(v, _)| *v)
                    .ok_or_else(|| format!("there is no song {id:?}"))
            })
            .collect()
    }

    /// Runs one of [`tools`]; `None` for another tool's name. True beside the
    /// result means that the operator's lists must be read again.
    pub fn run(
        &mut self,
        name: &str,
        input: &Value,
        transport: &dyn Transport,
    ) -> Option<(Outcome, bool)> {
        let (result, writes) = match name {
            "search_songs" => (self.search(input), false),
            "get_song" => (self.get(input), false),
            "save_song" => (self.save(input), true),
            "import_lyrics" => (self.import(input, transport), true),
            "format_songs" => (self.format(input), true),
            "delete_songs" => (self.delete(input), true),
            "list_themes" => (self.themes(), false),
            "save_theme" => (self.save_theme(input), true),
            "delete_theme" => (self.delete_theme(input), true),
            "set_theme" => (self.set_theme(input), true),
            _ => return None,
        };
        Some((result, writes))
    }

    fn search(&mut self, input: &Value) -> Outcome {
        let query = text(input, "query").unwrap_or("").trim().to_owned();
        let song = |v: &Version, title: &str| json!({ "song_id": hex(&v.id.0), "title": title });
        if query.is_empty() {
            let offset = input["offset"].as_u64().unwrap_or(0) as usize;
            let all = self.heads()?;
            let page: Vec<Value> = all
                .iter()
                .skip(offset)
                .take(100)
                .map(|(v, title)| song(v, title))
                .collect();
            return Ok(json!({ "total": all.len(), "songs": page }));
        }
        let found = self.with(|db| db.search(&query, 0))?;
        let songs: Vec<Value> = found
            .hits
            .iter()
            .take(100)
            .map(|hit| song(&hit.version, &hit.title))
            .collect();
        Ok(json!({ "songs": songs, "more": found.truncated || found.hits.len() > 100 }))
    }

    fn one(&mut self, id: &str) -> Result<(Version, Song), String> {
        let version = self.versions(&json!({ "ids": [id] }), "ids")?[0];
        Ok((version, self.with(|db| db.song(version))?))
    }

    fn get(&mut self, input: &Value) -> Outcome {
        let (version, song) = self.one(required(input, "song_id")?)?;
        let theme = self.with(|db| db.song_theme(version.id))?;
        let slides: Vec<Value> = song
            .sections
            .iter()
            .map(|s| {
                let mut slide = json!({ "label": s.label, "lyrics": s.lyrics });
                if !s.format.is_default() {
                    slide["format"] = show_format(&s.format);
                }
                if let Some(background) = &s.background {
                    slide["background"] = show_background(background);
                }
                if !s.elements.is_empty() {
                    slide["elements"] = show_elements(&s.elements);
                }
                if s.elements.alone {
                    slide["theme_elements"] = false.into();
                }
                slide
            })
            .collect();
        Ok(json!({
            "song_id": hex(&version.id.0), "title": song.title, "authors": song.authors,
            "copyright": song.copyright, "administrator": song.administrator,
            "song_number": song.song_number,
            "background": song.master.as_ref().map(show_background),
            "theme_id": theme.map(|t| hex(&t.0)), "slides": slides,
            "arrangements": song.variants.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(),
        }))
    }

    fn save(&mut self, input: &Value) -> Outcome {
        let (previous, mut song) = match text(input, "song_id") {
            Some(id) => {
                let (version, song) = self.one(id)?;
                (Some(version), song)
            }
            None => {
                required(input, "title")?;
                (None, blank())
            }
        };
        for (name, field) in [
            ("title", &mut song.title),
            ("authors", &mut song.authors),
            ("copyright", &mut song.copyright),
            ("administrator", &mut song.administrator),
            ("song_number", &mut song.song_number),
        ] {
            if let Some(value) = text(input, name) {
                *field = value.trim().to_owned();
            }
        }
        if let Some(value) = input.get("background")
            && let Some(changed) = background(value)?
        {
            song.master = changed;
        }
        if let Some(value) = input.get("slides") {
            song.sections = slides(value, &song.sections)?;
            // Arrangements lose the slides that are gone.
            for variant in &mut song.variants {
                variant
                    .occurrences
                    .retain(|o| song.sections.iter().any(|s| s.id == o.section));
            }
            song.variants.retain(|v| !v.occurrences.is_empty());
        }
        if song.sections.is_empty() {
            return Err("a song needs at least one slide".into());
        }
        self.store(previous, song)
    }

    fn store(&mut self, previous: Option<Version>, song: Song) -> Outcome {
        let version = self.with(|db| db.save_song(previous, song.clone()))?;
        Ok(json!({ "song_id": hex(&version.id.0), "title": song.title,
                   "slides": song.sections.len(), "saved": true }))
    }

    fn import(&mut self, input: &Value, transport: &dyn Transport) -> Outcome {
        let id = input["lyrics_id"].as_u64().ok_or("lyrics_id is missing")?;
        let lyrics = web::get_lyrics(transport, id)?;
        let lines = input["lines_per_slide"].as_u64().unwrap_or(4) as usize;
        let mut song = blank();
        song.title = text(input, "title").unwrap_or(&lyrics.title).to_owned();
        song.authors = text(input, "authors").unwrap_or(&lyrics.artist).to_owned();
        song.sections = split_lyrics(&lyrics.text, lines)
            .into_iter()
            .map(|(label, lyrics)| Section {
                elements: Default::default(),
                id: SectionId::allocate(),
                label,
                lyrics,
                format: SlideFormat::default(),
                background: None,
            })
            .collect();
        self.store(None, song)
    }

    fn format(&mut self, input: &Value) -> Outcome {
        let versions = self.versions(input, "song_ids")?;
        let numbers: Option<Vec<u64>> = input["slides"]
            .as_array()
            .map(|list| list.iter().filter_map(Value::as_u64).collect());
        let fill = input.get("background").map(background).transpose()?;
        // Every song is checked before the first is saved.
        let mut songs = Vec::new();
        for version in versions {
            let mut song = self.with(|db| db.song(version))?;
            if numbers.is_none()
                && let Some(Some(changed)) = &fill
            {
                song.master = changed.clone();
            }
            let count = song.sections.len();
            if let Some(n) = numbers
                .iter()
                .flatten()
                .find(|n| **n == 0 || **n > count as u64)
            {
                return Err(format!("{:?} has {count} slides, not {n}", song.title));
            }
            for (i, section) in song.sections.iter_mut().enumerate() {
                if numbers
                    .as_ref()
                    .is_some_and(|n| !n.contains(&(i as u64 + 1)))
                {
                    continue;
                }
                if let Some(format) = input.get("format") {
                    apply_format(&mut section.format, format)?;
                }
                if let Some(Some(changed)) = &fill {
                    section.background = numbers.as_ref().and(changed.clone());
                }
            }
            songs.push((version, song));
        }
        let changed = songs.len();
        for (version, song) in songs {
            self.store(Some(version), song)?;
        }
        Ok(json!({ "changed_songs": changed }))
    }

    fn delete(&mut self, input: &Value) -> Outcome {
        let versions = self.versions(input, "song_ids")?;
        for version in &versions {
            self.with(|db| db.delete_song(*version))?;
        }
        Ok(json!({ "deleted": versions.len() }))
    }

    fn themes(&mut self) -> Outcome {
        let set = self.with(|db| db.themes())?;
        let themes: Vec<Value> = set
            .themes
            .iter()
            .map(|t| {
                json!({ "theme_id": hex(&t.id.0), "name": t.name,
                        "format": show_format(&t.format),
                        "background": t.background.as_ref().map(show_background),
                        "elements": show_elements(&t.elements),
                        "show_copyright": t.show_copyright,
                        "kind": KINDS[t.kind.index()],
                        "default": set.defaults[t.kind.index()] == Some(t.id) })
            })
            .collect();
        Ok(json!({ "themes": themes }))
    }

    fn save_theme(&mut self, input: &Value) -> Outcome {
        let mut theme = match text(input, "theme_id") {
            Some(id) => {
                let id = unhex(id).ok_or("there is no such theme")?;
                let set = self.with(|db| db.themes())?;
                let found = set.themes.into_iter().find(|t| t.id.0 == id);
                found.ok_or("there is no such theme")?
            }
            None => Theme {
                id: ThemeId::allocate(),
                name: required(input, "name")?.trim().to_owned(),
                kind: kind(input)?,
                ..Theme::built_in()
            },
        };
        if let Some(name) = text(input, "name") {
            theme.name = name.trim().to_owned();
        }
        if let Some(format) = input.get("format") {
            match &theme.masters {
                None => apply_format(&mut theme.format, format)?,
                Some(masters) => {
                    // A title and a content are not of one size: that, and the
                    // margins, are for words that are not in a box.
                    let mut elements = masters.elements(None).clone();
                    for holder in elements.list.iter_mut().filter(|e| e.role.is_some()) {
                        let own = holder.format.placement();
                        apply_format(&mut holder.format, format)?;
                        holder.format = SlideFormat {
                            size: own.size,
                            valign: own.valign,
                            margins: own.margins,
                            ..std::mem::take(&mut holder.format)
                        };
                    }
                    let masters = masters.with(None, elements);
                    apply_format(&mut theme.format, format)?;
                    theme = theme.with_masters(masters);
                }
            }
        }
        if let Some(value) = input.get("background")
            && let Some(changed) = background(value)?
        {
            theme.background = changed;
        }
        if let Some(show) = input["show_copyright"].as_bool() {
            theme.show_copyright = show;
        }
        if !theme.is_valid() {
            return Err("a theme value is out of range".into());
        }
        self.with(|db| db.save_theme(&theme))?;
        Ok(json!({ "theme_id": hex(&theme.id.0), "saved": true }))
    }

    fn theme(input: &Value) -> Result<Option<ThemeId>, String> {
        match text(input, "theme_id") {
            None => Ok(None),
            Some(id) => unhex(id)
                .map(|id| Some(ThemeId(id)))
                .ok_or_else(|| "there is no such theme".into()),
        }
    }

    fn delete_theme(&mut self, input: &Value) -> Outcome {
        let id = Self::theme(input)?.ok_or("theme_id is missing")?;
        self.with(|db| db.delete_theme(id))?;
        Ok(json!({ "deleted": true }))
    }

    fn set_theme(&mut self, input: &Value) -> Outcome {
        let theme = Self::theme(input)?;
        if input["song_ids"].is_array() {
            let songs: Vec<Id> = self
                .versions(input, "song_ids")?
                .iter()
                .map(|v| v.id)
                .collect();
            self.with(|db| db.set_song_themes(&songs, theme))?;
            return Ok(json!({ "changed_songs": songs.len() }));
        }
        // A theme is the default of its own kind.
        let kind = match theme {
            Some(id) => {
                let set = self.with(|db| db.themes())?;
                set.get(id).ok_or("there is no such theme")?.kind
            }
            None => kind(input)?,
        };
        self.with(|db| db.set_default_theme(kind, theme))?;
        Ok(json!({ "default_changed": true }))
    }
}

/// As `theme::Kind::ALL`.
const KINDS: [&str; 3] = ["song", "scripture", "presentation"];

fn kind(input: &Value) -> Result<Kind, String> {
    let Some(name) = text(input, "kind") else {
        return Ok(Kind::Song);
    };
    let at = KINDS.iter().position(|kind| *kind == name);
    at.map(|at| Kind::ALL[at])
        .ok_or_else(|| format!("kind is one of {}", KINDS.join(", ")))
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
        sections: Vec::new(),
        variants: Vec::new(),
        master: None,
        looping: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::http::{Request, Response};

    struct Lyrics;
    impl Transport for Lyrics {
        fn send(&self, request: Request) -> Result<Response, String> {
            assert_eq!(request.url, "https://lrclib.net/api/get/7");
            let body = json!({ "id": 7, "trackName": "Test Hymn", "artistName": "Nobody",
                "plainLyrics": "One\nTwo\nThree\nFour\nFive\nSix\n\nRefrain\n\nNew\n\nRefrain" });
            Ok(Response {
                status: 200,
                retry_after: None,
                content_type: "application/json".into(),
                body: Box::new(std::io::Cursor::new(body.to_string())),
            })
        }
    }

    fn library() -> (tempfile::TempDir, Library) {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::new(dir.path().join("library.sqlite"));
        (dir, library)
    }

    fn run(library: &mut Library, name: &str, input: Value) -> Outcome {
        library.run(name, &input, &Lyrics).unwrap().0
    }

    #[test]
    fn lyrics_split_into_labelled_even_slides() {
        let split = split_lyrics("A\nB\nC\nD\nE\nF\n\n\nR\n\nG\n\nr\n", 4);
        let expected = [
            ("Verse 1", "A\nB\nC"),
            ("", "D\nE\nF"),
            ("Chorus", "R"),
            ("Verse 2", "G"),
            ("Chorus", "r"),
        ];
        assert_eq!(split.len(), expected.len());
        for ((label, text), want) in split.iter().zip(expected) {
            assert_eq!((label.as_str(), text.as_str()), want);
        }
        assert!(split_lyrics(" \n\n", 4).is_empty());
    }

    #[test]
    fn a_song_is_imported_found_changed_formatted_and_deleted() {
        let (_dir, mut library) = library();
        let saved = run(&mut library, "import_lyrics", json!({ "lyrics_id": 7 })).unwrap();
        let id = saved["song_id"].as_str().unwrap().to_owned();
        assert_eq!(saved["slides"], 5);
        let found = run(&mut library, "search_songs", json!({ "query": "refrain" })).unwrap();
        assert_eq!(found["songs"][0]["song_id"], *id);

        let input = json!({ "song_ids": [id], "slides": [2],
            "format": { "bold": true, "color": "#FFCC00", "size": "auto", "shadow": true },
            "background": "#102030" });
        run(&mut library, "format_songs", input).unwrap();
        let song = run(&mut library, "get_song", json!({ "song_id": id })).unwrap();
        assert!(song["slides"][0].get("format").is_none());
        assert_eq!(song["slides"][1]["format"]["color"], "#ffcc00");
        assert_eq!(song["slides"][1]["background"], "#102030");

        // Fields left out stay; the slide keeps its look by position.
        let input = json!({ "song_id": id, "authors": "Somebody", "slides": [
            { "label": "Verse 1", "lyrics": "One" }, { "lyrics": "Two" } ] });
        run(&mut library, "save_song", input).unwrap();
        let song = run(&mut library, "get_song", json!({ "song_id": id })).unwrap();
        assert_eq!(
            (&song["title"], &song["authors"]),
            (&"Test Hymn".into(), &"Somebody".into())
        );
        assert_eq!(song["slides"].as_array().unwrap().len(), 2);
        assert_eq!(song["slides"][1]["format"]["bold"], true);

        run(&mut library, "delete_songs", json!({ "song_ids": [id] })).unwrap();
        assert!(run(&mut library, "get_song", json!({ "song_id": id })).is_err());
    }

    #[test]
    fn a_song_names_what_stands_on_its_slides() {
        let (_dir, mut library) = library();
        let song = json!({ "title": "A", "slides": [{ "lyrics": "x" }] });
        let id = run(&mut library, "save_song", song).unwrap()["song_id"].clone();
        let (version, mut song) = library.one(id.as_str().unwrap()).unwrap();
        let mut words = Element::text(crate::element::tests::FRAME);
        words.words = "Hi".into();
        let image = crate::background::ImageRef {
            name: "sun.png".into(),
            sha256: [7; 32],
        };
        let picture = Element::picture(image, crate::element::tests::FRAME);
        song.sections[0].elements.list = vec![words, picture];
        song.sections[0].elements.alone = true;
        let mut theme = Theme::new("Church");
        theme.elements.list = song.sections[0].elements.list.clone();
        library.with(|db| db.save_theme(&theme)).unwrap();
        library
            .with(|db| db.save_song(Some(version), song.clone()))
            .unwrap();
        let shown = run(&mut library, "get_song", json!({ "song_id": id })).unwrap();
        let named = json!([{ "shape": "Rectangle", "words": "Hi" }, { "picture": "sun.png" }]);
        assert_eq!(shown["slides"][0]["elements"], named);
        assert_eq!(shown["slides"][0]["theme_elements"], false);
        let themes = run(&mut library, "list_themes", json!({})).unwrap();
        assert_eq!(themes["themes"][0]["elements"], named);
    }

    #[test]
    fn the_look_of_a_presentation_theme_is_that_of_its_boxes() {
        use crate::element::{Role, SlideKind};
        let (_dir, mut library) = library();
        let church = crate::theme::tests::church();
        library.with(|db| db.save_theme(&church)).unwrap();
        let input =
            json!({ "theme_id": hex(&church.id.0), "format": { "bold": true, "size": 90 } });
        run(&mut library, "save_theme", input).unwrap();
        let theme = library.with(|db| db.themes()).unwrap().themes.remove(0);
        assert_eq!(theme.format.bold, Some(true));
        let masters = theme.masters();
        let title = masters.of(SlideKind::Title).elements.holding(Role::Title);
        let format = &title.unwrap().format;
        assert_eq!((format.bold, format.color), (Some(true), Some([200, 0, 0])));
        // Titles and content keep a size each.
        let own = SlideKind::Title.space(Role::Title).format.size;
        assert_eq!(format.size, own);
        assert_eq!(theme.format.size, Some(Size::Fixed(90)));
    }

    #[test]
    fn elements_stay_with_the_words_they_were_put_beside() {
        // Stored with the line ends of Windows; the assistant writes others.
        let old: Vec<_> = ["one\r\nI", "two", "three", "two"]
            .into_iter()
            .enumerate()
            .map(|(n, words)| {
                let mut element = Element::text(crate::element::tests::FRAME);
                element.words = format!("beside {n}");
                Section {
                    elements: Elements {
                        kind: Default::default(),
                        list: vec![element],
                        behind: 0,
                        alone: false,
                    },
                    id: SectionId::allocate(),
                    label: String::new(),
                    lyrics: words.into(),
                    format: Default::default(),
                    background: Some(Background::color([n as u8; 3])),
                }
            })
            .collect();
        // The old slide whose elements each has, and the one whose background.
        let after = |words: &[&str]| {
            let input: Vec<_> = words.iter().map(|w| json!({ "lyrics": w })).collect();
            let new = slides(&input.into(), &old).unwrap();
            let from = |s: &Section| {
                let beside = |at: &usize| s.elements == old[*at].elements;
                let behind = |at: &usize| s.background == old[*at].background;
                ((0..4).find(beside), (0..4).find(behind))
            };
            new.iter().map(from).collect::<Vec<_>>()
        };
        let both = |at| (Some(at), Some(at));
        // One taken out, one changed, and one put in front.
        assert_eq!(after(&["one\nI", "three"]), [both(0), both(2)]);
        assert_eq!(after(&["one\nI", "2"]), [both(0), both(1)]);
        assert_eq!(
            after(&["zero", "one\nI", "two"]),
            [(None, Some(0)), both(0), both(1)]
        );
        // Equal words each keep their own.
        assert_eq!(after(&["zero", "", "", "two"])[3], both(3));
    }

    #[test]
    fn a_refused_change_saves_nothing() {
        let (_dir, mut library) = library();
        let song = json!({ "title": "A", "slides": [{ "lyrics": "x" }] });
        let id = run(&mut library, "save_song", song).unwrap()["song_id"].clone();
        for input in [
            json!({ "song_ids": [id, "nope"], "format": { "bold": true } }),
            json!({ "song_ids": [id], "slides": [2], "format": { "bold": true } }),
            json!({ "song_ids": [id], "format": { "size": 9999 } }),
            json!({ "song_ids": [id], "format": { "colour": "#ffffff" } }),
        ] {
            assert!(run(&mut library, "format_songs", input).is_err());
        }
        let song = run(&mut library, "get_song", json!({ "song_id": id })).unwrap();
        assert!(song["slides"][0].get("format").is_none());
        assert!(
            run(
                &mut library,
                "save_song",
                json!({ "title": "B", "slides": [] })
            )
            .is_err()
        );
        assert!(
            run(
                &mut library,
                "save_song",
                json!({ "slides": [{ "lyrics": "x" }] })
            )
            .is_err()
        );
    }

    #[test]
    fn themes_are_made_applied_and_removed() {
        let (_dir, mut library) = library();
        let song = json!({ "title": "A", "slides": [{ "lyrics": "x" }] });
        let id = run(&mut library, "save_song", song).unwrap()["song_id"].clone();
        let input = json!({ "name": "Night", "background": "#000033",
            "format": { "align": "left", "margins": { "left": 100 } } });
        let theme = run(&mut library, "save_theme", input).unwrap()["theme_id"].clone();
        run(
            &mut library,
            "set_theme",
            json!({ "theme_id": theme, "song_ids": [id] }),
        )
        .unwrap();
        let song = run(&mut library, "get_song", json!({ "song_id": id })).unwrap();
        assert_eq!(song["theme_id"], theme);
        run(&mut library, "set_theme", json!({ "theme_id": theme })).unwrap();
        let list = run(&mut library, "list_themes", json!({})).unwrap();
        assert_eq!(list["themes"][0]["default"], true);
        assert_eq!(list["themes"][0]["format"]["margins"]["left"], 100);
        run(&mut library, "delete_theme", json!({ "theme_id": theme })).unwrap();
        let list = run(&mut library, "list_themes", json!({})).unwrap();
        assert!(list["themes"].as_array().unwrap().is_empty());
    }
}
