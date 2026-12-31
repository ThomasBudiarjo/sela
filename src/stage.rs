//! Stage (confidence) output content: what performers see on their own
//! monitor. EasyWorship 8 calls this output "Foldback" (EW8-OBS-054/056).
//! Framework-independent: no GPUI, renderer or clock-source types.
//!
//! Privacy rule: a [`StagePanel`] travels only to a stage renderer. The
//! audience renderer refuses any cue that carries one (see
//! `scene::PreparedCue::for_stage`), so stage notes, the next slide and the stage
//! message can never be drawn on the audience output.
use crate::{
    alerts::Corner,
    clocks::{self, Format, Now, Target, Timer},
    scene::Extent,
    services::{self, Part, Services},
};
use std::time::Duration;

/// Each panel text field, the same bound as the renderer's text raster.
pub const MAX_FIELD_BYTES: usize = 4096;
/// Lines per field, the same bound as the renderer's text raster.
pub const MAX_FIELD_LINES: usize = 32;
/// The stage message is one short line typed by the operator.
pub const MAX_MESSAGE_CHARS: usize = 160;
/// Dark, low-glare stage background (Sela's choice; EW unobserved).
pub const BACKGROUND: [u8; 3] = [16, 17, 20];
/// Content id of every stage cue; the revision counts panels sent in one
/// operator run, so a stage version never collides with a slide version.
pub const STAGE_ID: u128 = u128::from_le_bytes(*b"sela-stage-panel");

/// The time of day in a corner of the stage (EW8-OBS-097).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clock {
    /// `clocks::clock`.
    pub format: String,
    pub corner: Corner,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            format: "HH:NN".into(),
            corner: Corner::TopRight,
        }
    }
}

/// The time to the start of the next service, then to its end, in a corner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interval {
    pub services: Services,
    pub format: Format,
    pub overrun: bool,
    pub corner: Corner,
}

impl Interval {
    /// Empty while a service runs and its end is not counted yet, unless the
    /// time since its start is wanted (`overrun`).
    fn text<Z: chrono::TimeZone>(&self, now: &chrono::DateTime<Z>) -> String {
        let late = if self.overrun { services::LATE } else { 0 };
        let unix_ms = now.timestamp_millis();
        let part = Part::Either;
        self.services
            .nearest(part, late, now)
            .filter(|moment| self.overrun || moment.left(part, unix_ms).0 > 0)
            .map_or_else(String::new, |moment| {
                let timer = Timer::Countdown {
                    target: Target::Service(part, moment, self.services.language),
                    format: self.format,
                    overrun: self.overrun,
                };
                let now = Now { unix_ms, second: 0 };
                timer.read(now, Duration::ZERO).text
            })
    }
}

/// What the clock and the service interval of a panel read at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Times {
    pub clock: String,
    pub service: String,
}

/// Everything one stage frame shows except the times, which the stage
/// renderer draws from its own wall clock so a stalled operator UI never
/// stops them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StagePanel {
    /// Item title and slide name of the current slide.
    pub current_label: String,
    /// Current slide text, as the audience sees it (without the copyright strip).
    pub current: String,
    /// "Next" line: the next slide's name, the next schedule item, or the end.
    pub next_label: String,
    /// Next slide text; empty when the next thing is not a slide of this item.
    pub next: String,
    /// Operator message to the stage only; empty when none is shown.
    pub message: String,
    pub clock: Option<Clock>,
    pub service: Option<Interval>,
    /// Draw the next-slide area; off gives the current slide the whole body.
    pub show_next: bool,
}

impl StagePanel {
    /// Field sizes and line counts within the renderer's text bounds, and a
    /// one-line message.
    pub fn is_valid(&self) -> bool {
        let field = |text: &str| {
            text.len() <= MAX_FIELD_BYTES && text.split('\n').count() <= MAX_FIELD_LINES
        };
        [
            &self.current_label,
            &self.current,
            &self.next_label,
            &self.next,
        ]
        .into_iter()
        .all(|text| field(text))
            && self.message.chars().count() <= MAX_MESSAGE_CHARS
            && !self.message.contains('\n')
            && !self.current_label.contains('\n')
            && !self.next_label.contains('\n')
            && self
                .clock
                .as_ref()
                .is_none_or(|clock| clocks::is_pattern(&clock.format))
            && self.service.as_ref().is_none_or(|service| {
                service.services.are_valid()
                    && self
                        .clock
                        .as_ref()
                        .is_none_or(|clock| clock.corner != service.corner)
            })
    }

    /// It shows something that changes with the time.
    pub fn ticks(&self) -> bool {
        self.clock.is_some() || self.service.is_some()
    }

    pub fn times<Z: chrono::TimeZone>(&self, now: &chrono::DateTime<Z>) -> Times {
        use chrono::Timelike;
        let second = now.num_seconds_from_midnight();
        Times {
            clock: self
                .clock
                .as_ref()
                .map_or_else(String::new, |c| clocks::clock(&c.format, second)),
            service: self
                .service
                .as_ref()
                .map_or_else(String::new, |service| service.text(now)),
        }
    }
}

/// What follows the current slide, decided only from the live item's own
/// slide snapshot and the schedule order, so it is deterministic: a repeated
/// chorus is "next" exactly where the arrangement repeats it, and editing the
/// song or its arrangement after Go Live changes nothing until the item is
/// sent live again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upcoming<'a> {
    /// The next slide of the same item (index into its slides).
    Slide { index: usize, text: &'a str },
    /// The live item's last slide is showing; the schedule continues with this
    /// item (its slides are not loaded, so only the title is known).
    Item { title: &'a str },
    /// Nothing follows: the last slide of the last item, or a library song
    /// that is not in the schedule.
    End,
}

/// `slides` are the live item's slide texts; `next_item` is the title of the
/// schedule entry after the live one, if the live item is a schedule entry
/// and one follows. An index past the end is treated as the last slide.
pub fn upcoming<'a>(slides: &[&'a str], index: usize, next_item: Option<&'a str>) -> Upcoming<'a> {
    let following = index.checked_add(1);
    match following.and_then(|at| Some((at, *slides.get(at)?))) {
        Some((index, text)) => Upcoming::Slide { index, text },
        None => match next_item {
            Some(title) => Upcoming::Item { title },
            None => Upcoming::End,
        },
    }
}

/// Trims an operator message to one line within the bound: line breaks
/// become spaces, surrounding whitespace is dropped, long text is cut at a
/// character boundary.
pub fn clean_message(text: &str) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    one_line.chars().take(MAX_MESSAGE_CHARS).collect()
}

/// A pixel box on the stage surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Region {
    pub fn bottom(&self) -> u32 {
        self.y + self.height
    }
    pub fn right(&self) -> u32 {
        self.x + self.width
    }
    pub fn overlaps(&self, other: &Region) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

/// Where each part of the panel is drawn. Sela's layout (EW's foldback layout
/// controls are UNOBSERVED beyond a clock and a "next line" strip in the
/// Options preview, EW8-OBS-056): a header with the current label, an
/// optional message band, the current slide large, then a divider, the next
/// label and the next slide smaller. The clock and the service interval take
/// a corner each: beside the label, or in a footer the body makes room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub label: Region,
    pub clock: Option<Region>,
    pub service: Option<Region>,
    pub message: Option<Region>,
    pub current: Region,
    pub divider: Option<Region>,
    pub next_label: Option<Region>,
    pub next: Option<Region>,
}

impl Layout {
    /// Every drawn region, for bounds and overlap checks.
    pub fn regions(&self) -> Vec<Region> {
        let mut all = vec![self.label, self.current];
        all.extend(self.clock);
        all.extend(self.service);
        all.extend(self.message);
        all.extend(self.divider);
        all.extend(self.next_label);
        all.extend(self.next);
        all
    }
}

/// Smallest surface the stage layout supports; smaller surfaces are refused.
pub const MIN_EXTENT: Extent = Extent {
    width: 320,
    height: 180,
};

/// The panel's regions on `extent`, or `None` below `MIN_EXTENT`. Regions
/// never overlap and stay inside the surface.
pub fn layout(extent: Extent, panel: &StagePanel) -> Option<Layout> {
    if extent.width < MIN_EXTENT.width || extent.height < MIN_EXTENT.height {
        return None;
    }
    let (w, h) = (extent.width, extent.height);
    let share = |side: u32, part: f32| ((side as f32) * part).round() as u32;
    let margin = share(h, 0.03).max(8);
    let gap = (margin / 2).max(4);
    let inner = w - 2 * margin;
    let header = share(h, 0.09).max(16);
    // Room for "3 days 22:59".
    let slot = share(inner, 0.3);
    let place = |corner: Corner| Region {
        x: if corner.left() {
            margin
        } else {
            margin + inner - slot
        },
        y: if corner.top() {
            margin
        } else {
            h - margin - header
        },
        width: slot,
        height: header,
    };
    let corners = [
        panel.clock.as_ref().map(|clock| clock.corner),
        panel.service.as_ref().map(|service| service.corner),
    ];
    let [clock, service] = corners.map(|corner| corner.map(place));
    let taken = |corner| u32::from(corners.contains(&Some(corner)));
    let before = taken(Corner::TopLeft) * (slot + gap);
    let label = Region {
        x: margin + before,
        y: margin,
        width: inner - before - taken(Corner::TopRight) * (slot + gap),
        height: header,
    };
    let footer = taken(Corner::BottomLeft).max(taken(Corner::BottomRight));
    let floor = h - margin - footer * (header + gap);
    let mut top = margin + header + gap;
    let message = (!panel.message.is_empty()).then(|| {
        let band = Region {
            x: margin,
            y: top,
            width: inner,
            height: share(h, 0.08).max(14),
        };
        top = band.bottom() + gap;
        band
    });
    let body = floor - top;
    if !panel.show_next {
        return Some(Layout {
            label,
            clock,
            service,
            message,
            current: Region {
                x: margin,
                y: top,
                width: inner,
                height: body,
            },
            divider: None,
            next_label: None,
            next: None,
        });
    }
    let current = Region {
        x: margin,
        y: top,
        width: inner,
        height: share(body, 0.58),
    };
    let rule = (h / 360).max(2);
    let divider = Region {
        x: margin,
        y: current.bottom() + gap,
        width: inner,
        height: rule,
    };
    let next_label = Region {
        x: margin,
        y: divider.bottom() + gap,
        width: inner,
        height: share(h, 0.05).max(12),
    };
    let next_top = next_label.bottom() + gap / 2;
    let next = Region {
        x: margin,
        y: next_top,
        width: inner,
        height: floor.saturating_sub(next_top).max(1),
    };
    Some(Layout {
        label,
        clock,
        service,
        message,
        current,
        divider: Some(divider),
        next_label: Some(next_label),
        next: Some(next),
    })
}

/// Line height used by the renderer's text raster (multiple of the size).
pub const LINE_HEIGHT: f32 = 1.3;
const MAX_SIZE: f32 = 288.;

/// Stand-ins for a character the face cannot draw, in order of preference.
const STAND_INS: [char; 2] = ['\u{FFFD}', '?'];

/// Invisible format characters (joiners, variation selectors, BOM): dropped
/// when the face lacks them rather than shown as a stand-in.
fn ignorable(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{2060}'..='\u{2064}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{E0100}'..='\u{E01EF}'
    )
}

/// `text` with every character the face cannot draw replaced by U+FFFD (or
/// `?`, or nothing when the face has neither); invisible format characters
/// it lacks are dropped. Newlines are kept. A stage field therefore never
/// fails for one uncovered character: the current slide still reaches the
/// performers even when a label, the message or the next slide holds a
/// glyph the live slide's face lacks. `None` only for an unparsable face.
pub fn covered<'a>(
    text: &'a str,
    font: &[u8],
    face_index: u32,
) -> Option<std::borrow::Cow<'a, str>> {
    let face = ttf_parser::Face::parse(font, face_index).ok()?;
    Some(cover(text, |c| c == '\n' || draws(&face, c)))
}

fn cover(text: &str, has: impl Fn(char) -> bool + Copy) -> std::borrow::Cow<'_, str> {
    use crate::scripture::passage::lowered;
    use std::borrow::Cow;
    if text.chars().all(has) {
        return Cow::Borrowed(text);
    }
    let stand_in = STAND_INS.into_iter().find(|c| has(*c));
    // Many faces have only three of the raised digits: 4² is no 42.
    let plain = text.chars().any(|c| lowered(c).is_some() && !has(c));
    Cow::Owned(
        text.chars()
            .filter_map(|c| match c {
                c if plain && lowered(c).is_some_and(has) => lowered(c),
                c if has(c) => Some(c),
                c if ignorable(c) => None,
                _ => stand_in,
            })
            .collect(),
    )
}

/// The face has a real (non-`.notdef`) glyph for `c`.
pub(crate) fn draws(face: &ttf_parser::Face, c: char) -> bool {
    face.glyph_index(c).is_some_and(|glyph| glyph.0 != 0)
}

/// Which face draws a stage chrome field: the header label, the clock, the
/// "Next ·" label and the stage message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeFace {
    /// The bundled DejaVu Sans (`fonts::BUNDLED`, face 0).
    Bundled,
    /// The live slide's face.
    Live,
}

/// Chrome stays in the bundled text face, so a decorative, script or symbol
/// song face never makes the clock or labels hard to read (UNOBSERVED best
/// guess; EW's Foldback "Default Font" may own this). The live face is used
/// only when it draws every character of `text` and the bundled face does
/// not (a CJK title, say). An unparsable live face falls back to bundled.
pub fn chrome_face(text: &str, live: &[u8], live_index: u32) -> ChromeFace {
    let Ok(bundled) = ttf_parser::Face::parse(crate::fonts::BUNDLED, 0) else {
        return ChromeFace::Bundled;
    };
    let Ok(live) = ttf_parser::Face::parse(live, live_index) else {
        return ChromeFace::Bundled;
    };
    chrome_choice(text, |c| draws(&bundled, c), |c| draws(&live, c))
}

fn chrome_choice(
    text: &str,
    bundled: impl Fn(char) -> bool,
    live: impl Fn(char) -> bool,
) -> ChromeFace {
    let all =
        |has: &dyn Fn(char) -> bool| text.chars().all(|c| c == '\n' || ignorable(c) || has(c));
    if !all(&bundled) && all(&live) {
        ChromeFace::Live
    } else {
        ChromeFace::Bundled
    }
}

/// Largest font size, by the face's advance widths, at which `text` fits
/// `region` without wrapping (one line per `\n`). `None` when the face lacks
/// a glyph, the text is too long or nothing fits. The renderer still checks
/// the shaped glyphs and steps down if the estimate is too large.
pub fn fit(text: &str, font: &[u8], face_index: u32, region: Region) -> Option<u16> {
    if text.is_empty()
        || text.len() > MAX_FIELD_BYTES
        || text.split('\n').count() > MAX_FIELD_LINES
        || region.width == 0
        || region.height == 0
    {
        return None;
    }
    let face = ttf_parser::Face::parse(font, face_index).ok()?;
    let em = f32::from(face.units_per_em());
    let mut widest: f32 = 0.;
    for line in text.split('\n') {
        let mut advance = 0u32;
        for c in line.chars() {
            let glyph = face.glyph_index(c)?;
            advance += u32::from(face.glyph_hor_advance(glyph).unwrap_or(0));
        }
        widest = widest.max(advance as f32 / em);
    }
    let lines = text.split('\n').count().max(1) as f32;
    let size = (region.height as f32 / (lines * LINE_HEIGHT))
        .min(region.width as f32 / (widest * 1.05).max(f32::EPSILON))
        .min(MAX_SIZE)
        .floor();
    (size >= 4.).then_some(size as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_prefers_the_bundled_face_unless_only_the_live_face_draws_it() {
        // Review finding (stage-display round 2): chrome in a symbol or
        // digit-less song face made the clock unreadable.
        let latin = |c: char| c.is_ascii() || c == '\u{b7}';
        let cjk = |c: char| matches!(c, '\u{4e2d}' | '\u{6587}' | ' ' | '\u{b7}');
        let symbols = |c: char| c.is_ascii_alphabetic();
        // Digits and labels the bundled face draws stay bundled, whatever
        // the live face covers.
        assert_eq!(chrome_choice("02:35", latin, symbols), ChromeFace::Bundled);
        assert_eq!(
            chrome_choice("Next \u{b7} Chorus", latin, latin),
            ChromeFace::Bundled
        );
        // A title only the live face draws uses the live face.
        assert_eq!(
            chrome_choice("\u{4e2d}\u{6587} \u{b7} \u{4e2d}", latin, cjk),
            ChromeFace::Live
        );
        // Neither covers it: bundled, with stand-ins.
        assert_eq!(
            chrome_choice("\u{4e2d} x", latin, symbols),
            ChromeFace::Bundled
        );
        // Line breaks and invisible format characters never decide.
        assert_eq!(
            chrome_choice("\u{4e2d}\n\u{200D}", latin, cjk),
            ChromeFace::Live
        );
        // Real faces: the bundled face draws a clock; a bad live face falls
        // back to bundled.
        let bold = crate::fonts::BUNDLED_BOLD;
        assert_eq!(chrome_face("02:35", bold, 0), ChromeFace::Bundled);
        assert_eq!(
            chrome_face("\u{4e2d}", b"not a font", 0),
            ChromeFace::Bundled
        );
    }

    #[test]
    fn covered_substitutes_only_what_the_face_lacks() {
        let font = crate::fonts::BUNDLED;
        assert!(matches!(
            covered("Signal\nHymn", font, 0).unwrap(),
            std::borrow::Cow::Borrowed("Signal\nHymn")
        ));
        // CJK is outside DejaVu Sans: each character becomes a stand-in,
        // the covered text and the line break stay.
        let mixed = covered("Next \u{4e2d}\u{6587}\nend", font, 0).unwrap();
        assert_eq!(mixed, "Next \u{FFFD}\u{FFFD}\nend");
        // A joiner or variation selector the face lacks is dropped.
        assert_eq!(covered("a\u{E0100}b", font, 0).unwrap(), "ab");
        assert!(covered("x", b"not a font", 0).is_none());
        // A face with only three raised digits, as many have, shows none of them.
        let few = |c: char| c.is_ascii() || "¹²³".contains(c);
        assert_eq!(cover("¹² a ⁴² b", few), "12 a 42 b");
        assert_eq!(cover("¹² a \u{4e2d}", few), "¹² a ?");
        assert!(
            fit(
                &mixed,
                font,
                0,
                Region {
                    x: 0,
                    y: 0,
                    width: 400,
                    height: 200
                }
            )
            .is_some()
        );
    }

    const HD: Extent = Extent {
        width: 1920,
        height: 1080,
    };

    fn panel() -> StagePanel {
        StagePanel {
            current_label: "Signal Hymn · Verse 1".into(),
            current: "First original line\nSecond original line".into(),
            next_label: "Next · Chorus".into(),
            next: "Original refrain".into(),
            message: String::new(),
            clock: Some(Clock::default()),
            service: None,
            show_next: true,
        }
    }

    #[test]
    fn next_is_the_following_slide_of_the_same_item() {
        let slides = ["Verse", "Chorus", "Verse two", "Chorus"];
        assert_eq!(
            upcoming(&slides, 0, Some("Later")),
            Upcoming::Slide {
                index: 1,
                text: "Chorus"
            }
        );
        // A repeated chorus is next exactly where the arrangement repeats it,
        // not the first slide with the same text.
        assert_eq!(
            upcoming(&slides, 2, None),
            Upcoming::Slide {
                index: 3,
                text: "Chorus"
            }
        );
    }

    #[test]
    fn last_slide_points_at_the_next_item_or_the_end() {
        let slides = ["Verse", "Chorus"];
        assert_eq!(
            upcoming(&slides, 1, Some("Closing Song")),
            Upcoming::Item {
                title: "Closing Song"
            }
        );
        assert_eq!(upcoming(&slides, 1, None), Upcoming::End);
        // An index past the end (a shrunk snapshot) never invents a slide.
        assert_eq!(upcoming(&slides, 7, None), Upcoming::End);
        // An item without slides goes straight to what follows it.
        assert_eq!(
            upcoming(&[], 0, Some("Empty next")),
            Upcoming::Item {
                title: "Empty next"
            }
        );
    }

    #[test]
    fn messages_are_one_bounded_line() {
        assert_eq!(clean_message("  Wrap up\n  now  "), "Wrap up now");
        let long = "é".repeat(400);
        let cleaned = clean_message(&long);
        assert_eq!(cleaned.chars().count(), MAX_MESSAGE_CHARS);
        assert!(
            StagePanel {
                message: cleaned,
                ..panel()
            }
            .is_valid()
        );
        assert!(
            !StagePanel {
                message: "a\nb".into(),
                ..panel()
            }
            .is_valid()
        );
        assert!(
            !StagePanel {
                current: "x\n".repeat(40),
                ..panel()
            }
            .is_valid()
        );
    }

    fn interval(corner: Corner, overrun: bool) -> Interval {
        Interval {
            services: Services {
                list: vec![
                    services::Service {
                        day: chrono::Weekday::Sun,
                        start: 9 * 3600,
                        stop: 10 * 3600,
                    },
                    services::Service {
                        day: chrono::Weekday::Sun,
                        start: 11 * 3600,
                        stop: 12 * 3600,
                    },
                ],
                ..Services::default()
            },
            format: Format::HoursMinutesLastSeconds,
            overrun,
            corner,
        }
    }

    #[test]
    fn the_service_interval_goes_from_one_start_to_its_end_and_to_the_next() {
        use chrono::TimeZone;
        // 2026-12-27 is a Sunday.
        let at = |hour, minute, second| {
            chrono::Utc
                .with_ymd_and_hms(2026, 12, 27, hour, minute, second)
                .unwrap()
        };
        let plain = interval(Corner::TopLeft, false);
        let over = interval(Corner::TopLeft, true);
        for (now, shown, overrun) in [
            (at(8, 58, 0), "00:02", "00:02"),
            (at(8, 59, 30), "00:00:30", "00:00:30"),
            // Begun; the last 20 minutes of the hour are counted.
            (at(9, 0, 0), "", "00:00:00"),
            (at(9, 30, 0), "", "-00:30"),
            (at(9, 40, 0), "00:20", "00:20"),
            // Over: on to the next one, or late until that one is nearer.
            (at(10, 0, 0), "01:00", "00:00:00"),
            (at(10, 20, 0), "00:40", "-00:20"),
            (at(10, 40, 0), "00:20", "00:20"),
            (at(13, 0, 0), "6 days 20:00", "6 days 20:00"),
        ] {
            assert_eq!(plain.text(&now), shown, "{now}");
            assert_eq!(over.text(&now), overrun, "{now} with overrun");
        }
        let panel = StagePanel {
            clock: Some(Clock {
                format: "hh:nn:ss am/pm".into(),
                ..Clock::default()
            }),
            service: Some(plain),
            ..panel()
        };
        let times = panel.times(&at(13, 5, 9));
        assert_eq!(
            (times.clock.as_str(), times.service.as_str()),
            ("01:05:09 pm", "6 days 19:54")
        );
        assert_eq!(StagePanel::default().times(&at(9, 0, 0)), Times::default());
    }

    #[test]
    fn two_times_never_share_a_corner() {
        let with = |corner| StagePanel {
            service: Some(interval(corner, false)),
            ..panel()
        };
        assert!(with(Corner::TopLeft).is_valid());
        assert!(!with(Corner::TopRight).is_valid());
        let mut bad = with(Corner::TopLeft);
        bad.clock.as_mut().unwrap().format = "\n".into();
        assert!(!bad.is_valid());
    }

    fn inside(region: Region, extent: Extent) -> bool {
        region.width > 0
            && region.height > 0
            && region.right() <= extent.width
            && region.bottom() <= extent.height
    }

    #[test]
    fn layout_regions_stay_inside_and_never_overlap() {
        let extents = [
            HD,
            Extent {
                width: 1280,
                height: 1024,
            },
            Extent {
                width: 3840,
                height: 1080,
            },
            MIN_EXTENT,
            Extent {
                width: 2560,
                height: 1600,
            },
        ];
        for extent in extents {
            for message in ["", "Two minutes left"] {
                let corners = || std::iter::once(None).chain(Corner::ALL.map(Some));
                let pairs = corners().flat_map(|a| corners().map(move |b| (a, b)));
                for (clock, service) in pairs.filter(|(a, b)| a.is_none() || a != b) {
                    for show_next in [false, true] {
                        let panel = StagePanel {
                            message: message.into(),
                            clock: clock.map(|corner| Clock {
                                corner,
                                ..Clock::default()
                            }),
                            service: service.map(|corner| interval(corner, false)),
                            show_next,
                            ..panel()
                        };
                        let layout = layout(extent, &panel).unwrap();
                        let regions = layout.regions();
                        for (i, a) in regions.iter().enumerate() {
                            assert!(inside(*a, extent), "{extent:?} {a:?}");
                            for b in &regions[i + 1..] {
                                assert!(!a.overlaps(b), "{extent:?} {a:?} {b:?}");
                            }
                        }
                        assert_eq!(layout.clock.is_some(), clock.is_some());
                        assert_eq!(layout.service.is_some(), service.is_some());
                        assert_eq!(layout.message.is_some(), !message.is_empty());
                        assert_eq!(layout.next.is_some(), show_next);
                        // The current slide always gets the largest share.
                        if let Some(next) = layout.next {
                            assert!(layout.current.height > next.height);
                        }
                    }
                }
            }
        }
        assert_eq!(
            layout(
                Extent {
                    width: 319,
                    height: 400
                },
                &panel()
            ),
            None
        );
    }

    #[test]
    fn a_message_takes_room_from_the_body_not_the_header() {
        let quiet = layout(HD, &panel()).unwrap();
        let loud = layout(
            HD,
            &StagePanel {
                message: "Wrap up".into(),
                ..panel()
            },
        )
        .unwrap();
        assert_eq!(quiet.label, loud.label);
        assert_eq!(quiet.clock, loud.clock);
        assert!(loud.current.y > quiet.current.y);
        assert!(loud.current.height < quiet.current.height);
    }

    #[test]
    fn fit_respects_width_height_lines_and_glyphs() {
        let font = crate::fonts::BUNDLED;
        let region = Region {
            x: 0,
            y: 0,
            width: 1000,
            height: 300,
        };
        let one = fit("Original refrain", font, 0, region).unwrap();
        let two = fit("Original refrain\nOriginal refrain", font, 0, region).unwrap();
        assert!(two < one, "{two} {one}");
        assert!(f32::from(two) * LINE_HEIGHT * 2. <= 300.);
        let wide = fit(&"W".repeat(40), font, 0, region).unwrap();
        let narrow = fit(&"i".repeat(40), font, 0, region).unwrap();
        assert!(wide < narrow);
        assert_eq!(fit("", font, 0, region), None);
        assert_eq!(fit("\u{4e2d}", font, 0, region), None, "no glyph");
        assert_eq!(fit("x", b"not a font", 0, region), None);
        assert_eq!(fit(&"x\n".repeat(40), font, 0, region), None);
    }
}
