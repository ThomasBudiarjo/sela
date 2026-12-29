//! How one picture on the output becomes the next (M0-07e, EW8-OBS-107): the
//! kinds of Options › Main Output › Transitions, and which one a change
//! takes. No GPU types; the renderer and the preview in Options both follow
//! these rules, so they cannot differ in time or direction.
//!
//! EasyWorship describes the controls but not the curves or the directions of
//! each kind; what is not observed is a best guess, listed in
//! docs/parity-pending.md (PP-TRN).
use crate::masks::Layer;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    None,
    /// One fades into the other.
    Blend,
    /// The new one slides over the old one.
    Cover,
    /// A circle opens or closes.
    Iris,
    /// The new one pushes the old one out.
    Push,
    /// The old one slides away from over the new one.
    Reveal,
    /// An edge travels across.
    Wipe,
}

impl Kind {
    /// In the order of EasyWorship's list.
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Blend,
        Self::Cover,
        Self::Iris,
        Self::Push,
        Self::Reveal,
        Self::Wipe,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Blend => "blend",
            Self::Cover => "cover",
            Self::Iris => "iris",
            Self::Push => "push",
            Self::Reveal => "reveal",
            Self::Wipe => "wipe",
        }
    }

    /// The directions it can take, its default first.
    pub fn directions(self) -> &'static [Direction] {
        use Direction::*;
        match self {
            Self::None | Self::Blend => &[],
            Self::Cover | Self::Reveal | Self::Wipe => {
                &[LeftDown, Left, LeftUp, Up, RightUp, Right, RightDown, Down]
            }
            Self::Push => &[Left, Up, Right, Down],
            Self::Iris => &[Out, In],
        }
    }

    /// It moves a whole picture, which can fade on its way.
    pub fn fades(self) -> bool {
        matches!(self, Self::Cover | Self::Push | Self::Reveal)
    }
}

/// Where things move to. `Out` and `In` are the circle that opens from the
/// middle and the one that closes on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Left,
    LeftUp,
    Up,
    RightUp,
    Right,
    RightDown,
    Down,
    LeftDown,
    Out,
    In,
}

impl Direction {
    pub const ALL: [Self; 10] = [
        Self::Left,
        Self::LeftUp,
        Self::Up,
        Self::RightUp,
        Self::Right,
        Self::RightDown,
        Self::Down,
        Self::LeftDown,
        Self::Out,
        Self::In,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::LeftUp => "left-up",
            Self::Up => "up",
            Self::RightUp => "right-up",
            Self::Right => "right",
            Self::RightDown => "right-down",
            Self::Down => "down",
            Self::LeftDown => "left-down",
            Self::Out => "out",
            Self::In => "in",
        }
    }

    /// One step along x and y, y growing downwards.
    pub fn step(self) -> [f32; 2] {
        match self {
            Self::Left => [-1., 0.],
            Self::LeftUp => [-1., -1.],
            Self::Up => [0., -1.],
            Self::RightUp => [1., -1.],
            Self::Right => [1., 0.],
            Self::RightDown => [1., 1.],
            Self::Down => [0., 1.],
            Self::LeftDown => [-1., 1.],
            Self::Out | Self::In => [0., 0.],
        }
    }
}

/// Where the two pictures are read for one place of the output, and how much
/// of each is seen there. What is missing to a whole is black.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shares {
    pub from: ([f32; 2], f32),
    pub to: ([f32; 2], f32),
}

fn inside(place: [f32; 2]) -> f32 {
    f32::from(place.iter().all(|x| (0. ..1.).contains(x)))
}

/// How wide the edge of Wipe and Iris is, as a part of its way.
pub const EDGE: f32 = 0.04;

/// 1 behind an edge that has come `t` of the way, 0 before it.
fn edge(t: f32, along: f32) -> f32 {
    ((t * (1. + EDGE) - along) / EDGE).clamp(0., 1.)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Transition {
    pub kind: Kind,
    /// Milliseconds.
    pub duration: u16,
    /// 0 starts slowly (Ease In), 50 is even, 100 ends slowly (Ease Out).
    pub ease: u8,
    /// One of `kind.directions()`; without any it means nothing.
    pub direction: Direction,
    pub fade_in: bool,
    pub fade_out: bool,
    /// "Lock background when possible": between two pictures with the same
    /// background only what is on it moves.
    pub lock: bool,
}

impl Default for Transition {
    /// Every row of EasyWorship's page as it comes.
    fn default() -> Self {
        Self {
            kind: Kind::Blend,
            duration: 500,
            ease: 50,
            direction: Direction::LeftDown,
            fade_in: false,
            fade_out: false,
            lock: false,
        }
    }
}

impl Transition {
    /// The end of EasyWorship's slider, read off its picture (best guess).
    pub const LONGEST: u16 = 5000;
    pub const BYTES: usize = 6;

    pub const NONE: Self = Self {
        kind: Kind::None,
        duration: 0,
        ease: 50,
        direction: Direction::LeftDown,
        fade_in: false,
        fade_out: false,
        lock: false,
    };

    pub fn is_valid(&self) -> bool {
        let directions = self.kind.directions();
        self.duration <= Self::LONGEST
            && self.ease <= 100
            && (directions.is_empty() || directions.contains(&self.direction))
    }

    /// The change is seen at once.
    pub fn is_cut(&self) -> bool {
        self.kind == Kind::None || self.duration == 0
    }

    pub fn length(&self) -> Duration {
        Duration::from_millis(self.duration.into())
    }

    /// Another kind keeps what it also has.
    pub fn with_kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        if let Some(first) = kind.directions().first()
            && !kind.directions().contains(&self.direction)
        {
            self.direction = *first;
        }
        self
    }

    /// How far the picture is after `elapsed`, 0 to 1; `None` once it is over.
    pub fn progress(&self, elapsed: Duration) -> Option<f32> {
        if self.is_cut() || elapsed >= self.length() {
            return None;
        }
        let time = elapsed.as_secs_f32() / self.length().as_secs_f32();
        let ease = f32::from(self.ease.min(100)) / 50. - 1.;
        // Up to the third power at either end of the slider (best guess).
        Some(if ease <= 0. {
            time.powf(1. - 2. * ease)
        } else {
            1. - (1. - time).powf(1. + 2. * ease)
        })
    }

    /// What is seen at `place` (0 to 1 along both axes) of an output of `size`
    /// at `progress`. The renderer's shader computes the same.
    pub fn shares(&self, progress: f32, place: [f32; 2], size: [f32; 2]) -> Shares {
        let t = progress;
        let step = self.direction.step();
        let moved = |by: f32| [place[0] + step[0] * by, place[1] + step[1] * by];
        let fade = |on: bool, share: f32| if on { share } else { 1. };
        let (arriving, leaving) = (fade(self.fade_in, t), fade(self.fade_out, 1. - t));
        let mut shares = Shares {
            from: (place, 0.),
            to: (place, 1.),
        };
        match self.kind {
            Kind::None => {}
            Kind::Blend => {
                shares.from.1 = 1. - t;
                shares.to.1 = t;
            }
            Kind::Cover | Kind::Push => {
                shares.to.0 = moved(1. - t);
                shares.to.1 = inside(shares.to.0) * arriving;
                if self.kind == Kind::Push {
                    shares.from.0 = moved(-t);
                }
                shares.from.1 = inside(shares.from.0) * leaving * (1. - shares.to.1);
            }
            Kind::Reveal => {
                shares.from.0 = moved(-t);
                shares.from.1 = inside(shares.from.0) * leaving;
                shares.to.1 = arriving * (1. - shares.from.1);
            }
            Kind::Wipe => {
                let (x, y) = (place[0] - 0.5, place[1] - 0.5);
                let along = (x * step[0] + y * step[1]) / (step[0].abs() + step[1].abs()) + 0.5;
                shares.to.1 = edge(t, along);
                shares.from.1 = 1. - shares.to.1;
            }
            Kind::Iris => {
                let (x, y) = ((place[0] - 0.5) * size[0], (place[1] - 0.5) * size[1]);
                let out = x.hypot(y) / (0.5 * size[0].hypot(size[1]));
                shares.to.1 = match self.direction {
                    Direction::In => 1. - edge(1. - t, out),
                    _ => edge(t, out),
                };
                shares.from.1 = 1. - shares.to.1;
            }
        }
        shares
    }

    /// Kind, direction, flags, ease, duration.
    pub fn to_bytes(self) -> [u8; Self::BYTES] {
        let [low, high] = self.duration.to_le_bytes();
        let flags =
            u8::from(self.fade_in) | u8::from(self.fade_out) << 1 | u8::from(self.lock) << 2;
        [
            self.kind as u8,
            self.direction as u8,
            flags,
            self.ease,
            low,
            high,
        ]
    }

    /// Strict inverse of [`Self::to_bytes`] for a valid transition.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let &[kind, direction, flags, ease, low, high] = bytes else {
            return None;
        };
        let transition = Self {
            kind: *Kind::ALL.get(usize::from(kind))?,
            direction: *Direction::ALL.get(usize::from(direction))?,
            duration: u16::from_le_bytes([low, high]),
            ease,
            fade_in: flags & 1 != 0,
            fade_out: flags & 2 != 0,
            lock: flags & 4 != 0,
        };
        (flags < 8 && transition.is_valid()).then_some(transition)
    }

    /// `kind,ms,ease,direction,fade-in,fade-out,lock` for the settings file.
    pub fn render(&self) -> String {
        format!(
            "{},{},{},{},{},{},{}",
            self.kind.code(),
            self.duration,
            self.ease,
            self.direction.code(),
            u8::from(self.fade_in),
            u8::from(self.fade_out),
            u8::from(self.lock),
        )
    }

    pub fn parse(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split(',').collect();
        let &[kind, duration, ease, direction, fade_in, fade_out, lock] = parts.as_slice() else {
            return None;
        };
        let transition = Self {
            kind: Kind::ALL.into_iter().find(|k| k.code() == kind)?,
            duration: duration.parse().ok()?,
            ease: ease.parse().ok()?,
            direction: Direction::ALL.into_iter().find(|d| d.code() == direction)?,
            fade_in: fade_in == "1",
            fade_out: fade_out == "1",
            lock: lock == "1",
        };
        transition.is_valid().then_some(transition)
    }
}

/// The four rows of Options › Main Output › Transitions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Transitions {
    pub slide: Transition,
    pub black: Transition,
    pub clear: Transition,
    pub logo: Transition,
}

impl Transitions {
    pub const BYTES: usize = 4 * Transition::BYTES;

    /// Every change is seen at once.
    pub const NONE: Self = Self {
        slide: Transition::NONE,
        black: Transition::NONE,
        clear: Transition::NONE,
        logo: Transition::NONE,
    };

    pub fn rows(&self) -> [Transition; 4] {
        [self.slide, self.black, self.clear, self.logo]
    }

    pub fn row_mut(&mut self, at: usize) -> &mut Transition {
        match at {
            0 => &mut self.slide,
            1 => &mut self.black,
            2 => &mut self.clear,
            _ => &mut self.logo,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.rows().iter().all(Transition::is_valid)
    }

    /// Between two masks. "Between black and un-black displays": a mask
    /// leaves the way it came, and the one that comes decides over the one
    /// that goes (best guess).
    pub fn between(&self, from: Layer, to: Layer) -> Transition {
        match if to == Layer::None { from } else { to } {
            Layer::None => self.slide,
            Layer::Black => self.black,
            Layer::Clear => self.clear,
            Layer::Logo => self.logo,
        }
    }

    pub fn to_bytes(self) -> [u8; Self::BYTES] {
        let mut bytes = [0; Self::BYTES];
        let slots = bytes.as_chunks_mut::<{ Transition::BYTES }>().0;
        for (slot, row) in slots.iter_mut().zip(self.rows()) {
            *slot = row.to_bytes();
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let bytes: &[u8; Self::BYTES] = bytes.try_into().ok()?;
        let mut rows = Self::NONE;
        for (at, row) in bytes
            .as_chunks::<{ Transition::BYTES }>()
            .0
            .iter()
            .enumerate()
        {
            *rows.row_mut(at) = Transition::from_bytes(row)?;
        }
        Some(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(transition: Transition, ms: u64) -> f32 {
        transition.progress(Duration::from_millis(ms)).unwrap()
    }

    #[test]
    fn the_slider_moves_the_speed_from_the_start_to_the_end() {
        let even = Transition::default();
        assert_eq!(at(even, 0), 0.);
        assert!((at(even, 125) - 0.25).abs() < 1e-6);
        // "Ease In will cause the transition to start out slowly", Ease Out
        // "to start out quickly and then slow down at the end".
        let slow_start = Transition { ease: 0, ..even };
        let slow_end = Transition { ease: 100, ..even };
        assert!((at(slow_start, 250) - 0.125).abs() < 1e-6);
        assert!((at(slow_end, 250) - 0.875).abs() < 1e-6);
        for ease in [0, 30, 50, 70, 100] {
            let transition = Transition { ease, ..even };
            let steps: Vec<f32> = (0..500).map(|ms| at(transition, ms)).collect();
            assert!(steps.is_sorted(), "{ease} never goes back");
            assert!((0.98..=1.).contains(&steps[499]), "{ease}");
            assert_eq!(transition.progress(Duration::from_millis(500)), None);
        }
    }

    #[test]
    fn none_and_no_time_are_a_cut() {
        let default = Transition::default();
        for cut in [default.with_kind(Kind::None), Transition::NONE] {
            assert!(cut.is_cut());
            assert_eq!(cut.progress(Duration::ZERO), None);
        }
        let hurried = Transition {
            duration: 0,
            ..default
        };
        assert_eq!(hurried.progress(Duration::ZERO), None);
    }

    #[test]
    fn each_kind_starts_with_the_old_picture_and_ends_with_the_new_one() {
        let size = [16., 9.];
        for kind in Kind::ALL.into_iter().skip(1) {
            for direction in kind.directions().iter().chain(&[Direction::Left]) {
                let transition = Transition {
                    direction: *direction,
                    ..Transition::default().with_kind(kind)
                };
                if !transition.is_valid() {
                    continue;
                }
                for place in [[0.01, 0.02], [0.5, 0.5], [0.3, 0.8], [0.99, 0.98]] {
                    let seen = |t| transition.shares(t, place, size);
                    let near = |a: [f32; 2]| (a[0] - place[0]).hypot(a[1] - place[1]) < 1e-5;
                    let (start, end) = (seen(0.), seen(1.));
                    assert!(start.from.1 > 0.999 && near(start.from.0), "{transition:?}");
                    assert!(end.to.1 > 0.999 && near(end.to.0), "{transition:?}");
                    for t in [0., 0.2, 0.7, 1.] {
                        let sum = seen(t).from.1 + seen(t).to.1;
                        assert!(
                            (sum - 1.).abs() < 1e-5,
                            "no gap and no more: {transition:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_direction_is_where_things_move_to() {
        let (left, right) = ([0.1, 0.5], [0.9, 0.5]);
        let new_at = |kind, direction, place| {
            let transition = Transition {
                direction,
                ..Transition::default().with_kind(kind)
            };
            transition.shares(0.5, place, [16., 9.]).to.1 > 0.5
        };
        for kind in [Kind::Cover, Kind::Push, Kind::Wipe] {
            // Coming in from the right, it is there first.
            assert!(new_at(kind, Direction::Left, right), "{kind:?}");
            assert!(!new_at(kind, Direction::Left, left), "{kind:?}");
            assert!(new_at(kind, Direction::Right, left), "{kind:?}");
        }
        // The old one goes to the left and leaves the right.
        assert!(new_at(Kind::Reveal, Direction::Left, right));
        assert!(!new_at(Kind::Reveal, Direction::Left, left));
        assert!(new_at(Kind::Iris, Direction::Out, [0.5, 0.5]));
        assert!(!new_at(Kind::Iris, Direction::Out, [0.02, 0.02]));
        assert!(!new_at(Kind::Iris, Direction::In, [0.5, 0.5]));
        assert!(new_at(Kind::Iris, Direction::In, [0.02, 0.02]));
    }

    #[test]
    fn a_mask_leaves_the_way_it_came() {
        let of = |duration| Transition {
            duration,
            ..Transition::default()
        };
        let rows = Transitions {
            slide: of(1),
            black: of(2),
            clear: of(3),
            logo: of(4),
        };
        for (from, to, wanted) in [
            (Layer::None, Layer::None, 1),
            (Layer::None, Layer::Black, 2),
            (Layer::Black, Layer::None, 2),
            (Layer::Clear, Layer::None, 3),
            (Layer::Clear, Layer::Black, 2),
            (Layer::Black, Layer::Logo, 4),
            (Layer::Logo, Layer::Clear, 3),
        ] {
            assert_eq!(rows.between(from, to).duration, wanted, "{from:?} {to:?}");
        }
    }

    #[test]
    fn another_kind_takes_a_direction_it_has() {
        let cover = Transition::default().with_kind(Kind::Cover);
        assert_eq!(cover.direction, Direction::LeftDown);
        let push = cover.with_kind(Kind::Push);
        assert_eq!(push.direction, Direction::Left);
        assert_eq!(push.with_kind(Kind::Wipe).direction, Direction::Left);
        assert_eq!(push.with_kind(Kind::Iris).direction, Direction::Out);
        assert!(Kind::ALL.iter().all(|k| push.with_kind(*k).is_valid()));
    }

    #[test]
    fn only_a_valid_one_comes_back_from_the_wire_or_the_file() {
        for kind in Kind::ALL {
            for direction in kind.directions().iter().chain(&[Direction::LeftDown]) {
                let transition = Transition {
                    kind,
                    duration: 1234,
                    ease: 7,
                    direction: *direction,
                    fade_in: true,
                    fade_out: false,
                    lock: true,
                };
                let back = transition.is_valid().then_some(transition);
                assert_eq!(Transition::from_bytes(&transition.to_bytes()), back);
                assert_eq!(Transition::parse(&transition.render()), back);
            }
        }
        let good = Transition::default().to_bytes();
        for (at, value) in [(0, 7), (1, 10), (2, 8), (3, 101), (5, 0xff)] {
            let mut bad = good;
            bad[at] = value;
            assert_eq!(Transition::from_bytes(&bad), None, "byte {at}");
        }
        assert_eq!(Transition::from_bytes(&good[..5]), None);
        for text in ["", "blend", "blend,500,50,left,0,0", "spin,5,5,left,0,0,0"] {
            assert_eq!(Transition::parse(text), None, "{text}");
        }
        let rows = Transitions {
            black: Transition::default().with_kind(Kind::Iris),
            ..Transitions::default()
        };
        assert_eq!(Transitions::from_bytes(&rows.to_bytes()), Some(rows));
        assert_eq!(Transitions::from_bytes(&rows.to_bytes()[1..]), None);
    }
}
