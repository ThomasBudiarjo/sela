//! Per-profile settings file: versioned text, atomic replace, and a worker
//! thread so the operator never touches the disk on the UI thread.
//!
//! Format: first line `sela-settings <version>`, then `key=value` lines.
//! Unknown keys are ignored so a newer build's file still loads; an unknown
//! (newer) version is treated as unreadable rather than guessed at.

use crate::alerts::{Backing, Corner, Edge, Look, MAX_SPEED};
use crate::capitals::{Capitals, Listed};
use crate::clocks::{self, Format};
use crate::format::{Join, LineEdge, LinePlace, MAX_OPACITY, Margins, Script, SlideFormat};
use crate::i18n::Language;
use crate::labels::{Label, Labels};
use crate::output_fonts::{LABEL_SIZES, OutputFonts};
use crate::output_place::{self, OutputPlace};
use crate::pane_layout::{self, Layout};
use crate::scripture::passage::{self, MIN_SIZES, PART_SIZES, Place};
use crate::services::{MAX_SERVICES, Service};
use crate::slides::{CopyrightOptions, VerseFont};
use crate::song_order::{SongOrder, SongSort};
use crate::transition::{Transition, Transitions};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::JoinHandle,
};

pub const VERSION: u32 = 1;
pub const FILE_NAME: &str = "settings.txt";
const HEADER: &str = "sela-settings";
const QUEUE: usize = 8;
pub const MAX_RECENT: usize = 10;

/// How the Schedule draws its items (EW8-OBS-110).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ItemsView {
    Small,
    #[default]
    Medium,
    Large,
    /// Titles only, without notes.
    Summary,
}

impl ItemsView {
    pub const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::Summary];

    fn name(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
            Self::Summary => "summary",
        }
    }
}

/// What the top of the window is made of (EW8-OBS-111).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowView {
    #[default]
    PreviewLive,
    /// One pane for both, with a picture of the output above the Schedule.
    Combined,
    /// Live with a large picture of the output; Preview is in the resources.
    ResourcePreview,
}

impl WindowView {
    const NAMES: [(Self, &str); 2] = [
        (Self::Combined, "combined"),
        (Self::ResourcePreview, "resource"),
    ];
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Device name of the audience output monitor (for example `\\.\DISPLAY6`);
    /// `None` means the default non-primary monitor.
    pub output_monitor: Option<String>,
    /// Operator UI language; the default (English) is not written to the file.
    pub language: Language,
    /// Schedule files most recently saved or opened, newest first, at most
    /// `MAX_RECENT` and without duplicates. Stored as `recent=<path>` lines
    /// (a key added within version 1: older builds ignore it, and a file
    /// without it loads with an empty list).
    pub recent_schedules: Vec<PathBuf>,
    /// Songs list order (`song_sort`, `song_sort_descending`; keys added
    /// within version 1, written only when not the default).
    pub song_order: SongOrder,
    /// Splitters, Resources collapsed state and window placement saved at the
    /// last normal close; `None` means the default layout.
    pub layout: Option<Layout>,
    /// Options › Main Output › Song › Copyright Info (`copyright_display`,
    /// `copyright_first_slide`, `license_info`; keys added within version 1,
    /// written only when not the default).
    pub copyright: CopyrightOptions,
    /// Default Font and Song Font of Options › Main Output with "Show
    /// Verse/Chorus Label" (`font_*`; written only when not the default). The
    /// Copyright Font is `copyright.font`.
    pub fonts: OutputFonts,
    /// Stage (Foldback) output, Options › Foldback (M3-01/M3-02). Keys
    /// `stage_*` were added within version 1 and are written only when not
    /// the default, so older builds ignore them.
    pub stage: StageSettings,
    /// Preview and Live list their slides as text instead of pictures
    /// (`preview_text`, `live_text`; written only when on).
    pub preview_text: bool,
    pub live_text: bool,
    /// The first rows of the View menu (`view`, written only when not Preview
    /// and Live).
    pub view: WindowView,
    /// Contiguous in the Schedule's view menu (`contiguous=1`, written only when
    /// on): Preview and Live Combined shows the whole Schedule.
    pub contiguous: bool,
    /// View › Interface Color › Dark (`interface=dark`, written only then).
    pub dark: bool,
    /// Options › Advanced › "Advance Schedule after Go Live is pressed" is
    /// off (`advance_schedule=0`, written only then; EW default: on).
    pub hold_schedule: bool,
    /// Options › Main Output › General › Custom Position: there instead of on
    /// `output_monitor` (`output_place=left,top,width,height`).
    pub output_place: Option<OutputPlace>,
    /// Screen Margins on the same page (`screen_margins=left,top,right,bottom`).
    pub screen_margins: Margins,
    /// Options › Advanced › "Show live screen on startup" (`live_on_start=1`,
    /// written only then; EW default: on).
    pub live_on_start: bool,
    /// Auto-Expand Items When Dragging in the menu of a Schedule row
    /// (`expand_on_drag=1`, written only when on).
    pub expand_on_drag: bool,
    /// View in the same menu (`schedule_view`, written only when not Medium).
    pub schedule_view: ItemsView,
    /// Check Schedule for changes… does not come up when a schedule opens
    /// (`check_schedule=0`, written only then; EW default: it does).
    pub no_schedule_check: bool,
    /// Options › Main Output › Alerts (`alert_*`; written only when not the
    /// default).
    pub alerts: AlertSettings,
    /// Options › Main Output › Scripture (`scripture_*`; written only when not
    /// the default).
    pub scripture: passage::Options,
    /// "Enable support for displaying scriptures" on the same page is off: there
    /// is no Scriptures tab (`scripture_support=0`, written only then).
    pub no_scripture_tab: bool,
    /// Options › Main Output › Transitions (`transition_slide`, `_black`,
    /// `_clear`, `_logo`; written only when not the default).
    pub transitions: Transitions,
    /// Options › Service Intervals, one `service=` line each, in the order
    /// they were added.
    pub services: Vec<Service>,
    /// Options › Slide Labels, one `label=` line for each row, written only when
    /// the table is not the default.
    pub labels: Labels,
}

/// Options › Main Output › Alerts, with the defaults of EW8-OBS-056.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlertSettings {
    pub nursery: bool,
    pub message: bool,
    pub look: Look,
    /// "Automatically Remove After" is on, and its seconds.
    pub auto_remove: bool,
    pub remove_after: u16,
}

/// Bounds of `AlertSettings::remove_after`, in seconds.
pub const REMOVE_AFTER: std::ops::RangeInclusive<u16> = 5..=99 * 60 + 59;

impl Default for AlertSettings {
    fn default() -> Self {
        Self {
            nursery: true,
            message: true,
            look: Look::default(),
            auto_remove: true,
            remove_after: 60,
        }
    }
}

/// "ffcc00".
fn parse_color(text: &str) -> Option<[u8; 3]> {
    let digits = text.len() == 6 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let [_, r, g, b] = u32::from_str_radix(text, 16).ok()?.to_be_bytes();
    digits.then_some([r, g, b])
}

impl AlertSettings {
    /// Takes one `alert_*` line; a value out of bounds keeps the default.
    fn accept(&mut self, key: &str, value: &str) {
        let backing = |backing: &mut Backing| {
            let Some((color, opacity)) = value.split_once(',') else {
                return;
            };
            let opacity = opacity.parse().ok().filter(|o: &u8| *o <= 100);
            if let (Some(color), Some(opacity)) = (parse_color(color), opacity) {
                *backing = Backing { color, opacity };
            }
        };
        match key {
            "alert_nursery" => self.nursery = value != "0",
            "alert_message" => self.message = value != "0",
            "alert_nursery_box" => backing(&mut self.look.nursery),
            "alert_message_box" => backing(&mut self.look.message),
            "alert_corner" => {
                if let Some(at) = CORNERS.iter().position(|code| *code == value) {
                    self.look.corner = Corner::ALL[at];
                }
            }
            "alert_edge" if value == "top" => self.look.edge = Edge::Top,
            "alert_speed" => {
                if let Some(speed) = value.parse().ok().filter(|s| (1..=MAX_SPEED).contains(s)) {
                    self.look.speed = speed;
                }
            }
            "alert_remove" => self.auto_remove = value != "0",
            "alert_remove_after" => {
                if let Some(secs) = value.parse().ok().filter(|s| REMOVE_AFTER.contains(s)) {
                    self.remove_after = secs;
                }
            }
            _ => {}
        }
    }

    fn render(&self, text: &mut String) {
        let default = Self::default();
        let mut line = |changed: bool, key: &str, value: String| {
            if changed {
                text.push_str(&format!("{key}={value}\n"));
            }
        };
        let backing = |b: Backing| {
            let [r, g, bl] = b.color;
            format!("{r:02x}{g:02x}{bl:02x},{}", b.opacity)
        };
        let (look, was) = (self.look, default.look);
        line(!self.nursery, "alert_nursery", "0".into());
        line(!self.message, "alert_message", "0".into());
        line(
            look.nursery != was.nursery,
            "alert_nursery_box",
            backing(look.nursery),
        );
        line(
            look.message != was.message,
            "alert_message_box",
            backing(look.message),
        );
        line(
            look.corner != was.corner,
            "alert_corner",
            CORNERS[look.corner as usize].into(),
        );
        line(look.edge != was.edge, "alert_edge", "top".into());
        line(
            look.speed != was.speed,
            "alert_speed",
            look.speed.to_string(),
        );
        line(!self.auto_remove, "alert_remove", "0".into());
        line(
            self.remove_after != default.remove_after,
            "alert_remove_after",
            self.remove_after.to_string(),
        );
    }
}

/// The rows of `Transitions`, as the file names them.
const TRANSITIONS: [&str; 4] = ["slide", "black", "clear", "logo"];

/// Values of `alert_corner` and the like, in `Corner::ALL` order.
const CORNERS: [&str; 4] = ["top-left", "top-right", "bottom-left", "bottom-right"];

/// Options › Foldback › General (EW8-OBS-056: "Enable support for Foldback
/// Output" plus its own monitor) and Sela's stage content switches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageSettings {
    /// Start the stage output together with Live output (EW default: off).
    pub enabled: bool,
    /// Device name of the stage monitor; `None` means the first monitor that
    /// is neither primary nor the audience monitor.
    pub monitor: Option<String>,
    /// Custom Position, which counts instead of the monitor, and Screen Margins
    /// (M1-16a), written as those of the audience output.
    pub place: Option<OutputPlace>,
    pub margins: Margins,
    /// Time of day (default on), its `clocks::clock` format and its corner.
    pub clock: bool,
    pub clock_format: String,
    pub clock_corner: Corner,
    /// Next slide area (default on).
    pub next: bool,
    /// Time to a service (default off); never in the corner of the clock.
    pub service: bool,
    pub service_format: Format,
    pub service_overrun: bool,
    pub service_corner: Corner,
}

impl Default for StageSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            monitor: None,
            place: None,
            margins: Margins::default(),
            clock: true,
            clock_format: "HH:NN".into(),
            clock_corner: Corner::TopRight,
            next: true,
            service: false,
            service_format: Format::HoursMinutesLastSeconds,
            service_overrun: false,
            service_corner: Corner::TopLeft,
        }
    }
}

impl StageSettings {
    /// Takes one `stage_*` line; a value it does not know keeps the default.
    fn accept(&mut self, key: &str, value: &str) {
        let corner = CORNERS.iter().position(|code| *code == value);
        let corner = corner.map(|at| Corner::ALL[at]);
        match key {
            "stage_enabled" => self.enabled = value == "1",
            "stage_monitor" if !value.is_empty() && !value.chars().any(char::is_control) => {
                self.monitor = Some(value.to_owned());
            }
            "stage_place" => self.place = OutputPlace::parse(value),
            "stage_margins" => self.margins = output_place::parse_margins(value),
            "stage_clock" => self.clock = value != "0",
            "stage_clock_format" if clocks::is_pattern(value) => {
                self.clock_format = value.to_owned();
            }
            "stage_clock_corner" => self.clock_corner = corner.unwrap_or(self.clock_corner),
            "stage_next" => self.next = value != "0",
            "stage_service" => self.service = value == "1",
            "stage_service_format" => {
                let known = Format::ALL.into_iter().find(|f| f.name() == value);
                self.service_format = known.unwrap_or(self.service_format);
            }
            "stage_service_overrun" => self.service_overrun = value == "1",
            "stage_service_corner" => {
                self.service_corner = corner.unwrap_or(self.service_corner);
            }
            _ => {}
        }
    }

    fn render(&self, text: &mut String) {
        let was = Self::default();
        let mut line = |changed: bool, key: &str, value: &str| {
            if changed {
                text.push_str(&format!("{key}={value}\n"));
            }
        };
        line(self.enabled, "stage_enabled", "1");
        if let Some(name) = &self.monitor {
            let writable = !name.is_empty() && !name.chars().any(char::is_control);
            line(writable, "stage_monitor", name);
        }
        if let Some(place) = self.place {
            line(true, "stage_place", &place.render());
        }
        line(
            self.margins != was.margins,
            "stage_margins",
            &output_place::render_margins(self.margins),
        );
        line(!self.clock, "stage_clock", "0");
        line(
            self.clock_format != was.clock_format && clocks::is_pattern(&self.clock_format),
            "stage_clock_format",
            &self.clock_format,
        );
        line(
            self.clock_corner != was.clock_corner,
            "stage_clock_corner",
            CORNERS[self.clock_corner as usize],
        );
        line(!self.next, "stage_next", "0");
        line(self.service, "stage_service", "1");
        line(
            self.service_format != was.service_format,
            "stage_service_format",
            self.service_format.name(),
        );
        line(self.service_overrun, "stage_service_overrun", "1");
        line(
            self.service_corner != was.service_corner,
            "stage_service_corner",
            CORNERS[self.service_corner as usize],
        );
    }
}

/// The saved layout of `path`, read without side effects. Unreadable or
/// corrupt files give `None` here; `load` handles the backup and note.
pub fn peek_layout(path: &Path) -> Option<Layout> {
    peek(path)?.layout
}

/// The saved settings of `path`, read without side effects and within
/// `MAX_FILE_BYTES`; `None` when unreadable or corrupt.
pub fn peek(path: &Path) -> Option<Settings> {
    let text = String::from_utf8(read_bounded(path).ok()?).ok()?;
    parse(&text).ok()
}

/// Largest settings file read. A real one is a few hundred bytes; ten recent
/// paths of the longest Windows length still fit. A larger file is damaged
/// and is treated as unreadable instead of being read into memory.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

fn read_bounded(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "settings file is too large",
        ));
    }
    Ok(bytes)
}

impl Settings {
    /// Moves `path` to the front of the recent schedules.
    pub fn remember_recent(&mut self, path: PathBuf) {
        self.recent_schedules.retain(|p| *p != path);
        self.recent_schedules.insert(0, path);
        self.recent_schedules.truncate(MAX_RECENT);
    }

    pub fn forget_recent(&mut self, path: &Path) {
        self.recent_schedules.retain(|p| p != path);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    Header,
    Version(u32),
    Line(usize),
}

pub fn parse(text: &str) -> Result<Settings, ParseError> {
    if text.is_empty() {
        return Err(ParseError::Empty);
    }
    // LF, CRLF and a bare CR (old Mac line ends, a stray CR from an editor)
    // all end a line, so a CR never becomes part of a path or name.
    let text = text.replace("\r\n", "\n");
    let mut lines = text.split(['\n', '\r']);
    let header = lines.next().ok_or(ParseError::Empty)?;
    let version = header
        .strip_prefix(HEADER)
        .and_then(|rest| rest.trim().parse::<u32>().ok())
        .ok_or(ParseError::Header)?;
    if version == 0 || version > VERSION {
        return Err(ParseError::Version(version));
    }
    let mut settings = Settings::default();
    let mut layout = pane_layout::Parts::default();
    let mut labels = Vec::new();
    for (index, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let (key, value) = line.split_once('=').ok_or(ParseError::Line(index + 2))?;
        if layout.accept(key, value) {
            continue;
        }
        // A name or path with control characters cannot be saved faithfully
        // (`render` leaves it out), so it is ignored like an unknown value.
        let usable = !value.is_empty() && !value.chars().any(char::is_control);
        if key == "output_monitor" && usable {
            settings.output_monitor = Some(value.to_owned());
        } else if key == "output_place" {
            settings.output_place = OutputPlace::parse(value);
        } else if key == "screen_margins" {
            settings.screen_margins = output_place::parse_margins(value);
        } else if key == "live_on_start" {
            settings.live_on_start = value == "1";
        } else if key == "language" {
            // Unknown codes are ignored like unknown keys: English applies.
            settings.language = Language::from_code(value).unwrap_or_default();
        } else if key == "song_sort" {
            settings.song_order.sort = SongSort::from_code(value).unwrap_or_default();
        } else if key == "song_sort_descending" {
            settings.song_order.descending = value == "1";
        } else if key == "copyright_display" {
            // Only an explicit 0 turns the observed default (on) off.
            settings.copyright.display = value != "0";
        } else if key == "copyright_first_slide" {
            settings.copyright.first_slide_only = value == "1";
        } else if key == "license_info" {
            settings.copyright.license_info = CopyrightOptions::clean_license(value);
        } else if key == "font_copyright" {
            accept_font(&mut settings.copyright.font, value);
        } else if let Some(look) = key.strip_prefix("font_copyright_") {
            accept_look(&mut settings.copyright.font, look, value);
        } else if key.starts_with("font_") {
            accept_fonts(&mut settings.fonts, key, value);
        } else if key == "preview_text" {
            settings.preview_text = value == "1";
        } else if key == "live_text" {
            settings.live_text = value == "1";
        } else if key == "view" {
            let named = WindowView::NAMES.into_iter().find(|(_, n)| *n == value);
            settings.view = named.map_or_else(Default::default, |(view, _)| view);
        } else if key == "contiguous" {
            settings.contiguous = value == "1";
        } else if key == "interface" {
            settings.dark = value == "dark";
        } else if key == "advance_schedule" {
            settings.hold_schedule = value == "0";
        } else if key == "expand_on_drag" {
            settings.expand_on_drag = value == "1";
        } else if key == "check_schedule" {
            settings.no_schedule_check = value == "0";
        } else if key == "schedule_view" {
            let named = ItemsView::ALL.into_iter().find(|v| v.name() == value);
            settings.schedule_view = named.unwrap_or_default();
        } else if key.starts_with("alert_") {
            settings.alerts.accept(key, value);
        } else if key == "scripture_support" {
            settings.no_scripture_tab = value == "0";
        } else if key.starts_with("scripture_") {
            accept_scripture(&mut settings.scripture, key, value);
        } else if let Some(row) = key.strip_prefix("transition_") {
            if let Some(at) = TRANSITIONS.iter().position(|name| *name == row)
                && let Some(transition) = Transition::parse(value)
            {
                *settings.transitions.row_mut(at) = transition;
            }
        } else if key == "service" {
            if settings.services.len() < MAX_SERVICES {
                settings.services.extend(Service::parse(value));
            }
        } else if key == "label" {
            labels.extend(Label::parse(value));
        } else if key.starts_with("stage_") {
            settings.stage.accept(key, value);
        } else if key == "recent" && usable {
            // Lines are newest first; keep the first occurrence of a path.
            let path = PathBuf::from(value);
            if settings.recent_schedules.len() < MAX_RECENT
                && !settings.recent_schedules.contains(&path)
            {
                settings.recent_schedules.push(path);
            }
        }
    }
    if !labels.is_empty() {
        settings.labels = Labels::new(labels);
    }
    let stage = &mut settings.stage;
    if stage.clock_corner == stage.service_corner {
        let was = StageSettings::default();
        (stage.clock_corner, stage.service_corner) = (was.clock_corner, was.service_corner);
    }
    settings.layout = layout.finish();
    Ok(settings)
}

pub fn render(settings: &Settings) -> String {
    let mut text = format!("{HEADER} {VERSION}\n");
    // A value with a control character (a line break would corrupt the
    // file) is left out rather than saved as a different name or path.
    let writable = |value: &str| !value.is_empty() && !value.chars().any(char::is_control);
    if let Some(name) = settings.output_monitor.as_deref().filter(|n| writable(n)) {
        text.push_str(&format!("output_monitor={name}\n"));
    }
    if let Some(place) = settings.output_place {
        text.push_str(&format!("output_place={}\n", place.render()));
    }
    if settings.screen_margins != Margins::default() {
        let margins = output_place::render_margins(settings.screen_margins);
        text.push_str(&format!("screen_margins={margins}\n"));
    }
    if settings.live_on_start {
        text.push_str("live_on_start=1\n");
    }
    if settings.language != Language::default() {
        text.push_str(&format!("language={}\n", settings.language.code()));
    }
    if settings.song_order.sort != SongSort::default() {
        text.push_str(&format!("song_sort={}\n", settings.song_order.sort.code()));
    }
    if settings.song_order.descending {
        text.push_str("song_sort_descending=1\n");
    }
    if !settings.copyright.display {
        text.push_str("copyright_display=0\n");
    }
    if settings.copyright.first_slide_only {
        text.push_str("copyright_first_slide=1\n");
    }
    let license = CopyrightOptions::clean_license(&settings.copyright.license_info);
    if !license.is_empty() {
        text.push_str(&format!("license_info={license}\n"));
    }
    render_fonts(&settings.fonts, &settings.copyright.font, &mut text);
    if settings.preview_text {
        text.push_str("preview_text=1\n");
    }
    if settings.live_text {
        text.push_str("live_text=1\n");
    }
    let named = WindowView::NAMES
        .into_iter()
        .find(|(view, _)| *view == settings.view);
    if let Some((_, name)) = named {
        text.push_str(&format!("view={name}\n"));
    }
    if settings.contiguous {
        text.push_str("contiguous=1\n");
    }
    if settings.dark {
        text.push_str("interface=dark\n");
    }
    if settings.hold_schedule {
        text.push_str("advance_schedule=0\n");
    }
    if settings.expand_on_drag {
        text.push_str("expand_on_drag=1\n");
    }
    if settings.no_schedule_check {
        text.push_str("check_schedule=0\n");
    }
    if settings.schedule_view != ItemsView::default() {
        text.push_str(&format!(
            "schedule_view={}\n",
            settings.schedule_view.name()
        ));
    }
    settings.alerts.render(&mut text);
    if settings.no_scripture_tab {
        text.push_str("scripture_support=0\n");
    }
    render_scripture(settings.scripture.clone(), &mut text);
    for (name, row) in TRANSITIONS.iter().zip(settings.transitions.rows()) {
        if row != Transition::default() {
            text.push_str(&format!("transition_{name}={}\n", row.render()));
        }
    }
    for service in &settings.services {
        text.push_str(&format!("service={}\n", service.render()));
    }
    if settings.labels != Labels::default() {
        for label in settings.labels.rows() {
            text.push_str(&format!("label={}\n", label.render()));
        }
    }
    settings.stage.render(&mut text);
    for path in settings.recent_schedules.iter().take(MAX_RECENT) {
        // A path that is not valid Unicode cannot be written back either.
        if let Some(path) = path.to_str().filter(|p| writable(p)) {
            text.push_str(&format!("recent={path}\n"));
        }
    }
    if let Some(layout) = &settings.layout {
        text.push_str(&layout.render());
    }
    text
}

const STYLES: [(&str, (bool, bool)); 4] = [
    ("regular", (false, false)),
    ("bold", (true, false)),
    ("italic", (false, true)),
    ("bold-italic", (true, true)),
];

/// A font as the bytes the library keeps of it, in hexadecimal: what each kind
/// of font may say, and its bounds, are in one place (`SlideFormat::decode`).
fn accept_font(font: &mut SlideFormat, value: &str) {
    let digits = value.as_bytes().chunks(2).map(|pair| {
        let pair = std::str::from_utf8(pair)
            .ok()
            .filter(|pair| pair.len() == 2)?;
        let digits = pair.bytes().all(|b| b.is_ascii_hexdigit());
        u8::from_str_radix(pair, 16).ok().filter(|_| digits)
    });
    // An empty value is a font that says nothing.
    let decoded = match value {
        "" => Some(SlideFormat::default()),
        _ => digits
            .collect::<Option<Vec<u8>>>()
            .and_then(|bytes| SlideFormat::decode(&bytes)),
    };
    if let Some(decoded) = decoded.filter(|font| font.timing.is_none()) {
        *font = SlideFormat {
            // Sela wrote it before the font at first.
            capitals: font.capitals,
            ..decoded
        };
    }
}

const CAPITALS: [(&str, Capitals); 3] = [
    ("written", Capitals::AsWritten),
    ("lines", Capitals::Lines),
    ("all", Capitals::Words),
];

const SCRIPTS: [(&str, Script); 3] = [
    ("normal", Script::Normal),
    ("super", Script::Super),
    ("sub", Script::Sub),
];
const LINE_PLACES: [(&str, LinePlace); 3] = [
    ("outer", LinePlace::Outer),
    ("center", LinePlace::Center),
    ("inner", LinePlace::Inner),
];
const JOINS: [(&str, Join); 3] = [
    ("round", Join::Round),
    ("bevel", Join::Bevel),
    ("miter", Join::Miter),
];

fn named<T: Copy>(all: &[(&str, T)], name: &str) -> Option<T> {
    let found = all.iter().find(|(own, _)| *own == name);
    found.map(|(_, value)| *value)
}

fn name_of<T: PartialEq>(all: &[(&'static str, T)], value: &T) -> &'static str {
    let found = all.iter().find(|(_, own)| own == value);
    found.map_or("", |(name, _)| name)
}

/// What `SlideFormat::encode` leaves out has keys of its own, since an older Sela
/// would refuse the whole font for it. The edge of an outline comes after it.
fn accept_look(font: &mut SlideFormat, look: &str, value: &str) {
    match look {
        "capitals" => font.capitals = named(&CAPITALS, value),
        "script" => font.script = named(&SCRIPTS, value),
        "opacity" => font.opacity = value.parse().ok().filter(|o| *o <= MAX_OPACITY),
        "wrap" => {
            font.wrap = match value {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            }
        }
        "outline" => {
            let edge = value.split_once(',').and_then(|(place, join)| {
                Some(LineEdge {
                    place: named(&LINE_PLACES, place)?,
                    join: named(&JOINS, join)?,
                })
            });
            if let Some(outline) = &mut font.outline {
                outline.edge = edge.unwrap_or_default();
            }
        }
        _ => {}
    }
}

/// Takes one `font_*` line; a value out of bounds keeps the default.
fn accept_fonts(fonts: &mut OutputFonts, key: &str, value: &str) {
    match key {
        "font_default" => accept_font(&mut fonts.default, value),
        "font_song" => accept_font(&mut fonts.song, value),
        "font_label" => accept_font(&mut fonts.label, value),
        "font_title" => accept_font(&mut fonts.title, value),
        "font_subtitle" => accept_font(&mut fonts.subtitle, value),
        "font_content" => accept_font(&mut fonts.content, value),
        "font_words" => fonts.listed.on = value == "1",
        "font_word_list" => fonts.listed.words = Listed::parse(value),
        "font_label_show" => fonts.show_label = value == "1",
        "font_label_size" => {
            let percent = value.parse().ok().filter(|p| LABEL_SIZES.contains(p));
            fonts.label_percent = percent.unwrap_or(fonts.label_percent);
        }
        _ => {
            for (font, name) in [
                (&mut fonts.default, "font_default_"),
                (&mut fonts.song, "font_song_"),
                (&mut fonts.title, "font_title_"),
                (&mut fonts.subtitle, "font_subtitle_"),
                (&mut fonts.content, "font_content_"),
            ] {
                if let Some(look) = key.strip_prefix(name) {
                    accept_look(font, look, value);
                }
            }
        }
    }
}

fn render_fonts(fonts: &OutputFonts, copyright: &SlideFormat, text: &mut String) {
    let default = OutputFonts::default();
    for (key, font, was) in [
        ("font_default", &fonts.default, &default.default),
        ("font_song", &fonts.song, &default.song),
        ("font_label", &fonts.label, &default.label),
        ("font_title", &fonts.title, &default.title),
        ("font_subtitle", &fonts.subtitle, &default.subtitle),
        ("font_content", &fonts.content, &default.content),
        ("font_copyright", copyright, &SlideFormat::default()),
    ] {
        if !font.is_valid() {
            continue;
        }
        let stored = font.stored();
        if stored != *was {
            let bytes = if stored.is_default() {
                Vec::new()
            } else {
                stored.encode()
            };
            let digits: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            text.push_str(&format!("{key}={digits}\n"));
        }
        let mut look = |look: &str, value: &str| {
            text.push_str(&format!("{key}_{look}={value}\n"));
        };
        if let Some(how) = font.capitals {
            look("capitals", name_of(&CAPITALS, &how));
        }
        if let Some(script) = font.script {
            look("script", name_of(&SCRIPTS, &script));
        }
        if let Some(opacity) = font.opacity {
            look("opacity", &opacity.to_string());
        }
        if let Some(wrap) = font.wrap {
            look("wrap", if wrap { "1" } else { "0" });
        }
        let edge = font.outline.map(|outline| outline.edge);
        if let Some(edge) = edge.filter(|edge| *edge != LineEdge::OUTER) {
            let (place, join) = (
                name_of(&LINE_PLACES, &edge.place),
                name_of(&JOINS, &edge.join),
            );
            look("outline", &format!("{place},{join}"));
        }
    }
    if fonts.listed.on {
        text.push_str("font_words=1\n");
    }
    if fonts.listed.words != default.listed.words {
        text.push_str(&format!("font_word_list={}\n", fonts.listed.text()));
    }
    if fonts.show_label {
        text.push_str("font_label_show=1\n");
    }
    if fonts.label_percent != default.label_percent {
        text.push_str(&format!("font_label_size={}\n", fonts.label_percent));
    }
}

/// The fonts of the Scripture tab by what their keys begin with.
fn scripture_fonts(options: &mut passage::Options) -> [(&'static str, &mut VerseFont); 3] {
    [
        ("scripture_font", &mut options.words_font),
        ("scripture_number_font", &mut options.number_font),
        ("scripture_reference_font", &mut options.reference_font),
    ]
}

fn is_font_name(name: &str) -> bool {
    let format = SlideFormat {
        font: Some(name.to_owned()),
        ..SlideFormat::default()
    };
    format.is_valid()
}

/// Takes the line of a font: its name, or one ending in `_style`, `_color` or
/// `_size`.
fn accept_scripture_font(font: &mut VerseFont, what: &str, value: &str) {
    match what {
        "" if is_font_name(value) => font.name = Some(value.to_owned()),
        "_style" => {
            let style = STYLES.iter().find(|(name, _)| *name == value);
            font.style = style.map(|(_, style)| *style).or(font.style);
        }
        "_color" => font.color = parse_color(value).or(font.color),
        "_size" => {
            let percent = value.parse().ok().filter(|p| PART_SIZES.contains(p));
            font.percent = percent.unwrap_or(font.percent);
        }
        _ => {}
    }
}

fn render_scripture_font(key: &str, font: &VerseFont, text: &mut String) {
    if let Some(name) = font.name.as_ref().filter(|name| is_font_name(name)) {
        text.push_str(&format!("{key}={name}\n"));
    }
    if let Some((name, _)) = STYLES.iter().find(|(_, style)| Some(*style) == font.style) {
        text.push_str(&format!("{key}_style={name}\n"));
    }
    if let Some([r, g, b]) = font.color {
        text.push_str(&format!("{key}_color={r:02x}{g:02x}{b:02x}\n"));
    }
    if font.percent != VerseFont::default().percent {
        text.push_str(&format!("{key}_size={}\n", font.percent));
    }
}

const PLACES: [&str; 3] = ["before", "after", "passage"];

/// The check boxes of the Scripture tab by their keys.
fn scripture_checks(options: &mut passage::Options) -> [(&'static str, &mut bool); 9] {
    [
        ("scripture_numbers", &mut options.numbers),
        ("scripture_reference", &mut options.reference),
        ("scripture_whole", &mut options.whole),
        ("scripture_indent", &mut options.indent),
        ("scripture_abbreviate", &mut options.abbreviated),
        ("scripture_spaced", &mut options.spaced),
        ("scripture_reference_only", &mut options.only),
        ("scripture_each_verse", &mut options.apart),
        ("scripture_flow", &mut options.flow),
    ]
}

/// Takes one `scripture_*` line; a value out of bounds keeps the default.
fn accept_scripture(options: &mut passage::Options, key: &str, value: &str) {
    if key == "scripture_place" {
        if let Some(at) = PLACES.iter().position(|name| *name == value) {
            options.place = Place::ALL[at];
        }
    } else if key == "scripture_min_size" {
        let size = value.parse().ok();
        options.min_size = size
            .filter(|size| MIN_SIZES.contains(size))
            .unwrap_or(options.min_size);
    } else if let Some((font, what)) = scripture_fonts(options)
        .into_iter()
        .find_map(|(name, font)| Some((font, key.strip_prefix(name)?)))
    {
        accept_scripture_font(font, what, value);
    } else {
        let mut checks = scripture_checks(options).into_iter();
        if let Some((_, on)) = checks.find(|(name, _)| *name == key)
            && matches!(value, "0" | "1")
        {
            *on = value == "1";
        }
    }
}

fn render_scripture(mut options: passage::Options, text: &mut String) {
    let mut default = passage::Options::default();
    if options.place != default.place {
        let place = PLACES[options.place as usize];
        text.push_str(&format!("scripture_place={place}\n"));
    }
    if options.min_size != default.min_size {
        text.push_str(&format!("scripture_min_size={}\n", options.min_size));
    }
    for (key, font) in scripture_fonts(&mut options) {
        render_scripture_font(key, font, text);
    }
    let checks = scripture_checks(&mut options).into_iter();
    for ((key, on), (_, was)) in checks.zip(scripture_checks(&mut default)) {
        if on != was {
            text.push_str(&format!("{key}={}\n", u8::from(*on)));
        }
    }
}

pub fn path_in(profile: &Path) -> PathBuf {
    profile.join(FILE_NAME)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Loaded {
    pub settings: Settings,
    /// Set once, when the file existed but could not be used.
    pub note: Option<String>,
}

/// Reads the settings. A missing file gives defaults silently; an unreadable
/// one gives defaults plus a note, and is renamed aside (never deleted).
pub fn load(path: &Path) -> Loaded {
    let text = match read_bounded(path) {
        Ok(bytes) => String::from_utf8(bytes).map_err(|_| ()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Loaded {
                settings: Settings::default(),
                note: None,
            };
        }
        Err(_) => Err(()),
    };
    match text.ok().and_then(|text| parse(&text).ok()) {
        Some(settings) => Loaded {
            settings,
            note: None,
        },
        None => {
            let backup = backup_path(path);
            let kept = std::fs::rename(path, &backup).is_ok();
            let note = if kept {
                format!(
                    "Settings file was unreadable; using defaults. The old file was kept as {}.",
                    backup
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                )
            } else {
                "Settings file was unreadable; using defaults.".to_owned()
            };
            Loaded {
                settings: Settings::default(),
                note: Some(note),
            }
        }
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| FILE_NAME.into());
    let mut candidate = path.with_file_name(format!("{name}.bad"));
    let mut n = 1;
    while candidate.exists() {
        candidate = path.with_file_name(format!("{name}.bad{n}"));
        n += 1;
    }
    candidate
}

/// Writes `settings` to a temporary file, syncs it, then replaces `path` with
/// `replace`. A failure before `replace` completes leaves the old file intact.
pub fn save_with(
    path: &Path,
    settings: &Settings,
    replace: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    let result = (|| {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(render(settings).as_bytes())?;
        file.sync_all()?;
        drop(file);
        replace(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

pub fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
    save_with(path, settings, |from, to| std::fs::rename(from, to))
}

/// One audience-capable monitor as reported by `sela --list-monitors`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorInfo {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
}

impl MonitorInfo {
    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            self.name.replace(['\t', '\n', '\r'], " "),
            self.width,
            self.height,
            self.x,
            self.y,
            u8::from(self.primary)
        )
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let mut parts = line.trim_end().split('\t');
        let info = Self {
            name: parts.next()?.to_owned(),
            width: parts.next()?.parse().ok()?,
            height: parts.next()?.parse().ok()?,
            x: parts.next()?.parse().ok()?,
            y: parts.next()?.parse().ok()?,
            primary: parts.next()? == "1",
        };
        (parts.next().is_none() && !info.name.is_empty()).then_some(info)
    }

    /// `\\.\DISPLAY6` shown as `DISPLAY6`.
    pub fn short_name(&self) -> &str {
        self.name.rsplit('\\').next().unwrap_or(&self.name)
    }
}

/// The `--audience` monitor argument for a saved choice.
pub fn monitor_arg(saved: Option<&str>, monitors: Option<&[MonitorInfo]>) -> String {
    match (saved, monitors) {
        (Some(name), Some(list)) if !list.iter().any(|m| m.name == name) => "secondary".into(),
        (Some(name), _) => format!("name:{name}"),
        (None, _) => "secondary".into(),
    }
}

/// The `--stage` monitor argument: that of `stage_monitor`, or the saved one
/// while the list is unknown. `None`: the stage is not started.
pub fn stage_monitor_arg(
    saved: Option<&str>,
    audience: Option<&str>,
    place: Option<OutputPlace>,
    monitors: Option<&[MonitorInfo]>,
) -> Option<String> {
    let name = match monitors {
        Some(list) => &stage_monitor(saved, audience, place, list)?.name,
        None => saved?,
    };
    Some(format!("name:{name}"))
}

/// The saved stage monitor while it is connected, else the first monitor that is
/// neither primary nor the audience's. `None` when there is no such monitor, so a
/// stage feed is never silently mapped over the audience (M3-01). Choosing the
/// audience or primary monitor explicitly is allowed.
pub fn stage_monitor<'a>(
    saved: Option<&str>,
    audience: Option<&str>,
    place: Option<OutputPlace>,
    list: &'a [MonitorInfo],
) -> Option<&'a MonitorInfo> {
    if let Some(saved) = saved.and_then(|name| list.iter().find(|m| m.name == name)) {
        return Some(saved);
    }
    // The audience monitor as `monitor_arg` resolves it.
    let audience = audience
        .filter(|name| list.iter().any(|m| m.name == *name))
        .or_else(|| list.iter().find(|m| !m.primary).map(|m| m.name.as_str()));
    let taken = |m: &MonitorInfo| match place {
        Some(place) => place.shared(&OutputPlace::of(m)) > 0,
        None => Some(m.name.as_str()) == audience,
    };
    list.iter().find(|m| !m.primary && !taken(m))
}

/// True when a saved choice is known to name no connected monitor.
pub fn monitor_missing(saved: Option<&str>, monitors: Option<&[MonitorInfo]>) -> bool {
    match (saved, monitors) {
        (Some(name), Some(list)) => !list.iter().any(|m| m.name == name),
        _ => false,
    }
}

pub type Writer = Arc<dyn Fn(&Path, &Settings) -> std::io::Result<()> + Send + Sync>;

pub fn default_writer() -> Writer {
    Arc::new(save)
}

pub type Loader = Arc<dyn Fn(&Path) -> Loaded + Send + Sync>;

pub fn default_loader() -> Loader {
    Arc::new(load)
}

enum Job {
    Load,
    // Boxed: the settings grew past clippy's large-error bound once the
    // copyright and stage options were both added (integration).
    Save(Box<Settings>),
}

#[derive(Debug)]
pub enum Reply {
    Loaded(Box<Loaded>),
    Saved(Result<(), String>),
}

/// Owns the settings file. All reads and writes happen on its own thread;
/// requests go through a bounded queue and replies are polled.
pub struct Worker {
    jobs: Option<SyncSender<Job>>,
    replies: Receiver<Reply>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(path: PathBuf, writer: Writer) -> std::io::Result<Self> {
        Self::start_with(path, writer, default_loader())
    }

    pub fn start_with(path: PathBuf, writer: Writer, loader: Loader) -> std::io::Result<Self> {
        let (jobs, job_rx) = mpsc::sync_channel::<Job>(QUEUE);
        let (reply_tx, replies) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("sela-settings".into())
            .spawn(move || {
                for job in job_rx {
                    let reply = match job {
                        Job::Load => Reply::Loaded(Box::new(loader(&path))),
                        Job::Save(settings) => Reply::Saved(
                            writer(&path, &settings).map_err(|error| error.to_string()),
                        ),
                    };
                    // A dropped receiver must not discard saves still queued.
                    let _ = reply_tx.send(reply);
                }
            })?;
        Ok(Self {
            jobs: Some(jobs),
            replies,
            thread: Some(thread),
        })
    }

    /// `false` when the queue is full; the caller reports it and may retry.
    pub fn load(&self) -> bool {
        self.submit(Job::Load)
    }

    pub fn save(&self, settings: Settings) -> bool {
        self.submit(Job::Save(Box::new(settings)))
    }

    fn submit(&self, job: Job) -> bool {
        match self.jobs.as_ref().map(|jobs| jobs.try_send(job)) {
            Some(Ok(())) => true,
            Some(Err(TrySendError::Full(_) | TrySendError::Disconnected(_))) | None => false,
        }
    }

    pub fn poll(&self) -> Option<Reply> {
        self.replies.try_recv().ok()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Closing the queue lets the thread finish every queued write and exit;
        // the handle is detached so a slow write never delays the UI thread.
        self.jobs = None;
        self.thread.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Outline;
    use std::time::{Duration, Instant};

    fn chosen(name: &str) -> Settings {
        Settings {
            output_monitor: Some(name.into()),
            ..Settings::default()
        }
    }

    #[test]
    fn layout_round_trips_and_default_layout_is_not_written() {
        assert!(!render(&Settings::default()).contains("pane_ratios"));
        let settings = Settings {
            layout: Some(Layout {
                ratios: [2000, 5000, 7000],
                collapsed: true,
                window: Some(pane_layout::Placement {
                    x: 10,
                    y: 20,
                    width: 1300,
                    height: 810,
                    maximized: false,
                }),
            }),
            ..chosen(r"\\.\DISPLAY6")
        };
        assert_eq!(parse(&render(&settings)), Ok(settings));
    }

    #[test]
    fn corrupt_layout_keeps_other_settings_and_is_overwritten_by_the_next_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        std::fs::write(
            &path,
            "sela-settings 1\nlanguage=id\npane_ratios=[1,2\nwindow=a,b,c,d\n",
        )
        .unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.note, None, "no crash, no unreadable-file backup");
        assert_eq!(loaded.settings.layout, None);
        assert_eq!(loaded.settings.language, Language::Indonesian);
        assert_eq!(peek_layout(&path), None);
        let mut settings = loaded.settings;
        settings.layout = Some(Layout::default());
        save(&path, &settings).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("pane_ratios=2400,6200,6200") && !text.contains("[1,2"));
        assert_eq!(peek_layout(&path), Some(Layout::default()));
    }

    #[test]
    fn extreme_window_coordinates_fall_back_to_the_default_layout() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        for window in [
            "-2147483648,0,1280,800",
            "0,-2147483648,1280,800",
            "2147483647,2147483647,1280,800",
            "0,0,4294967295,4294967295",
        ] {
            std::fs::write(
                &path,
                format!(
                    "sela-settings 1\nlanguage=id\npane_ratios=2000,5000,7000\nwindow={window}\n"
                ),
            )
            .unwrap();
            assert_eq!(peek_layout(&path), None, "startup read of window={window}");
            let loaded = load(&path);
            assert_eq!(loaded.note, None, "window={window}");
            assert_eq!(loaded.settings.layout, None, "window={window}");
            assert_eq!(loaded.settings.language, Language::Indonesian);
        }
    }

    #[test]
    fn language_round_trips_and_defaults_to_english() {
        let mut settings = chosen(r"\\.\DISPLAY6");
        assert!(!render(&settings).contains("language="));
        settings.language = Language::Indonesian;
        let text = render(&settings);
        assert!(text.contains("language=id\n"));
        assert_eq!(parse(&text), Ok(settings));
        assert_eq!(
            parse("sela-settings 1\nlanguage=de\n"),
            Ok(Settings::default())
        );
    }

    #[test]
    fn song_order_round_trips_and_the_default_is_not_written() {
        let mut settings = Settings::default();
        assert!(!render(&settings).contains("song_sort"));
        settings.song_order = SongOrder {
            sort: SongSort::Modified,
            descending: true,
        };
        let text = render(&settings);
        assert!(text.contains("song_sort=modified\n") && text.contains("song_sort_descending=1\n"));
        assert_eq!(parse(&text), Ok(settings.clone()));
        assert_eq!(
            parse("sela-settings 1\nsong_sort=composer\n"),
            Ok(Settings::default())
        );
        for sort in SongSort::ALL {
            settings.song_order = SongOrder {
                sort,
                descending: false,
            };
            assert_eq!(parse(&render(&settings)), Ok(settings.clone()));
        }
        assert_eq!(
            parse("sela-settings 1\nsong_sort=song_number\n")
                .unwrap()
                .song_order
                .sort,
            SongSort::SongNumber
        );
    }

    #[test]
    fn what_an_older_sela_does_not_know_of_a_font_has_keys_of_its_own() {
        let mut settings = Settings::default();
        let song = &mut settings.fonts.song;
        song.outline = Some(Outline {
            enabled: true,
            color: [1, 2, 3],
            size: 6,
            opacity: 90,
            edge: LineEdge::OUTER,
        });
        let plain = render(&settings);
        let song = &mut settings.fonts.song;
        song.outline.as_mut().unwrap().edge = LineEdge {
            place: LinePlace::Inner,
            join: Join::Miter,
        };
        song.script = Some(Script::Sub);
        song.wrap = Some(false);
        settings.fonts.default.opacity = Some(40);
        settings.copyright.font.opacity = Some(70);
        let text = render(&settings);
        assert_eq!(parse(&text), Ok(settings));
        for line in [
            "font_song_outline=inner,miter\n",
            "font_song_script=sub\n",
            "font_song_wrap=0\n",
            "font_default_opacity=40\n",
            "font_copyright_opacity=70\n",
        ] {
            assert!(text.contains(line), "{line:?} in {text}");
        }
        let font = plain.lines().find(|line| line.starts_with("font_song="));
        assert!(text.lines().any(|line| Some(line) == font), "{text}");
        // Values that there are not say nothing.
        for bad in [
            "font_song_script=high",
            "font_song_wrap=2",
            "font_song_opacity=101",
            "font_song_opacity=-1",
            "font_song_outline=inner,miter",
        ] {
            let read = parse(&format!("sela-settings 1\n{bad}\n"));
            assert_eq!(read, Ok(Settings::default()), "{bad}");
        }
        let early = format!("font_song_capitals=all\n{}\n", font.unwrap());
        let read = parse(&format!("sela-settings 1\n{early}"))
            .unwrap()
            .fonts
            .song;
        assert!(read.in_capitals() && read.outline.is_some());
    }

    #[test]
    fn each_font_of_a_presentation_has_keys_of_its_own() {
        let mut settings = Settings::default();
        let fonts = &mut settings.fonts;
        for (n, font) in [&mut fonts.title, &mut fonts.subtitle, &mut fonts.content]
            .into_iter()
            .enumerate()
        {
            font.color = Some([n as u8; 3]);
            font.opacity = Some(40 + n as u8);
        }
        let text = render(&settings);
        for line in [
            "font_title_opacity=40",
            "font_subtitle_opacity=41",
            "font_content_opacity=42",
        ] {
            assert!(text.contains(&format!("{line}\n")), "{text}");
        }
        assert_eq!(text.matches("font_").count(), 6, "{text}");
        assert_eq!(parse(&text), Ok(settings));
    }

    #[test]
    fn a_damaged_font_keeps_the_default_and_an_empty_one_says_nothing() {
        let bold = SlideFormat {
            bold: Some(true),
            ..SlideFormat::default()
        };
        let mut settings = Settings::default();
        assert!(!render(&settings).contains("font_"));
        settings.fonts.song = bold.clone();
        settings.fonts.label = SlideFormat::default();
        settings.fonts.song.capitals = Some(crate::capitals::Capitals::Words);
        settings.fonts.listed.on = true;
        settings.fonts.listed.words = Listed::parse("Tuhan, Yesus");
        settings.fonts.show_label = true;
        settings.fonts.label_percent = 60;
        settings.copyright.font = bold.clone();
        let text = render(&settings);
        assert!(text.contains("font_label=\n"), "{text}");
        assert!(text.contains("font_word_list=Tuhan, Yesus\n"), "{text}");
        // An older Sela has the font without the capitals.
        assert!(text.contains("font_song_capitals=all\n"), "{text}");
        let plain: String = bold.encode().iter().map(|b| format!("{b:02x}")).collect();
        assert!(text.contains(&format!("font_song={plain}\n")), "{text}");
        assert_eq!(parse(&text), Ok(settings));
        let read = |line: &str| parse(&format!("sela-settings 1\n{line}\n")).unwrap();
        let digits: String = bold.encode().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(read(&format!("font_song={digits}")).fonts.song, bold);
        let cut = &digits[..digits.len() - 1];
        for broken in [cut, "zz", "+1", "01\u{e9}", "010000"] {
            let read = read(&format!("font_song={broken}\nfont_label={broken}"));
            assert_eq!(read, Settings::default(), "{broken}");
        }
        for size in ["29", "101", "-1", ""] {
            assert_eq!(
                read(&format!("font_label_size={size}")),
                Settings::default()
            );
        }
    }

    #[test]
    fn copyright_options_round_trip_and_defaults_are_not_written() {
        let mut settings = Settings::default();
        let text = render(&settings);
        assert!(!text.contains("copyright") && !text.contains("license_info"));
        settings.copyright = CopyrightOptions {
            display: false,
            first_slide_only: true,
            license_info: "CCLI License # 11223344".into(),
            font: SlideFormat::default(),
        };
        let text = render(&settings);
        assert!(text.contains("copyright_display=0\n"));
        assert!(text.contains("copyright_first_slide=1\n"));
        assert!(text.contains("license_info=CCLI License # 11223344\n"));
        assert_eq!(parse(&text), Ok(settings.clone()));
        // A line break cannot inject another key; overlong text is capped.
        settings.copyright.license_info = "x\nlanguage=id".into();
        let parsed = parse(&render(&settings)).unwrap();
        assert_eq!(parsed.language, Language::English);
        assert_eq!(parsed.copyright.license_info, "x language=id");
        let long = format!("sela-settings 1\nlicense_info={}\n", "a".repeat(400));
        assert_eq!(
            parse(&long).unwrap().copyright.license_info.len(),
            crate::slides::MAX_LICENSE_INFO
        );
        // Unknown values keep the default.
        let odd = parse("sela-settings 1\ncopyright_display=maybe\ncopyright_first_slide=yes\n");
        assert_eq!(odd.unwrap().copyright, CopyrightOptions::default());
    }

    #[test]
    fn recent_schedules_keep_ten_newest_first_without_duplicates() {
        let mut settings = Settings::default();
        for n in 0..12 {
            settings.remember_recent(PathBuf::from(format!("C:/s/{n}.selaschedule")));
        }
        settings.remember_recent(PathBuf::from("C:/s/5.selaschedule"));
        assert_eq!(settings.recent_schedules.len(), MAX_RECENT);
        assert_eq!(
            settings.recent_schedules[..2],
            [
                PathBuf::from("C:/s/5.selaschedule"),
                PathBuf::from("C:/s/11.selaschedule")
            ]
        );
        assert!(
            !settings
                .recent_schedules
                .contains(&PathBuf::from("C:/s/0.selaschedule"))
        );
        assert_eq!(parse(&render(&settings)), Ok(settings.clone()));
        settings.forget_recent(Path::new("C:/s/5.selaschedule"));
        assert_eq!(settings.recent_schedules.len(), MAX_RECENT - 1);
    }

    #[test]
    fn version_one_files_without_recent_keys_load_and_extra_lines_are_capped() {
        let old = "sela-settings 1\noutput_monitor=X\nlanguage=id\n";
        let loaded = parse(old).unwrap();
        assert!(loaded.recent_schedules.is_empty());
        assert_eq!(loaded.output_monitor.as_deref(), Some("X"));
        let mut many = String::from("sela-settings 1\n");
        for n in 0..30 {
            many.push_str(&format!("recent=C:/s/{}.selaschedule\n", n % 15));
        }
        let loaded = parse(&many).unwrap();
        assert_eq!(loaded.recent_schedules.len(), MAX_RECENT);
        assert_eq!(
            loaded.recent_schedules[0],
            PathBuf::from("C:/s/0.selaschedule")
        );
    }

    #[test]
    fn round_trips_and_ignores_unknown_keys() {
        let settings = chosen(r"\\.\DISPLAY6");
        assert_eq!(parse(&render(&settings)), Ok(settings));
        assert_eq!(
            parse("sela-settings 1\nfuture=1\n"),
            Ok(Settings::default())
        );
    }

    #[test]
    fn rejects_bad_headers_versions_and_lines() {
        assert_eq!(parse(""), Err(ParseError::Empty));
        assert_eq!(parse("hello\n"), Err(ParseError::Header));
        assert_eq!(parse("sela-settings 2\n"), Err(ParseError::Version(2)));
        assert_eq!(
            parse("sela-settings 1\nnonsense\n"),
            Err(ParseError::Line(2))
        );
    }

    #[test]
    fn missing_file_gives_defaults_without_a_note() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = load(&path_in(dir.path()));
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.note, None);
    }

    #[test]
    fn corrupt_file_gives_defaults_a_note_and_a_kept_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        std::fs::write(&path, "sela-settings 1\noutput_mon").unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.note.is_some());
        assert!(!path.exists());
        let backup = dir.path().join("settings.txt.bad");
        assert_eq!(
            std::fs::read_to_string(backup).unwrap(),
            "sela-settings 1\noutput_mon"
        );
        // The problem is reported once: the next load sees no file.
        assert_eq!(load(&path).note, None);
    }

    #[test]
    fn binary_garbage_is_treated_as_corrupt() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        std::fs::write(&path, [0xff, 0xfe, 0x00, 0x9f]).unwrap();
        assert!(load(&path).note.is_some());
    }

    #[test]
    fn save_interrupted_before_rename_keeps_the_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        save(&path, &chosen("A")).unwrap();
        let result = save_with(&path, &chosen("B"), |_, _| {
            Err(std::io::Error::other("power loss"))
        });
        assert!(result.is_err());
        assert_eq!(load(&path).settings, chosen("A"));
        assert!(!path.with_extension("tmp").exists());
    }

    #[test]
    fn save_replaces_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        save(&path, &chosen("A")).unwrap();
        save(&path, &chosen("B")).unwrap();
        assert_eq!(load(&path).settings, chosen("B"));
    }

    #[test]
    fn worker_save_returns_immediately_while_the_writer_is_slow() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        let writer: Writer = Arc::new(|path, settings| {
            std::thread::sleep(Duration::from_millis(600));
            save(path, settings)
        });
        let worker = Worker::start(path.clone(), writer).unwrap();
        let started = Instant::now();
        assert!(worker.save(chosen("A")));
        assert!(started.elapsed() < Duration::from_millis(200));
        assert!(worker.poll().is_none());
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(reply) = worker.poll() {
                assert!(matches!(reply, Reply::Saved(Ok(()))));
                break;
            }
            assert!(Instant::now() < deadline, "no reply");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(load(&path).settings, chosen("A"));
    }

    #[test]
    fn worker_drains_every_queued_save_after_the_worker_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        let writer: Writer = Arc::new(|path, settings| {
            std::thread::sleep(Duration::from_millis(200));
            save(path, settings)
        });
        let worker = Worker::start(path.clone(), writer).unwrap();
        assert!(worker.save(chosen("A")));
        assert!(worker.save(chosen("B")));
        drop(worker);
        let deadline = Instant::now() + Duration::from_secs(5);
        while load(&path).settings != chosen("B") {
            assert!(Instant::now() < deadline, "second save was dropped");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn worker_loads_off_thread_and_reports_write_failures() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        std::fs::write(&path, render(&chosen("X"))).unwrap();
        let writer: Writer = Arc::new(|_, _| Err(std::io::Error::other("disk full")));
        let worker = Worker::start(path, writer).unwrap();
        assert!(worker.load());
        assert!(worker.save(chosen("Y")));
        let mut replies = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        while replies.len() < 2 {
            match worker.poll() {
                Some(reply) => replies.push(reply),
                None => {
                    assert!(Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }
        assert!(matches!(&replies[0], Reply::Loaded(l) if l.settings == chosen("X")));
        assert!(matches!(&replies[1], Reply::Saved(Err(e)) if e.contains("disk full")));
    }

    #[test]
    fn monitor_lines_round_trip() {
        let info = MonitorInfo {
            name: r"\\.\DISPLAY6".into(),
            width: 1920,
            height: 1080,
            x: -1920,
            y: 0,
            primary: false,
        };
        assert_eq!(MonitorInfo::from_line(&info.to_line()), Some(info.clone()));
        assert_eq!(info.short_name(), "DISPLAY6");
        assert_eq!(MonitorInfo::from_line("junk"), None);
    }

    #[test]
    fn stage_settings_round_trip_and_defaults_are_not_written() {
        let mut settings = Settings::default();
        assert!(settings.stage.clock && settings.stage.next && !settings.stage.enabled);
        assert!(!render(&settings).contains("stage_"));
        settings.stage = StageSettings {
            enabled: true,
            monitor: Some(r"\\.\DISPLAY7".into()),
            place: OutputPlace::parse("-1280,40,1280,720"),
            margins: output_place::margins([1, 20, 300, 2000]).unwrap(),
            clock: false,
            clock_format: "hh:nn:ss am/pm".into(),
            clock_corner: Corner::TopLeft,
            next: false,
            service: true,
            service_format: Format::MinutesSeconds,
            service_overrun: true,
            service_corner: Corner::BottomRight,
        };
        let text = render(&settings);
        assert!(text.contains("stage_enabled=1\n") && text.contains("stage_clock=0\n"));
        assert!(text.contains("stage_service_format=nn:ss\nstage_service_overrun=1\n"));
        assert!(text.contains("stage_place=-1280,40,1280,720\nstage_margins=1,20,300,2000\n"));
        assert_eq!(parse(&text), Ok(settings));
        // Values it does not know, and two times in one corner.
        let bad = "stage_clock_format= \nstage_service_format=x\nstage_clock_corner=middle\n\
                   stage_service_corner=top-right\nstage_place=0,0,100,720\n\
                   stage_margins=1,2,3,2001\n";
        assert_eq!(
            parse(&format!("sela-settings 1\n{bad}")).unwrap().stage,
            StageSettings::default()
        );
        // A file from before the stage keys loads with the defaults.
        assert_eq!(
            parse("sela-settings 1\noutput_monitor=X\n").unwrap().stage,
            StageSettings::default()
        );
    }

    #[test]
    fn stage_monitor_never_defaults_onto_the_audience_monitor() {
        let info = |name: &str, primary| MonitorInfo {
            name: name.into(),
            width: 1920,
            height: 1080,
            x: 0,
            y: 0,
            primary,
        };
        let three = [info("P", true), info("A", false), info("S", false)];
        // Default audience is the first non-primary monitor (A); the stage
        // takes the next free one.
        let arg = |saved, audience, list| stage_monitor_arg(saved, audience, None, list);
        assert_eq!(arg(None, None, Some(&three[..])).as_deref(), Some("name:S"));
        assert_eq!(
            arg(None, Some("S"), Some(&three[..])).as_deref(),
            Some("name:A")
        );
        assert_eq!(
            arg(Some("P"), None, Some(&three[..])).as_deref(),
            Some("name:P")
        );
        // A saved stage monitor that is gone falls back to a free one.
        assert_eq!(
            arg(Some("Z"), Some("A"), Some(&three[..])).as_deref(),
            Some("name:S")
        );
        // Two monitors: no free one, so no stage rather than the audience's.
        let two = [info("P", true), info("A", false)];
        assert_eq!(arg(None, None, Some(&two[..])), None);
        assert_eq!(arg(Some("Z"), None, Some(&two[..])), None);
        // An explicit choice of the audience monitor is honoured.
        assert_eq!(
            arg(Some("A"), None, Some(&two[..])).as_deref(),
            Some("name:A")
        );
        assert_eq!(arg(Some("Q"), None, None).as_deref(), Some("name:Q"));
        assert_eq!(arg(None, None, None), None);
    }

    #[test]
    fn monitor_arg_falls_back_to_secondary_when_saved_monitor_is_gone() {
        let list = [MonitorInfo {
            name: "A".into(),
            width: 1,
            height: 1,
            x: 0,
            y: 0,
            primary: false,
        }];
        assert_eq!(monitor_arg(Some("A"), Some(&list)), "name:A");
        assert_eq!(monitor_arg(Some("B"), Some(&list)), "secondary");
        assert_eq!(monitor_arg(Some("B"), None), "name:B");
        assert_eq!(monitor_arg(None, Some(&list)), "secondary");
        assert!(monitor_missing(Some("B"), Some(&list)));
        assert!(!monitor_missing(Some("B"), None));
        assert!(!monitor_missing(Some("A"), Some(&list)));
    }

    // M5-02 fuzz finding: a bare CR (old Mac line ends, an editor's stray
    // CR) stayed inside a recent path, which then never opened, and saving
    // silently rewrote it into another path.
    #[test]
    fn a_bare_cr_ends_a_line_and_never_joins_a_path() {
        let parsed = parse("sela-settings 1\rlanguage=id\rrecent=C:/s/b.selaschedule\r").unwrap();
        assert_eq!(parsed.language, Language::Indonesian);
        assert_eq!(
            parsed.recent_schedules,
            [PathBuf::from("C:/s/b.selaschedule")]
        );
        let parsed = parse("sela-settings 1\r\nrecent=C:/a\rrecent=C:/b\r\n").unwrap();
        assert_eq!(
            parsed.recent_schedules,
            [PathBuf::from("C:/a"), PathBuf::from("C:/b")]
        );
        assert_eq!(parse(&render(&parsed)), Ok(parsed));
    }

    // M5-02 fuzz finding: `render` stripped control characters, so loading
    // and saving changed a path or monitor name into a different one.
    #[test]
    fn values_with_control_characters_are_left_out_not_rewritten() {
        let mut settings = Settings {
            output_monitor: Some("DISPLAY\u{1}6".into()),
            ..Settings::default()
        };
        settings.remember_recent(PathBuf::from("C:/s/kept.selaschedule"));
        settings.remember_recent(PathBuf::from("C:/s/a\tb.selaschedule"));
        let text = render(&settings);
        assert!(!text.contains("output_monitor"), "{text:?}");
        assert!(!text.contains("ab.selaschedule"), "{text:?}");
        let loaded = parse(&text).unwrap();
        assert_eq!(loaded.output_monitor, None);
        assert_eq!(
            loaded.recent_schedules,
            [PathBuf::from("C:/s/kept.selaschedule")]
        );
        assert_eq!(
            parse("sela-settings 1\noutput_monitor=X\u{7f}\nrecent=a\u{85}b\n").unwrap(),
            Settings::default()
        );
        // The stage monitor (stage-display, merged after SEC-05) follows the
        // same rule instead of being saved with its controls stripped.
        let stage = Settings {
            stage: StageSettings {
                monitor: Some("\\\\.\\DISPLAY\u{1}2".into()),
                ..StageSettings::default()
            },
            ..Settings::default()
        };
        assert!(!render(&stage).contains("stage_monitor"));
        assert_eq!(
            parse("sela-settings 1\nstage_monitor=D\u{1}2\n").unwrap(),
            Settings::default()
        );
    }

    // M5-02 audit finding: the whole file was read into memory, so a damaged
    // multi-gigabyte settings.txt stalled or exhausted startup.
    #[test]
    fn an_oversized_file_is_unreadable_and_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = path_in(dir.path());
        let mut text = String::from("sela-settings 1\nlanguage=id\npane_ratios=2000,5000,7000\n");
        text.push_str(&"\n".repeat(MAX_FILE_BYTES as usize));
        std::fs::write(&path, &text).unwrap();
        assert_eq!(peek_layout(&path), None);
        assert_eq!(peek(&path), None);
        let loaded = load(&path);
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.note.is_some());
        assert!(dir.path().join("settings.txt.bad").exists());
        // Exactly at the bound still loads.
        std::fs::write(&path, &text[..MAX_FILE_BYTES as usize]).unwrap();
        assert!(peek_layout(&path).is_some());
        assert_eq!(peek(&path).unwrap().language, Language::Indonesian);
        assert_eq!(load(&path).settings.language, Language::Indonesian);
    }

    #[test]
    fn text_views_round_trip_and_default_to_slides() {
        let mut settings = Settings::default();
        assert!(!render(&settings).contains("_text"));
        settings.live_text = true;
        settings.dark = true;
        settings.view = WindowView::ResourcePreview;
        settings.contiguous = true;
        settings.expand_on_drag = true;
        settings.schedule_view = ItemsView::Summary;
        settings.no_schedule_check = true;
        let text = render(&settings);
        assert!(text.contains("live_text=1\n") && !text.contains("preview_text"));
        assert!(text.contains("interface=dark\n"));
        assert!(text.contains("view=resource\ncontiguous=1\n"));
        assert_eq!(parse(&text), Ok(settings));
    }

    #[test]
    fn advance_schedule_is_on_unless_the_file_says_0() {
        assert!(!render(&Settings::default()).contains("advance_schedule"));
        let held = Settings {
            hold_schedule: true,
            ..Default::default()
        };
        let text = render(&held);
        assert!(text.contains("advance_schedule=0\n"));
        assert_eq!(parse(&text), Ok(held));
        let odd = parse("sela-settings 1\nadvance_schedule=maybe\n").unwrap();
        assert!(!odd.hold_schedule);
    }

    #[test]
    fn the_place_of_the_output_round_trips_and_bad_values_keep_the_default() {
        let plain = render(&Settings::default());
        assert!(
            !["output_place", "screen_margins", "live_on_start"]
                .iter()
                .any(|key| plain.contains(key))
        );
        let text =
            "output_place=-1280,40,1280,720\nscreen_margins=1,20,300,2000\nlive_on_start=1\n";
        let settings = parse(&format!("sela-settings 1\n{text}")).unwrap();
        let place = settings.output_place.unwrap();
        assert_eq!(
            (place.x, place.y, place.width, place.height),
            (-1280, 40, 1280, 720)
        );
        let margins = settings.screen_margins;
        assert_eq!((margins.left, margins.top), (1, 20));
        assert_eq!((margins.right, margins.bottom), (300, 2000));
        assert!(settings.live_on_start);
        assert!(render(&settings).contains(text));
        for bad in [
            "output_place=0,0,100,720\n",
            "screen_margins=1,2,3\n",
            "screen_margins=1,2,3,4,5\n",
            "screen_margins=1,2,3,-4\n",
            "screen_margins=1,2,3,2001\n",
            "live_on_start=yes\n",
        ] {
            let settings = parse(&format!("sela-settings 1\n{bad}"));
            assert_eq!(settings, Ok(Settings::default()), "{bad}");
        }
    }

    #[test]
    fn scripture_support_is_on_unless_the_file_says_0() {
        assert!(!render(&Settings::default()).contains("scripture_support"));
        let off = Settings {
            no_scripture_tab: true,
            ..Default::default()
        };
        assert_eq!(parse(&render(&off)), Ok(off));
        let odd = parse("sela-settings 1\nscripture_support=\n").unwrap();
        assert_eq!(odd, Settings::default());
    }

    #[test]
    fn services_round_trip_in_their_order_and_bad_lines_are_left_out() {
        assert!(!render(&Settings::default()).contains("service"));
        let text = "sela-settings 1\nservice=Sun 17:00:00 19:00:00\n\
                    service=Sun 25:00:00 26:00:00\nservice=Wed 19:00:00 20:30:00\n";
        let settings = parse(text).unwrap();
        let days: Vec<_> = settings
            .services
            .iter()
            .map(|s| s.day.to_string())
            .collect();
        assert_eq!(days, ["Sun", "Wed"]);
        assert_eq!(parse(&render(&settings)), Ok(settings));
        let many = "service=Sun 10:00:00 12:00:00\n".repeat(MAX_SERVICES + 1);
        let settings = parse(&format!("sela-settings 1\n{many}")).unwrap();
        assert_eq!(settings.services.len(), MAX_SERVICES);
    }

    #[test]
    fn a_table_of_labels_round_trips_and_bad_rows_are_left_out() {
        assert!(!render(&Settings::default()).contains("label="));
        let mut reff = Label::named("Reff, 2nd");
        reff.colors[0] = Some([1, 0, 254]);
        reff.key = Some('f');
        // All names but one removed: the others do not come back.
        let settings = Settings {
            labels: Labels::new([reff]),
            ..Settings::default()
        };
        let text = render(&settings);
        assert!(text.contains("label=f,0100fe,-,Reff, 2nd\n"), "{text}");
        assert_eq!(parse(&text), Ok(settings.clone()));
        let text = format!("{text}label=f,red,-,Bait\nlabel=\n");
        assert_eq!(parse(&text), Ok(settings));
        let none = parse("sela-settings 1\nlabel=\n").unwrap();
        assert_eq!(none, Settings::default(), "a damaged table is the default");
    }

    #[test]
    fn scripture_options_round_trip_and_bad_values_keep_the_default() {
        let mut settings = Settings::default();
        assert!(!render(&settings).contains("scripture"));
        // One at a time, so that no key stands for another.
        for at in 0..9 {
            let mut one = Settings::default();
            let on = &mut *scripture_checks(&mut one.scripture)[at].1;
            *on = !*on;
            assert_eq!(parse(&render(&one)).unwrap().scripture, one.scripture);
        }
        for (at, (_, style)) in STYLES.iter().enumerate().take(3) {
            let mut one = Settings::default();
            *scripture_fonts(&mut one.scripture)[at].1 = VerseFont {
                name: Some("Nimbus Roman".into()),
                style: Some(*style),
                color: Some([1, 0, 254]),
                percent: 80,
                ..VerseFont::default()
            };
            assert_eq!(parse(&render(&one)).unwrap().scripture, one.scripture);
        }
        // A name that would end its line is not written.
        let mut broken = Settings::default();
        broken.scripture.words_font.name = Some("A\nscripture_flow=0".into());
        assert_eq!(render(&broken), render(&Settings::default()));
        settings.scripture = passage::Options {
            place: Place::Passage,
            min_size: 72,
            ..Default::default()
        };
        assert_eq!(parse(&render(&settings)).unwrap(), settings);
        let odd = "sela-settings 1\nscripture_place=left\nscripture_min_size=9\n\
            scripture_flow=no\nscripture_numbers=\nscripture_new=1\n\
            scripture_font= \nscripture_font_style=thin\nscripture_font_color=+12345\n\
            scripture_number_font_size=29\nscripture_reference_font_size=101\n";
        assert_eq!(parse(odd).unwrap(), Settings::default());
    }

    #[test]
    fn transitions_round_trip_and_bad_values_keep_the_default() {
        use crate::transition::Kind;
        assert!(!render(&Settings::default()).contains("transition_"));
        let mut settings = Settings::default();
        settings.transitions.slide = Transition::default().with_kind(Kind::Push);
        settings.transitions.logo = Transition {
            duration: 0,
            lock: true,
            ..Transition::default()
        };
        let text = render(&settings);
        assert_eq!(text.matches("transition_").count(), 2, "{text}");
        assert_eq!(parse(&text), Ok(settings));
        let bad = "sela-settings 1\ntransition_slide=spin,500,50,left,0,0,0\n\
                   transition_black=blend,9999,50,left,0,0,0\ntransition_side=x\n";
        assert_eq!(parse(bad), Ok(Settings::default()));
    }

    #[test]
    fn alert_settings_round_trip_and_bad_values_keep_the_default() {
        assert!(!render(&Settings::default()).contains("alert_"));
        let alerts = AlertSettings {
            nursery: false,
            message: false,
            look: Look {
                nursery: Backing {
                    color: [0x01, 0xab, 0xff],
                    opacity: 0,
                },
                corner: Corner::BottomLeft,
                message: Backing {
                    color: [250, 204, 21],
                    opacity: 75,
                },
                edge: Edge::Top,
                speed: 10,
            },
            auto_remove: false,
            remove_after: 605,
        };
        let settings = Settings {
            alerts,
            ..Settings::default()
        };
        assert_eq!(parse(&render(&settings)).unwrap(), settings);
        let bad = "sela-settings 1\nalert_nursery_box=12345,50\n\
                   alert_message_box=102030,101\nalert_corner=middle\n\
                   alert_edge=left\nalert_speed=0\nalert_remove_after=4\nalert_new=1\n";
        assert_eq!(parse(bad).unwrap(), Settings::default());
    }
}
