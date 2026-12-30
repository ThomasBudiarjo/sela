//! The shapes of the editor's Shape list, by EasyWorship's groups (M4-01a).
//! The outlines are Sela's own. No GPUI types.
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tiny_skia::{Path, PathBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Rectangles,
    Basic,
    Arrows,
    Stars,
    Callouts,
}

impl Group {
    pub const ALL: [Self; 5] = [
        Self::Rectangles,
        Self::Basic,
        Self::Arrows,
        Self::Stars,
        Self::Callouts,
    ];
}

macro_rules! shapes {
    ($($name:ident = $code:literal, $group:ident, $adjust:expr;)*) => {
        /// The number is what is stored; it never changes.
        #[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Shape {
            #[default]
            $($name = $code,)*
        }

        impl Shape {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            pub fn from_code(code: u8) -> Option<Self> {
                match code {
                    $($code => Some(Self::$name),)*
                    _ => None,
                }
            }

            pub fn group(self) -> Group {
                match self {
                    $(Self::$name => Group::$group,)*
                }
            }

            /// Where the reshape point is at first, in percent; `None` for a
            /// shape without one.
            pub fn adjust(self) -> Option<u8> {
                match self {
                    $(Self::$name => $adjust,)*
                }
            }
        }
    };
}

shapes! {
    Rectangle = 0, Rectangles, None;
    Rounded = 1, Rectangles, Some(17);
    SnipOne = 2, Rectangles, Some(17);
    SnipTwo = 3, Rectangles, Some(17);
    SnipDiagonal = 4, Rectangles, Some(17);
    SnipRound = 5, Rectangles, Some(17);
    RoundOne = 6, Rectangles, Some(17);
    RoundTwo = 7, Rectangles, Some(17);
    RoundDiagonal = 8, Rectangles, Some(17);
    Ellipse = 20, Basic, None;
    Triangle = 21, Basic, Some(50);
    RightTriangle = 22, Basic, None;
    Parallelogram = 23, Basic, Some(25);
    Trapezoid = 24, Basic, Some(25);
    Diamond = 25, Basic, None;
    Pentagon = 26, Basic, None;
    Hexagon = 27, Basic, Some(25);
    Heptagon = 28, Basic, None;
    Octagon = 29, Basic, Some(29);
    Decagon = 30, Basic, None;
    Dodecagon = 31, Basic, None;
    Pie = 32, Basic, Some(75);
    Chord = 33, Basic, Some(62);
    Teardrop = 34, Basic, None;
    Frame = 35, Basic, Some(13);
    HalfFrame = 36, Basic, Some(33);
    Corner = 37, Basic, Some(50);
    Stripe = 38, Basic, Some(50);
    Cross = 39, Basic, Some(25);
    Donut = 40, Basic, Some(25);
    BlockArc = 41, Basic, Some(25);
    Heart = 42, Basic, None;
    Lightning = 43, Basic, None;
    Moon = 44, Basic, Some(50);
    Cloud = 45, Basic, None;
    Sun = 46, Basic, Some(25);
    ArrowRight = 60, Arrows, Some(50);
    ArrowLeft = 61, Arrows, Some(50);
    ArrowUp = 62, Arrows, Some(50);
    ArrowDown = 63, Arrows, Some(50);
    ArrowBoth = 64, Arrows, Some(50);
    ArrowUpDown = 65, Arrows, Some(50);
    ArrowFour = 66, Arrows, Some(22);
    ArrowNotched = 67, Arrows, Some(50);
    ArrowPentagon = 68, Arrows, Some(50);
    Chevron = 69, Arrows, Some(50);
    Star4 = 80, Stars, Some(38);
    Star5 = 81, Stars, Some(38);
    Star6 = 82, Stars, Some(58);
    Star8 = 83, Stars, Some(75);
    Star12 = 84, Stars, Some(75);
    Star16 = 85, Stars, Some(75);
    Star24 = 86, Stars, Some(75);
    Ribbon = 87, Stars, Some(17);
    Wave = 88, Stars, Some(13);
    CalloutRectangle = 100, Callouts, Some(25);
    CalloutRounded = 101, Callouts, Some(25);
    CalloutEllipse = 102, Callouts, Some(25);
}

impl Shape {
    /// The outline in a box this large, its corner at the origin. It is filled
    /// by the even-odd rule. A callout points outside its box.
    pub fn path(self, adjust: u8, width: f32, height: f32) -> Option<Path> {
        let a = f32::from(adjust.min(100)) / 100.;
        let mut draw = Draw {
            path: PathBuilder::new(),
            width,
            height,
        };
        let short = width.min(height);
        // Corners cut or rounded by `adjust` go up to half the short side.
        let cut = a.min(0.5) * short;
        let (square, snip, round) = (Edge::Square, Edge::Cut(cut), Edge::Round(cut));
        match self {
            Self::Rectangle => draw.corners([square; 4]),
            Self::Rounded => draw.corners([round; 4]),
            Self::SnipOne => draw.corners([square, snip, square, square]),
            Self::SnipTwo => draw.corners([snip, snip, square, square]),
            Self::SnipDiagonal => draw.corners([square, snip, square, snip]),
            Self::SnipRound => draw.corners([round, snip, square, square]),
            Self::RoundOne => draw.corners([square, round, square, square]),
            Self::RoundTwo => draw.corners([round, round, square, square]),
            Self::RoundDiagonal => draw.corners([round, square, round, square]),
            Self::Ellipse => draw.oval(1.),
            Self::Triangle => draw.polygon(&[(a, 0.), (1., 1.), (0., 1.)]),
            Self::RightTriangle => draw.polygon(&[(0., 0.), (1., 1.), (0., 1.)]),
            Self::Parallelogram => draw.polygon(&[(a, 0.), (1., 0.), (1. - a, 1.), (0., 1.)]),
            Self::Trapezoid => {
                let a = a.min(0.5);
                draw.polygon(&[(a, 0.), (1. - a, 0.), (1., 1.), (0., 1.)]);
            }
            Self::Diamond => draw.polygon(&[(0.5, 0.), (1., 0.5), (0.5, 1.), (0., 0.5)]),
            Self::Pentagon => draw.star(5, None),
            Self::Hexagon => {
                let a = a.min(0.5);
                draw.polygon(&[
                    (a, 0.),
                    (1. - a, 0.),
                    (1., 0.5),
                    (1. - a, 1.),
                    (a, 1.),
                    (0., 0.5),
                ]);
            }
            Self::Heptagon => draw.star(7, None),
            Self::Octagon => draw.corners([snip; 4]),
            Self::Decagon => draw.star(10, None),
            Self::Dodecagon => draw.star(12, None),
            Self::Pie => {
                draw.path.move_to(width / 2., height / 2.);
                draw.arc(1., -FRAC_PI_2, a.max(0.01) * TAU, true);
                draw.path.close();
            }
            Self::Chord => {
                draw.arc(1., -FRAC_PI_2, a.max(0.01) * TAU, false);
                draw.path.close();
            }
            Self::Teardrop => {
                draw.path.move_to(width, 0.);
                draw.path.line_to(width, height / 2.);
                draw.arc(1., 0., 1.5 * PI, true);
                draw.path.close();
            }
            Self::Frame => {
                draw.corners([square; 4]);
                draw.inner(cut);
            }
            Self::HalfFrame => {
                let (x, y) = (a * short / width, a * short / height);
                draw.polygon(&[
                    (0., 0.),
                    (1., 0.),
                    (1. - x, y),
                    (x, y),
                    (x, 1. - y),
                    (0., 1.),
                ]);
            }
            Self::Corner => {
                let (x, y) = (a * short / width, a * short / height);
                draw.polygon(&[
                    (0., 0.),
                    (x, 0.),
                    (x, 1. - y),
                    (1., 1. - y),
                    (1., 1.),
                    (0., 1.),
                ]);
            }
            Self::Stripe => draw.polygon(&[(0., a), (a, 0.), (1., 0.), (0., 1.)]),
            Self::Cross => {
                let a = a.min(0.49);
                let (x, y) = (a * short / width, a * short / height);
                draw.polygon(&[
                    (x, 0.),
                    (1. - x, 0.),
                    (1. - x, y),
                    (1., y),
                    (1., 1. - y),
                    (1. - x, 1. - y),
                    (1. - x, 1.),
                    (x, 1.),
                    (x, 1. - y),
                    (0., 1. - y),
                    (0., y),
                    (x, y),
                ]);
            }
            Self::Donut => {
                draw.oval(1.);
                draw.hole(cut);
            }
            Self::BlockArc => {
                let inner = 1. - 2. * a.min(0.49);
                draw.arc(1., PI, PI, false);
                draw.arc(inner, TAU, -PI, true);
                draw.path.close();
            }
            Self::Heart => {
                draw.start(0.5, 0.25);
                draw.curve([(0.61, -0.08), (1., -0.04), (1., 0.3)]);
                draw.curve([(1., 0.6), (0.66, 0.78), (0.5, 1.)]);
                draw.curve([(0.34, 0.78), (0., 0.6), (0., 0.3)]);
                draw.curve([(0., -0.04), (0.39, -0.08), (0.5, 0.25)]);
                draw.path.close();
            }
            Self::Lightning => draw.polygon(&[
                (0.39, 0.),
                (0.6, 0.28),
                (0.51, 0.32),
                (0.76, 0.55),
                (0.68, 0.6),
                (1., 1.),
                (0.46, 0.68),
                (0.57, 0.63),
                (0.23, 0.44),
                (0.35, 0.38),
                (0., 0.18),
            ]),
            Self::Moon => {
                let inner = 1. - a.max(0.05) * 0.9;
                draw.start(1., 0.);
                draw.curve([(-0.33, 0.), (-0.33, 1.), (1., 1.)]);
                let back = 1. - inner * 1.33;
                draw.curve([(back, 0.8), (back, 0.2), (1., 0.)]);
                draw.path.close();
            }
            Self::Cloud => {
                draw.start(0.2, 0.88);
                draw.curve([(-0.02, 0.9), (-0.06, 0.56), (0.1, 0.52)]);
                draw.curve([(0., 0.26), (0.2, 0.1), (0.34, 0.2)]);
                draw.curve([(0.44, -0.06), (0.76, -0.04), (0.78, 0.22)]);
                draw.curve([(1., 0.18), (1.06, 0.5), (0.92, 0.58)]);
                draw.curve([(1.04, 0.84), (0.8, 1.), (0.68, 0.86)]);
                draw.curve([(0.56, 1.06), (0.3, 1.02), (0.2, 0.88)]);
                draw.path.close();
            }
            Self::Sun => draw.sun(a.clamp(0.1, 0.45)),
            Self::ArrowRight
            | Self::ArrowLeft
            | Self::ArrowUp
            | Self::ArrowDown
            | Self::ArrowBoth
            | Self::ArrowUpDown
            | Self::ArrowNotched => draw.polygon(&arrow(self, a, width, height)),
            Self::ArrowFour => {
                // Half a shaft, and half a head, which is as deep.
                let head = a.clamp(0.05, 0.4);
                let shaft = head / 2.;
                draw.turned(
                    4,
                    &[
                        (shaft, -shaft),
                        (shaft, head - 0.5),
                        (head, head - 0.5),
                        (0., -0.5),
                        (-head, head - 0.5),
                        (-shaft, head - 0.5),
                    ],
                );
            }
            Self::ArrowPentagon | Self::Chevron => {
                let tip = 1. - (a * short / width).min(1.);
                let mut points = vec![(0., 0.), (tip, 0.), (1., 0.5), (tip, 1.), (0., 1.)];
                if self == Self::Chevron {
                    points.push((1. - tip, 0.5));
                }
                draw.polygon(&points);
            }
            Self::Star4 => draw.star(4, Some(a)),
            Self::Star5 => draw.star(5, Some(a)),
            Self::Star6 => draw.star(6, Some(a)),
            Self::Star8 => draw.star(8, Some(a)),
            Self::Star12 => draw.star(12, Some(a)),
            Self::Star16 => draw.star(16, Some(a)),
            Self::Star24 => draw.star(24, Some(a)),
            Self::Ribbon => {
                let fold = a.min(0.4);
                draw.polygon(&[
                    (0., fold),
                    (0.15, fold),
                    (0.15, 0.),
                    (0.85, 0.),
                    (0.85, fold),
                    (1., fold),
                    (0.92, (1. + fold) / 2.),
                    (1., 1.),
                    (0.75, 1.),
                    (0.75, 1. - fold),
                    (0.25, 1. - fold),
                    (0.25, 1.),
                    (0., 1.),
                    (0.08, (1. + fold) / 2.),
                ]);
            }
            Self::Wave => {
                let a = a.min(0.25);
                draw.start(0., a);
                draw.curve([(0.33, a - 3. * a), (0.67, a + 3. * a), (1., a)]);
                draw.path.line_to(width, height * (1. - a));
                draw.curve([(0.67, 1. + 2. * a), (0.33, 1. - 4. * a), (0., 1. - a)]);
                draw.path.close();
            }
            Self::CalloutRectangle => draw.callout(a, 0.),
            Self::CalloutRounded => draw.callout(a, 0.17 * short),
            Self::CalloutEllipse => {
                // The gap in the ellipse faces the point below it.
                let x = (a - 0.5) * width;
                let toward = (0.7 * height).atan2(x);
                draw.path.move_to(a * width, 1.2 * height);
                draw.arc(1., toward + 0.2, TAU - 0.4, true);
                draw.path.close();
            }
        }
        draw.path.finish()
    }

    /// Where the point that reshapes it is in such a box, on the part of the
    /// outline that moves with it.
    pub fn point(self, adjust: u8, width: f32, height: f32) -> Option<(f32, f32)> {
        self.adjust()?;
        let a = f32::from(adjust.min(100)) / 100.;
        let short = width.min(height);
        let cut = a.min(0.5) * short;
        let round = |angle: f32| {
            (
                width / 2. * (1. + angle.cos()),
                height / 2. * (1. + angle.sin()),
            )
        };
        let star = |points| {
            let (x, y) = star(points, Some(a))[1];
            (x * width, y * height)
        };
        Some(match self {
            Self::SnipOne | Self::SnipDiagonal | Self::RoundOne => (width - cut, 0.),
            Self::Triangle | Self::Parallelogram | Self::Stripe => (a * width, 0.),
            Self::Trapezoid | Self::Hexagon => (a.min(0.5) * width, 0.),
            Self::Pie | Self::Chord => round(a.max(0.01) * TAU - FRAC_PI_2),
            Self::Frame | Self::Cross => (cut, cut),
            Self::HalfFrame => (a * short, a * short),
            Self::Corner => (a * short, height - a * short),
            Self::Donut => (cut, height / 2.),
            Self::BlockArc => (a.min(0.49) * width, height / 2.),
            Self::Moon => {
                let back = 1. - (1. - a.max(0.05) * 0.9) * 1.33;
                ((0.25 + 0.75 * back) * width, height / 2.)
            }
            Self::Sun => (a.clamp(0.1, 0.45) * width, height / 2.),
            Self::ArrowRight
            | Self::ArrowLeft
            | Self::ArrowUp
            | Self::ArrowDown
            | Self::ArrowBoth
            | Self::ArrowUpDown
            | Self::ArrowNotched => {
                let (x, y) = arrow(self, a, width, height)[1];
                (x * width, y * height)
            }
            Self::ArrowFour => {
                let head = a.clamp(0.05, 0.4);
                ((0.5 + head) * width, head * height)
            }
            Self::ArrowPentagon | Self::Chevron => (width - (a * short).min(width), 0.),
            Self::Star4 => star(4),
            Self::Star5 => star(5),
            Self::Star6 => star(6),
            Self::Star8 => star(8),
            Self::Star12 => star(12),
            Self::Star16 => star(16),
            Self::Star24 => star(24),
            Self::Ribbon => (0.15 * width, a.min(0.4) * height),
            Self::Wave => (0., a.min(0.25) * height),
            Self::CalloutRectangle | Self::CalloutRounded | Self::CalloutEllipse => {
                (a * width, 1.2 * height)
            }
            _ => (cut, 0.),
        })
    }

    /// How far words stay off the left, top, right and bottom of the box, as
    /// shares of it, so they are inside the shape.
    pub fn room(self) -> [f32; 4] {
        match self.group() {
            Group::Rectangles | Group::Callouts if self != Self::CalloutEllipse => [0.; 4],
            _ => match self {
                Self::Triangle => [0.25, 0.5, 0.25, 0.],
                Self::RightTriangle => [0.08, 0.55, 0.42, 0.05],
                Self::Diamond | Self::Star4 | Self::Star5 | Self::Star6 => [0.25; 4],
                Self::Heart => [0.17, 0.2, 0.17, 0.35],
                Self::Ribbon => [0.17, 0.02, 0.17, 0.18],
                Self::Wave => [0., 0.25, 0., 0.25],
                Self::ArrowRight | Self::ArrowNotched | Self::ArrowPentagon => {
                    [0.05, 0.25, 0.2, 0.25]
                }
                Self::ArrowLeft => [0.2, 0.25, 0.05, 0.25],
                Self::ArrowUp => [0.25, 0.2, 0.25, 0.05],
                Self::ArrowDown => [0.25, 0.05, 0.25, 0.2],
                Self::ArrowBoth | Self::Chevron | Self::Parallelogram | Self::Trapezoid => {
                    [0.22, 0.25, 0.22, 0.25]
                }
                _ => [0.15; 4],
            },
        }
    }
}

#[derive(Clone, Copy)]
enum Edge {
    Square,
    Cut(f32),
    Round(f32),
}

/// Bézier handle of a quarter circle.
const QUARTER: f32 = 0.552_284_8;

struct Draw {
    path: PathBuilder,
    width: f32,
    height: f32,
}

impl Draw {
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (x * self.width, y * self.height)
    }

    fn start(&mut self, x: f32, y: f32) {
        let (x, y) = self.at((x, y));
        self.path.move_to(x, y);
    }

    fn curve(&mut self, points: [(f32, f32); 3]) {
        let [a, b, c] = points.map(|point| self.at(point));
        self.path.cubic_to(a.0, a.1, b.0, b.1, c.0, c.1);
    }

    /// Points as shares of the box.
    fn polygon(&mut self, points: &[(f32, f32)]) {
        for (at, point) in points.iter().enumerate() {
            let (x, y) = self.at(*point);
            match at {
                0 => self.path.move_to(x, y),
                _ => self.path.line_to(x, y),
            }
        }
        self.path.close();
    }

    /// A rectangle with these corners, from the top left one clockwise.
    fn corners(&mut self, edges: [Edge; 4]) {
        let (w, h) = (self.width, self.height);
        // Each corner, the way it is reached and the way it is left.
        let places = [
            ((0., 0.), (0., -1.), (1., 0.)),
            ((w, 0.), (1., 0.), (0., 1.)),
            ((w, h), (0., 1.), (-1., 0.)),
            ((0., h), (-1., 0.), (0., -1.)),
        ];
        for (at, ((x, y), into, out)) in places.into_iter().enumerate() {
            let size = match edges[at] {
                Edge::Square => 0.,
                Edge::Cut(size) | Edge::Round(size) => size,
            };
            let first = (x - into.0 * size, y - into.1 * size);
            match at {
                0 => self.path.move_to(first.0, first.1),
                _ => self.path.line_to(first.0, first.1),
            }
            let last = (x + out.0 * size, y + out.1 * size);
            match edges[at] {
                Edge::Square => {}
                Edge::Cut(_) => self.path.line_to(last.0, last.1),
                Edge::Round(_) => {
                    let near = size * (1. - QUARTER);
                    self.path.cubic_to(
                        x - into.0 * near,
                        y - into.1 * near,
                        x + out.0 * near,
                        y + out.1 * near,
                        last.0,
                        last.1,
                    );
                }
            }
        }
        self.path.close();
    }

    /// A rectangle this far inside the box.
    fn inner(&mut self, by: f32) {
        let (w, h) = (self.width - 2. * by, self.height - 2. * by);
        if let Some(rect) = tiny_skia::Rect::from_xywh(by, by, w, h) {
            self.path.push_rect(rect);
        }
    }

    /// An ellipse in the middle, `share` of the box.
    fn oval(&mut self, share: f32) {
        self.arc(share, 0., TAU, false);
        self.path.close();
    }

    /// An ellipse this far inside the one of the box.
    fn hole(&mut self, by: f32) {
        let (w, h) = (self.width - 2. * by, self.height - 2. * by);
        if let Some(rect) = tiny_skia::Rect::from_xywh(by, by, w, h) {
            self.path.push_oval(rect);
        }
    }

    /// Part of an ellipse in the middle, clockwise from `from`, 0 being on the
    /// right; `joined` with what was drawn before.
    fn arc(&mut self, share: f32, from: f32, sweep: f32, joined: bool) {
        let (rx, ry) = (self.width / 2. * share, self.height / 2. * share);
        let (cx, cy) = (self.width / 2., self.height / 2.);
        let steps = (sweep.abs() / FRAC_PI_2).ceil().max(1.);
        let step = sweep / steps;
        let handle = 4. / 3. * (step / 4.).tan();
        let point = |angle: f32| (cx + rx * angle.cos(), cy + ry * angle.sin());
        let first = point(from);
        match joined {
            true => self.path.line_to(first.0, first.1),
            false => self.path.move_to(first.0, first.1),
        }
        for at in 0..steps as u32 {
            let (a, b) = (from + step * at as f32, from + step * (at + 1) as f32);
            let (start, end) = (point(a), point(b));
            self.path.cubic_to(
                start.0 - handle * rx * a.sin(),
                start.1 + handle * ry * a.cos(),
                end.0 + handle * rx * b.sin(),
                end.1 - handle * ry * b.cos(),
                end.0,
                end.1,
            );
        }
    }

    fn star(&mut self, points: u32, inner: Option<f32>) {
        self.polygon(&star(points, inner));
    }

    /// `part`, around a middle at 0, drawn `times` turned a bit further.
    fn turned(&mut self, times: u32, part: &[(f32, f32)]) {
        let mut all = Vec::new();
        for turn in 0..times {
            let (sin, cos) = (-TAU * turn as f32 / times as f32).sin_cos();
            let turn = |(x, y): &(f32, f32)| (x * cos - y * sin + 0.5, x * sin + y * cos + 0.5);
            all.extend(part.iter().map(turn));
        }
        self.polygon(&all);
    }

    fn sun(&mut self, depth: f32) {
        let inner = 1. - 2. * depth;
        self.oval(inner);
        for ray in 0..8 {
            let angle = TAU * ray as f32 / 8.;
            let place = |angle: f32, radius: f32| {
                (
                    0.5 + radius * angle.cos() / 2.,
                    0.5 + radius * angle.sin() / 2.,
                )
            };
            let foot = inner + depth * 0.4;
            self.polygon(&[
                place(angle, 1.),
                place(angle + 0.22, foot),
                place(angle - 0.22, foot),
            ]);
        }
    }

    /// A box whose point is below it, at `a` of its width.
    fn callout(&mut self, a: f32, radius: f32) {
        let (w, h) = (self.width, self.height);
        let near = radius * (1. - QUARTER);
        let base = (a * w).clamp(radius + 0.1 * w, w - radius - 0.1 * w);
        let path = &mut self.path;
        path.move_to(radius, 0.);
        path.line_to(w - radius, 0.);
        path.cubic_to(w - near, 0., w, near, w, radius);
        path.line_to(w, h - radius);
        path.cubic_to(w, h - near, w - near, h, w - radius, h);
        path.line_to(base + 0.08 * w, h);
        path.line_to(a * w, 1.2 * h);
        path.line_to(base - 0.08 * w, h);
        path.line_to(radius, h);
        path.cubic_to(near, h, 0., h - near, 0., h - radius);
        path.line_to(0., radius);
        path.cubic_to(0., near, near, 0., radius, 0.);
        path.close();
    }
}

/// `points` around a middle, the first one on top, stretched to the box; with
/// `inner`, points at that share of the radius between them.
fn star(points: u32, inner: Option<f32>) -> Vec<(f32, f32)> {
    // Any further out they would be the corners.
    let inner = inner.map(|share| share.min((PI / points as f32).cos()));
    let count = points * if inner.is_some() { 2 } else { 1 };
    let place = |at: u32| {
        let angle = -FRAC_PI_2 + TAU * at as f32 / count as f32;
        let radius = inner.filter(|_| at % 2 == 1).unwrap_or(1.);
        (radius * angle.cos(), radius * angle.sin())
    };
    // The outer points reach the edges of the box.
    let outer = (0..count).step_by(if inner.is_some() { 2 } else { 1 });
    let outer: Vec<(f32, f32)> = outer.map(place).collect();
    let least = |get: fn(&(f32, f32)) -> f32| outer.iter().map(get).fold(f32::MAX, f32::min);
    let most = |get: fn(&(f32, f32)) -> f32| outer.iter().map(get).fold(f32::MIN, f32::max);
    let (left, right) = (least(|p| p.0), most(|p| p.0));
    let (top, bottom) = (least(|p| p.1), most(|p| p.1));
    (0..count)
        .map(place)
        .map(|(x, y)| ((x - left) / (right - left), (y - top) / (bottom - top)))
        .collect()
}

/// The outline of an arrow in a box this large; the second point is where a
/// barb of its head starts, which reshapes it.
fn arrow(shape: Shape, a: f32, width: f32, height: f32) -> Vec<(f32, f32)> {
    // Along the arrow and across it, both from 0 to 1.
    let upright = matches!(
        shape,
        Shape::ArrowUp | Shape::ArrowDown | Shape::ArrowUpDown
    );
    let (long, wide) = match upright {
        true => (height, width),
        false => (width, height),
    };
    let both = matches!(shape, Shape::ArrowBoth | Shape::ArrowUpDown);
    let head = (a * long.min(wide) / long).min(if both { 0.5 } else { 1. });
    let tip = 1. - head;
    let mut points = vec![(tip, 0.25), (tip, 0.), (1., 0.5), (tip, 1.), (tip, 0.75)];
    if both {
        points.extend([
            (head, 0.75),
            (head, 1.),
            (0., 0.5),
            (head, 0.),
            (head, 0.25),
        ]);
    } else {
        points.push((0., 0.75));
        if shape == Shape::ArrowNotched {
            points.push((head / 2., 0.5));
        }
        points.push((0., 0.25));
    }
    for (along, across) in &mut points {
        if matches!(shape, Shape::ArrowLeft | Shape::ArrowUp) {
            *along = 1. - *along;
        }
        if upright {
            std::mem::swap(along, across);
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shape has an outline at any reshape point and in any box, keeps
    /// inside it (a callout points out below) and is not empty.
    #[test]
    fn every_shape_is_drawn_inside_its_box() {
        for shape in Shape::ALL {
            assert_eq!(Shape::from_code(*shape as u8), Some(*shape));
            for (w, h) in [(400., 300.), (900., 40.), (30., 700.)] {
                for adjust in [0, shape.adjust().unwrap_or(50), 100] {
                    let path = shape.path(adjust, w, h);
                    let path = path.unwrap_or_else(|| panic!("{shape:?} {w}x{h} {adjust}"));
                    let bounds = path.compute_tight_bounds().unwrap();
                    let below = match shape.group() {
                        Group::Callouts => 0.21 * h,
                        _ => 0.5,
                    };
                    let inside = bounds.left() >= -0.5
                        && bounds.top() >= -0.5
                        && bounds.right() <= w + 0.5
                        && bounds.bottom() <= h + below;
                    assert!(inside, "{shape:?} {w}x{h} {adjust}: {bounds:?}");
                }
                // At first it fills its box; of these two only a part is left.
                if matches!(shape, Shape::Chord | Shape::BlockArc) {
                    continue;
                }
                let first = shape.path(shape.adjust().unwrap_or(0), w, h).unwrap();
                let bounds = first.compute_tight_bounds().unwrap();
                assert!(
                    bounds.width() > 0.9 * w && bounds.height() > 0.9 * h,
                    "{shape:?} {w}x{h}: {bounds:?}"
                );
            }
        }
    }
}
