//! Where an output is (Options › Main Output and Foldback, M1-16a): a place the
//! operator typed instead of a monitor, and the margins around the picture.
use crate::{
    format::Margins,
    scene::{Extent, MAX_SCENE_BYTES},
    settings::MonitorInfo,
};
use std::ops::RangeInclusive;

/// Of each margin, in pixels of the screen.
pub const MAX_SCREEN_MARGIN: u16 = 2000;
/// X11 counts positions in 16 bits.
const POSITION: RangeInclusive<i32> = i16::MIN as i32..=i16::MAX as i32;
const EDGE: RangeInclusive<u32> = 120..=8192;

/// Pixels of the whole desktop, as the system counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl OutputPlace {
    pub fn of(monitor: &MonitorInfo) -> Self {
        Self {
            x: monitor.x,
            y: monitor.y,
            width: monitor.width,
            height: monitor.height,
        }
    }

    pub fn extent(&self) -> Extent {
        Extent {
            width: self.width,
            height: self.height,
        }
    }

    /// The renderer can draw a picture of this size there.
    pub fn is_valid(&self) -> bool {
        let bytes = u64::from(self.width) * u64::from(self.height) * 4;
        [self.x, self.y].iter().all(|at| POSITION.contains(at))
            && [self.width, self.height].iter().all(|n| EDGE.contains(n))
            && bytes <= MAX_SCENE_BYTES as u64
    }

    /// `1920,0,1280,720`, as the settings file and the audience process have it.
    pub fn render(&self) -> String {
        let Self {
            x,
            y,
            width,
            height,
        } = self;
        format!("{x},{y},{width},{height}")
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(',');
        let place = Self {
            x: parts.next()?.parse().ok()?,
            y: parts.next()?.parse().ok()?,
            width: parts.next()?.parse().ok()?,
            height: parts.next()?.parse().ok()?,
        };
        (parts.next().is_none() && place.is_valid()).then_some(place)
    }

    /// How many pixels both have.
    pub fn shared(&self, other: &Self) -> u64 {
        let along = |a: i32, a_size: u32, b: i32, b_size: u32| {
            let end = (i64::from(a) + i64::from(a_size)).min(i64::from(b) + i64::from(b_size));
            u64::try_from(end - i64::from(a.max(b))).unwrap_or(0)
        };
        along(self.x, self.width, other.x, other.width)
            * along(self.y, self.height, other.y, other.height)
    }

    /// The monitor that shows most of it; `None` when nobody would see it.
    pub fn monitor<'a>(&self, monitors: &'a [MonitorInfo]) -> Option<&'a MonitorInfo> {
        let shown = monitors.iter().map(|m| (self.shared(&Self::of(m)), m));
        let most = shown.filter(|(shared, _)| *shared > 0);
        most.max_by_key(|(shared, _)| *shared).map(|(_, m)| m)
    }
}

/// The picture on an output of this size: its left and top edge, and its size. A
/// margin takes at most a third, so there is always a picture.
pub fn inside(margins: Margins, output: Extent) -> ([u32; 2], Extent) {
    let along = |size: u32, before: u16, after: u16| {
        let [before, after] = [before, after].map(|margin| u32::from(margin).min(size / 3));
        (before, size - before - after)
    };
    let (left, width) = along(output.width, margins.left, margins.right);
    let (top, height) = along(output.height, margins.top, margins.bottom);
    ([left, top], Extent { width, height })
}

/// Left, top, right and bottom, as Options and the settings file have them.
pub fn sides(margins: Margins) -> [u16; 4] {
    [margins.left, margins.top, margins.right, margins.bottom]
}

/// `200,100,120,80`, as the settings file has them.
pub fn render_margins(margins: Margins) -> String {
    sides(margins).map(|side| side.to_string()).join(",")
}

/// None at all when the text is damaged.
pub fn parse_margins(text: &str) -> Margins {
    let sides = text.split(',').map(|side| side.parse().ok());
    let sides = sides.collect::<Option<Vec<u16>>>();
    let margins = sides.and_then(|sides| margins(sides.try_into().ok()?));
    margins.unwrap_or_default()
}

/// `None` when one is too large.
pub fn margins([left, top, right, bottom]: [u16; 4]) -> Option<Margins> {
    let margins = Margins {
        left,
        right,
        top,
        bottom,
    };
    let fits = |side: &u16| *side <= MAX_SCREEN_MARGIN;
    sides(margins).iter().all(fits).then_some(margins)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, x: i32) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            width: 1920,
            height: 1080,
            x,
            y: 0,
            primary: x == 0,
        }
    }

    #[test]
    fn a_place_is_read_as_written_and_within_what_can_be_drawn() {
        for text in ["-2560,-146,2560,1600", "0,0,120,120", "0,0,8192,2048"] {
            assert_eq!(OutputPlace::parse(text).unwrap().render(), text);
        }
        for text in [
            "",
            "0,0,1920",
            "0,0,1920,1080,1",
            "0,0,1920,-1080",
            "0,0,119,1080",
            "0,0,8193,1080",
            "0,0,8192,2049",
            "40000,0,1920,1080",
        ] {
            assert_eq!(OutputPlace::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_place_is_on_the_monitor_that_shows_most_of_it() {
        let monitors = [monitor("A", 0), monitor("B", 1920)];
        let on = |x, y| {
            let place = OutputPlace {
                x,
                y,
                width: 1000,
                height: 500,
            };
            place.monitor(&monitors).map(|m| m.name.as_str())
        };
        assert_eq!(on(1300, 0), Some("A"));
        assert_eq!(on(1500, 0), Some("B"));
        assert_eq!(on(3839, 1079), Some("B"));
        // Its edge is beside them, and both ways outside is no overlap either.
        assert_eq!(on(3840, 0), None);
        assert_eq!(on(-1000, 0), None);
        assert_eq!(on(-2000, -2000), None);
    }

    #[test]
    fn margins_leave_a_picture_in_the_right_place() {
        let output = Extent {
            width: 1920,
            height: 1080,
        };
        let at = |sides| inside(margins(sides).unwrap(), output);
        assert_eq!(at([0; 4]), ([0, 0], output));
        let size = |width, height| Extent { width, height };
        assert_eq!(at([10, 20, 30, 40]), ([10, 20], size(1880, 1020)));
        assert_eq!(at([2000; 4]), ([640, 360], size(640, 360)));
        assert_eq!(margins([0, 0, 2001, 0]), None);
    }
}
