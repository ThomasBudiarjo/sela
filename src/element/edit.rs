//! The arithmetic of arranging elements: places, sizes, turning, reshaping and
//! order (M4-01a, EW8-OBS-116). Places are canvas pixels. No GPUI types.
use super::{CANVAS, Element, Elements, Frame, MAX_PLACE, MAX_SIDE, MIN_SIDE};

/// Pixels from the left and from the top.
pub type Place = (f32, f32);
/// A corner or the middle of a side: -1 is left or top, 1 right or bottom.
pub type Side = (i8, i8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Back,
    Backward,
    Forward,
    Front,
}

/// Where on the canvas an element is put.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

/// Clockwise, as `Element::rotate`.
fn turned((x, y): Place, degrees: f32) -> Place {
    let (sin, cos) = degrees.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

impl Frame {
    fn middle(&self) -> Place {
        (
            self.left as f32 + self.width as f32 / 2.,
            self.top as f32 + self.height as f32 / 2.,
        )
    }

    /// This large around `middle`.
    fn around(middle: Place, width: f32, height: f32) -> Self {
        let place = |at: f32| (at.round() as i32).clamp(-MAX_PLACE, MAX_PLACE);
        let side = |size: f32| (size.round() as u32).clamp(MIN_SIDE, MAX_SIDE);
        let (width, height) = (side(width), side(height));
        Self {
            left: place(middle.0 - width as f32 / 2.),
            top: place(middle.1 - height as f32 / 2.),
            width,
            height,
        }
    }

    pub fn moved(&self, (x, y): Place) -> Self {
        let place = |at: i32, by: f32| {
            at.saturating_add(by.round() as i32)
                .clamp(-MAX_PLACE, MAX_PLACE)
        };
        Self {
            left: place(self.left, x),
            top: place(self.top, y),
            ..*self
        }
    }
}

impl Element {
    fn size(&self) -> (f32, f32) {
        (self.frame.width as f32, self.frame.height as f32)
    }

    /// From its own box, the middle at the origin, to the canvas.
    fn out(&self, point: Place) -> Place {
        let (x, y) = turned(point, f32::from(self.rotate));
        let middle = self.frame.middle();
        (middle.0 + x, middle.1 + y)
    }

    fn into(&self, (x, y): Place) -> Place {
        let middle = self.frame.middle();
        turned((x - middle.0, y - middle.1), -f32::from(self.rotate))
    }

    pub fn side(&self, (x, y): Side) -> Place {
        let (width, height) = self.size();
        self.out((f32::from(x) * width / 2., f32::from(y) * height / 2.))
    }

    /// This far above the middle of its top side.
    pub fn above(&self, distance: f32) -> Place {
        self.out((0., -self.size().1 / 2. - distance))
    }

    pub fn holds(&self, point: Place) -> bool {
        let ((x, y), (width, height)) = (self.into(point), self.size());
        x.abs() <= width / 2. && y.abs() <= height / 2.
    }

    /// Where its reshape point is.
    pub fn point(&self) -> Option<Place> {
        self.point_at(self.adjust)
    }

    fn point_at(&self, adjust: u8) -> Option<Place> {
        let (width, height) = self.size();
        let (x, y) = self.shape.point(adjust, width, height)?;
        let flip = |on: bool, at: f32| if on { -at } else { at };
        Some(self.out((
            flip(self.flip.0, x - width / 2.),
            flip(self.flip.1, y - height / 2.),
        )))
    }

    /// The reshape point as near as it comes to `to`.
    pub fn reshaped(&self, to: Place) -> u8 {
        let far = |adjust: u8| {
            let point = self.point_at(adjust).unwrap_or(to);
            (point.0 - to.0).hypot(point.1 - to.1)
        };
        (0..=100)
            .min_by(|a, b| far(*a).total_cmp(&far(*b)))
            .unwrap_or(self.adjust)
    }

    /// Its frame once `side` is dragged to `to`; the opposite side stays where
    /// it is. `keep` keeps its proportions.
    pub fn resized(&self, side: Side, to: Place, keep: bool) -> Frame {
        let (x, y) = (f32::from(side.0), f32::from(side.1));
        let stays = self.side((-side.0, -side.1));
        let back = -f32::from(self.rotate);
        let reach = turned((to.0 - stays.0, to.1 - stays.1), back);
        let (width, height) = self.size();
        let new = |along: f32, reach: f32, old: f32| match along == 0. {
            true => old,
            false => (reach * along).clamp(MIN_SIDE as f32, MAX_SIDE as f32),
        };
        let mut size = (new(x, reach.0, width), new(y, reach.1, height));
        if keep {
            let (across, down) = (size.0 / width, size.1 / height);
            let share = match (side.0, side.1) {
                (0, _) => down,
                (_, 0) => across,
                _ => across.max(down),
            };
            let (short, long) = (width.min(height), width.max(height));
            let share = share.min(MAX_SIDE as f32 / long);
            let share = share.max(MIN_SIDE as f32 / short);
            size = (width * share, height * share);
        }
        let middle = turned((x * size.0 / 2., y * size.1 / 2.), -back);
        Frame::around((stays.0 + middle.0, stays.1 + middle.1), size.0, size.1)
    }

    /// Its size as typed: the corner at the left top stays, `keep` keeps the
    /// proportions.
    pub fn sized(&self, width: Option<u32>, height: Option<u32>, keep: bool) -> Frame {
        let old = self.frame;
        let side = |size: u64| size.clamp(MIN_SIDE.into(), MAX_SIDE.into()) as u32;
        let along = |new: u32, of: u32, other: u32| {
            side((u64::from(new) * u64::from(other) + u64::from(of) / 2) / u64::from(of))
        };
        let (width, height) = match (width, height) {
            (Some(width), None) if keep => (width, along(width, old.width, old.height)),
            (None, Some(height)) if keep => (along(height, old.height, old.width), height),
            _ => (width.unwrap_or(old.width), height.unwrap_or(old.height)),
        };
        Frame {
            width,
            height,
            ..old
        }
    }

    /// Turned so that its top points at `to`; `steps` stops at every 15 degrees.
    pub fn faced(&self, to: Place, steps: bool) -> u16 {
        let middle = self.frame.middle();
        let angle = (to.0 - middle.0).atan2(middle.1 - to.1).to_degrees();
        let step = if steps { 15. } else { 1. };
        ((angle / step).round() * step).rem_euclid(360.) as u16 % 360
    }

    /// Its frame at a side or in the middle of the canvas, as it is seen turned.
    pub fn aligned(&self, align: Align) -> Frame {
        let (width, height) = self.size();
        let (sin, cos) = f32::from(self.rotate).to_radians().sin_cos();
        let (sin, cos) = (sin.abs(), cos.abs());
        let half = (
            (width * cos + height * sin) / 2.,
            (width * sin + height * cos) / 2.,
        );
        let (right, bottom) = (CANVAS.0 as f32, CANVAS.1 as f32);
        let (x, y) = self.frame.middle();
        let middle = match align {
            Align::Left => (half.0, y),
            Align::Center => (right / 2., y),
            Align::Right => (right - half.0, y),
            Align::Top => (x, half.1),
            Align::Middle => (x, bottom / 2.),
            Align::Bottom => (x, bottom - half.1),
        };
        let new = Frame::around(middle, width, height);
        // What is not aligned stays to the pixel.
        match align {
            Align::Left | Align::Center | Align::Right => Frame {
                top: self.frame.top,
                ..new
            },
            _ => Frame {
                left: self.frame.left,
                ..new
            },
        }
    }
}

impl Elements {
    /// Puts it in front of all others; where it is in the list.
    pub fn add(&mut self, element: Element) -> usize {
        self.list.push(Element {
            themed: false,
            ..element
        });
        self.list.len() - 1
    }

    pub fn remove(&mut self, at: usize) -> Element {
        self.behind -= usize::from(at < self.behind);
        self.list.remove(at)
    }

    /// The foremost one at `point`.
    pub fn at(&self, point: Place) -> Option<usize> {
        self.list.iter().rposition(|element| element.holds(point))
    }

    /// The smallest one at `point`. On a master the boxes are in front of all
    /// else and mostly empty.
    pub fn smallest_at(&self, point: Place) -> Option<usize> {
        let list = self.list.iter().enumerate().rev();
        let held = list.filter(|(_, element)| element.holds(point));
        let size = |frame: &Frame| u64::from(frame.width) * u64::from(frame.height);
        let smallest = held.min_by_key(|(_, element)| size(&element.frame));
        smallest.map(|(at, _)| at)
    }

    /// Moves one between the others and the slide's own words, which count as
    /// one of them when there are any; where it is afterwards.
    pub fn reorder(&mut self, at: usize, order: Order, words: bool) -> usize {
        let front = self.list.len();
        let place = at + usize::from(at >= self.behind);
        let to = match order {
            Order::Back => 0,
            Order::Backward => place.saturating_sub(1),
            Order::Forward => (place + 1).min(front),
            Order::Front => front,
        };
        let element = self.remove(at);
        let new = match to <= self.behind {
            true => {
                self.behind += 1;
                to
            }
            false => to - 1,
        };
        self.list.insert(new, element);
        let step = matches!(order, Order::Backward | Order::Forward);
        // Only past words that are not there: on to what is seen.
        if step && !words && new == at && to != place {
            return self.reorder(at, order, true);
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::Shape;

    fn element(rotate: u16) -> Element {
        let frame = Frame {
            left: 100,
            top: 200,
            width: 400,
            height: 200,
        };
        Element {
            rotate,
            ..Element::shape(Shape::Rectangle, frame)
        }
    }

    fn near(a: Place, b: Place) {
        assert!((a.0 - b.0).hypot(a.1 - b.1) < 1.5, "{a:?} is not {b:?}");
    }

    #[test]
    fn a_turned_box_is_where_it_is_seen() {
        // On its side it is 200 wide and 400 high around the same middle.
        let upright = element(90);
        near(upright.side((-1, -1)), (400., 100.));
        near(upright.side((0, -1)), (400., 300.));
        near(upright.above(50.), (450., 300.));
        assert!(upright.holds((210., 490.)) && !upright.holds((110., 300.)));
        assert!(element(0).holds((110., 300.)) && !element(0).holds((210., 490.)));
    }

    #[test]
    fn dragging_a_side_leaves_the_opposite_one_in_place() {
        for rotate in [0, 30, 90, 200] {
            let old = element(rotate);
            for side in [(-1, -1), (1, -1), (0, 1), (-1, 0)] {
                for keep in [false, true] {
                    let mut new = old.clone();
                    let pulled = old.side((side.0 * 2, side.1 * 2));
                    new.frame = old.resized(side, pulled, keep);
                    let other = (-side.0, -side.1);
                    near(new.side(other), old.side(other));
                    // Twice as far from the middle is half as large again.
                    let grown = |on: i8, size: u32| if on == 0 { size } else { size * 3 / 2 };
                    let (width, height) = match keep {
                        true => (600, 300),
                        false => (grown(side.0, 400), grown(side.1, 200)),
                    };
                    let size = (new.frame.width, new.frame.height);
                    assert_eq!(size, (width, height), "{rotate} {side:?} {keep}");
                }
            }
        }
        // Past the other side it stays a sliver, and keeps its proportions.
        let old = element(0);
        let thin = old.resized((1, 0), (-500., 300.), false);
        assert_eq!((thin.width, thin.height), (MIN_SIDE, 200));
        let small = old.resized((1, 1), (-500., -500.), true);
        assert_eq!((small.width, small.height), (2 * MIN_SIDE, MIN_SIDE));
        let large = old.resized((1, 1), (99_999., 99_999.), true);
        assert_eq!((large.width, large.height), (MAX_SIDE, MAX_SIDE / 2));
        assert!(old.frame.moved((-1e9, 1e9)).is_valid());
    }

    #[test]
    fn typed_sizes_keep_the_corner_and_the_proportions_on_request() {
        let old = element(0);
        let wide = old.sized(Some(600), None, false);
        assert_eq!((wide.left, wide.width, wide.height), (100, 600, 200));
        let both = old.sized(None, Some(300), true);
        assert_eq!((both.top, both.width, both.height), (200, 600, 300));
    }

    #[test]
    fn it_faces_the_pointer() {
        let element = element(0);
        // Around the middle at 300, 300.
        assert_eq!(element.faced((300., 0.), false), 0);
        assert_eq!(element.faced((600., 300.), false), 90);
        assert_eq!(element.faced((0., 300.), false), 270);
        assert_eq!(element.faced((299., 0.), false), 0);
        assert_eq!(element.faced((400., 80.), false), 24);
        assert_eq!(element.faced((400., 80.), true), 30);
    }

    #[test]
    fn aligning_uses_what_is_seen_of_a_turned_box() {
        let place = |rotate, align| {
            let new = element(rotate).aligned(align);
            assert_eq!((new.width, new.height), (400, 200));
            (new.left, new.top)
        };
        assert_eq!(place(0, Align::Left), (0, 200));
        assert_eq!(place(0, Align::Center), (760, 200));
        assert_eq!(place(0, Align::Bottom), (100, 880));
        // Upright it reaches 100 less to the sides and 100 more up and down.
        assert_eq!(place(90, Align::Left), (-100, 200));
        assert_eq!(place(90, Align::Right), (1620, 200));
        assert_eq!(place(90, Align::Top), (100, 100));
        assert_eq!(place(90, Align::Middle), (100, 440));
    }

    /// The reshape point goes to where it is dragged, also mirrored and turned.
    #[test]
    fn every_reshape_point_follows_the_pointer() {
        for shape in Shape::ALL {
            let mut element = Element {
                shape: *shape,
                flip: (true, false),
                ..element(35)
            };
            if shape.adjust().is_none() {
                assert_eq!(element.point(), None);
                continue;
            }
            let [low, high] = [12, 24].map(|adjust| {
                element.adjust = adjust;
                let point = element.point().unwrap();
                let found = element.reshaped(point);
                assert!(found.abs_diff(adjust) <= 1, "{shape:?} {adjust}: {found}");
                point
            });
            let moved = (low.0 - high.0).hypot(low.1 - high.1);
            assert!(moved > 5., "{shape:?} moves by {moved}");
        }
    }

    #[test]
    fn order_counts_the_words_of_the_slide_as_one_of_them() {
        let numbered = |names: &[u8], behind| {
            let of = |n: &u8| Element {
                opacity: *n,
                ..element(0)
            };
            Elements {
                kind: Default::default(),
                list: names.iter().map(of).collect(),
                behind,
                alone: false,
            }
        };
        let seen = |elements: &Elements| -> (Vec<u8>, usize) {
            let names = elements.list.iter().map(|e| e.opacity).collect();
            (names, elements.behind)
        };
        // 1, the words, 2, 3.
        for (at, order, list, behind) in [
            (2, Order::Backward, [1, 3, 2], 1),
            (1, Order::Backward, [1, 2, 3], 2),
            (0, Order::Forward, [1, 2, 3], 0),
            (2, Order::Back, [3, 1, 2], 2),
            (0, Order::Front, [2, 3, 1], 0),
            (0, Order::Backward, [1, 2, 3], 1),
            (2, Order::Front, [1, 2, 3], 1),
        ] {
            let mut elements = numbered(&[1, 2, 3], 1);
            let name = elements.list[at].opacity;
            let new = elements.reorder(at, order, true);
            assert_eq!(seen(&elements), (list.to_vec(), behind), "{at} {order:?}");
            assert_eq!(elements.list[new].opacity, name);
        }
        // Without words there is nothing between 1 and 2.
        let mut elements = numbered(&[1, 2, 3], 1);
        assert_eq!(elements.reorder(1, Order::Backward, false), 0);
        assert_eq!(seen(&elements).0, [2, 1, 3]);
        let mut elements = numbered(&[1, 2, 3], 3);
        assert_eq!(elements.reorder(2, Order::Forward, false), 2);
        assert_eq!(seen(&elements).0, [1, 2, 3]);

        let mut elements = numbered(&[1, 2, 3], 2);
        elements.remove(0);
        assert_eq!(seen(&elements), (vec![2, 3], 1));
        elements.join(numbered(&[4, 5], 1));
        assert_eq!(seen(&elements), (vec![2, 4, 3, 5], 2));
        assert_eq!(elements.at((150., 250.)), Some(3));
    }
}
