//! A horizontal slider: the volume of the output and the place in a video.
//!
//! The pointer never takes the keyboard focus to it. The arrow keys change
//! slides, also right after a click anywhere else, and a remote sends them
//! too; only Tab brings them here.
use super::*;
use gpui::AccessibleAction;

gpui::actions!(
    sela_slider,
    [SliderLess, SliderMore, SliderStart, SliderEnd]
);

const KNOB: f32 = 12.;
const TRACK: f32 = 4.;

pub(crate) fn bind_keys(cx: &mut App) {
    let slider = Some("SelaSlider");
    cx.bind_keys([
        KeyBinding::new("left", SliderLess, slider),
        KeyBinding::new("down", SliderLess, slider),
        KeyBinding::new("right", SliderMore, slider),
        KeyBinding::new("up", SliderMore, slider),
        KeyBinding::new("home", SliderStart, slider),
        KeyBinding::new("end", SliderEnd, slider),
    ]);
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SliderEvent {
    /// The pointer holds the knob at this share of the track.
    Hold(f32),
    /// The pointer was released, here or elsewhere; also without a `Hold`.
    Release,
    /// One step up (`true`) or down.
    Step(bool),
    /// To the end (`true`) or the start.
    Edge(bool),
}

pub(crate) struct Slider<'a> {
    pub(crate) control: Control,
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    /// 0 to 1.
    pub(crate) value: f32,
    /// The value in words.
    pub(crate) text: String,
    pub(crate) fill: Color,
    /// Keeps where the track was drawn.
    pub(crate) track: &'a ScrollHandle,
}

/// What a drag of the slider with this id carries.
struct Grab(&'static str);

impl Operator {
    pub(crate) fn slider(
        &self,
        spec: Slider,
        on: impl Fn(&mut Self, SliderEvent, &mut Context<Self>) + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let Slider {
            control,
            id,
            name,
            value,
            text,
            fill,
            track,
        } = spec;
        let share = |x: Pixels, track: &ScrollHandle| {
            let bounds = track.bounds();
            let travel = (f32::from(bounds.size.width) - KNOB).max(1.);
            ((f32::from(x - bounds.origin.x) - KNOB / 2.) / travel).clamp(0., 1.)
        };
        let (pressed, dragged) = (track.clone(), track.clone());
        let release = move |this: &mut Self,
                            _: &gpui::MouseUpEvent,
                            _: &mut Window,
                            cx: &mut Context<Self>| {
            Self::slid(this, on, SliderEvent::Release, cx);
        };
        let key = move |event: SliderEvent| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                window.prevent_default();
                Self::slid(this, on, event, cx);
            }
        };
        let (less, more) = (key(SliderEvent::Step(false)), key(SliderEvent::Step(true)));
        let (start, end) = (key(SliderEvent::Edge(false)), key(SliderEvent::Edge(true)));
        let a11y = |up: bool| {
            let this = cx.weak_entity();
            move |_: Option<&gpui::accesskit::ActionData>, _: &mut Window, cx: &mut App| {
                let _ = this.update(cx, |this, cx| {
                    Self::slid(this, on, SliderEvent::Step(up), cx);
                });
            }
        };
        div()
            .id(id)
            .debug_selector(|| id.into())
            .role(control.role())
            .aria_label(name)
            .aria_value(text)
            .aria_numeric_value(f64::from((value * 100.).round()))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .accessibility_id(id)
            .on_a11y_action(AccessibleAction::Decrement, a11y(false))
            .on_a11y_action(AccessibleAction::Increment, a11y(true))
            .track_focus(&self.controls[control])
            .key_context("SelaControl SelaSlider")
            .track_scroll(track)
            .h(px(CONTROL_H))
            .min_w(px(3. * KNOB))
            .rounded(px(RADIUS))
            .cursor_pointer()
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .on_action(cx.listener(move |this, _: &SliderLess, w, cx| less(this, w, cx)))
            .on_action(cx.listener(move |this, _: &SliderMore, w, cx| more(this, w, cx)))
            .on_action(cx.listener(move |this, _: &SliderStart, w, cx| start(this, w, cx)))
            .on_action(cx.listener(move |this, _: &SliderEnd, w, cx| end(this, w, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    // Leaves the focus where it is.
                    window.prevent_default();
                    let at = share(event.position.x, &pressed);
                    Self::slid(this, on, SliderEvent::Hold(at), cx);
                }),
            )
            .on_drag(Grab(id), |_, _, _, cx| cx.new(|_| Empty))
            .on_drag_move::<Grab>(
                cx.listener(move |this, event: &DragMoveEvent<Grab>, _, cx| {
                    if event.drag(cx).0 == id {
                        let at = share(event.event.position.x, &dragged);
                        Self::slid(this, on, SliderEvent::Hold(at), cx);
                    }
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(release))
            .child(
                div()
                    .relative()
                    .size_full()
                    .child(
                        div()
                            .absolute()
                            .top(px((CONTROL_H - TRACK) / 2.))
                            .left(px(KNOB / 2.))
                            .right(px(KNOB / 2.))
                            .h(px(TRACK))
                            .rounded(px(TRACK / 2.))
                            .bg(rgb(FIELD_BORDER))
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(value))
                                    .rounded(px(TRACK / 2.))
                                    .bg(rgb(fill)),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px((CONTROL_H - KNOB) / 2.))
                            .left_0()
                            .right(px(KNOB))
                            .h(px(KNOB))
                            .child(
                                div()
                                    .absolute()
                                    .left(gpui::relative(value))
                                    .size(px(KNOB))
                                    .rounded_full()
                                    .bg(rgb(FIELD))
                                    .border_2()
                                    .border_color(rgb(fill)),
                            ),
                    ),
            )
    }

    fn slid(
        this: &mut Self,
        on: impl Fn(&mut Self, SliderEvent, &mut Context<Self>),
        event: SliderEvent,
        cx: &mut Context<Self>,
    ) {
        on(this, event, cx);
        cx.notify();
    }
}
