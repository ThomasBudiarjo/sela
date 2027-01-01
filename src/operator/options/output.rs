//! Options › Main Output › General: Custom Position and Screen Margins, and the
//! choice under Advanced to start with Live output on (M1-16a, EW8-OBS-056).

use super::*;
use gpui::ScrollHandle;
use sela::output_place::{self, OutputPlace};

const FIELDS_TAB: isize = 820;
const START_TAB: isize = ADVANCE_TAB_INDEX - 1;
const FIELD_W: f32 = 100.;

/// Id, caption and accessible name: four of the position, then four margins.
const FIELDS: [(&str, Msg, Msg); 8] = [
    ("output-left", Msg::MarginLeft, Msg::MarginLeft),
    ("output-top", Msg::MarginTop, Msg::MarginTop),
    ("output-width", Msg::ElementWidth, Msg::ElementWidth),
    ("output-height", Msg::ElementHeight, Msg::ElementHeight),
    ("screen-left", Msg::MarginLeft, Msg::MarginLeftField),
    ("screen-top", Msg::MarginTop, Msg::MarginTopField),
    ("screen-right", Msg::MarginRight, Msg::MarginRightField),
    ("screen-bottom", Msg::MarginBottom, Msg::MarginBottomField),
];
/// Where the margins begin, and the width, in `FIELDS`.
const MARGINS: usize = 4;
const WIDTH: usize = 2;
/// Output Position on the page, which scrolls, below the monitors; Screen Margins
/// come after it.
const FIRST_ITEM: usize = 6;
const LANGUAGE_ITEM: usize = 2;
const FONT_ITEM: usize = 9;

/// As numbers of `FIELDS`.
fn numbers(place: OutputPlace) -> [i64; MARGINS] {
    let [width, height] = [place.width, place.height].map(i64::from);
    [place.x.into(), place.y.into(), width, height]
}

/// The place, or which of its numbers cannot be.
fn place_of(numbers: [i64; MARGINS]) -> Result<OutputPlace, (Msg, usize)> {
    let place = |[x, y, width, height]: [i64; MARGINS]| {
        let place = OutputPlace {
            x: x.try_into().ok()?,
            y: y.try_into().ok()?,
            width: width.try_into().ok()?,
            height: height.try_into().ok()?,
        };
        place.is_valid().then_some(place)
    };
    // One after another, beside numbers that are good for sure.
    for (at, number) in numbers.into_iter().enumerate() {
        let mut one = [0, 0, 1000, 1000];
        one[at] = number;
        place(one).ok_or((Msg::OutputPlaceBad, at))?;
    }
    place(numbers).ok_or((Msg::PlaceLarge, WIDTH))
}

/// What OK stores.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Draft {
    /// `None` is the chosen monitor.
    pub(super) place: Option<OutputPlace>,
    pub(super) margins: Margins,
    pub(super) start: bool,
}

pub(crate) struct OutputOptions {
    /// Being edited while Options is open; empty before.
    fields: Vec<Entity<TextInput>>,
    /// The position counts, not the monitor.
    pub(super) custom: bool,
    /// Its own, as the rows above it change with the monitors.
    pub(super) custom_row: FocusHandle,
    start: bool,
    /// What OK found, and in which field.
    pub(crate) wrong: Option<(Msg, usize)>,
    start_row: FocusHandle,
    pub(super) scroll: ScrollHandle,
    /// The item of the page that has the keyboard.
    focused: Option<usize>,
}

impl OutputOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        Self {
            fields: Vec::new(),
            custom: false,
            custom_row: cx.focus_handle().tab_index(FIELDS_TAB - 1).tab_stop(true),
            start: false,
            wrong: None,
            start_row: cx.focus_handle().tab_index(START_TAB).tab_stop(true),
            scroll: ScrollHandle::new(),
            focused: None,
        }
    }

    pub(crate) fn close(&mut self) {
        self.fields.clear();
        self.wrong = None;
        // From the top the next time.
        self.scroll = ScrollHandle::new();
    }

    /// What was typed, or what is wrong and in which field.
    fn typed(&self, cx: &App) -> Result<Draft, (Msg, usize)> {
        let number = |at: usize| self.fields[at].read(cx).text().trim().parse::<i64>();
        let place = match self.custom {
            true => {
                let mut numbers = [0; MARGINS];
                for (at, typed) in numbers.iter_mut().enumerate() {
                    *typed = number(at).map_err(|_| (Msg::OutputPlaceBad, at))?;
                }
                Some(place_of(numbers)?)
            }
            false => None,
        };
        let mut sides = [0; 4];
        for (side, at) in sides.iter_mut().zip(MARGINS..) {
            let margin = number(at).ok().and_then(|n| u16::try_from(n).ok());
            let margin = margin.filter(|n| *n <= output_place::MAX_SCREEN_MARGIN);
            *side = margin.ok_or((Msg::ScreenMarginBad, at))?;
        }
        Ok(Draft {
            place,
            margins: output_place::margins(sides).unwrap_or_default(),
            start: self.start,
        })
    }
}

impl SettingsState {
    /// The monitor the output is on without a custom position, resolved like
    /// `monitor_arg`: the saved name, else the first non-primary monitor, else
    /// the only one.
    fn monitor_of(&self, saved: Option<&str>) -> Option<&MonitorInfo> {
        let list = self.monitors.as_deref()?;
        saved
            .and_then(|name| list.iter().find(|m| m.name == name))
            .or_else(|| list.iter().find(|m| !m.primary))
            .or(list.first())
    }

    /// Size of the picture on the audience output, without its margins.
    pub(crate) fn audience_extent(&self) -> Option<Extent> {
        let place = self.current.output_place.or_else(|| {
            let monitor = self.monitor_of(self.current.output_monitor.as_deref());
            monitor.map(OutputPlace::of)
        })?;
        let output = Extent {
            width: place.width,
            height: place.height,
        };
        Some(output_place::inside(self.current.screen_margins, output).1)
    }

    /// The custom position is known to be on no monitor.
    fn hidden(&self, place: OutputPlace) -> bool {
        let monitors = self.monitors.as_deref();
        monitors.is_some_and(|list| !list.is_empty() && place.monitor(list).is_none())
    }

    pub(super) fn output_hidden(&self) -> bool {
        let place = self.current.output_place;
        place.is_some_and(|place| self.hidden(place))
    }
}

impl Operator {
    /// Starts from the stored place and margins.
    pub(super) fn begin_output(&mut self, cx: &mut Context<Self>) {
        self.settings.output.close();
        if !self.settings.loaded {
            return;
        }
        let current = &self.settings.current;
        let place = current.output_place.map_or([0; MARGINS], numbers);
        let margins = output_place::sides(current.screen_margins).map(i64::from);
        let output = &mut self.settings.output;
        output.custom = current.output_place.is_some();
        output.start = current.live_on_start;
        for (at, number) in place.into_iter().chain(margins).enumerate() {
            output.fields.push(cx.new(|cx| {
                let tab = FIELDS_TAB + at as isize;
                let mut field = TextInput::new(&number.to_string(), false, 12, tab, cx)
                    .expect("a number is one short line");
                field.set_accessible(FIELDS[at].0, t!(FIELDS[at].2));
                field
            }));
        }
    }

    /// `None` when a number cannot be used, or before the settings are loaded.
    pub(super) fn drafted_output(&self, cx: &App) -> Option<Draft> {
        let output = &self.settings.output;
        let begun = !output.fields.is_empty();
        begun.then(|| output.typed(cx).ok()).flatten()
    }

    /// Before OK: goes to the first number that cannot be used and says why.
    pub(crate) fn check_output(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.settings.output.fields.is_empty() {
            return true;
        }
        let (message, at) = match self.settings.output.typed(cx) {
            Err(wrong) => wrong,
            // One that was stored stays: its monitor may come back.
            Ok(Draft { place, .. }) => match place.filter(|place| self.settings.hidden(*place)) {
                Some(place) if self.settings.current.output_place != Some(place) => {
                    (Msg::PlaceNowhere, 0)
                }
                _ => return true,
            },
        };
        self.select_options_section(OptionsSection::MainOutput);
        self.settings.song.tab = OptionsTab::General;
        let output = &mut self.settings.output;
        output.wrong = Some((message, at));
        output.scroll.scroll_to_item(FIRST_ITEM + at / MARGINS);
        let field = output.fields[at].clone();
        field.update(cx, |field, cx| field.select_all(cx));
        field.read(cx).focus_handle(cx).focus(window, cx);
        false
    }

    /// Tab goes on below what fits.
    pub(crate) fn reveal_output(&mut self, window: &Window, cx: &App) {
        let settings = &mut self.settings;
        let any = |handles: &[FocusHandle]| handles.iter().any(|at| at.is_focused(window));
        let typing = |field: &Entity<TextInput>| field.read(cx).focus_handle(cx).is_focused(window);
        let field = settings.output.fields.iter().position(typing);
        let focused = if any(&settings.language_rows) {
            Some(LANGUAGE_ITEM)
        } else if any(&settings.rows) || settings.output.custom_row.is_focused(window) {
            Some(FIRST_ITEM - 1)
        } else if settings.fonts.default_focused(window) {
            Some(FONT_ITEM)
        } else {
            field.map(|at| FIRST_ITEM + at / MARGINS)
        };
        let output = &mut settings.output;
        if let Some(item) = focused.filter(|_| focused != output.focused)
            && window.last_input_was_keyboard()
        {
            output.scroll.scroll_to_item(item);
        }
        output.focused = focused;
    }

    /// Starts from where the output is with the chosen monitor.
    pub(super) fn choose_place(&mut self, cx: &mut Context<Self>) {
        let output = &self.settings.output;
        if output.custom || output.fields.is_empty() {
            return;
        }
        let saved = self.settings.draft.clone().flatten();
        let monitor = self.settings.monitor_of(saved.as_deref());
        let place = monitor.map_or([0, 0, 1920, 1080], |m| numbers(OutputPlace::of(m)));
        for (field, number) in output.fields.iter().zip(place) {
            field.update(cx, |field, cx| {
                let _ = field.set_text(&number.to_string(), cx);
            });
        }
        self.settings.output.custom = true;
    }

    /// The arrows of a number.
    fn step_output(&mut self, at: usize, up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.settings.output.fields.get(at).cloned() else {
            return;
        };
        self.settings.output.wrong = None;
        let least = if at < WIDTH { i64::MIN } else { 0 };
        field.update(cx, |field, cx| {
            if let Ok(number) = field.text().trim().parse::<i64>() {
                let next = number.saturating_add(if up { 1 } else { -1 }).max(least);
                let _ = field.set_text(&next.to_string(), cx);
            }
        });
        field.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(crate) fn send_margins(&mut self) {
        if let Some(output) = &mut self.output {
            output.set_margins(self.settings.current.screen_margins);
        }
    }

    /// "Show live screen on startup": once, when it is known where the output
    /// goes, and not after Live was turned on or off by hand.
    pub(super) fn start_live(&mut self) {
        if self.settings.start_live && self.settings.loaded && self.settings.monitors.is_some() {
            self.settings.start_live = false;
            if self.settings.current.live_on_start {
                self.toggle_output();
            }
        }
    }

    pub(super) fn live_on_start_row(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let output = &self.settings.output;
        self.option_check(
            "options-live-on-start",
            t!(Msg::OptionsLiveOnStart),
            (output.start, true),
            &output.start_row,
            |this| {
                if this.settings.loaded {
                    this.settings.output.start ^= true;
                }
            },
            cx,
        )
    }

    /// Four numbers beside each other, each below its caption.
    fn output_row(
        &self,
        fields: std::ops::Range<usize>,
        fixed: Option<[i64; MARGINS]>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let cells = fields.clone().filter_map(|at| {
            let (id, caption, name) = FIELDS[at];
            let field = self.settings.output.fields.get(at)?;
            let value = match fixed {
                Some(numbers) => {
                    let text = SharedString::from(numbers[at - fields.start].to_string());
                    div()
                        .id(id)
                        .debug_selector(move || id.into())
                        .role(Role::Label)
                        .aria_label(text.clone())
                        .aria_value(text.clone())
                        .accessibility_id(id)
                        .h(px(36.))
                        .px_2()
                        .flex()
                        .items_center()
                        .rounded(px(RADIUS))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .text_color(rgb(DISABLED))
                        .child(text)
                        .into_any_element()
                }
                None => {
                    let step = move |this: &mut Self,
                                     up: bool,
                                     window: &mut Window,
                                     cx: &mut Context<Self>| {
                        this.step_output(at, up, window, cx);
                    };
                    let spin = spin_box(id, t!(name), field, step, cx);
                    spin.debug_selector(move || id.into()).into_any_element()
                }
            };
            Some(
                div()
                    .w(px(FIELD_W))
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(MUTED))
                            .child(t!(caption)),
                    )
                    .child(value),
            )
        });
        let cells = cells.collect::<Vec<_>>();
        div().flex().flex_wrap().gap_2().children(cells)
    }

    /// Output Position under the monitors, then Screen Margins.
    pub(super) fn output_fields(&self, cx: &mut Context<Self>) -> [gpui::Div; 2] {
        let saved = self.settings.draft.clone().flatten();
        let monitor = self.settings.monitor_of(saved.as_deref());
        let fixed = monitor.map(|monitor| numbers(OutputPlace::of(monitor)));
        let custom = self.settings.output.custom;
        let part = |heading, hint, row, wrong: Option<Msg>| {
            div()
                .mt_4()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(div().font_weight(FontWeight::MEDIUM).child(t!(heading)))
                .child(
                    div()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(t!(hint)),
                )
                .child(row)
                .children(wrong.map(|message| {
                    let message = SharedString::from(t!(message));
                    div().child(
                        div()
                            .id("output-message")
                            .debug_selector(|| "output-message".into())
                            .role(Role::Label)
                            // AccessKit names a Label node by its value.
                            .aria_label(message.clone())
                            .aria_value(message.clone())
                            .accessibility_id("output-message")
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(ERROR))
                            .child(message),
                    )
                }))
        };
        let wrong = |margins| {
            let wrong = self.settings.output.wrong;
            let here = wrong.filter(|(_, at)| (*at >= MARGINS) == margins);
            here.map(|(message, _)| message)
        };
        let place = if custom || fixed.is_some() {
            let row = self.output_row(0..MARGINS, fixed.filter(|_| !custom), cx);
            let (heading, hint) = (Msg::OutputPositionHeading, Msg::OutputPositionHint);
            part(heading, hint, row, wrong(false))
        } else {
            div()
        };
        let row = self.output_row(MARGINS..FIELDS.len(), None, cx);
        let (heading, hint) = (Msg::ScreenMarginsHeading, Msg::ScreenMarginsHint);
        [place, part(heading, hint, row, wrong(true))]
    }
}
