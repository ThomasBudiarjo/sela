//! Public alerts over the audience output (M3-04): nursery calls in a corner
//! and messages that scroll along an edge. No GPUI and no renderer types.
//!
//! The operator sends the whole wanted list (`AlertList`) on its own delivery
//! lane; the renderer's `Player` owns time: how often a message has passed,
//! which one runs and when a nursery call expires. So a stalled or closed
//! operator never leaves a finite alert running. Progress is kept by id, and
//! ids are never reused in a session, so sending the list again neither
//! restarts a running alert nor brings a finished one back.
use crate::{
    clocks::{Now, Timer},
    fonts::Face,
    format::Align,
    scene::{Extent, TextStyle},
};
use std::{sync::Arc, time::Duration};

pub mod template;
pub mod token;

pub const MAX_NURSERY: usize = 8;
pub const MAX_MESSAGES: usize = 8;
pub const MAX_NURSERY_CHARS: usize = 12;
pub const MAX_MESSAGE_CHARS: usize = 200;
/// Passes the operator may ask for (EW manual: 1-9) and the default (3).
pub const MAX_PASSES: u8 = 9;
pub const DEFAULT_PASSES: u8 = 3;
/// How long one display of a message that stands still lasts. EW's time is
/// not recorded; this is Sela's.
pub const STILL: Duration = Duration::from_secs(10);
/// Bytes of all different fonts in one list.
pub const MAX_FACE_BYTES: usize = 16 * 1024 * 1024;
/// Clocks and countdowns in one message.
pub const MAX_TIMERS: usize = 4;
/// Stands in a message's text for its next timer.
pub const MARK: char = '\u{FFFC}';
/// Scroll speed steps; Sela's scale, EW's slider has no numbers.
pub const MAX_SPEED: u8 = 10;
/// Longest "Automatically Remove After" (99:59).
pub const MAX_LIFETIME: Duration = Duration::from_secs(99 * 60 + 59);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];
    pub(crate) fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }
    pub(crate) fn left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    Top,
    #[default]
    Bottom,
}

/// The box behind an alert: sRGB color and opacity in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Backing {
    pub color: [u8; 3],
    pub opacity: u8,
}

impl Backing {
    /// White text, or near-black on a light box.
    pub fn text_color(self) -> [u8; 3] {
        let [r, g, b] = self.color.map(u32::from);
        if self.opacity >= 50 && r * 299 + g * 587 + b * 114 > 150_000 {
            [17, 17, 17]
        } else {
            [255, 255, 255]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub nursery: Backing,
    pub corner: Corner,
    pub message: Backing,
    pub edge: Edge,
    /// 1 (slow) to `MAX_SPEED`.
    pub speed: u8,
}

impl Default for Look {
    /// Places and opacity as observed (EW8-OBS-056); EW's colors and speed
    /// are not recorded, so black and the middle step are Sela's.
    fn default() -> Self {
        let backing = Backing {
            color: [0, 0, 0],
            opacity: 100,
        };
        Self {
            nursery: backing,
            corner: Corner::default(),
            message: backing,
            edge: Edge::default(),
            speed: 5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nursery {
    pub id: u32,
    pub text: String,
    /// `None`: stays until the operator removes it.
    pub lifetime: Option<Duration>,
}

/// EW's Display Method (EW8-OBS-094).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    Static,
    #[default]
    Scrolling,
    /// Scrolls only when the line is wider than the screen.
    WhenNeeded,
}

impl Display {
    pub const ALL: [Self; 3] = [Self::Static, Self::Scrolling, Self::WhenNeeded];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: u32,
    pub text: String,
    /// Total passes, including the ones already made. `None`: goes on until
    /// the operator removes it.
    pub passes: Option<u8>,
    pub display: Display,
    /// Color, effects and, for a line that stands still, its alignment.
    pub style: TextStyle,
    /// `None`: the bundled bold face.
    pub face: Option<Face>,
    /// One for each `MARK` in `text`, in order.
    pub timers: Vec<Timer>,
    /// The timer whose end is the end of the message.
    pub until: Option<u8>,
}

/// A message's text at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub text: String,
    /// The timer the message waits for has ended.
    pub over: bool,
    /// Until the text may change.
    pub next: Option<Duration>,
}

impl Message {
    /// `up`: monotonic time since the message was put up.
    pub fn read(&self, now: Now, up: Duration) -> Reading {
        let readings: Vec<_> = self.timers.iter().map(|t| t.read(now, up)).collect();
        let mut text = String::with_capacity(self.text.len());
        for (at, part) in self.text.split(MARK).enumerate() {
            if at > 0 {
                text.push_str(&readings[at - 1].text);
            }
            text.push_str(part);
        }
        Reading {
            text,
            over: self
                .until
                .is_some_and(|at| readings[usize::from(at)].expired),
            next: readings.iter().filter_map(|r| r.next).min(),
        }
    }

    fn timers_are_valid(&self) -> bool {
        self.timers.len() <= MAX_TIMERS
            && self.text.matches(MARK).count() == self.timers.len()
            && self.timers.iter().all(Timer::is_valid)
            && self
                .until
                .is_none_or(|at| usize::from(at) < self.timers.len() && self.passes.is_none())
    }

    /// Three passes in the bundled bold face; the simple message alert.
    pub fn simple(id: u32, text: String, color: [u8; 3]) -> Self {
        Self {
            id,
            text,
            passes: Some(DEFAULT_PASSES),
            display: Display::Scrolling,
            style: TextStyle {
                color,
                ..TextStyle::default()
            },
            face: None,
            timers: Vec::new(),
            until: None,
        }
    }
}

/// Priority or Next: run `id` now. Obeyed once per `turn`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Jump {
    pub turn: u32,
    pub id: u32,
}

/// Every alert wanted on one output; replaces the list sent before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertList {
    pub revision: u64,
    /// Must equal the renderer's surface, like a slide's.
    pub extent: Extent,
    pub look: Look,
    pub nursery: Vec<Nursery>,
    pub messages: Vec<Message>,
    /// Hide: messages are neither drawn nor counted. Nursery calls stay.
    pub hidden: bool,
    pub jump: Option<Jump>,
}

impl AlertList {
    /// Within every bound above; the wire refuses anything else.
    pub fn is_valid(&self) -> bool {
        let text = |text: &str, max: usize| {
            !text.trim().is_empty()
                && text.chars().count() <= max
                && !text.chars().any(char::is_control)
        };
        let ids: Vec<u32> = self
            .nursery
            .iter()
            .map(|n| n.id)
            .chain(self.messages.iter().map(|m| m.id))
            .collect();
        self.nursery.len() <= MAX_NURSERY
            && self.messages.len() <= MAX_MESSAGES
            && ids
                .iter()
                .enumerate()
                .all(|(at, id)| *id != 0 && !ids[..at].contains(id))
            && self.nursery.iter().all(|n| {
                text(&n.text, MAX_NURSERY_CHARS)
                    && !n.text.contains(MARK)
                    && n.lifetime.is_none_or(|l| !l.is_zero() && l <= MAX_LIFETIME)
            })
            && self.messages.iter().all(|m| {
                text(&m.text, MAX_MESSAGE_CHARS)
                    && m.passes != Some(0)
                    && m.style.is_valid()
                    && m.timers_are_valid()
            })
            && self.faces().iter().map(|f| f.bytes().len()).sum::<usize>() <= MAX_FACE_BYTES
            && self.look.nursery.opacity <= 100
            && self.look.message.opacity <= 100
            && (1..=MAX_SPEED).contains(&self.look.speed)
            && self.extent.width > 0
            && self.extent.height > 0
    }

    /// The different fonts of the messages, in order of first use.
    pub fn faces(&self) -> Vec<&Face> {
        let mut faces: Vec<&Face> = Vec::new();
        for face in self.messages.iter().filter_map(|m| m.face.as_ref()) {
            if !faces.contains(&face) {
                faces.push(face);
            }
        }
        faces
    }
}

/// Typed text as one line of at most `max` characters.
pub fn clean(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept = line.chars().filter(|c| !c.is_control() && *c != MARK);
    let kept: String = kept.take(max).collect();
    kept.trim_end().to_owned()
}

/// Text sizes in pixels for a surface.
pub fn nursery_size(extent: Extent) -> f32 {
    (extent.height as f32 * 0.07).clamp(10., 400.)
}
pub fn message_size(extent: Extent) -> f32 {
    (extent.height as f32 * 0.055).clamp(10., 400.)
}
/// Room kept free at the sides of the screen.
fn margin(extent: Extent) -> f32 {
    (extent.height as f32 * 0.03).round()
}
/// Widest line that stands still; a longer static message is wrapped.
pub fn still_width(extent: Extent) -> f32 {
    (extent.width as f32 - 2. * margin(extent)).max(1.)
}

/// Pixel sizes of the drawn texts, in list order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sizes {
    pub nursery: Vec<(u32, u32)>,
    pub separator: (u32, u32),
    pub messages: Vec<(u32, u32)>,
    /// Bit per message, in list order: its `Reading::over`.
    pub over: u8,
}

/// What the renderer tells the operator about the list with `revision`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub revision: u64,
    /// The message that runs; 0 for none.
    pub current: u32,
    /// Bit per nursery call, in list order: expired.
    pub expired: u8,
    /// Passes finished per message, in list order.
    pub done: [u8; MAX_MESSAGES],
    /// Bit per message, in list order: ended by its timer.
    pub over: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Solid,
    Nursery(usize),
    Separator,
    Message(usize),
}

/// One rectangle to draw, in surface pixels, back to front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub tile: Tile,
    /// x, y, width, height.
    pub rect: [f32; 4],
    pub color: [u8; 3],
    /// Percent.
    pub opacity: u8,
}

/// The renderer's side of one session's alerts. Starts empty, so nothing of
/// an earlier session can come back.
#[derive(Default)]
pub struct Player {
    list: Option<Arc<AlertList>>,
    sizes: Sizes,
    /// Shown time per nursery call, in list order.
    ages: Vec<Duration>,
    /// Finished passes per message, in list order.
    done: Vec<u8>,
    /// Bit per message, in list order: ended by its timer, for good.
    over: u8,
    /// Index of the running message and the time into its pass.
    current: Option<(usize, Duration)>,
    turn: u32,
}

impl Player {
    pub fn list(&self) -> Option<&Arc<AlertList>> {
        self.list.as_ref()
    }

    /// Takes the next list; alerts that stay keep their progress.
    pub fn apply(&mut self, list: Arc<AlertList>, sizes: Sizes) {
        let old = self.list.take();
        let nursery = old.as_ref().map_or(&[][..], |l| &l.nursery);
        let messages = old.as_ref().map_or(&[][..], |l| &l.messages);
        let ages = list
            .nursery
            .iter()
            .map(|n| {
                let at = nursery.iter().position(|o| o.id == n.id);
                at.map_or(Duration::ZERO, |at| self.ages[at])
            })
            .collect();
        let done: Vec<u8> = list
            .messages
            .iter()
            .map(|m| {
                let at = messages.iter().position(|o| o.id == m.id);
                at.map_or(0, |at| self.done[at])
            })
            .collect();
        let running = self
            .current
            .map(|(at, elapsed)| (at, messages[at].id, elapsed));
        let over = list.messages.iter().enumerate().fold(0, |bits, (at, m)| {
            let old = messages.iter().position(|o| o.id == m.id);
            let ended = old.is_some_and(|old| self.over & 1 << old != 0);
            bits | u8::from(ended) << at
        });
        self.over = over | sizes.over;
        self.ages = ages;
        self.done = done;
        self.sizes = sizes;
        self.list = Some(list.clone());
        let index_of = |id: u32| list.messages.iter().position(|m| m.id == id);
        let jump = list.jump.filter(|jump| jump.turn != self.turn);
        if let Some(jump) = jump {
            self.turn = jump.turn;
        }
        let jump = jump
            .and_then(|jump| index_of(jump.id))
            .filter(|at| self.waiting(*at));
        self.current = if let Some(at) = jump {
            Some((at, Duration::ZERO))
        } else if let Some((old, id, elapsed)) = running {
            match index_of(id).filter(|at| self.waiting(*at)) {
                Some(at) => Some((at, elapsed)),
                // Removed or finished: go on with the one after it.
                None => self
                    .next_from(index_of(id).map_or(old, |at| at + 1))
                    .map(|at| (at, Duration::ZERO)),
            }
        } else {
            self.next_from(0).map(|at| (at, Duration::ZERO))
        };
    }

    /// The texts of the list were drawn again with the time of now.
    pub fn redrawn(&mut self, sizes: Sizes) {
        self.over |= sizes.over;
        self.sizes = sizes;
        if let Some((at, _)) = self.current.filter(|(at, _)| !self.waiting(*at)) {
            self.current = self.next_from(at + 1).map(|at| (at, Duration::ZERO));
        }
    }

    fn waiting(&self, at: usize) -> bool {
        self.over & 1 << at == 0
            && self
                .list
                .as_ref()
                .and_then(|l| l.messages.get(at))
                .is_some_and(|m| m.passes.is_none_or(|passes| self.done[at] < passes))
    }

    /// The first unfinished message from `start` on, wrapping around.
    fn next_from(&self, start: usize) -> Option<usize> {
        let count = self.done.len();
        (0..count)
            .map(|step| (start + step) % count)
            .find(|at| self.waiting(*at))
    }

    fn expired(&self, at: usize) -> bool {
        self.list
            .as_ref()
            .and_then(|l| l.nursery[at].lifetime)
            .is_some_and(|lifetime| self.ages[at] >= lifetime)
    }

    /// Pixels a message moves per second.
    fn pace(list: &AlertList) -> f32 {
        list.extent.width as f32 * 0.025 * f32::from(list.look.speed)
    }

    /// The message keeps its place on the screen.
    fn stands(&self, list: &AlertList, at: usize) -> bool {
        match list.messages[at].display {
            Display::Static => true,
            Display::Scrolling => false,
            Display::WhenNeeded => self.sizes.messages[at].0 as f32 <= still_width(list.extent),
        }
    }

    /// From entering at the right edge to leaving at the left one, or the
    /// time a message stands still.
    fn pass(&self, list: &AlertList, at: usize) -> Duration {
        if self.stands(list, at) {
            return STILL;
        }
        let width = self.sizes.messages.get(at).map_or(0, |size| size.0);
        let way = (list.extent.width + width) as f32;
        Duration::from_secs_f32(way / Self::pace(list)).max(Duration::from_millis(1))
    }

    /// Moves time on by `by`, the time the alerts could be seen. Returns true
    /// when what is shown differs in more than a message's position.
    pub fn advance(&mut self, by: Duration) -> bool {
        let Some(list) = self.list.clone() else {
            return false;
        };
        let before = self.report();
        for age in &mut self.ages {
            *age = age.saturating_add(by);
        }
        let mut left = by;
        while !list.hidden
            && let Some((at, elapsed)) = self.current
        {
            let rest = self.pass(&list, at).saturating_sub(elapsed);
            if left < rest {
                self.current = Some((at, elapsed + left));
                break;
            }
            left -= rest;
            self.done[at] = self.done[at].saturating_add(1);
            // One without an end lets the others have their turn.
            let again = list.messages[at].passes.is_some() && self.waiting(at);
            self.current = if again {
                Some(at)
            } else {
                self.next_from(at + 1)
            }
            .map(|at| (at, Duration::ZERO));
        }
        before != self.report()
    }

    /// A message is moving: every frame differs from the one before.
    pub fn moving(&self) -> bool {
        let (Some(list), Some((at, _))) = (&self.list, self.current) else {
            return false;
        };
        !list.hidden && !self.stands(list, at)
    }

    /// Time until a nursery call expires or a message that stands still has
    /// been up for one display.
    pub fn next_change(&self) -> Option<Duration> {
        let list = self.list.as_ref()?;
        let still = self
            .current
            .filter(|(at, _)| !list.hidden && self.stands(list, *at))
            .map(|(_, elapsed)| STILL.saturating_sub(elapsed));
        list.nursery
            .iter()
            .zip(&self.ages)
            .filter_map(|(n, age)| n.lifetime?.checked_sub(*age))
            .chain(still)
            .filter(|left| !left.is_zero())
            .min()
    }

    pub fn report(&self) -> Report {
        let Some(list) = &self.list else {
            return Report::default();
        };
        let mut done = [0; MAX_MESSAGES];
        for (slot, count) in done.iter_mut().zip(&self.done) {
            *slot = *count;
        }
        Report {
            revision: list.revision,
            current: self.current.map_or(0, |(at, _)| list.messages[at].id),
            expired: (0..self.ages.len())
                .filter(|at| self.expired(*at))
                .fold(0, |bits, at| bits | 1 << at),
            done,
            over: self.over,
        }
    }

    /// Everything to draw now; empty when no alert is up.
    pub fn place(&self) -> Vec<Placed> {
        let Some(list) = &self.list else {
            return Vec::new();
        };
        let (width, height) = (list.extent.width as f32, list.extent.height as f32);
        let look = &list.look;
        let mut placed = Vec::new();
        let mut band = 0.;
        if let Some((at, elapsed)) = self.current.filter(|_| !list.hidden) {
            let (text_w, text_h) = self.sizes.messages[at];
            let pad = (text_h as f32 * 0.15).round();
            band = text_h as f32 + 2. * pad;
            let top = match look.edge {
                Edge::Top => 0.,
                Edge::Bottom => height - band,
            };
            placed.push(solid([0., top, width, band], look.message));
            let (text_w, style) = (text_w as f32, list.messages[at].style);
            let left = if self.stands(list, at) {
                match style.align {
                    Align::Left => margin(list.extent),
                    Align::Center => ((width - text_w) / 2.).round(),
                    Align::Right => width - margin(list.extent) - text_w,
                }
            } else {
                width - Self::pace(list) * elapsed.as_secs_f32()
            };
            placed.push(Placed {
                tile: Tile::Message(at),
                rect: [left, top + pad, text_w, text_h as f32],
                color: style.color,
                opacity: 100,
            });
        }
        self.place_nursery(list, band, &mut placed);
        placed
    }

    /// The calls that are up, in rows inside one box in the chosen corner,
    /// clear of a message band on the same edge.
    fn place_nursery(&self, list: &AlertList, band: f32, placed: &mut Vec<Placed>) {
        let up: Vec<usize> = (0..self.ages.len())
            .filter(|at| !self.expired(*at))
            .collect();
        if up.is_empty() {
            return;
        }
        let look = &list.look;
        let (width, height) = (list.extent.width as f32, list.extent.height as f32);
        let line = self.sizes.separator.1 as f32;
        let (margin, pad) = (margin(list.extent), (line * 0.25).round());
        let room = width - 2. * (margin + pad);
        let mut rows: Vec<(f32, Vec<usize>)> = Vec::new();
        for at in up {
            let own = self.sizes.nursery[at].0 as f32;
            match rows.last_mut() {
                Some((used, row)) if *used + self.sizes.separator.0 as f32 + own <= room => {
                    *used += self.sizes.separator.0 as f32 + own;
                    row.push(at);
                }
                _ => rows.push((own, vec![at])),
            }
        }
        let widest = rows.iter().fold(0f32, |most, (used, _)| most.max(*used));
        let (box_w, box_h) = (widest + 2. * pad, line * rows.len() as f32 + 2. * pad);
        let same_edge = look.corner.top() == (look.edge == Edge::Top);
        let inset = margin + if same_edge { band } else { 0. };
        let left = if look.corner.left() {
            margin
        } else {
            width - margin - box_w
        };
        let top = if look.corner.top() {
            inset
        } else {
            height - inset - box_h
        };
        placed.push(solid([left, top, box_w, box_h], look.nursery));
        for (index, (_, row)) in rows.iter().enumerate() {
            let y = top + pad + line * index as f32;
            let mut x = left + pad;
            for (column, at) in row.iter().enumerate() {
                if column > 0 {
                    let (w, h) = self.sizes.separator;
                    let rect = [x, y, w as f32, h as f32];
                    placed.push(text(Tile::Separator, rect, look.nursery));
                    x += w as f32;
                }
                let (w, h) = self.sizes.nursery[*at];
                let rect = [x, y, w as f32, h as f32];
                placed.push(text(Tile::Nursery(*at), rect, look.nursery));
                x += w as f32;
            }
        }
    }
}

fn solid(rect: [f32; 4], backing: Backing) -> Placed {
    Placed {
        tile: Tile::Solid,
        rect,
        color: backing.color,
        opacity: backing.opacity,
    }
}

fn text(tile: Tile, rect: [f32; 4], backing: Backing) -> Placed {
    Placed {
        tile,
        rect,
        color: backing.text_color(),
        opacity: 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTENT: Extent = Extent {
        width: 1000,
        height: 500,
    };

    fn list(revision: u64, nursery: &[(u32, u64)], messages: &[(u32, u8)]) -> AlertList {
        AlertList {
            revision,
            extent: EXTENT,
            look: Look {
                speed: 4, // 100 px a second on this surface
                ..Look::default()
            },
            nursery: nursery
                .iter()
                .map(|(id, secs)| Nursery {
                    id: *id,
                    text: format!("N{id}"),
                    lifetime: (*secs > 0).then(|| Duration::from_secs(*secs)),
                })
                .collect(),
            messages: messages
                .iter()
                .map(|(id, passes)| Message {
                    // 0 stands for no end.
                    passes: (*passes > 0).then_some(*passes),
                    ..Message::simple(*id, format!("Message {id}"), [255; 3])
                })
                .collect(),
            hidden: false,
            jump: None,
        }
    }

    /// Messages are 200 px wide, so one pass takes 12 seconds.
    fn sizes(list: &AlertList) -> Sizes {
        Sizes {
            nursery: vec![(60, 40); list.nursery.len()],
            separator: (20, 40),
            messages: vec![(200, 30); list.messages.len()],
            over: 0,
        }
    }

    fn send(player: &mut Player, list: AlertList) {
        assert!(list.is_valid());
        let sizes = sizes(&list);
        player.apply(Arc::new(list), sizes);
    }

    fn secs(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    #[test]
    fn messages_run_their_passes_in_list_order_and_then_stop() {
        let mut player = Player::default();
        send(&mut player, list(1, &[], &[(1, 2), (2, 1)]));
        player.advance(secs(11));
        assert_eq!((player.report().current, player.report().done[0]), (1, 0));
        player.advance(secs(2));
        assert_eq!((player.report().current, player.report().done[0]), (1, 1));
        // One long stall covers the rest of 1 and the start of 2.
        player.advance(secs(12));
        assert_eq!((player.report().current, player.report().done[0]), (2, 2));
        assert_eq!(player.place()[1].rect[0], 900.);
        player.advance(secs(60));
        assert_eq!(player.report().current, 0);
        assert!(!player.moving() && player.place().is_empty());
    }

    #[test]
    fn a_resent_list_keeps_progress_and_never_revives_a_finished_alert() {
        let mut player = Player::default();
        send(&mut player, list(1, &[(9, 10)], &[(1, 1), (2, 3)]));
        player.advance(secs(17));
        assert_eq!(player.report().expired, 1);
        // The operator has not heard yet and adds one more of each.
        send(
            &mut player,
            list(2, &[(9, 10), (10, 10)], &[(1, 1), (2, 3), (3, 1)]),
        );
        let report = player.report();
        assert_eq!((report.revision, report.current), (2, 2));
        assert_eq!((report.expired, report.done[0]), (0b01, 1));
        assert_eq!(player.place()[1].rect[0], 500., "5 s into its pass");
        // One more pass for a finished message runs it again, on purpose.
        send(&mut player, list(3, &[], &[(1, 2)]));
        assert_eq!(player.report().current, 1);
    }

    #[test]
    fn removing_the_running_message_goes_on_with_the_one_after_it() {
        let mut player = Player::default();
        let mut first = list(1, &[], &[(1, 1), (2, 1), (3, 1)]);
        first.jump = Some(Jump { turn: 1, id: 2 });
        send(&mut player, first);
        assert_eq!(player.report().current, 2);
        send(&mut player, list(2, &[], &[(1, 1), (3, 1)]));
        assert_eq!(player.report().current, 3);
        player.advance(secs(12));
        assert_eq!(player.report().current, 1, "wraps to the one passed over");
    }

    #[test]
    fn a_jump_is_obeyed_once_per_turn() {
        let mut player = Player::default();
        let jumping = |revision, turn| {
            let mut list = list(revision, &[], &[(1, 1), (2, 1)]);
            list.jump = Some(Jump { turn, id: 2 });
            list
        };
        send(&mut player, jumping(1, 1));
        player.advance(secs(12));
        assert_eq!(player.report().current, 1);
        send(&mut player, jumping(2, 1));
        assert_eq!(player.report().current, 1, "the same turn again");
        send(&mut player, jumping(3, 2));
        assert_eq!(player.report().current, 1, "2 has already finished");
    }

    #[test]
    fn hide_pauses_messages_and_leaves_nursery_calls() {
        let mut player = Player::default();
        send(&mut player, list(1, &[(9, 0)], &[(1, 1)]));
        player.advance(secs(5));
        let mut hidden = list(2, &[(9, 0)], &[(1, 1)]);
        hidden.hidden = true;
        send(&mut player, hidden);
        player.advance(secs(600));
        assert!(!player.moving());
        let tiles: Vec<_> = player.place().iter().map(|p| p.tile).collect();
        assert_eq!(tiles, [Tile::Solid, Tile::Nursery(0)]);
        send(&mut player, list(3, &[(9, 0)], &[(1, 1)]));
        assert_eq!(player.place()[1].rect[0], 500.);
    }

    #[test]
    fn a_message_without_an_end_takes_turns_with_the_others() {
        let mut player = Player::default();
        send(&mut player, list(1, &[], &[(1, 0), (2, 1)]));
        player.advance(secs(12));
        assert_eq!(player.report().current, 2);
        player.advance(secs(12));
        assert_eq!(player.report().current, 1);
        // Alone it goes on, far past what the count can hold.
        player.advance(secs(12 * 300));
        assert_eq!((player.report().current, player.report().done[0]), (1, 255));
        send(&mut player, list(2, &[], &[]));
        assert!(player.place().is_empty(), "until it is removed");
    }

    #[test]
    fn a_static_message_stands_where_it_is_aligned_and_then_goes() {
        let mut player = Player::default();
        // 200 px wide with a margin of 15 px on a surface of 1000.
        for (align, left) in [
            (Align::Left, 15.),
            (Align::Center, 400.),
            (Align::Right, 785.),
        ] {
            let mut still = list(1, &[], &[(1, 2)]);
            still.messages[0].display = Display::Static;
            still.messages[0].style.align = align;
            player = Player::default();
            send(&mut player, still);
            assert_eq!(player.place()[1].rect[0], left);
        }
        assert!(!player.moving());
        assert_eq!(player.next_change(), Some(STILL));
        assert!(!player.advance(secs(9)));
        assert_eq!(player.place()[1].rect[0], 785.);
        assert_eq!(player.next_change(), Some(secs(1)));
        assert!(player.advance(secs(1)), "one of two displays is done");
        assert!(player.advance(secs(10)));
        assert!(player.place().is_empty());
        assert_eq!(player.next_change(), None);
    }

    #[test]
    fn scroll_when_needed_scrolls_only_a_line_wider_than_the_screen() {
        let mut wanted = list(1, &[], &[(1, 1)]);
        wanted.messages[0].display = Display::WhenNeeded;
        for (width, moves) in [(970, false), (971, true)] {
            let mut player = Player::default();
            let mut sizes = sizes(&wanted);
            sizes.messages[0].0 = width;
            player.apply(Arc::new(wanted.clone()), sizes);
            assert_eq!(player.moving(), moves, "{width}");
        }
    }

    #[test]
    fn nursery_calls_expire_one_by_one_and_close_the_gap() {
        let mut player = Player::default();
        send(&mut player, list(1, &[(1, 5), (2, 0), (3, 9)], &[]));
        assert_eq!(player.next_change(), Some(secs(5)));
        assert!(!player.advance(secs(4)));
        assert!(player.advance(secs(1)));
        let placed = player.place();
        let tiles: Vec<_> = placed.iter().map(|p| p.tile).collect();
        assert_eq!(
            tiles,
            [
                Tile::Solid,
                Tile::Nursery(1),
                Tile::Separator,
                Tile::Nursery(2)
            ]
        );
        // Top right: 15 px margin, 10 px padding, 60 + 20 + 60 of text.
        assert_eq!(placed[0].rect, [825., 15., 160., 60.]);
        assert_eq!(player.next_change(), Some(secs(4)));
        player.advance(secs(100));
        assert_eq!(player.next_change(), None);
        assert_eq!(player.place().len(), 2, "2 has no time limit");
    }

    #[test]
    fn a_nursery_box_stays_clear_of_a_message_on_its_edge_and_wraps() {
        let mut player = Player::default();
        let mut both = list(1, &[(1, 0)], &[(2, 1)]);
        both.look.corner = Corner::BottomRight;
        send(&mut player, both.clone());
        let placed = player.place();
        // The band is 30 + 2 * 5 (rounded) high.
        assert_eq!(placed[0].rect, [0., 460., 1000., 40.]);
        assert_eq!(placed[2].rect[1] + placed[2].rect[3], 445.);
        both.look.edge = Edge::Top;
        send(&mut player, both);
        let placed = player.place();
        assert_eq!(placed[2].rect[1] + placed[2].rect[3], 485.);

        let many: Vec<(u32, u64)> = (1..=8).map(|id| (id, 0)).collect();
        let many = list(2, &many, &[]);
        let mut wide = sizes(&many);
        wide.nursery = vec![(400, 40); 8];
        player.apply(Arc::new(many), wide);
        let placed = player.place();
        assert_eq!(
            placed[0].rect,
            [145., 15., 840., 180.],
            "two in each of 4 rows"
        );
        for p in placed {
            assert!(p.rect[0] >= 0. && p.rect[0] + p.rect[2] <= 1000.);
        }
    }

    #[test]
    fn lists_outside_the_bounds_are_refused() {
        let ok = list(1, &[(1, 5)], &[(2, 3)]);
        assert!(ok.is_valid());
        let bad = |edit: fn(&mut AlertList)| {
            let mut list = ok.clone();
            edit(&mut list);
            !list.is_valid()
        };
        assert!(bad(|l| l.messages[0].id = 1), "an id used twice");
        assert!(bad(|l| l.nursery[0].id = 0));
        assert!(bad(|l| l.messages[0].passes = Some(0)));
        assert!(bad(|l| l.messages[0].style.outline =
            Some(crate::scene::OutlineStyle {
                color: [0; 3],
                size: 0,
                opacity: 100,
                edge: Default::default(),
            })));
        assert!(bad(|l| l.messages[0].text = "a\nb".into()));
        assert!(bad(|l| l.messages[0].text = "é".repeat(201)));
        assert!(!bad(|l| l.messages[0].text = "é".repeat(200)));
        assert!(bad(|l| l.nursery[0].text = " ".into()));
        assert!(bad(|l| l.nursery[0].lifetime = Some(Duration::ZERO)));
        assert!(bad(|l| l.look.speed = 0));
        assert!(bad(|l| l.look.message.opacity = 101));
    }

    #[test]
    fn typed_text_becomes_one_bounded_line() {
        assert_eq!(clean("  Car\n B 12\tXY ", 200), "Car B 12 XY");
        assert_eq!(clean("abc def", 4), "abc");
        assert_eq!(clean(" \n ", 10), "");
    }

    #[test]
    fn text_reads_on_light_and_dark_boxes() {
        let on = |color, opacity| Backing { color, opacity }.text_color();
        assert_eq!(on([0, 0, 0], 100), [255; 3]);
        assert_eq!(on([250, 204, 21], 100), [17; 3]);
        assert_eq!(on([250, 204, 21], 10), [255; 3], "the slide shows through");
    }

    #[test]
    fn a_message_waits_for_its_timer_and_does_not_come_back_after_it() {
        let mut both = list(1, &[], &[(1, 1), (2, 1)]);
        let mut waits = Message::simple(1, format!("In {MARK}"), [255; 3]);
        waits.passes = None;
        waits.display = Display::Static;
        waits.timers = vec![Timer::Clock("HH:NN".into())];
        waits.until = Some(0);
        both.messages[0] = waits;
        assert!(both.is_valid());
        let mut player = Player::default();
        player.apply(Arc::new(both.clone()), sizes(&both));
        assert_eq!(player.report().current, 1);
        // Drawn again: a wider text, and the time is up.
        let mut drawn = sizes(&both);
        drawn.messages[0] = (300, 30);
        player.redrawn(drawn.clone());
        assert_eq!((player.report().current, player.report().over), (1, 0));
        drawn.over = 1;
        player.redrawn(drawn);
        assert_eq!((player.report().current, player.report().over), (2, 1));
        // A clock set back would show time again; the message stays over,
        // also at another place in the next list.
        both.revision = 2;
        both.messages.reverse();
        player.apply(Arc::new(both.clone()), sizes(&both));
        assert_eq!((player.report().current, player.report().over), (2, 0b10));
        player.advance(Duration::from_secs(600));
        assert_eq!(player.report().current, 0);
        assert!(player.place().is_empty());
    }

    #[test]
    fn a_message_reads_with_its_timers_in_their_places() {
        let mut message = Message::simple(1, format!("{MARK} - {MARK}!"), [0; 3]);
        message.passes = None;
        message.timers = vec![
            Timer::Clock("HH:NN".into()),
            Timer::Countdown {
                target: crate::clocks::Target::After(10),
                format: crate::clocks::Format::MinutesSeconds,
                overrun: false,
            },
        ];
        message.until = Some(1);
        let now = Now {
            unix_ms: 250,
            second: 3600,
        };
        let first = message.read(now, Duration::from_millis(500));
        assert_eq!((first.text.as_str(), first.over), ("01:00 - 00:10!", false));
        assert_eq!(first.next, Some(Duration::from_millis(500)));
        let last = message.read(now, Duration::from_secs(10));
        assert_eq!((last.text.as_str(), last.over), ("01:00 - 00:00!", true));
        assert_eq!(last.next, Some(Duration::from_millis(750)));
    }
}
