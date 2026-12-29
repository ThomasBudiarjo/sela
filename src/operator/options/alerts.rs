//! Options › Main Output › Alerts: the controls of EW8-OBS-056. The two font
//! menus of the same page are not built yet; alerts use Sela's bundled bold
//! face. EW's opacity and speed are sliders; Sela has steps with a number.

use super::super::controls::mark_disabled;
use super::*;
use sela::{
    alerts::{Corner, Edge, MAX_SPEED},
    settings::{AlertSettings, REMOVE_AFTER},
};

const ALERTS_TAB_INDEX: isize = 790;
const LABEL_W: f32 = 150.;
const PLACE_W: f32 = 112.;

const COLORS: [(Msg, [u8; 3]); 8] = [
    (Msg::ColorBlack, [0, 0, 0]),
    (Msg::ColorGray, [75, 85, 99]),
    (Msg::ColorWhite, [255, 255, 255]),
    (Msg::ColorRed, [185, 28, 28]),
    (Msg::ColorAmber, [250, 204, 21]),
    (Msg::ColorGreen, [21, 128, 61]),
    (Msg::ColorBlue, [29, 78, 216]),
    (Msg::ColorPurple, [109, 40, 217]),
];

/// Every control of the page, in Tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Knob {
    Nursery,
    NurseryColor(usize),
    NurseryOpacity(bool),
    Corner(usize),
    AutoRemove,
    RemoveAfter(bool),
    Message,
    MessageColor(usize),
    MessageOpacity(bool),
    Edge(usize),
    Speed(bool),
}

const EDGES: [(Msg, Edge); 2] = [(Msg::AlertTop, Edge::Top), (Msg::AlertBottom, Edge::Bottom)];
const CORNERS: [Msg; 4] = [
    Msg::AlertTopLeft,
    Msg::AlertTopRight,
    Msg::AlertBottomLeft,
    Msg::AlertBottomRight,
];

impl Knob {
    fn all() -> Vec<Self> {
        let steps = |knob: fn(bool) -> Self| [knob(false), knob(true)];
        let mut all = vec![Self::Nursery];
        all.extend((0..COLORS.len()).map(Self::NurseryColor));
        all.extend(steps(Self::NurseryOpacity));
        all.extend((0..CORNERS.len()).map(Self::Corner));
        all.push(Self::AutoRemove);
        all.extend(steps(Self::RemoveAfter));
        all.push(Self::Message);
        all.extend((0..COLORS.len()).map(Self::MessageColor));
        all.extend(steps(Self::MessageOpacity));
        all.extend((0..EDGES.len()).map(Self::Edge));
        all.extend(steps(Self::Speed));
        all
    }

    fn selector(self) -> String {
        let step = |more| if more { "more" } else { "less" };
        match self {
            Self::Nursery => "options-alerts-nursery".into(),
            Self::NurseryColor(at) => format!("options-alerts-nursery-color-{at}"),
            Self::NurseryOpacity(more) => format!("options-alerts-nursery-opacity-{}", step(more)),
            Self::Corner(at) => format!("options-alerts-corner-{at}"),
            Self::AutoRemove => "options-alerts-remove".into(),
            Self::RemoveAfter(more) => format!("options-alerts-remove-{}", step(more)),
            Self::Message => "options-alerts-message".into(),
            Self::MessageColor(at) => format!("options-alerts-message-color-{at}"),
            Self::MessageOpacity(more) => format!("options-alerts-message-opacity-{}", step(more)),
            Self::Edge(at) => format!("options-alerts-edge-{at}"),
            Self::Speed(more) => format!("options-alerts-speed-{}", step(more)),
        }
    }

    fn apply(self, to: &mut AlertSettings) {
        let step = |value: u8, more: bool, by: u8, low: u8, high: u8| {
            if more {
                value.saturating_add(by).min(high)
            } else {
                value.saturating_sub(by).max(low)
            }
        };
        let look = &mut to.look;
        match self {
            Self::Nursery => to.nursery = !to.nursery,
            Self::NurseryColor(at) => look.nursery.color = COLORS[at].1,
            Self::NurseryOpacity(more) => {
                look.nursery.opacity = step(look.nursery.opacity, more, 10, 0, 100);
            }
            Self::Corner(at) => look.corner = Corner::ALL[at],
            Self::AutoRemove => to.auto_remove = !to.auto_remove,
            Self::RemoveAfter(more) => {
                // Quarter minutes; 5 seconds is the least.
                let at = to.remove_after;
                let next = if more {
                    (at / 15 + 1) * 15
                } else {
                    at.saturating_sub(1) / 15 * 15
                };
                to.remove_after = next.clamp(*REMOVE_AFTER.start(), *REMOVE_AFTER.end());
            }
            Self::Message => to.message = !to.message,
            Self::MessageColor(at) => look.message.color = COLORS[at].1,
            Self::MessageOpacity(more) => {
                look.message.opacity = step(look.message.opacity, more, 10, 0, 100);
            }
            Self::Edge(at) => look.edge = EDGES[at].1,
            Self::Speed(more) => look.speed = step(look.speed, more, 1, 1, MAX_SPEED),
        }
    }

    /// Its group is switched on, so it does something.
    fn enabled(self, options: &AlertSettings) -> bool {
        match self {
            Self::Nursery | Self::Message => true,
            Self::RemoveAfter(_) => options.nursery && options.auto_remove,
            Self::NurseryColor(_)
            | Self::NurseryOpacity(_)
            | Self::Corner(_)
            | Self::AutoRemove => options.nursery,
            _ => options.message,
        }
    }
}

pub(crate) struct AlertOptions {
    /// Choices being edited (`None` while Options is closed).
    pub(crate) draft: Option<AlertSettings>,
    knobs: Vec<(Knob, FocusHandle)>,
}

impl AlertOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        Self {
            draft: None,
            knobs: (ALERTS_TAB_INDEX..)
                .zip(Knob::all())
                .map(|(index, knob)| (knob, cx.focus_handle().tab_index(index).tab_stop(true)))
                .collect(),
        }
    }
}

impl Operator {
    fn turn_alert_knob(&mut self, knob: Knob) {
        if self.settings.loaded
            && let Some(draft) = &mut self.settings.alerts.draft
            && knob.enabled(draft)
        {
            knob.apply(draft);
        }
    }

    /// The shared behavior of one control; `base` brings its looks.
    fn alert_knob(
        &self,
        knob: Knob,
        label: String,
        role: Role,
        on: Option<bool>,
        base: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let focus = self
            .settings
            .alerts
            .knobs
            .iter()
            .find(|(k, _)| *k == knob)
            .map(|(_, focus)| focus.clone())
            .expect("every control has a handle");
        let draft = self.settings.alerts.draft.unwrap_or_default();
        let enabled = self.settings.loaded && knob.enabled(&draft);
        let (key, click) = (focus.clone(), focus.clone());
        let element = base
            .id(SharedString::from(knob.selector()))
            .debug_selector(move || knob.selector())
            .role(role)
            .accessibility_id(knob.selector())
            .aria_label(label)
            .when_some(on, |d, on| {
                d.aria_toggled(if on { Toggled::True } else { Toggled::False })
            })
            .track_focus(&focus)
            .key_context("SelaControl")
            .when(enabled, |d| d.cursor_pointer())
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                if key.is_focused(window) {
                    window.prevent_default();
                    this.turn_alert_knob(knob);
                    cx.notify();
                }
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        return;
                    }
                    click.focus(window, cx);
                    this.turn_alert_knob(knob);
                    cx.notify();
                }),
            );
        if enabled {
            element.into_any_element()
        } else {
            mark_disabled(element).into_any_element()
        }
    }

    fn alert_check(
        &self,
        knob: Knob,
        msg: Msg,
        on: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let draft = self.settings.alerts.draft.unwrap_or_default();
        let enabled = self.settings.loaded && knob.enabled(&draft);
        let base = div()
            .h(px(CONTROL_H + 2.))
            .px_2()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS))
            .when(!enabled, |d| d.text_color(rgb(DISABLED)))
            .child(check_box(on, enabled))
            .child(t!(msg));
        self.alert_knob(knob, t!(msg).into(), Role::CheckBox, Some(on), base, cx)
    }

    /// − value +, for a number.
    fn alert_steps(
        &self,
        knob: fn(bool) -> Knob,
        name: Msg,
        value: String,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let draft = self.settings.alerts.draft.unwrap_or_default();
        let enabled = knob(true).enabled(&draft);
        let button = |more: bool, cx: &mut Context<Self>| {
            let label = if more {
                t!(Msg::OptionsMore, name = t!(name))
            } else {
                t!(Msg::OptionsLess, name = t!(name))
            };
            let base = div()
                .size(px(CONTROL_H))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS))
                .border_1()
                .border_color(rgb(FIELD_BORDER))
                .bg(rgb(FIELD))
                .when(!enabled, |d| d.text_color(rgb(DISABLED)))
                .child(if more { "+" } else { "\u{2212}" });
            self.alert_knob(knob(more), label, Role::Button, None, base, cx)
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(button(false, cx))
            .child(
                div()
                    .w(px(52.))
                    .flex()
                    .justify_center()
                    .when(!enabled, |d| d.text_color(rgb(DISABLED)))
                    .child(value),
            )
            .child(button(true, cx))
    }

    fn alert_swatches(
        &self,
        knob: fn(usize) -> Knob,
        current: [u8; 3],
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let draft = self.settings.alerts.draft.unwrap_or_default();
        let enabled = knob(0).enabled(&draft);
        let mut swatches = Vec::new();
        for (at, (name, color)) in COLORS.into_iter().enumerate() {
            let on = color == current;
            let [r, g, b] = color.map(u32::from);
            let base = div()
                .size(px(22.))
                .rounded(px(RADIUS))
                .border_2()
                .border_color(rgb(if on { ACCENT } else { SURFACE }))
                .p(px(1.))
                .child(
                    div()
                        .size_full()
                        .rounded(px(RADIUS_SMALL))
                        .border_1()
                        .border_color(rgb(FIELD_BORDER))
                        .bg(rgb(r << 16 | g << 8 | b))
                        .when(!enabled, |d| d.opacity(0.35)),
                );
            let label = t!(name).to_owned();
            swatches.push(self.alert_knob(knob(at), label, Role::RadioButton, Some(on), base, cx));
        }
        div().flex().gap_1().children(swatches)
    }

    fn alert_places(&self, places: Vec<(Knob, Msg, bool)>, cx: &mut Context<Self>) -> gpui::Div {
        let draft = self.settings.alerts.draft.unwrap_or_default();
        let mut choices = Vec::new();
        for (knob, name, on) in places {
            let enabled = knob.enabled(&draft);
            let base = div()
                .h(px(CONTROL_H))
                .min_w(px(PLACE_W))
                .px_2()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS))
                .border_1()
                .border_color(rgb(if on { ACCENT } else { FIELD_BORDER }))
                .bg(rgb(if on { SELECTED_ROW } else { FIELD }))
                .when(!enabled, |d| d.text_color(rgb(DISABLED)))
                .child(t!(name));
            let label = t!(name).to_owned();
            choices.push(self.alert_knob(knob, label, Role::RadioButton, Some(on), base, cx));
        }
        // Two in a row, so the four corners sit as they do on the screen.
        div()
            .w(px(2. * PLACE_W + 4.))
            .flex()
            .flex_wrap()
            .gap_1()
            .children(choices)
    }

    /// The Alerts tab page.
    pub(crate) fn alert_options_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = self.settings.alerts.draft.unwrap_or_default();
        let look = options.look;
        let row = |name: Msg, enabled: bool, control: gpui::Div| {
            div()
                .flex()
                .items_center()
                .pl_2()
                .min_h(px(CONTROL_H + 4.))
                .child(
                    div()
                        .w(px(LABEL_W))
                        .flex_shrink_0()
                        .text_color(rgb(if enabled { MUTED } else { DISABLED }))
                        .child(t!(name)),
                )
                .child(control)
        };
        let heading = |msg: Msg| div().font_weight(FontWeight::MEDIUM).child(t!(msg));
        let corners = (0..CORNERS.len())
            .map(|at| {
                let on = look.corner == Corner::ALL[at];
                (Knob::Corner(at), CORNERS[at], on)
            })
            .collect();
        let edges = EDGES
            .iter()
            .enumerate()
            .map(|(at, (name, edge))| (Knob::Edge(at), *name, look.edge == *edge))
            .collect();
        let after = options.remove_after;
        div()
            .debug_selector(|| "options-alerts-page".into())
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(heading(Msg::OptionsNurseryHeading))
            .child(self.alert_check(
                Knob::Nursery,
                Msg::OptionsNurseryEnable,
                options.nursery,
                cx,
            ))
            .child(row(
                Msg::OptionsAlertColor,
                options.nursery,
                self.alert_swatches(Knob::NurseryColor, look.nursery.color, cx),
            ))
            .child(row(
                Msg::OptionsAlertOpacity,
                options.nursery,
                self.alert_steps(
                    Knob::NurseryOpacity,
                    Msg::OptionsAlertOpacity,
                    format!("{}%", look.nursery.opacity),
                    cx,
                ),
            ))
            .child(row(
                Msg::OptionsAlertPlace,
                options.nursery,
                self.alert_places(corners, cx),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.alert_check(
                        Knob::AutoRemove,
                        Msg::OptionsAlertRemove,
                        options.auto_remove,
                        cx,
                    ))
                    .child(self.alert_steps(
                        Knob::RemoveAfter,
                        Msg::OptionsAlertRemove,
                        format!("{:02}:{:02}", after / 60, after % 60),
                        cx,
                    )),
            )
            .child(heading(Msg::OptionsMessageHeading).mt_2())
            .child(self.alert_check(
                Knob::Message,
                Msg::OptionsMessageEnable,
                options.message,
                cx,
            ))
            .child(row(
                Msg::OptionsAlertColor,
                options.message,
                self.alert_swatches(Knob::MessageColor, look.message.color, cx),
            ))
            .child(row(
                Msg::OptionsAlertOpacity,
                options.message,
                self.alert_steps(
                    Knob::MessageOpacity,
                    Msg::OptionsAlertOpacity,
                    format!("{}%", look.message.opacity),
                    cx,
                ),
            ))
            .child(row(
                Msg::OptionsAlertPlace,
                options.message,
                self.alert_places(edges, cx),
            ))
            .child(row(
                Msg::OptionsAlertSpeed,
                options.message,
                self.alert_steps(
                    Knob::Speed,
                    Msg::OptionsAlertSpeed,
                    look.speed.to_string(),
                    cx,
                ),
            ))
            .into_any_element()
    }
}
