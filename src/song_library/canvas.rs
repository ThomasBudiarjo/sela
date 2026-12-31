//! The slide of the Song Editor as a place to work: text boxes and shapes are
//! added, chosen, moved, resized, turned, reshaped and written in here (M4-01a,
//! EW8-OBS-116). Every change is one undo step of the document, a whole drag or a
//! run of arrow keys included. The slide itself is the preview the audience's
//! renderer draws; what this adds is only the marks around the elements.
use super::format_pane::{Drag, Menu};
use super::verse_pane::VerseDrag;
use super::*;
use crate::text_input::{Copy, Cut, Paste};
use crate::ui::theme::{self, ACCENT};
use sela::element::{
    CANVAS, Element, Frame, MAX_ELEMENTS, Order, Place, Role as Holds, Shape, Side,
};
use std::{cell::Cell, rc::Rc};

/// Toolbar buttons.
pub(super) const TEXT: usize = 33;
pub(super) const SHAPE: usize = 34;
pub(super) const MEDIA: usize = 35;
pub(super) const VERSES: usize = 36;
/// Between the slides and arrangement rows and the Format pane.
const TAB: isize = 990;
/// Handles, in pixels of the window.
const HANDLE: f32 = 8.;
/// How near a handle counts as on it.
const REACH: f32 = 9.;
/// The turn handle is this far above the element.
const TURN: f32 = 24.;
/// Shorter pointer moves are a click.
const STILL: f32 = 3.;
/// Arrow keys, in canvas pixels, and with Shift.
const NUDGE: f32 = 10.;
const SMALL_NUDGE: f32 = 1.;
/// A new picture or video is at most this large.
const PICTURE: (f32, f32) = (1280., 720.);
/// Between an element and a copy of it.
const APART: f32 = 40.;
const SIDES: [Side; 8] = [
    (-1, -1),
    (1, -1),
    (1, 1),
    (-1, 1),
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
];

actions!(canvas, [RemoveElement, WriteElement, LeaveElement]);

/// An arrow key.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = canvas, no_json)]
struct Nudge {
    by: (f32, f32),
}

pub(super) fn bind_keys(cx: &mut App) {
    const KEYS: Option<&str> = Some("SelaCanvas");
    cx.bind_keys([
        KeyBinding::new("delete", RemoveElement, KEYS),
        KeyBinding::new("backspace", RemoveElement, KEYS),
        KeyBinding::new("enter", WriteElement, KEYS),
        KeyBinding::new("escape", LeaveElement, KEYS),
        KeyBinding::new("escape", LeaveElement, Some("SelaElementWords")),
    ]);
    for (key, x, y) in [
        ("left", -1., 0.),
        ("right", 1., 0.),
        ("up", 0., -1.),
        ("down", 0., 1.),
    ] {
        for (prefix, step) in [("", NUDGE), ("shift-", SMALL_NUDGE)] {
            let by = (x * step, y * step);
            cx.bind_keys([KeyBinding::new(
                &format!("{prefix}{key}"),
                Nudge { by },
                KEYS,
            )]);
        }
    }
    for modifier in ["ctrl", "cmd"] {
        cx.bind_keys([
            KeyBinding::new(&format!("{modifier}-c"), Copy, KEYS),
            KeyBinding::new(&format!("{modifier}-x"), Cut, KEYS),
            KeyBinding::new(&format!("{modifier}-v"), Paste, KEYS),
        ]);
    }
}

/// The element last copied or cut, in any editor window.
struct Copied(Element);

impl Global for Copied {}

/// Keys or clicks that go on with what the one before began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Run {
    Move,
    Step(super::format_pane::Num),
}

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hold {
    Turn,
    Reshape,
    Side(Side),
    Element(usize),
}

/// A drag of the chosen element, from where and what it started with.
pub(super) struct Grip {
    /// Which element it is; the drag ends when another is chosen.
    of: Option<(SectionId, usize)>,
    hold: Hold,
    from: Point<Pixels>,
    start: Element,
}

pub(super) struct Canvas {
    pub(super) focus: FocusHandle,
    /// By the slide's ID: it is of that slide alone.
    chosen: Option<(SectionId, usize)>,
    under: Option<Hold>,
    /// Constrain Proportions, for this window.
    pub(super) keep: bool,
    /// The field for the words of the chosen element is open.
    writing: bool,
    /// Words are typed in the list of a presentation: the element of theirs is
    /// marked without its handles, which would be over other words.
    pub(super) quiet: bool,
    /// Give the slide the keys with the next frame.
    pub(super) refocus: bool,
    pub(super) words: Entity<TextInput>,
    /// Of the Shape list.
    pub(super) search: Entity<TextInput>,
    pub(super) shapes: ScrollHandle,
    /// Where the slide was painted last.
    pub(super) slide: Rc<Cell<Bounds<Pixels>>>,
    /// The last record of the history when it is of an arrow key.
    pub(super) nudged: Option<(u64, (SectionId, usize), Run)>,
    pub(super) subscriptions: Vec<Subscription>,
}

impl Canvas {
    pub(super) fn new(cx: &mut Context<Library>) -> Self {
        let owner = cx.weak_entity();
        let words = cx.new(|cx| {
            let most = sela::element::MAX_WORDS;
            let mut input =
                TextInput::new("", true, most, TAB + 1, cx).expect("empty text is valid");
            input.set_flow(false);
            input.set_placeholder(t!(Msg::ElementWordsHint));
            input.set_accessible("element-words", t!(Msg::ElementWords));
            input.use_document_history(move |text, cx| {
                let _ = owner.update(cx, |this, cx| {
                    this.change_element(cx, |element| element.words = text.into())
                });
            });
            input
        });
        let search = cx.new(|cx| {
            let mut input = TextInput::new("", false, 64, 36, cx).expect("empty text is valid");
            input.set_flow(false);
            input.set_placeholder(t!(Msg::ShapeSearch));
            input.set_accessible("shape-search", t!(Msg::ShapeSearch));
            input.use_document_history(|_, _| {});
            input
        });
        Self {
            focus: cx.focus_handle(),
            chosen: None,
            under: None,
            keep: false,
            writing: false,
            quiet: false,
            refocus: false,
            words,
            search,
            shapes: ScrollHandle::new(),
            slide: Rc::default(),
            nudged: None,
            subscriptions: Vec::new(),
        }
    }

    /// Window pixels in a canvas pixel.
    fn scale(&self) -> f32 {
        f32::from(self.slide.get().size.width) / CANVAS.0 as f32
    }

    pub(super) fn place(&self, position: Point<Pixels>) -> Place {
        let from = position - self.slide.get().origin;
        let scale = self.scale().max(f32::EPSILON);
        (f32::from(from.x) / scale, f32::from(from.y) / scale)
    }
}

/// The corners of an element, as a line around it.
fn corners(element: &Element) -> [Place; 4] {
    [SIDES[0], SIDES[1], SIDES[2], SIDES[3]].map(|side| element.side(side))
}

/// Nothing of it is seen on the slide.
fn unseen(element: &Element) -> bool {
    let filled = element.fill.as_ref().is_some_and(|fill| fill.opacity > 0);
    let drawn = filled || element.border.is_some() || !element.words.trim().is_empty();
    !drawn || element.opacity == 0
}

pub(super) fn middle(width: u32, height: u32) -> Frame {
    Frame {
        left: (CANVAS.0 as i32 - width as i32) / 2,
        top: (CANVAS.1 as i32 - height as i32) / 2,
        width,
        height,
    }
}

impl Library {
    #[cfg(test)]
    pub(super) fn canvas_focus(&self) -> &FocusHandle {
        &self.canvas.focus
    }

    pub(super) fn canvas_writes(&self) -> bool {
        self.canvas.writing
    }

    pub(super) fn elements(&self) -> Option<&Elements> {
        if self.on_masters() {
            return Some(self.draft.masters().elements(self.master));
        }
        if self.layouts {
            return None;
        }
        let section = self.draft.sections.get(self.section)?;
        Some(&section.elements)
    }

    /// Which element of the slide shown is chosen.
    pub(super) fn chosen(&self) -> Option<usize> {
        let (section, at) = self.canvas.chosen?;
        let shown = self.page_id()?;
        (!self.all && section == shown && at < self.elements()?.list.len()).then_some(at)
    }

    /// Of the slide shown, when it can have elements.
    pub(super) fn slide_key(&self) -> Option<SectionId> {
        self.elements()?;
        self.page_id()
    }

    /// The chosen element, when it is a picture or a video.
    pub(super) fn shown_media(&self) -> Option<&Element> {
        self.element().filter(|element| element.file().is_some())
    }

    pub(super) fn element(&self) -> Option<&Element> {
        self.elements()?.list.get(self.chosen()?)
    }

    /// Another choice of the operator: a number still being typed is of the old one.
    pub(super) fn choose_element(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        if at != self.chosen() {
            // Of a handle or of a slider.
            self.drag_end(cx);
            self.commit_typed(cx);
        }
        self.set_chosen(at);
    }

    pub(super) fn set_chosen(&mut self, at: Option<usize>) {
        let chosen = self.page_id().zip(at);
        if chosen != self.canvas.chosen {
            self.canvas.chosen = chosen;
            self.canvas.writing = false;
            self.pane.menu = None;
            self.pane.reload();
        }
    }

    /// The same element after an undo, which can move it in the list.
    pub(super) fn choose_again(&mut self, element: Option<Element>) {
        let list = self.elements().map(|elements| &elements.list);
        let same = element.and_then(|old| list?.iter().position(|new| *new == old));
        if same.is_some() {
            self.canvas.chosen = self.canvas.chosen.and_then(|(id, _)| Some((id, same?)));
        }
    }

    /// Changes the chosen element of `song` during a drag or a run of arrow keys.
    pub(super) fn put_element(&self, song: &mut Song, change: impl FnOnce(&mut Element)) {
        let Some(at) = self.chosen() else {
            return;
        };
        let drag = self.pane.drag.as_ref().map(|(_, before)| before);
        let before = drag.or(self.history.undo.last());
        self.edit_page(song, before.map(|before| &before.song), |elements| {
            change(elements.list.get_mut(at)?);
            Some(at)
        });
    }

    /// One change of the slide's elements as one undo step; `change` says which
    /// one is chosen afterwards. What cannot be stored is refused.
    pub(super) fn change_elements(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Elements) -> Option<usize>,
    ) -> bool {
        if self.locked() || self.elements().is_none() {
            return false;
        }
        self.drag_end(cx);
        let mut song = self.current(cx);
        let chosen = self.edit_page(&mut song, None, change);
        if let Some(why) = refused(&song, Msg::SongWouldExceed) {
            self.reject_status(why);
            cx.notify();
            return false;
        }
        self.clear_rejection();
        self.record(song);
        if self.presentation {
            // Words has the same words.
            self.load_fields(cx);
        }
        if chosen != self.chosen() {
            self.set_chosen(chosen);
        }
        cx.notify();
        true
    }

    pub(super) fn change_element(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Element),
    ) -> bool {
        let Some(at) = self.chosen() else {
            return false;
        };
        if self.refuse_locked(cx) {
            return false;
        }
        self.change_elements(cx, |elements| {
            change(&mut elements.list[at]);
            Some(at)
        })
    }

    /// A locked element is only unlocked.
    fn refuse_locked(&mut self, cx: &mut Context<Self>) -> bool {
        let locked = self.element().is_some_and(|element| element.locked);
        if locked {
            self.reject_status(t!(Msg::ElementLocked));
            cx.notify();
        }
        locked
    }

    pub(super) fn lock_element(&mut self, locked: bool, cx: &mut Context<Self>) {
        let Some(at) = self.chosen() else {
            return;
        };
        self.change_elements(cx, |elements| {
            elements.list[at].locked = locked;
            Some(at)
        });
    }

    pub(super) fn order_element(&mut self, order: Order, cx: &mut Context<Self>) {
        let Some(at) = self.chosen() else {
            return;
        };
        if self.refuse_locked(cx) {
            return;
        }
        let words = self.draft.sections.get(self.section);
        let words = !self.layouts && words.is_some_and(|section| !section.lyrics.trim().is_empty());
        self.change_elements(cx, |elements| Some(elements.reorder(at, order, words)));
    }

    /// Puts `element` on the slide in front of all others, a bit beside one that
    /// has its place, and chooses it.
    fn add_element(
        &mut self,
        element: Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let added = self.place_element(element, cx);
        if added {
            self.canvas.refocus = false;
            self.canvas.focus.focus(window, cx);
        }
        added
    }

    /// The same without a window at hand: the slide gets the keys a frame later.
    pub(super) fn place_element(&mut self, mut element: Element, cx: &mut Context<Self>) -> bool {
        self.exit_all(cx);
        self.commit_typed(cx);
        let Some(elements) = self.elements() else {
            return false;
        };
        if elements.list.len() >= MAX_ELEMENTS {
            self.reject_status(t!(Msg::ElementsFull, max = MAX_ELEMENTS));
            cx.notify();
            return false;
        }
        while elements.list.iter().any(|e| e.frame == element.frame) {
            let moved = element.frame.moved((APART, APART));
            if moved == element.frame {
                break;
            }
            element.frame = moved;
        }
        let added = self.change_elements(cx, |elements| Some(elements.add(element)));
        self.canvas.refocus |= added;
        added
    }

    /// A file from the Media button, in the middle of the slide: as large as it
    /// is, where that is not too large to handle.
    pub(super) fn add_media(
        &mut self,
        size: Extent,
        shown: impl FnOnce(Frame) -> Element,
        cx: &mut Context<Self>,
    ) {
        let (width, height) = (size.width.max(1) as f32, size.height.max(1) as f32);
        let (most_wide, most_high) = PICTURE;
        let scale = (most_wide / width).min(most_high / height).min(1.);
        let side = |side: f32| ((side * scale).round() as u32).max(sela::element::MIN_SIDE);
        self.place_element(shown(middle(side(width), side(height))), cx);
    }

    /// The Text button: an empty text box, ready to be written in.
    pub(super) fn add_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.add_element(Element::text(middle(960, 200)), window, cx) {
            self.write_element(window, cx);
        }
    }

    pub(super) fn add_shape(&mut self, shape: Shape, window: &mut Window, cx: &mut Context<Self>) {
        self.add_element(Element::shape(shape, middle(400, 400)), window, cx);
    }

    /// The chosen element, for a key that means it. While its words are written
    /// the field passes on keys it has no use for, such as Up in the first line.
    fn meant(&self) -> Option<usize> {
        self.chosen().filter(|_| !self.canvas.writing)
    }

    fn remove_element(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.meant() else {
            return;
        };
        if self.refuse_locked(cx) || self.refuse_box(cx) {
            return;
        }
        self.change_elements(cx, |elements| {
            elements.remove(at);
            None
        });
    }

    /// Opens the field for the words of the chosen element.
    fn write_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A file has no words (EW8-OBS-116: Media stands in the place of Text).
        let written = self.element().filter(|element| element.file().is_none());
        let Some(words) = written.map(|element| element.words.clone()) else {
            return;
        };
        if self.refuse_locked(cx) || self.refuse_box(cx) {
            return;
        }
        let verses = self.scripture_space().map(|(at, _)| at);
        if verses.is_some()
            && verses == self.chosen()
            && verse_pane::scripture_options(cx).is_some()
        {
            return self.open_menu(Menu::Verses, window, cx);
        }
        self.canvas.writing = true;
        self.canvas.words.update(cx, |field, cx| {
            let _ = field.set_text(&words, cx);
            field.set_cursor(usize::MAX, cx);
        });
        let field = self.canvas.words.read(cx).focus_handle(cx);
        field.focus(window, cx);
        cx.notify();
    }

    /// Escape: from the words to the element, from the element to the slide.
    fn leave_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.canvas.writing {
            true => {
                self.canvas.writing = false;
                self.canvas.focus.focus(window, cx);
            }
            false => self.choose_element(None, cx),
        }
        cx.notify();
    }

    /// An arrow key. A run of them is one undo step.
    fn nudge(&mut self, by: Place, cx: &mut Context<Self>) {
        if self.meant().is_some() {
            self.go_on(Run::Move, cx, |e| e.frame = e.frame.moved(by));
        }
    }

    /// Changes the chosen element. A run of the same is one undo step, and
    /// slides follow a master from where the run began.
    pub(super) fn go_on(
        &mut self,
        run: Run,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Element),
    ) {
        let Some(chosen) = self.canvas.chosen else {
            return;
        };
        let last = Some((self.history.records, chosen, run));
        if self.canvas.nudged == last && self.history.redo.is_empty() && !self.locked() {
            let mut song = self.current(cx);
            self.put_element(&mut song, change);
            self.draft = song;
            cx.notify();
            return;
        }
        // A step at the end of its range changes nothing and begins no run.
        let records = self.history.records;
        if self.change_element(cx, change) && self.history.records != records {
            self.canvas.nudged = Some((self.history.records, chosen, run));
        }
    }

    fn copy_element(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some(element) = self.element().filter(|_| self.meant().is_some()) else {
            return;
        };
        let element = element.clone();
        cx.set_global(Copied(element));
        if cut {
            self.remove_element(cx);
        }
    }

    fn paste_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.canvas.writing
            && let Some(Copied(element)) = cx.try_global::<Copied>()
        {
            // It is the slide's title again where that is missing. Beside another
            // title it is a text box.
            let missing = |role: &Holds| {
                self.elements().is_some_and(|slide| {
                    let takes = slide.kind.is_some_and(|kind| kind.roles().contains(role));
                    takes && slide.holding(*role).is_none()
                })
            };
            let element = Element {
                locked: false,
                role: element.role.filter(missing),
                ..element.clone()
            };
            self.add_element(element, window, cx);
        }
    }

    /// Tab goes through the elements, from the hindmost, and then on.
    fn next_element(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.elements().map_or(0, |elements| elements.list.len());
        let next = match (self.chosen(), forward) {
            (None, true) => Some(0),
            (None, false) => count.checked_sub(1),
            (Some(at), true) => Some(at + 1),
            (Some(at), false) => at.checked_sub(1),
        };
        match next.filter(|at| *at < count) {
            Some(at) => {
                self.choose_element(Some(at), cx);
                cx.notify();
            }
            None => cx.propagate(),
        }
    }

    // -----------------------------------------------------------------------
    // The pointer

    fn hold_at(&self, position: Point<Pixels>) -> Option<Hold> {
        let (at, scale) = (self.canvas.place(position), self.canvas.scale());
        let far = |to: Place| (at.0 - to.0).hypot(at.1 - to.1) * scale;
        let grips = self.element().filter(|e| !e.locked && !self.canvas.quiet);
        if let Some(element) = grips {
            if far(element.above(TURN / scale)) <= REACH {
                return Some(Hold::Turn);
            }
            // The middle of a small one is within reach of its handles.
            let (left, top) = (element.frame.left as f32, element.frame.top as f32);
            let (width, height) = (element.frame.width as f32, element.frame.height as f32);
            let middle = far((left + width / 2., top + height / 2.));
            let point = element.point().map(far);
            if point.is_some_and(|far| far <= REACH && far <= middle) {
                return Some(Hold::Reshape);
            }
            let near = SIDES.map(|side| (side, far(element.side(side))));
            let near = near.into_iter().min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((side, _)) = near.filter(|(_, far)| *far <= REACH && *far < middle) {
                return Some(Hold::Side(side));
            }
        }
        let elements = self.elements()?;
        let held = match self.on_masters() {
            true => elements.smallest_at(at),
            false => elements.at(at),
        };
        held.map(Hold::Element)
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        let Some(hold) = self.hold_at(event.position) else {
            // The words of the slide are under the pointer, or nothing is.
            let on_slide = self.canvas.slide.get().contains(&event.position);
            if self.elements().is_some() {
                // The slide takes the keys: an element can be pasted here.
                self.exit_all(cx);
                self.choose_element(None, cx);
                cx.notify();
            } else {
                window.prevent_default();
            }
            if event.click_count == 2 && on_slide && !self.layouts {
                window.prevent_default();
                self.exit_all(cx);
                self.slides = false;
                self.focus_cell(self.section, LYRICS, usize::MAX, window, cx);
            }
            return;
        };
        if let Hold::Element(at) = hold {
            self.exit_all(cx);
            self.choose_element(Some(at), cx);
            if event.click_count == 2 {
                window.prevent_default();
                return self.write_element(window, cx);
            }
        }
        self.canvas.writing = false;
        cx.notify();
        if let Some(start) = self.element().filter(|element| !element.locked) {
            let grip = Grip {
                of: self.canvas.chosen,
                hold,
                from: event.position,
                start: start.clone(),
            };
            self.drag_begin(Drag::Element(Box::new(grip)), cx);
        }
    }

    pub(super) fn holds(&self, grip: &Grip) -> bool {
        grip.of == self.canvas.chosen
    }

    /// The chosen element as `grip` has it with the pointer at `position`.
    pub(super) fn dragged(
        &self,
        grip: &Grip,
        position: Point<Pixels>,
        shift: bool,
    ) -> Option<Element> {
        let mut new = grip.start.clone();
        let (from, to) = (self.canvas.place(grip.from), self.canvas.place(position));
        let mut by = (to.0 - from.0, to.1 - from.1);
        let still = by.0.hypot(by.1) * self.canvas.scale() < STILL;
        if still && self.element() == Some(&grip.start) {
            return None;
        }
        match grip.hold {
            Hold::Element(_) => {
                if shift {
                    // Straight along the way it goes most.
                    match by.0.abs() > by.1.abs() {
                        true => by.1 = 0.,
                        false => by.0 = 0.,
                    }
                }
                new.frame = new.frame.moved(by);
            }
            Hold::Side(side) => {
                let held = new.side(side);
                let to = (held.0 + by.0, held.1 + by.1);
                new.frame = new.resized(side, to, shift || self.canvas.keep);
            }
            Hold::Turn => new.rotate = new.faced(to, shift),
            Hold::Reshape => new.adjust = new.reshaped(to),
        }
        Some(new)
    }

    fn cursor(&self) -> CursorStyle {
        let hold = match &self.pane.drag {
            Some((Drag::Element(grip), _)) => Some(grip.hold),
            _ => self.canvas.under,
        };
        let dragging = matches!(self.pane.drag, Some((Drag::Element(_), _)));
        match hold {
            None => CursorStyle::Arrow,
            Some(Hold::Element(at)) => {
                let list = self.elements().map(|elements| &elements.list);
                match list.and_then(|list| list.get(at)) {
                    Some(element) if element.locked => CursorStyle::Arrow,
                    _ if dragging => CursorStyle::ClosedHand,
                    _ => CursorStyle::OpenHand,
                }
            }
            Some(Hold::Turn) if dragging => CursorStyle::ClosedHand,
            Some(Hold::Turn) => CursorStyle::OpenHand,
            Some(Hold::Reshape) => CursorStyle::PointingHand,
            Some(Hold::Side((x, y))) => {
                let rotate = self.element().map_or(0., |e| f32::from(e.rotate));
                let angle = f32::from(y).atan2(f32::from(x)).to_degrees() + rotate;
                match (angle / 45.).round().rem_euclid(4.) as u8 {
                    0 => CursorStyle::ResizeLeftRight,
                    1 => CursorStyle::ResizeUpLeftDownRight,
                    2 => CursorStyle::ResizeUpDown,
                    _ => CursorStyle::ResizeUpRightDownLeft,
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // What is seen

    /// Follows the focus out of the fields and the draft into them.
    pub(super) fn sync_canvas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas.subscriptions.is_empty() {
            let words = self.canvas.words.read(cx).focus_handle(cx);
            let field = words.clone();
            let left = cx.on_focus_out(&words, window, move |s, _, w, cx| {
                // Another window in front does not end the writing.
                s.canvas.writing &= field.is_focused(w);
                cx.notify();
            });
            self.canvas.subscriptions.push(left);
            let search = self.canvas.search.read(cx).focus_handle(cx);
            let verses = self.lookup.field.read(cx).focus_handle(cx);
            for handle in [search, verses, self.pane.menu_focus.clone()] {
                let left = cx.on_focus_out(&handle, window, |s, _, w, cx| {
                    let search = s.canvas.search.read(cx).focus_handle(cx);
                    let verses = s.lookup.field.read(cx).focus_handle(cx);
                    let open = s.pane.menu.as_ref().map(|open| open.menu);
                    let own = [&search, &verses, &s.pane.menu_focus];
                    let gone = !own.into_iter().any(|own| own.is_focused(w));
                    let list = matches!(open, Some(Menu::Shapes | Menu::Insert | Menu::Verses));
                    if list && gone {
                        s.pane.menu = None;
                        cx.notify();
                    }
                });
                self.canvas.subscriptions.push(left);
            }
        }
        // Who went on typing keeps the field.
        let typing = |window: &Window| {
            let contexts = window.context_stack();
            contexts.iter().any(|c| c.contains("SelaTextInput"))
        };
        // The field of a list that closed is none to type in.
        let closed = self.lookup.field.read(cx).focus_handle(cx);
        if std::mem::take(&mut self.canvas.refocus)
            && (closed.is_focused(window) || !typing(window))
        {
            self.canvas.focus.focus(window, cx);
        }
        let locked = self.locked();
        let words = self.element().map(|element| element.words.clone());
        self.canvas.writing &= words.is_some();
        let field = self.canvas.words.clone();
        // It closes without a key of its own after an undo, or on another element.
        if !self.canvas.writing && field.read(cx).focus_handle(cx).is_focused(window) {
            self.canvas.focus.focus(window, cx);
        }
        field.update(cx, |field, cx| {
            field.set_read_only(locked);
            // After an undo, or when the words were refused.
            if let Some(words) = words.filter(|words| words != field.text()) {
                let caret = field.selection().end;
                let _ = field.set_text(&words, cx);
                field.set_cursor(caret, cx);
            }
        });
    }

    /// The place around the slide: it takes the pointer and the keys.
    pub(super) fn stage(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let some = self.elements().is_some_and(|elements| !elements.is_empty());
        let focus = self.canvas.focus.clone();
        div()
            .id("slide-canvas")
            .debug_selector(|| "slide-canvas".into())
            .role(Role::Group)
            .aria_label(t!(Msg::ElementCanvas))
            .accessibility_id("slide-canvas")
            .key_context("SelaCanvas")
            .track_focus(&focus.tab_stop(some).tab_index(TAB))
            .relative()
            .overflow_hidden()
            .cursor(self.cursor())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                let under = match e.pressed_button {
                    None => s.hold_at(e.position),
                    Some(_) => return,
                };
                if under != s.canvas.under {
                    s.canvas.under = under;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|s, over: &bool, _, cx| {
                if !over && s.canvas.under.take().is_some() {
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|s, _: &VerseDrag, window, cx| {
                let at = s.canvas.place(window.mouse_position());
                s.put_verses(Some(at), cx);
            }))
            .on_action(cx.listener(|s, _: &RemoveElement, _, cx| s.remove_element(cx)))
            .on_action(cx.listener(|s, _: &WriteElement, w, cx| s.write_element(w, cx)))
            .on_action(cx.listener(|s, _: &LeaveElement, w, cx| s.leave_element(w, cx)))
            .on_action(cx.listener(|s, nudge: &Nudge, _, cx| s.nudge(nudge.by, cx)))
            .on_action(cx.listener(|s, _: &Copy, _, cx| s.copy_element(false, cx)))
            .on_action(cx.listener(|s, _: &Cut, _, cx| s.copy_element(true, cx)))
            .on_action(cx.listener(|s, _: &Paste, w, cx| s.paste_element(w, cx)))
            .on_action(cx.listener(|s, _: &FocusNext, _, cx| s.next_element(true, cx)))
            .on_action(cx.listener(|s, _: &FocusPrevious, _, cx| s.next_element(false, cx)))
    }

    /// Finds out where the slide is.
    pub(super) fn slide_place(&self) -> impl IntoElement {
        let slide = self.canvas.slide.clone();
        canvas(move |bounds, _, _| slide.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0()
            .size_full()
    }

    /// The marks: a line around the chosen element with its handles, around the
    /// one under the pointer, and around what would not be seen otherwise.
    pub(super) fn outlines(&self) -> impl IntoElement {
        let list = self.elements().map_or(&[][..], |elements| &elements.list);
        let chosen = self.element().cloned();
        let under = match self.canvas.under {
            Some(Hold::Element(at)) if Some(at) != self.chosen() => list.get(at),
            _ => None,
        };
        let under = under.map(corners);
        let unseen: Vec<_> = list.iter().filter(|e| unseen(e)).map(corners).collect();
        let slide = self.canvas.slide.clone();
        let quiet = self.canvas.quiet;
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let slide = slide.get();
                let scale = f32::from(slide.size.width) / CANVAS.0 as f32;
                let at = |(x, y): Place| slide.origin + point(px(x * scale), px(y * scale));
                let mut marks = Marks { window };
                for corners in unseen {
                    marks.line(&corners.map(at), Some(4.), rgba(theme::MARK_UNSEEN));
                }
                if let Some(corners) = under {
                    marks.line(&corners.map(at), None, rgb(ACCENT));
                }
                let Some(element) = chosen else {
                    return;
                };
                let around = corners(&element).map(at);
                if element.locked {
                    return marks.line(&around, Some(6.), rgb(ACCENT));
                }
                if quiet {
                    return marks.line(&around, None, rgb(ACCENT));
                }
                let turn = at(element.above(TURN / scale));
                marks.line(&[at(element.side((0, -1))), turn], None, rgb(ACCENT));
                marks.line(&around, None, rgb(ACCENT));
                let angle = f32::from(element.rotate);
                for side in SIDES {
                    marks.handle(at(element.side(side)), angle, rgb(theme::ON_FILL));
                }
                if let Some(point) = element.point() {
                    marks.handle(at(point), angle, rgb(theme::MARK_RESHAPE));
                }
                marks.turn(turn);
            },
        )
        .absolute()
        .inset_0()
        .size_full()
    }

    /// The field for the words of the chosen element, below it or, where that is
    /// off the slide, above it: the slide shows them as they are typed.
    pub(super) fn words_field(&self, slide_width: f32) -> Option<impl IntoElement + use<>> {
        const HEIGHT: f32 = 96.;
        /// Of one line, with the distance to the element.
        const LINE: f32 = 38.;
        let element = self.element().filter(|_| self.canvas.writing)?;
        let scale = slide_width / CANVAS.0 as f32;
        let slide_height = CANVAS.1 as f32 * scale;
        let corners = corners(element).map(|(x, y)| (x * scale, y * scale));
        let left = corners.iter().fold(f32::MAX, |a, c| a.min(c.0));
        let right = corners.iter().fold(f32::MIN, |a, c| a.max(c.0));
        let top = corners.iter().fold(f32::MAX, |a, c| a.min(c.1));
        let bottom = corners.iter().fold(f32::MIN, |a, c| a.max(c.1));
        let width = (right - left).clamp(220_f32.min(slide_width), slide_width);
        let left = ((left + right - width) / 2.).clamp(0., slide_width - width);
        let below = bottom + LINE <= slide_height;
        Some(
            div()
                .id("element-words")
                .debug_selector(|| "element-words".into())
                .key_context("SelaElementWords")
                .occlude()
                .absolute()
                .left(px(left))
                .map(|d| match below || top < TURN + LINE {
                    true => d.top(px((bottom + 8.).clamp(0., (slide_height - 30.).max(0.)))),
                    false => d.bottom(px(slide_height - top + TURN + 12.)),
                })
                .w(px(width))
                .max_h(px(HEIGHT))
                .overflow_y_scroll()
                .px_2()
                .py_1()
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(rgb(ACCENT))
                .bg(rgb(theme::FIELD))
                .shadow_md()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(self.canvas.words.clone()),
        )
    }

    /// The toolbar's Media button with the files of the profile.
    pub(super) fn media_button(&self, enabled: bool, cx: &mut Context<Self>) -> Div {
        let open = self.pane.menu.as_ref().map(|open| open.menu) == Some(Menu::Insert);
        let button = self.control(MEDIA, t!(Msg::EditorMedia), enabled, false, cx);
        div()
            .relative()
            .flex_shrink_0()
            .child(button)
            .when(open, |d| {
                let list = self.media_popover(Menu::Insert, cx);
                d.child(self.popover(list, cx))
            })
    }

    /// The toolbar's Shape button with its list.
    pub(super) fn shape_button(&self, enabled: bool, cx: &mut Context<Self>) -> Div {
        let open = self.pane.menu.as_ref().map(|open| open.menu) == Some(Menu::Shapes);
        let button = self.control(SHAPE, t!(Msg::EditorShape), enabled, false, cx);
        div()
            .relative()
            .flex_shrink_0()
            .child(button)
            .when(open, |d| {
                let list = self.shape_popover(cx);
                d.child(self.popover(list, cx))
            })
    }
}

/// Draws the marks. Each has a light rim, so it is seen on any slide.
struct Marks<'a> {
    window: &'a mut Window,
}

impl Marks<'_> {
    fn draw(&mut self, path: PathBuilder, color: Rgba) {
        if let Ok(path) = path.build() {
            self.window.paint_path(path, color);
        }
    }

    /// Two points are joined, more are a line around.
    fn line(&mut self, points: &[Point<Pixels>], dashes: Option<f32>, color: Rgba) {
        for (width, color) in [(3., rgba(theme::MARK_RIM)), (1.5, color)] {
            let mut path = PathBuilder::stroke(px(width));
            if let Some(dash) = dashes {
                path = path.dash_array(&[px(dash)]);
            }
            path.add_polygon(points, points.len() > 2);
            self.draw(path, color);
        }
    }

    fn handle(&mut self, middle: Point<Pixels>, angle: f32, color: Rgba) {
        for (size, color) in [(HANDLE + 2., rgb(ACCENT)), (HANDLE, color)] {
            let half = px(size / 2.);
            let mut path = PathBuilder::fill();
            path.add_polygon(
                &[
                    point(-half, -half),
                    point(half, -half),
                    point(half, half),
                    point(-half, half),
                ],
                true,
            );
            path.rotate(angle);
            path.translate(middle);
            self.draw(path, color);
        }
    }

    /// A round arrow on a disc.
    fn turn(&mut self, middle: Point<Pixels>) {
        let disc = |radius: f32| {
            let radii = point(px(radius), px(radius));
            let (left, right) = (point(px(-radius), px(0.)), point(px(radius), px(0.)));
            let mut path = PathBuilder::fill();
            path.move_to(middle + left);
            path.arc_to(radii, px(0.), false, true, middle + right);
            path.arc_to(radii, px(0.), false, true, middle + left);
            path.close();
            path
        };
        self.draw(disc(9.), rgb(ACCENT));
        self.draw(disc(8.), rgb(theme::ON_FILL));
        let at = |x: f32, y: f32| middle + point(px(x), px(y));
        let mut arc = PathBuilder::stroke(px(1.5));
        arc.move_to(at(2.8, -2.8));
        arc.arc_to(point(px(4.), px(4.)), px(0.), true, false, at(4., 0.5));
        self.draw(arc, rgb(ACCENT));
        let mut tip = PathBuilder::fill();
        tip.add_polygon(&[at(0.6, -3.6), at(5., -5.4), at(4.6, -0.8)], true);
        self.draw(tip, rgb(ACCENT));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::format_pane::{MediaKind, Tab};
    use super::super::tests::{action, caret, fixture, focused, wait};
    use super::*;
    use core::prelude::v1::test;
    use sela::storage::Repository;

    type Fixture = (
        tempfile::TempDir,
        PathBuf,
        VisualTestContext,
        Entity<Library>,
    );

    fn editor(cx: &mut TestAppContext) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        cx.simulate_resize(size(px(1180.), px(740.)));
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.simulate_input("Amazing grace");
        cx.run_until_parked();
        (dir, path, cx, view)
    }

    pub(crate) fn place_of(
        cx: &VisualTestContext,
        view: &Entity<Library>,
        place: Place,
    ) -> Point<Pixels> {
        view.read_with(cx, |v, _| {
            let scale = v.canvas.scale();
            assert!(scale > 0.1, "the slide was not painted");
            v.canvas.slide.get().origin + point(px(place.0 * scale), px(place.1 * scale))
        })
    }

    pub(crate) fn press(
        cx: &mut VisualTestContext,
        view: &Entity<Library>,
        from: Place,
        to: Place,
        shift: bool,
    ) {
        let (from, to) = (place_of(cx, view, from), place_of(cx, view, to));
        let modifiers = Modifiers {
            shift,
            ..Modifiers::default()
        };
        cx.simulate_mouse_down(from, MouseButton::Left, modifiers);
        cx.simulate_mouse_move(to, MouseButton::Left, modifiers);
        cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
        cx.run_until_parked();
    }

    pub(crate) fn double_click(cx: &mut VisualTestContext, view: &Entity<Library>, place: Place) {
        let position = place_of(cx, view, place);
        for click_count in [1, 2] {
            cx.simulate_event(MouseDownEvent {
                position,
                click_count,
                button: MouseButton::Left,
                ..Default::default()
            });
            cx.simulate_event(MouseUpEvent {
                position,
                click_count,
                button: MouseButton::Left,
                ..Default::default()
            });
        }
        cx.run_until_parked();
    }

    fn elements(cx: &VisualTestContext, view: &Entity<Library>) -> Elements {
        view.read_with(cx, |v, _| v.draft.sections[v.section].elements.clone())
    }

    fn chosen(cx: &VisualTestContext, view: &Entity<Library>) -> Option<Element> {
        view.read_with(cx, |v, _| v.element().cloned())
    }

    fn place(element: &Element) -> [i32; 4] {
        let frame = element.frame;
        let (width, height) = (frame.width as i32, frame.height as i32);
        [frame.left, frame.top, width, height]
    }

    /// The pointer works in window pixels, more than one of the canvas each.
    fn near(element: &Element, wanted: [i32; 4]) {
        let is = place(element);
        let near = is.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 3);
        assert!(near, "{is:?} is not {wanted:?}");
    }

    fn undone(cx: &mut VisualTestContext, view: &Entity<Library>) -> Elements {
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        elements(cx, view)
    }

    #[gpui::test]
    fn a_shape_from_the_list_is_moved_resized_turned_and_stored(cx: &mut TestAppContext) {
        let (_dir, path, mut cx, view) = editor(cx);
        action(&mut cx, &view, SHAPE);
        cx.run_until_parked();
        cx.simulate_input("5-point");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let star = chosen(&cx, &view).unwrap();
        assert_eq!(
            (star.shape, place(&star)),
            (Shape::Star5, [760, 340, 400, 400])
        );

        // A press that does not move is no change.
        let steps = view.read_with(&cx, |v, _| v.history.undo.len());
        press(&mut cx, &view, (960., 540.), (960., 540.), false);
        assert_eq!(view.read_with(&cx, |v, _| v.history.undo.len()), steps);

        press(&mut cx, &view, (960., 540.), (500., 400.), false);
        let moved = chosen(&cx, &view).unwrap();
        near(&moved, [300, 200, 400, 400]);
        // With Shift straight, here to the right.
        press(&mut cx, &view, (500., 400.), (800., 460.), true);
        near(&chosen(&cx, &view).unwrap(), [600, 200, 400, 400]);
        assert_eq!(undone(&mut cx, &view).list, std::slice::from_ref(&moved));

        // By the corner at the right bottom, and with Shift in proportion.
        press(&mut cx, &view, (700., 600.), (900., 700.), false);
        near(&chosen(&cx, &view).unwrap(), [300, 200, 600, 500]);
        undone(&mut cx, &view);
        press(&mut cx, &view, (700., 600.), (900., 700.), true);
        near(&chosen(&cx, &view).unwrap(), [300, 200, 600, 600]);
        assert_eq!(undone(&mut cx, &view).list, std::slice::from_ref(&moved));

        // By the round handle above it to the right: a quarter turn.
        let above = view.read_with(&cx, |v, _| moved.above(TURN / v.canvas.scale()));
        press(&mut cx, &view, above, (900., 400.), false);
        let turned = chosen(&cx, &view).unwrap();
        assert_eq!((turned.rotate, place(&turned)), (90, place(&moved)));
        // The yellow point makes it a plumper star.
        let inner = turned.point().unwrap();
        press(&mut cx, &view, inner, (1200., 0.), false);
        let plump = chosen(&cx, &view).unwrap();
        assert!(plump.adjust > turned.adjust + 20, "{}", plump.adjust);
        assert_eq!(undone(&mut cx, &view).list, std::slice::from_ref(&turned));

        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Star", cx)).unwrap();
        });
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(stored.sections[0].elements.list, [turned]);
        assert_eq!(stored.sections[0].lyrics, "Amazing grace");
    }

    #[gpui::test]
    fn words_are_written_into_an_element_and_not_into_the_song(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        action(&mut cx, &view, TEXT);
        cx.run_until_parked();
        cx.simulate_input("Selamat datang");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("semua");
        cx.run_until_parked();
        let text = chosen(&cx, &view).unwrap();
        assert_eq!(
            (text.words.as_str(), text.fill.as_ref()),
            ("Selamat datang\nsemua", None)
        );
        view.read_with(&cx, |v, cx| {
            assert_eq!(v.current(cx).sections[0].lyrics, "Amazing grace");
            assert_eq!(
                v.audience_pages(cx)[0].elements.list,
                std::slice::from_ref(&text)
            );
        });
        assert_eq!(undone(&mut cx, &view).list[0].words, "Selamat datang\nsemu");
        // More lines than an element holds: refused, and the field shows so.
        let lines = "\n".repeat(sela::element::MAX_LINES);
        cx.simulate_input(&lines);
        cx.run_until_parked();
        view.read_with(&cx, |v, cx| {
            let words = &v.element().unwrap().words;
            assert_eq!(words.split('\n').count(), sela::element::MAX_LINES);
            assert_eq!(v.canvas.words.read(cx).text(), words);
            assert_eq!(v.status, t!(Msg::ElementRefused));
        });

        // Escape goes to the box and then to the slide; the words of the song
        // are written in their list, as before.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!view.read_with(&cx, |v, _| v.canvas.writing) && chosen(&cx, &view).is_some());
        cx.simulate_keystrokes("escape");
        assert_eq!(chosen(&cx, &view), None);
        double_click(&mut cx, &view, (200., 200.));
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        double_click(&mut cx, &view, (960., 540.));
        assert!(view.read_with(&cx, |v, _| v.canvas.writing));
        // The caret in the song's words lets go of the element.
        caret(&mut cx, &view, 0, LYRICS, 0);
        assert_eq!(chosen(&cx, &view), None);
    }

    #[gpui::test]
    fn a_locked_element_stays_as_it_is_until_it_is_unlocked(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        cx.update(|w, cx| view.update(cx, |v, cx| v.add_shape(Shape::Heart, w, cx)));
        cx.update(|_, cx| view.update(cx, |v, cx| v.lock_element(true, cx)));
        cx.run_until_parked();
        let locked = elements(&cx, &view);
        press(&mut cx, &view, (960., 540.), (500., 400.), false);
        press(&mut cx, &view, (1160., 740.), (1400., 900.), false);
        assert_eq!(chosen(&cx, &view), None, "the corner is not on it");
        press(&mut cx, &view, (960., 540.), (960., 540.), false);
        for keys in ["delete", "left", "ctrl-x", "enter"] {
            cx.simulate_keystrokes(keys);
        }
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.order_element(Order::Back, cx);
                v.apply_format(cx, |f| f.bold = Some(true));
                assert_eq!(v.status, t!(Msg::ElementLocked));
            })
        });
        assert_eq!(elements(&cx, &view), locked);
        cx.update(|_, cx| view.update(cx, |v, cx| v.lock_element(false, cx)));
        cx.simulate_keystrokes("delete");
        assert!(elements(&cx, &view).is_empty());
    }

    #[gpui::test]
    fn keys_choose_move_copy_and_remove_elements(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        for shape in [Shape::Sun, Shape::Moon] {
            cx.update(|w, cx| view.update(cx, |v, cx| v.add_shape(shape, w, cx)));
        }
        cx.run_until_parked();
        // The second is a bit beside the first.
        let both = elements(&cx, &view);
        assert_eq!(place(&both.list[1]), [800, 380, 400, 400]);

        // A run of arrow keys is one step back.
        cx.simulate_keystrokes("right right shift-up");
        assert_eq!(place(&chosen(&cx, &view).unwrap()), [820, 379, 400, 400]);
        assert_eq!(undone(&mut cx, &view), both);
        // After it another run is another step.
        cx.simulate_keystrokes("left");
        assert_eq!(undone(&mut cx, &view), both);

        cx.simulate_keystrokes("shift-tab");
        assert_eq!(chosen(&cx, &view).unwrap().shape, Shape::Sun);
        cx.simulate_keystrokes("ctrl-x ctrl-v ctrl-v");
        cx.run_until_parked();
        let shapes: Vec<_> = elements(&cx, &view).list.iter().map(|e| e.shape).collect();
        assert_eq!(shapes, [Shape::Moon, Shape::Sun, Shape::Sun]);
        cx.simulate_keystrokes("tab");
        let focus = view.read_with(&cx, |v, _| v.canvas.focus.clone());
        assert!(
            !cx.update(|w, _| focus.is_focused(w)),
            "on to the next control"
        );
    }

    #[gpui::test]
    fn an_element_goes_behind_the_words_and_stays_chosen_when_undone(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        for shape in [Shape::Sun, Shape::Moon] {
            cx.update(|w, cx| view.update(cx, |v, cx| v.add_shape(shape, w, cx)));
        }
        let order = |cx: &mut VisualTestContext, order| {
            cx.update(|_, cx| view.update(cx, |v, cx| v.order_element(order, cx)));
            cx.run_until_parked();
            let elements = elements(cx, &view);
            let shapes: Vec<_> = elements.list.iter().map(|e| e.shape).collect();
            let chosen = view.read_with(cx, |v, _| v.element().unwrap().shape);
            assert_eq!(chosen, Shape::Moon);
            (shapes, elements.behind)
        };
        let (sun, moon) = (Shape::Sun, Shape::Moon);
        assert_eq!(order(&mut cx, Order::Backward), (vec![moon, sun], 0));
        assert_eq!(order(&mut cx, Order::Backward), (vec![moon, sun], 1));
        assert_eq!(order(&mut cx, Order::Front), (vec![sun, moon], 0));
        let back = undone(&mut cx, &view);
        assert_eq!((back.list[0].shape, back.behind), (moon, 1));
        assert_eq!(chosen(&cx, &view).unwrap().shape, moon);
    }

    fn add(cx: &mut VisualTestContext, view: &Entity<Library>, shapes: &[Shape]) {
        cx.update(|w, _| w.activate_window());
        for shape in shapes {
            cx.update(|w, cx| view.update(cx, |v, cx| v.add_shape(*shape, w, cx)));
        }
        cx.run_until_parked();
    }

    fn keys(cx: &mut VisualTestContext, keys: &str) {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn keys_without_use_in_the_words_leave_the_element_alone(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[]);
        action(&mut cx, &view, TEXT);
        cx.run_until_parked();
        cx.simulate_input("Selamat");
        cx.run_until_parked();
        let before = elements(&cx, &view);
        keys(&mut cx, "home backspace up down down end delete right");
        assert_eq!(elements(&cx, &view), before);
        keys(&mut cx, "a");
        assert_eq!(chosen(&cx, &view).unwrap().words, "Selamata");
    }

    #[gpui::test]
    fn the_slide_has_the_keys_after_the_words_close_by_themselves(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun]);
        action(&mut cx, &view, TEXT);
        cx.run_until_parked();
        assert_eq!(undone(&mut cx, &view).list.len(), 1);
        keys(&mut cx, "ctrl-shift-z");
        assert_eq!(elements(&cx, &view).list.len(), 2);
        // From the words back to the element before.
        double_click(&mut cx, &view, (960., 540.));
        assert!(view.read_with(&cx, |v, _| v.canvas.writing));
        keys(&mut cx, "shift-tab right");
        let sun = chosen(&cx, &view).unwrap();
        assert_eq!((sun.shape, sun.frame.left), (Shape::Sun, 770));
    }

    #[gpui::test]
    fn an_element_is_pasted_on_a_slide_that_has_none(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun]);
        cx.update(|_, cx| view.update(cx, |v, cx| v.lock_element(true, cx)));
        keys(&mut cx, "ctrl-c");
        action(&mut cx, &view, 7);
        cx.run_until_parked();
        press(&mut cx, &view, (300., 300.), (300., 300.), false);
        keys(&mut cx, "ctrl-v");
        assert_eq!(view.read_with(&cx, |v, _| v.section), 1);
        let copy = chosen(&cx, &view).unwrap();
        assert_eq!((copy.shape, copy.locked), (Shape::Sun, false));
        // Also one that a theme put on its slide: the copy is the slide's own.
        view.update(&mut cx, |v, _| {
            v.draft.sections[1].elements.list[0].themed = true
        });
        keys(&mut cx, "ctrl-c ctrl-v");
        let themed = elements(&cx, &view).list.into_iter().map(|e| e.themed);
        assert_eq!(themed.collect::<Vec<_>>(), [true, false]);
    }

    #[gpui::test]
    fn a_typed_number_is_of_the_element_it_was_typed_for(cx: &mut TestAppContext) {
        use super::super::format_pane::{Num, Tab};
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Rectangle, Shape::Rectangle]);
        // The other element, an empty place, a new element, the words of the song.
        for (n, typed) in [333, 444, 555, 666].into_iter().enumerate() {
            cx.update(|_, cx| {
                view.update(cx, |v, cx| {
                    v.format = true;
                    v.pane.element_tab = Tab::Arrange;
                    v.choose_element(Some(1), cx);
                    cx.notify();
                })
            });
            cx.run_until_parked();
            let field = view.read_with(&cx, |v, _| v.pane.nums[Num::Width as usize].clone());
            cx.update(|w, cx| field.read(cx).focus_handle(cx).focus(w, cx));
            cx.update(|_, cx| field.update(cx, |f, cx| f.select_all(cx)));
            cx.simulate_input(&typed.to_string());
            cx.run_until_parked();
            match n {
                0 => press(&mut cx, &view, (766., 610.), (766., 610.), false),
                1 => press(&mut cx, &view, (100., 100.), (100., 100.), false),
                2 => action(&mut cx, &view, TEXT),
                _ => caret(&mut cx, &view, 0, LYRICS, 0),
            }
            let widths = elements(&cx, &view).list.into_iter().map(|e| e.frame.width);
            assert_eq!(widths.take(2).collect::<Vec<_>>(), [400, typed], "{n}");
        }
    }

    #[gpui::test]
    fn a_drag_ends_when_another_element_is_chosen(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun, Shape::Moon]);
        let [from, half, to] =
            [(1100., 700.), (1150., 700.), (1300., 800.)].map(|place| place_of(&cx, &view, place));
        let none = Modifiers::default();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.simulate_mouse_move(half, MouseButton::Left, none);
        keys(&mut cx, "shift-tab");
        cx.simulate_mouse_move(to, MouseButton::Left, none);
        cx.simulate_mouse_up(to, MouseButton::Left, none);
        cx.run_until_parked();
        let list = elements(&cx, &view).list;
        assert_eq!((list[0].shape, list[1].shape), (Shape::Sun, Shape::Moon));
        near(&list[0], [760, 340, 400, 400]);
        near(&list[1], [850, 380, 400, 400]);
    }

    #[gpui::test]
    fn a_slider_stays_with_the_element_it_was_pressed_for(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun, Shape::Moon]);
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.format = true;
                cx.notify();
            })
        });
        cx.run_until_parked();
        press(&mut cx, &view, (1100., 700.), (1100., 700.), false);
        let track = cx.debug_bounds("format-slider-Opacity").unwrap();
        let end = point(track.left() + px(20.), track.center().y);
        let none = Modifiers::default();
        cx.simulate_mouse_down(track.center(), MouseButton::Left, none);
        keys(&mut cx, "shift-tab");
        assert_eq!(chosen(&cx, &view).unwrap().shape, Shape::Sun);
        cx.simulate_mouse_move(end, MouseButton::Left, none);
        cx.simulate_mouse_up(end, MouseButton::Left, none);
        cx.run_until_parked();
        let list = elements(&cx, &view).list;
        let opacity: Vec<_> = list.iter().map(|e| e.opacity).collect();
        assert_eq!(opacity, [100, 50]);
    }

    #[gpui::test]
    fn arrows_on_two_slides_are_two_undo_steps(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun]);
        action(&mut cx, &view, 7);
        add(&mut cx, &view, &[Shape::Moon]);
        keys(&mut cx, "right right");
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.slides = true;
                v.select_section(0, w, cx);
            })
        });
        cx.run_until_parked();
        press(&mut cx, &view, (960., 540.), (960., 540.), false);
        keys(&mut cx, "right");
        let lefts = |cx: &VisualTestContext| {
            view.read_with(cx, |v, _| {
                let left = |s: &Section| s.elements.list[0].frame.left;
                v.draft.sections.iter().map(left).collect::<Vec<_>>()
            })
        };
        assert_eq!(lefts(&cx), [770, 780]);
        keys(&mut cx, "ctrl-z");
        assert_eq!(lefts(&cx), [760, 780]);
        keys(&mut cx, "ctrl-z");
        assert_eq!(lefts(&cx), [760, 760], "a run is one step");
    }

    #[gpui::test]
    fn a_picture_from_the_list_is_added_replaced_and_stored(cx: &mut TestAppContext) {
        use sela::background::Aspect;
        let (dir, path, mut cx, view) = editor(cx);
        let folder = sela::images::images_dir(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        for (name, width, color) in [
            ("A wide.png", 1600, [255, 0, 0, 255]),
            ("B.png", 200, [0, 0, 255, 255]),
        ] {
            let picture = image::RgbaImage::from_pixel(width, 200, image::Rgba(color));
            picture.save(folder.join(name)).unwrap();
        }
        let settled = |cx: &mut VisualTestContext| {
            for _ in 0..4 {
                cx.run_until_parked();
            }
        };
        cx.update(|w, _| w.activate_window());
        action(&mut cx, &view, MEDIA);
        settled(&mut cx);
        // The list closes with the focus, with the Format pane closed too.
        let title = view.read_with(&cx, |v, cx| v.fields[0].read(cx).focus_handle(cx));
        cx.update(|w, cx| title.focus(w, cx));
        settled(&mut cx);
        view.read_with(&cx, |v, _| {
            assert!(!v.format);
            assert!(v.pane.menu.is_none());
        });
        action(&mut cx, &view, MEDIA);
        settled(&mut cx);
        let rows = view.read_with(&cx, |v, cx| v.menu_rows(Menu::Insert, cx));
        assert_eq!((rows[0].0.as_str(), rows[1].0.as_str()), ("A wide", "B"));
        cx.simulate_keystrokes("enter");
        settled(&mut cx);
        let wide = chosen(&cx, &view).unwrap();
        assert_eq!(wide.image().unwrap().name, "A wide.png");
        // In proportion, no wider than two thirds of the slide.
        assert_eq!(place(&wide), [320, 460, 1280, 160]);
        // It is in front of the words, and the slide keeps its own background.
        view.read_with(&cx, |v, _| {
            assert_eq!(v.draft.sections[0].background, None);
            let image = v.preview.as_ref().unwrap().image.clone().unwrap();
            let width = image.size(0).width.0 as usize;
            let pixels = image.as_bytes(0).unwrap().as_chunks::<4>().0;
            let middle = pixels[pixels.len() / 2 + width / 2];
            assert_eq!(middle[..3], [0, 0, 255], "blue, green, red");
        });
        // The slide has the keys, and a picture has no words to write.
        keys(&mut cx, "enter right");
        assert!(!view.read_with(&cx, |v, _| v.canvas.writing));
        assert_eq!(chosen(&cx, &view).unwrap().frame.left, 330);
        keys(&mut cx, "ctrl-z");

        // Another file keeps the place, the aspect and the style.
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.format = true;
                v.pane.element_tab = Tab::Text;
                v.choose(Menu::Aspect, 1, w, cx);
                v.open_menu(Menu::Media, w, cx);
            })
        });
        settled(&mut cx);
        assert!(cx.debug_bounds("format-TabMedia").is_some());
        assert!(cx.debug_bounds("format-TabText").is_none());
        cx.update(|w, cx| view.update(cx, |v, cx| v.choose(Menu::Media, 1, w, cx)));
        settled(&mut cx);
        let small = chosen(&cx, &view).unwrap();
        assert_eq!(small.image().unwrap().name, "B.png");
        assert_eq!(small.fill.as_ref().unwrap().with.aspect, Aspect::Stretch);
        assert_eq!(small.frame, wide.frame);

        // One of its own size, beside nothing.
        keys(&mut cx, "escape");
        action(&mut cx, &view, MEDIA);
        settled(&mut cx);
        cx.simulate_keystrokes("down enter");
        settled(&mut cx);
        assert_eq!(place(&chosen(&cx, &view).unwrap()), [860, 440, 200, 200]);

        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title
                .update(cx, |f, cx| f.set_text("Pictures", cx))
                .unwrap();
        });
        let shown = elements(&cx, &view);
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(stored.sections[0].elements, shown);

        // Without its file the slide says so and shows the rest.
        std::fs::remove_file(folder.join("B.png")).unwrap();
        cx.update(|_, cx| view.update(cx, |v, cx| v.change_element(cx, |e| e.opacity = 90)));
        view.update(&mut cx, |v, cx| {
            v.backdrops = Arc::new(Backdrops::new(Some(path.parent().unwrap().into())));
            v.change_element(cx, |e| e.opacity = 80);
        });
        settled(&mut cx);
        view.read_with(&cx, |v, _| {
            let preview = v.preview.as_ref().unwrap();
            assert!(preview.image.is_some());
            assert!(preview.warning.as_ref().unwrap().contains("B.png"));
        });
    }

    #[gpui::test]
    fn a_small_element_is_moved_by_its_middle(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Ellipse]);
        let small = |frame| {
            move |v: &mut Library, cx: &mut Context<Library>| {
                v.change_element(cx, |e| e.frame = frame);
            }
        };
        let frame = Frame {
            left: 940,
            top: 520,
            width: 40,
            height: 40,
        };
        cx.update(|_, cx| view.update(cx, small(frame)));
        cx.run_until_parked();
        press(&mut cx, &view, (960., 540.), (1200., 540.), false);
        near(&chosen(&cx, &view).unwrap(), [1180, 520, 40, 40]);
        press(&mut cx, &view, (1220., 560.), (1320., 660.), false);
        near(&chosen(&cx, &view).unwrap(), [1180, 520, 140, 140]);
    }

    #[gpui::test]
    fn elements_follow_the_slides_that_are_joined_split_and_replaced(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun]);
        let shapes = |cx: &VisualTestContext| {
            view.read_with(cx, |v, _| {
                let of = |s: &Section| s.elements.list.iter().map(|e| e.shape).collect::<Vec<_>>();
                v.draft.sections.iter().map(of).collect::<Vec<_>>()
            })
        };
        caret(&mut cx, &view, 0, LYRICS, 7);
        keys(&mut cx, "ctrl-enter");
        assert_eq!(shapes(&cx), [vec![Shape::Sun], vec![]]);
        add(&mut cx, &view, &[Shape::Moon]);
        caret(&mut cx, &view, 1, LYRICS, 0);
        keys(&mut cx, "backspace");
        assert_eq!(shapes(&cx), [[Shape::Sun, Shape::Moon]]);
        // The slide that stays keeps its look: nothing of the other's theme.
        keys(&mut cx, "ctrl-z");
        view.update(&mut cx, |v, _| {
            let elements = &mut v.draft.sections[1].elements;
            elements.list.push(Element {
                themed: true,
                ..Element::text(middle(9, 9))
            });
            elements.alone = true;
        });
        caret(&mut cx, &view, 1, LYRICS, 0);
        keys(&mut cx, "backspace");
        assert_eq!(shapes(&cx), [[Shape::Sun, Shape::Moon]]);
        assert!(!view.read_with(&cx, |v, _| v.draft.sections[0].elements.alone));
        keys(&mut cx, "ctrl-z ctrl-a");
        cx.simulate_input("New");
        cx.run_until_parked();
        assert_eq!(shapes(&cx), [[Shape::Sun]]);
    }

    #[gpui::test]
    fn a_slide_can_be_without_what_its_theme_has(cx: &mut TestAppContext) {
        let (_dir, path, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun]);
        action(&mut cx, &view, 18);
        view.update(&mut cx, |v, cx| {
            v.set_chosen(None);
            v.pane.tab = Tab::Slide;
            cx.notify();
        });
        cx.run_until_parked();
        let toggle = |cx: &mut VisualTestContext| {
            let bounds = cx.debug_bounds("theme-elements").expect("the checkbox");
            cx.simulate_click(bounds.center(), Modifiers::default());
            cx.run_until_parked();
            let elements = elements(cx, &view);
            (elements.alone, elements.list.len())
        };
        assert_eq!(toggle(&mut cx), (true, 1));
        assert_eq!(toggle(&mut cx), (false, 1));
        assert!(undone(&mut cx, &view).alone);
        // What a theme put on this one slide goes with the tick, and comes with
        // the theme of the item again.
        view.update(&mut cx, |v, _| {
            let theme = Elements {
                list: vec![Element::shape(Shape::Moon, middle(90, 90))],
                ..Elements::default()
            };
            let elements = &mut v.draft.sections[0].elements;
            *elements = elements.dressed(&theme);
        });
        assert_eq!(toggle(&mut cx), (true, 1));
        assert_eq!(undone(&mut cx, &view).list.len(), 2);
        assert_eq!(toggle(&mut cx), (true, 1));
        // With every slide selected it is for all of them.
        action(&mut cx, &view, 7);
        cx.run_until_parked();
        caret(&mut cx, &view, 0, LYRICS, 0);
        keys(&mut cx, "ctrl-a");
        assert!(view.read_with(&cx, |v, _| v.all));
        for hidden in [true, false, true] {
            assert_eq!(toggle(&mut cx), (hidden, 0));
            view.read_with(&cx, |v, _| {
                assert_eq!(v.draft.sections.len(), 2);
                let mut sections = v.draft.sections.iter();
                assert!(sections.all(|s| s.elements.alone == hidden));
            });
        }
        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Bare", cx)).unwrap();
        });
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert!(stored.sections[0].elements.alone);
    }

    #[gpui::test]
    fn the_preview_shows_a_changed_element(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Rectangle]);
        let red = |cx: &VisualTestContext| {
            view.read_with(cx, |v, _| {
                let image = v.preview.as_ref().unwrap().image.clone().unwrap();
                let width = image.size(0).width.0 as usize;
                let pixels = image.as_bytes(0).unwrap().as_chunks::<4>().0;
                // The middle of the slide, as blue, green, red.
                pixels[width * pixels.len() / width / 2 + width / 2 - width * 100][2]
            })
        };
        let before = red(&cx);
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.change_element(cx, |e| {
                    e.fill.as_mut().unwrap().with =
                        sela::background::Background::color([255, 0, 0]);
                });
            })
        });
        cx.run_until_parked();
        assert_eq!((before, red(&cx)), (68, 255));
    }

    #[gpui::test]
    fn nothing_is_added_or_changed_while_saving_or_on_the_layouts(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        add(&mut cx, &view, &[Shape::Sun]);
        let before = elements(&cx, &view);
        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Sun", cx)).unwrap();
        });
        action(&mut cx, &view, 1);
        assert!(view.read_with(&cx, |v, _| v.locked()));
        add(&mut cx, &view, &[Shape::Moon]);
        cx.update(|_, cx| {
            view.update(cx, |v, cx| assert!(!v.change_element(cx, |e| e.rotate = 9)));
        });
        assert_eq!(elements(&cx, &view), before);
        wait(&mut cx, &view);
        view.update(&mut cx, |v, _| v.layouts = true);
        add(&mut cx, &view, &[Shape::Moon]);
        assert_eq!(elements(&cx, &view), before);
    }

    /// Two pictures in the profile, A.png and B.png.
    fn two_pictures(profile: &std::path::Path) {
        let folder = sela::images::images_dir(profile);
        std::fs::create_dir_all(&folder).unwrap();
        for (name, width) in [("A.png", 160), ("B.png", 200)] {
            let picture = image::RgbaImage::from_pixel(width, 200, image::Rgba([255, 0, 0, 255]));
            picture.save(folder.join(name)).unwrap();
        }
    }

    fn settled(cx: &mut VisualTestContext) {
        for _ in 0..4 {
            cx.run_until_parked();
        }
    }

    /// Chooses a row of the list; its file is not read yet.
    fn pick(cx: &mut VisualTestContext, view: &Entity<Library>, menu: Menu, row: usize) {
        cx.update(|w, cx| view.update(cx, |v, cx| v.open_menu(menu, w, cx)));
        settled(cx);
        cx.update(|w, cx| view.update(cx, |v, cx| v.choose(menu, row, w, cx)));
    }

    /// The file of each element, or its words.
    fn shown(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<String> {
        let of = |e: &Element| e.file().map_or(e.words.clone(), str::to_owned);
        elements(cx, view).list.iter().map(of).collect()
    }

    #[gpui::test]
    fn a_picture_read_late_goes_only_where_it_was_chosen_for(cx: &mut TestAppContext) {
        let (dir, _, mut cx, view) = editor(cx);
        two_pictures(dir.path());
        let refused = |cx: &VisualTestContext| {
            view.read_with(cx, |v, _| {
                v.status_is_rejection && v.status.contains("B.png")
            })
        };
        pick(&mut cx, &view, Menu::Insert, 0);
        settled(&mut cx);
        add(&mut cx, &view, &[Shape::Sun]);
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.change_element(cx, |e| e.words = "Selamat".into());
                v.choose_element(Some(0), cx);
            })
        });
        // The picture is removed and the sun, now in its place, chosen.
        pick(&mut cx, &view, Menu::Media, 1);
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.remove_element(cx);
                v.choose_element(Some(0), cx);
            })
        });
        settled(&mut cx);
        assert_eq!(shown(&cx, &view), ["Selamat"]);
        assert!(refused(&cx));

        // Another place in the order is still the same picture.
        pick(&mut cx, &view, Menu::Insert, 0);
        settled(&mut cx);
        pick(&mut cx, &view, Menu::Media, 1);
        cx.update(|_, cx| view.update(cx, |v, cx| v.order_element(Order::Back, cx)));
        settled(&mut cx);
        assert_eq!(shown(&cx, &view), ["B.png", "Selamat"]);
        assert!(!refused(&cx));

        // Another slide does not get it.
        action(&mut cx, &view, 7);
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(0, w, cx)));
        pick(&mut cx, &view, Menu::Insert, 1);
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(1, w, cx)));
        settled(&mut cx);
        let counts: Vec<_> = view.read_with(&cx, |v, _| {
            let slides = v.draft.sections.iter();
            slides.map(|s| s.elements.list.len()).collect()
        });
        assert_eq!(counts, [2, 0]);
        assert!(refused(&cx));
    }

    #[gpui::test]
    fn a_picture_read_late_leaves_the_typing_and_waits_for_a_save(cx: &mut TestAppContext) {
        let (dir, _, mut cx, view) = editor(cx);
        two_pictures(dir.path());
        cx.update(|w, _| w.activate_window());
        pick(&mut cx, &view, Menu::Insert, 0);
        caret(&mut cx, &view, 0, LYRICS, 13);
        settled(&mut cx);
        cx.simulate_input(" how");
        settled(&mut cx);
        assert_eq!(shown(&cx, &view), ["A.png"]);
        let lyrics = view.read_with(&cx, |v, cx| v.current(cx).sections[0].lyrics.clone());
        assert_eq!(lyrics, "Amazing grace how");

        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Saved", cx)).unwrap();
        });
        pick(&mut cx, &view, Menu::Insert, 1);
        cx.update(|w, cx| view.update(cx, |v, cx| v.action(1, w, cx)));
        assert!(view.read_with(&cx, |v, _| v.locked()));
        settled(&mut cx);
        assert_eq!(shown(&cx, &view), ["A.png"], "not while it is stored");
        wait(&mut cx, &view);
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        settled(&mut cx);
        assert_eq!(shown(&cx, &view), ["A.png", "B.png"]);
    }

    #[gpui::test]
    fn the_pane_of_a_picture_has_media_for_text_and_no_fill(cx: &mut TestAppContext) {
        let (dir, _, mut cx, view) = editor(cx);
        two_pictures(dir.path());
        add(&mut cx, &view, &[Shape::Sun]);
        pick(&mut cx, &view, Menu::Insert, 0);
        settled(&mut cx);
        let mut has = |at, tab, control: &'static str| {
            cx.update(|_, cx| {
                view.update(cx, |v, cx| {
                    v.format = true;
                    v.pane.element_tab = tab;
                    v.choose_element(Some(at), cx);
                    cx.notify();
                })
            });
            settled(&mut cx);
            cx.debug_bounds(control).is_some()
        };
        assert!(has(1, Tab::Text, "format-media-name"));
        assert!(has(0, Tab::Media, "format-Font"), "words again");
        assert!(has(0, Tab::Style, "format-ElementFill"));
        assert!(!has(1, Tab::Style, "format-ElementFill"));
        cx.update(|w, cx| view.update(cx, |v, cx| v.open_menu(Menu::Insert, w, cx)));
        settled(&mut cx);
        let kind = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.pane.media.kind);
        assert_eq!(kind(&cx), MediaKind::Images, "pictures first");
        keys(&mut cx, "left");
        assert_eq!(kind(&cx), MediaKind::Videos);
    }

    #[gpui::test]
    fn the_one_video_of_a_slide_is_added_set_replaced_and_stored(cx: &mut TestAppContext) {
        use sela::background::Fill;
        let Some(tools) = sela::videos::tools() else {
            let message = "SKIPPED the_one_video_of_a_slide_is_added_set_replaced_and_stored";
            let must = std::env::var_os("SELA_REQUIRE_FFMPEG").is_some_and(|v| v == "1");
            assert!(!must, "{message}: no FFmpeg");
            eprintln!("{message}: no FFmpeg");
            return;
        };
        let (dir, path, mut cx, view) = editor(cx);
        two_pictures(dir.path());
        let folder = sela::videos::videos_dir(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        for (name, color) in [("Fire.mkv", "red"), ("Waves.mkv", "blue")] {
            let source = format!("color=c={color}:size=320x180:rate=10:duration=1");
            let made = std::process::Command::new(&tools.ffmpeg)
                .args(["-loglevel", "error", "-nostdin", "-f", "lavfi", "-i"])
                .args([&source, "-c:v", "ffv1"])
                .arg(folder.join(name))
                .status();
            assert!(made.unwrap().success());
        }
        let choose = |cx: &mut VisualTestContext, menu, kind, row| {
            cx.update(|w, cx| {
                view.update(cx, |v, cx| {
                    v.open_menu(menu, w, cx);
                    v.media_category(kind, cx);
                })
            });
            settled(cx);
            cx.update(|w, cx| view.update(cx, |v, cx| v.choose(menu, row, w, cx)));
            settled(cx);
        };
        let middle = |cx: &VisualTestContext| {
            view.read_with(cx, |v, _| {
                let preview = v.preview.as_ref().unwrap();
                assert_eq!(preview.warning, None);
                let image = preview.image.clone().unwrap();
                let width = image.size(0).width.0 as usize;
                let pixels = image.as_bytes(0).unwrap().as_chunks::<4>().0;
                let [b, _, r, _] = pixels[pixels.len() / 2 + width / 2];
                (r > 200, b > 200)
            })
        };
        choose(&mut cx, Menu::Insert, MediaKind::Videos, 1);
        let waves = chosen(&cx, &view).unwrap();
        assert_eq!(waves.file(), Some("Waves.mkv"));
        assert_eq!(place(&waves), [800, 450, 320, 180], "as large as it is");
        assert_eq!(middle(&cx), (false, true), "its first frame");

        // No second one, by the list, by copying or by replacing a picture.
        let refused = |cx: &VisualTestContext, wanted: &[&str]| {
            assert_eq!(shown(cx, &view), wanted);
            view.read_with(cx, |v, _| {
                assert!(v.status_is_rejection);
                assert_eq!(v.status, t!(Msg::ElementOneVideo));
            })
        };
        choose(&mut cx, Menu::Insert, MediaKind::Videos, 0);
        refused(&cx, &["Waves.mkv"]);
        cx.update(|_, cx| view.update(cx, |v, cx| v.choose_element(Some(0), cx)));
        keys(&mut cx, "ctrl-c ctrl-v");
        refused(&cx, &["Waves.mkv"]);
        choose(&mut cx, Menu::Insert, MediaKind::Images, 0);
        assert_eq!(shown(&cx, &view), ["Waves.mkv", "A.png"]);
        choose(&mut cx, Menu::Media, MediaKind::Videos, 0);
        refused(&cx, &["Waves.mkv", "A.png"]);

        // It has no words, and joining keeps to one as well.
        cx.update(|_, cx| view.update(cx, |v, cx| v.choose_element(Some(0), cx)));
        keys(&mut cx, "enter");
        assert!(!view.read_with(&cx, |v, _| v.canvas.writing));
        caret(&mut cx, &view, 0, LYRICS, 7);
        keys(&mut cx, "ctrl-enter");
        choose(&mut cx, Menu::Insert, MediaKind::Videos, 0);
        assert_eq!(shown(&cx, &view), ["Fire.mkv"]);
        caret(&mut cx, &view, 1, LYRICS, 0);
        keys(&mut cx, "backspace");
        view.read_with(&cx, |v, _| {
            assert_eq!(v.draft.sections.len(), 2);
            assert_eq!(v.status, t!(Msg::ElementOneVideo));
        });
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.select_section(0, w, cx);
                v.canvas.focus.focus(w, cx);
            })
        });
        settled(&mut cx);

        // How it is played stays with another file.
        let played = |cx: &VisualTestContext| {
            let video = elements(cx, &view).list[0].clone();
            match video.fill.unwrap().with.fill {
                Fill::Video { repeat, clip, .. } => (repeat, clip.level.percent),
                _ => panic!("no video"),
            }
        };
        assert_eq!(played(&cx), (false, 100));
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.format = true;
                v.pane.element_tab = Tab::Media;
                v.choose_element(Some(0), cx);
                cx.notify();
            })
        });
        settled(&mut cx);
        super::super::tests::click(&mut cx, "format-repeat");
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                v.change_element(cx, |e| {
                    super::super::format_pane::Num::Volume.put(e, 40, false)
                });
            })
        });
        choose(&mut cx, Menu::Media, MediaKind::Videos, 0);
        assert_eq!(shown(&cx, &view), ["Fire.mkv", "A.png"]);
        assert_eq!(played(&cx), (true, 40));
        assert_eq!(undone(&mut cx, &view).list[0].file(), Some("Waves.mkv"));

        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Waves", cx)).unwrap();
        });
        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let version = view.read_with(&cx, |v, _| v.version.unwrap());
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(stored.sections[0].elements, elements(&cx, &view));
        assert_eq!(played(&cx), (true, 40));
    }
}
