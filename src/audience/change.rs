//! The change from one picture of the audience to the next (M0-07e): which
//! transition it takes, what is kept of the old picture meanwhile, and what
//! happens when another change comes before it is over. The new picture is
//! applied from the first frame on, so nothing waits for a transition; it
//! only decides how the output gets there.
use super::{
    FRAME_INTERVAL, Shown,
    compositor::{Canvas, Change, Compositor, Draw, Quad, ReadyComposition},
    video::Playback,
};
use sela::{
    masks::Layer,
    scene::{ContentVersion, Extent, PreparedBackground, PreparedCue},
    transition::{Kind, Transition, Transitions},
};
use std::{sync::Arc, time::Instant};

/// What makes two scenes have the same background.
#[derive(Clone)]
pub enum Backdrop {
    Color([u8; 4]),
    Image(ContentVersion, Extent),
    /// Keeps a video running as long as its picture can still be seen.
    Video(Arc<Playback>),
}

impl Backdrop {
    /// `None` for a video without its playback, which is never applied.
    pub fn of(background: &PreparedBackground, video: Option<&Arc<Playback>>) -> Option<Self> {
        match background {
            PreparedBackground::Color(color) => Some(Self::Color(*color)),
            PreparedBackground::Image {
                version, extent, ..
            } => Some(Self::Image(*version, *extent)),
            PreparedBackground::Video { .. } => video.cloned().map(Self::Video),
        }
    }
}

impl PartialEq for Backdrop {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Color(a), Self::Color(b)) => a == b,
            (Self::Image(a, x), Self::Image(b, y)) => a == b && x == y,
            (Self::Video(a), Self::Video(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// A slide or the logo as it is applied.
#[derive(Clone)]
pub struct Applied<R = ReadyComposition> {
    pub extent: Extent,
    pub ready: R,
    pub version: ContentVersion,
    pub words: Arc<str>,
    pub backdrop: Option<Backdrop>,
    /// The video among its elements, for the same reasons.
    pub film: Option<Backdrop>,
}

/// The text of a cue without its line breaks, which move with its size.
pub fn words(cue: &PreparedCue) -> Arc<str> {
    let text = cue.text().map_or("", |text| text.content());
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").into()
}

/// What the audience sees, able to be drawn again.
#[derive(Clone)]
pub struct Picture<R = ReadyComposition> {
    layer: Layer,
    shown: Shown,
    /// The slide or the logo; `None` is black.
    applied: Option<Applied<R>>,
}

impl<R: Clone + PartialEq> Picture<R> {
    /// `None` when the picture before it has to stay.
    pub fn of(
        layer: Layer,
        shown: Shown,
        scene: Option<&Applied<R>>,
        logo: Option<&Applied<R>>,
    ) -> Option<Self> {
        let applied = match shown {
            Shown::Scene | Shown::SceneBackground => Some(scene?.clone()),
            Shown::Logo => Some(logo?.clone()),
            Shown::Black => None,
            Shown::Keep => return None,
        };
        Some(Self {
            layer,
            shown,
            applied,
        })
    }

    fn nothing() -> Self {
        Self {
            layer: Layer::None,
            shown: Shown::Black,
            applied: None,
        }
    }

    fn backdrop(&self) -> Option<&Backdrop> {
        self.applied
            .as_ref()
            .filter(|_| self.shown != Shown::Logo)?
            .backdrop
            .as_ref()
    }

    /// Nothing the audience could see changes, or only what a slide sent
    /// again brings along (another size of the same text, the stage clock). Its
    /// version names neither the theme nor the arrangement.
    fn looks_like(&self, other: &Self) -> bool {
        if self.shown != other.shown {
            return false;
        }
        match (self.shown, &self.applied, &other.applied) {
            (Shown::SceneBackground, ..) => {
                self.backdrop().is_some() && self.backdrop() == other.backdrop()
            }
            (_, Some(a), Some(b)) => {
                (a.version, &a.words) == (b.version, &b.words)
                    && (&a.backdrop, &a.film) == (&b.backdrop, &b.film)
            }
            (_, None, None) => true,
            _ => false,
        }
    }

    fn transition(&self, to: &Self, rows: &Transitions) -> Transition {
        match (self.layer, to.layer) {
            (Layer::Logo, Layer::Logo) => rows.logo,
            (from, to) if from == to => rows.slide,
            (from, to) => rows.between(from, to),
        }
    }
}

impl Picture {
    fn draw(&self) -> Draw<'_> {
        match (self.shown, &self.applied) {
            (Shown::Scene, Some(scene)) => Draw::Scene(&scene.ready),
            (Shown::SceneBackground | Shown::Logo, Some(applied)) => {
                Draw::Background(&applied.ready)
            }
            _ => Draw::Black,
        }
    }

    /// The same without its text.
    fn background(&self) -> Draw<'_> {
        match self.draw() {
            Draw::Scene(ready) => Draw::Background(ready),
            other => other,
        }
    }
}

/// What has to be kept of a change that another one interrupts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keep {
    /// The texts alone; the background goes on standing still.
    Texts,
    /// Its texts over the background that stood still.
    WithBackground,
    /// It was whole.
    Whole,
}

struct Running<R> {
    /// `None` is what the canvas kept.
    from: Option<Picture<R>>,
    transition: Transition,
    lock: bool,
    since: Instant,
}

/// The change under way, if any. Without a GPU.
struct Course<R> {
    seen: Picture<R>,
    running: Option<Running<R>>,
}

impl<R: Clone + PartialEq> Course<R> {
    fn is_over(&self, now: Instant) -> bool {
        self.running.as_ref().is_some_and(|running| {
            let elapsed = now.saturating_duration_since(running.since);
            running.transition.progress(elapsed).is_none()
        })
    }

    /// Lets go of the old picture, and a video in it, once its time is over,
    /// also while the window cannot be drawn. The last frame is still owed.
    fn rest(&mut self, now: Instant) {
        if self.is_over(now)
            && let Some(running) = &mut self.running
        {
            running.from = None;
        }
    }

    fn follow(&mut self, to: Picture<R>) {
        self.running = None;
        self.seen = to;
    }

    /// `to` is what is drawn from `now` on. Names what is to be kept first of
    /// a change that was still under way, which is drawn as it was before.
    fn turn(
        &mut self,
        to: Picture<R>,
        rows: &Transitions,
        surface: Extent,
        now: Instant,
    ) -> Option<Keep> {
        if self.is_over(now) {
            self.running = None;
        }
        // A picture made for another size of the output cannot be drawn.
        let seen = self.seen.applied.as_ref();
        if seen.is_some_and(|applied| applied.extent != surface) {
            self.running = None;
            self.seen = to;
            return None;
        }
        if self.seen.looks_like(&to) {
            self.seen = to;
            return None;
        }
        let transition = self.seen.transition(&to, rows);
        let before = std::mem::replace(&mut self.seen, to);
        let interrupted = self.running.take();
        if transition.is_cut() {
            return None;
        }
        let same = before.backdrop().is_some() && before.backdrop() == self.seen.backdrop();
        // A blend over the same background is the same picture either way;
        // locked, a video goes on moving in it when it is interrupted.
        let mut lock = same && (transition.lock || transition.kind == Kind::Blend);
        let keep = interrupted.map(|running| match (running.lock, lock) {
            (true, true) => Keep::Texts,
            (true, false) => Keep::WithBackground,
            (false, _) => {
                lock = false;
                Keep::Whole
            }
        });
        self.running = Some(Running {
            from: keep.is_none().then_some(before),
            transition,
            lock,
            // The first frame already shows it move.
            since: now.checked_sub(FRAME_INTERVAL).unwrap_or(now),
        });
        keep
    }
}

/// The changes of the audience's picture and what draws them.
pub struct Changes {
    pub rows: Transitions,
    course: Course<ReadyComposition>,
    canvas: Option<Canvas>,
}

impl Changes {
    pub fn new(rows: Transitions) -> Self {
        Self {
            rows,
            course: Course {
                seen: Picture::nothing(),
                running: None,
            },
            canvas: None,
        }
    }

    /// Frames are wanted until it is over.
    pub fn running(&self) -> bool {
        self.course.running.is_some()
    }

    /// Called when nothing may be drawn for a while.
    pub fn rest(&mut self, now: Instant) {
        self.course.rest(now);
    }

    /// Nobody sees `to` (M1-03c): the next picture changes from it, and not
    /// from the last one that was drawn.
    pub fn follow(&mut self, to: Picture) {
        self.course.follow(to);
    }

    /// The output keeps a picture that cannot be drawn again (another size).
    pub fn give_up(&mut self) {
        self.course.running = None;
    }

    /// Draws `to`, or the way there. Event loop only; never blocks.
    pub fn submit(
        &mut self,
        compositor: &Compositor,
        view: &wgpu::TextureView,
        surface: Extent,
        to: Picture,
        overlay: &[Quad<'_>],
        now: Instant,
    ) {
        if self.canvas.as_ref().is_some_and(|c| c.extent != surface) {
            self.canvas = None;
            self.course.running = None;
        }
        let before = self.course.seen.clone();
        if let Some(keep) = self.course.turn(to, &self.rows, surface, now)
            && let Some(canvas) = &mut self.canvas
        {
            let background = (keep == Keep::WithBackground).then(|| before.background());
            compositor.keep(canvas, background, keep == Keep::Texts);
        }
        let running = self.course.running.as_ref().and_then(|running| {
            let elapsed = now.saturating_duration_since(running.since);
            Some((running, running.transition.progress(elapsed)?))
        });
        let change = running.map(|(running, progress)| {
            let canvas = self
                .canvas
                .get_or_insert_with(|| compositor.canvas(surface));
            let change = Change {
                from: running.from.as_ref().map(Picture::draw),
                transition: running.transition,
                progress,
                lock: running.lock,
            };
            (&*canvas, change)
        });
        compositor.submit_native(view, surface, self.course.seen.draw(), change, overlay);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const EXTENT: Extent = Extent {
        width: 16,
        height: 9,
    };
    const BLUE: [u8; 4] = [0, 0, 200, 255];
    const RED: [u8; 4] = [200, 0, 0, 255];

    /// A slide with this number, over this color.
    fn slide(number: u64, color: [u8; 4]) -> Applied<u64> {
        Applied {
            extent: EXTENT,
            ready: number,
            version: ContentVersion {
                id: 1,
                revision: number,
            },
            words: "".into(),
            backdrop: Some(Backdrop::Color(color)),
            film: None,
        }
    }

    fn picture(layer: Layer, scene: &Applied<u64>) -> Picture<u64> {
        let shown = super::super::shown(layer, Some(true), Some(true));
        Picture::of(layer, shown, Some(scene), Some(&slide(99, RED))).unwrap()
    }

    fn course(seen: Picture<u64>) -> Course<u64> {
        Course {
            seen,
            running: None,
        }
    }

    fn rows() -> Transitions {
        let of = |kind, duration| Transition {
            duration,
            ..Transition::default().with_kind(kind)
        };
        Transitions {
            slide: of(Kind::Push, 1000),
            black: of(Kind::Wipe, 1000),
            clear: of(Kind::Cover, 1000),
            logo: of(Kind::Iris, 1000),
        }
    }

    #[test]
    fn what_was_followed_unseen_is_there_at_once() {
        let (one, two) = (slide(1, BLUE), slide(2, RED));
        let now = Instant::now();
        let mut course = course(picture(Layer::None, &one));
        let black = || picture(Layer::Black, &two);
        // In the middle of a change, too.
        course.turn(picture(Layer::None, &two), &rows(), EXTENT, now);
        course.follow(black());
        assert_eq!(course.turn(black(), &rows(), EXTENT, now), None);
        assert!(course.running.is_none());
    }

    #[test]
    fn a_change_shows_the_old_picture_going_in_its_own_transition() {
        let (one, two) = (slide(1, BLUE), slide(2, RED));
        for (from, to, kind) in [
            (Layer::None, Layer::None, Kind::Push),
            (Layer::None, Layer::Black, Kind::Wipe),
            (Layer::Black, Layer::None, Kind::Wipe),
            (Layer::None, Layer::Clear, Kind::Cover),
            (Layer::Clear, Layer::None, Kind::Cover),
            (Layer::Clear, Layer::Clear, Kind::Push),
            (Layer::None, Layer::Logo, Kind::Iris),
        ] {
            let now = Instant::now();
            let mut course = course(picture(from, &one));
            assert_eq!(course.turn(picture(to, &two), &rows(), EXTENT, now), None);
            let running = course.running.as_ref().expect("on its way");
            assert_eq!(running.transition.kind, kind, "{from:?} {to:?}");
            let old = running.from.as_ref().unwrap();
            assert!(old.looks_like(&picture(from, &one)));
            assert!(course.seen.looks_like(&picture(to, &two)));
            // Drawn again until it is over, then only the new one.
            let later = now + Duration::from_millis(900);
            course.turn(picture(to, &two), &rows(), EXTENT, later);
            assert!(course.running.is_some());
            course.turn(
                picture(to, &two),
                &rows(),
                EXTENT,
                now + Duration::from_secs(1),
            );
            assert!(course.running.is_none());
        }
    }

    #[test]
    fn what_nobody_can_see_takes_no_transition() {
        let (one, two) = (slide(1, BLUE), slide(2, BLUE));
        let now = Instant::now();
        // Another slide under Black or the logo, one with the same background
        // under Clear, and the same slide sent again.
        for (layer, next) in [
            (Layer::Black, &two),
            (Layer::Logo, &two),
            (Layer::Clear, &two),
            (Layer::None, &one),
        ] {
            let mut course = course(picture(layer, &one));
            assert_eq!(
                course.turn(picture(layer, next), &rows(), EXTENT, now),
                None
            );
            assert!(course.running.is_none(), "{layer:?}");
        }
        let mut course = course(picture(Layer::None, &one));
        course.turn(picture(Layer::None, &two), &Transitions::NONE, EXTENT, now);
        assert!(course.running.is_none(), "None is a cut");
        assert_eq!(course.seen.applied.as_ref().unwrap().ready, 2);
    }

    #[test]
    fn the_same_background_stands_still_when_wanted() {
        let now = Instant::now();
        let mut locked = rows();
        locked.slide.lock = true;
        let mut blend = rows();
        blend.slide.kind = Kind::Blend;
        for (rows, color, lock) in [
            (rows(), BLUE, false),
            (locked, BLUE, true),
            (locked, RED, false),
            (blend, BLUE, true),
        ] {
            let mut course = course(picture(Layer::None, &slide(1, BLUE)));
            course.turn(picture(Layer::None, &slide(2, color)), &rows, EXTENT, now);
            assert_eq!(course.running.unwrap().lock, lock);
        }
    }

    #[test]
    fn a_change_that_is_interrupted_is_kept_as_it_was() {
        let now = Instant::now();
        let half = now + Duration::from_millis(500);
        let mut locked = rows();
        locked.slide.lock = true;
        for (rows, third, keep, lock) in [
            (rows(), BLUE, Keep::Whole, false),
            (locked, BLUE, Keep::Texts, true),
            (locked, RED, Keep::WithBackground, false),
        ] {
            let mut course = course(picture(Layer::None, &slide(1, BLUE)));
            course.turn(picture(Layer::None, &slide(2, BLUE)), &rows, EXTENT, now);
            let next = picture(Layer::None, &slide(3, third));
            assert_eq!(course.turn(next, &rows, EXTENT, half), Some(keep));
            let running = course.running.as_ref().unwrap();
            assert!(running.from.is_none(), "from what was kept");
            assert_eq!(running.lock, lock);
            assert_eq!(course.seen.applied.as_ref().unwrap().ready, 3);
        }
        // One that is over is not kept.
        let mut course = course(picture(Layer::None, &slide(1, BLUE)));
        course.turn(picture(Layer::None, &slide(2, BLUE)), &rows(), EXTENT, now);
        let next = picture(Layer::None, &slide(3, BLUE));
        let over = now + Duration::from_secs(1);
        assert_eq!(course.turn(next, &rows(), EXTENT, over), None);
        assert!(course.running.unwrap().from.is_some());
    }

    #[test]
    fn the_same_version_with_another_look_is_another_picture() {
        let now = Instant::now();
        let one = slide(1, BLUE);
        let themed = slide(1, RED);
        let arranged = Applied {
            words: "Chorus".into(),
            ..one.clone()
        };
        // Drawn again in another size of its text.
        let resized = Applied {
            ready: 7,
            ..one.clone()
        };
        // Its video was exchanged; the color stands for one.
        let replayed = Applied {
            film: Some(Backdrop::Color(RED)),
            ..one.clone()
        };
        for (next, changes) in [
            (themed, true),
            (arranged, true),
            (replayed, true),
            (resized, false),
        ] {
            let mut course = course(picture(Layer::None, &one));
            let next = picture(Layer::None, &next);
            course.turn(next.clone(), &rows(), EXTENT, now);
            assert_eq!(course.running.is_some(), changes);
            assert!(course.seen.looks_like(&next));
        }
    }

    #[test]
    fn a_picture_of_another_size_is_never_drawn_again() {
        const LARGE: Extent = Extent {
            width: 32,
            height: 18,
        };
        let now = Instant::now();
        let one = slide(1, BLUE);
        let two = Applied {
            extent: LARGE,
            ..slide(2, RED)
        };
        // The next slide, Black, and a logo that has no picture of this size.
        for (from, to) in [
            (Layer::None, picture(Layer::None, &two)),
            (Layer::None, picture(Layer::Black, &one)),
            (Layer::Logo, picture(Layer::Black, &one)),
        ] {
            let mut course = course(picture(from, &one));
            assert_eq!(course.turn(to.clone(), &rows(), LARGE, now), None);
            assert!(course.running.is_none(), "{from:?}");
            assert!(course.seen.looks_like(&to), "{from:?}");
        }
    }

    #[test]
    fn the_old_picture_is_let_go_when_its_time_is_over_even_undrawn() {
        let now = Instant::now();
        let mut course = course(picture(Layer::None, &slide(1, BLUE)));
        let next = picture(Layer::None, &slide(2, RED));
        course.turn(next.clone(), &rows(), EXTENT, now);
        course.rest(now + Duration::from_millis(900));
        assert!(course.running.as_ref().unwrap().from.is_some());
        let over = now + Duration::from_secs(1);
        course.rest(over);
        // One more frame is wanted: the new picture as a whole.
        assert!(course.running.as_ref().unwrap().from.is_none());
        assert_eq!(course.turn(next, &rows(), EXTENT, over), None);
        assert!(course.running.is_none());
    }
}
