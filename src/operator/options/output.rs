//! Custom Position and Screen Margins of Main Output and of Foldback, each under
//! its General, and the choice under Advanced to start with Live output on
//! (M1-16a, EW8-OBS-056).

use super::*;
use gpui::ScrollHandle;
use sela::{
    output_place::{self, OutputPlace},
    stage::MIN_EXTENT,
};

const FIELDS_TAB: isize = 820;
const START_TAB: isize = ADVANCE_TAB_INDEX - 1;
const FIELD_W: f32 = 100.;

/// Ids of Main Output and Foldback, caption and accessible name: four of the
/// position, then four margins.
const FIELDS: [([&str; 2], Msg, Msg); 8] = [
    (
        ["output-left", "stage-left"],
        Msg::MarginLeft,
        Msg::MarginLeft,
    ),
    (["output-top", "stage-top"], Msg::MarginTop, Msg::MarginTop),
    (
        ["output-width", "stage-width"],
        Msg::ElementWidth,
        Msg::ElementWidth,
    ),
    (
        ["output-height", "stage-height"],
        Msg::ElementHeight,
        Msg::ElementHeight,
    ),
    (
        ["screen-left", "stage-margin-left"],
        Msg::MarginLeft,
        Msg::MarginLeftField,
    ),
    (
        ["screen-top", "stage-margin-top"],
        Msg::MarginTop,
        Msg::MarginTopField,
    ),
    (
        ["screen-right", "stage-margin-right"],
        Msg::MarginRight,
        Msg::MarginRightField,
    ),
    (
        ["screen-bottom", "stage-margin-bottom"],
        Msg::MarginBottom,
        Msg::MarginBottomField,
    ),
];
/// Where the margins begin, and the width, in `FIELDS`.
const MARGINS: usize = 4;
const WIDTH: usize = 2;
const LANGUAGE_ITEM: usize = 2;
const FONT_ITEM: usize = 9;

/// The outputs that Options can put somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Which {
    Main,
    Stage,
}

impl Which {
    const ALL: [Self; 2] = [Self::Main, Self::Stage];

    /// Output Position and Screen Margins on their page, which scrolls. The
    /// monitors are before the first.
    fn items(self) -> [usize; 2] {
        match self {
            Self::Main => [6, 7],
            Self::Stage => [4, 7],
        }
    }
}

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

/// The place of one output while Options is open.
pub(crate) struct Place {
    which: Which,
    /// Empty before.
    fields: Vec<Entity<TextInput>>,
    /// The position counts, not the monitor.
    pub(crate) custom: bool,
    /// Its own, as the rows above it change with the monitors.
    pub(crate) custom_row: FocusHandle,
    /// What OK found, and in which field.
    pub(crate) wrong: Option<(Msg, usize)>,
    pub(crate) scroll: ScrollHandle,
    /// The item of the page that has the keyboard.
    focused: Option<usize>,
}

impl Place {
    fn new(which: Which, cx: &mut Context<Operator>) -> Self {
        Self {
            which,
            fields: Vec::new(),
            custom: false,
            custom_row: cx.focus_handle().tab_index(FIELDS_TAB - 1).tab_stop(true),
            wrong: None,
            scroll: ScrollHandle::new(),
            focused: None,
        }
    }

    fn close(&mut self) {
        self.fields.clear();
        self.wrong = None;
        // From the top the next time.
        self.scroll = ScrollHandle::new();
    }

    fn begin(&mut self, place: Option<OutputPlace>, margins: Margins, cx: &mut Context<Operator>) {
        self.custom = place.is_some();
        let place = place.map_or([0; MARGINS], numbers);
        let margins = output_place::sides(margins).map(i64::from);
        for (at, number) in place.into_iter().chain(margins).enumerate() {
            let (ids, _, name) = FIELDS[at];
            self.fields.push(cx.new(|cx| {
                let tab = FIELDS_TAB + at as isize;
                let mut field = TextInput::new(&number.to_string(), false, 12, tab, cx)
                    .expect("a number is one short line");
                field.set_accessible(ids[self.which as usize], t!(name));
                field
            }));
        }
    }

    /// The position, unless a monitor is chosen, and the margins; or what is
    /// wrong and in which field.
    fn typed(&self, cx: &App) -> Result<(Option<OutputPlace>, Margins), (Msg, usize)> {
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
        Ok((place, output_place::margins(sides).unwrap_or_default()))
    }

    #[cfg(test)]
    pub(crate) fn probe(&self, id: &str, cx: &App) -> String {
        let at = FIELDS.iter().position(|(ids, ..)| ids.contains(&id));
        self.fields[at.unwrap()].read(cx).text().to_owned()
    }

    /// `None` when a number cannot be used, or before the settings are loaded.
    fn drafted(&self, cx: &App) -> Option<(Option<OutputPlace>, Margins)> {
        let begun = !self.fields.is_empty();
        begun.then(|| self.typed(cx).ok()).flatten()
    }
}

pub(crate) struct OutputOptions {
    places: [Place; 2],
    start: bool,
    start_row: FocusHandle,
}

impl OutputOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        Self {
            places: Which::ALL.map(|which| Place::new(which, cx)),
            start: false,
            start_row: cx.focus_handle().tab_index(START_TAB).tab_stop(true),
        }
    }

    pub(crate) fn of(&self, which: Which) -> &Place {
        &self.places[which as usize]
    }

    pub(crate) fn of_mut(&mut self, which: Which) -> &mut Place {
        &mut self.places[which as usize]
    }

    pub(crate) fn close(&mut self) {
        self.places.iter_mut().for_each(Place::close);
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
        Some(output_place::inside(self.current.screen_margins, place.extent()).1)
    }

    /// The custom position is known to be on no monitor.
    fn hidden(&self, place: OutputPlace) -> bool {
        let monitors = self.monitors.as_deref();
        monitors.is_some_and(|list| !list.is_empty() && place.monitor(list).is_none())
    }

    /// The stored position of this output is on no monitor.
    pub(super) fn output_hidden(&self, which: Which) -> bool {
        self.stored_place(which)
            .is_some_and(|place| self.hidden(place))
    }

    fn stored_place(&self, which: Which) -> Option<OutputPlace> {
        match which {
            Which::Main => self.current.output_place,
            Which::Stage => self.current.stage.place,
        }
    }
}

impl Operator {
    /// Starts from the stored places and margins.
    pub(super) fn begin_output(&mut self, cx: &mut Context<Self>) {
        self.settings.output.close();
        if !self.settings.loaded {
            return;
        }
        let current = &self.settings.current;
        let output = &mut self.settings.output;
        output.start = current.live_on_start;
        let [main, stage] = &mut output.places;
        main.begin(current.output_place, current.screen_margins, cx);
        stage.begin(current.stage.place, current.stage.margins, cx);
    }

    pub(super) fn drafted_output(&self, cx: &App) -> Option<Draft> {
        let output = &self.settings.output;
        let drafted = output.of(Which::Main).drafted(cx);
        drafted.map(|(place, margins)| Draft {
            place,
            margins,
            start: output.start,
        })
    }

    /// Takes what was typed over into the draft of Foldback.
    pub(super) fn draft_stage_place(&mut self, cx: &App) {
        let drafted = self.settings.output.of(Which::Stage).drafted(cx);
        let stored = self.settings.stored_place(Which::Stage);
        // While Foldback is off nobody checked it.
        let nowhere = |place| self.settings.hidden(place) && Some(place) != stored;
        let drafted = drafted.filter(|(place, _)| !place.is_some_and(nowhere));
        if let Some((place, margins)) = drafted {
            self.edit_stage_draft(|draft| (draft.place, draft.margins) = (place, margins));
        }
    }

    /// Before OK: goes to the first number that cannot be used and says why.
    pub(crate) fn check_output(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        Which::ALL
            .into_iter()
            .all(|which| self.check_place(which, window, cx))
    }

    fn check_place(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.settings.output.of_mut(which).wrong = None;
        let output = self.settings.output.of(which);
        // Nobody can correct a number of Foldback while it is off.
        let off = which == Which::Stage && !self.stage.draft.as_ref().is_some_and(|d| d.enabled);
        if output.fields.is_empty() || off {
            return true;
        }
        let (message, at) = match output.typed(cx) {
            Err(wrong) => wrong,
            Ok((place, margins)) => {
                let hidden = place.filter(|place| self.settings.hidden(*place));
                let place = place.or_else(|| self.drafted_monitor(which, cx).map(OutputPlace::of));
                let small = place.and_then(|place| {
                    let inside = output_place::inside(margins, place.extent()).1;
                    let small =
                        |is: Extent| [is.width < MIN_EXTENT.width, is.height < MIN_EXTENT.height];
                    // The number that is the reason: a side of its own, or a margin.
                    let [width, height] = small(place.extent()).map(|small| small && output.custom);
                    match small(inside) {
                        [false, false] => None,
                        _ if width => Some(WIDTH),
                        _ if height => Some(WIDTH + 1),
                        [true, _] => Some(MARGINS),
                        _ => Some(MARGINS + 1),
                    }
                });
                match (which, small) {
                    (Which::Stage, Some(at)) => (Msg::FoldbackSmall, at),
                    // One that was stored stays: its monitor may come back.
                    _ if hidden.is_none() || hidden == self.settings.stored_place(which) => {
                        return true;
                    }
                    (Which::Main, _) => (Msg::PlaceNowhere, 0),
                    (Which::Stage, None) => (Msg::FoldbackNowhere, 0),
                }
            }
        };
        match which {
            Which::Main => {
                self.select_options_section(OptionsSection::MainOutput);
                self.settings.song.tab = OptionsTab::General;
            }
            Which::Stage => {
                self.select_options_section(OptionsSection::Foldback);
                self.settings.clocks.shown = false;
            }
        }
        let output = self.settings.output.of_mut(which);
        output.wrong = Some((message, at));
        output.scroll.scroll_to_item(which.items()[at / MARGINS]);
        let field = output.fields[at].clone();
        field.update(cx, |field, cx| field.select_all(cx));
        field.read(cx).focus_handle(cx).focus(window, cx);
        false
    }

    /// Tab goes on below what fits.
    pub(crate) fn reveal_output(&mut self, window: &Window, cx: &App) {
        let any = |handles: &[FocusHandle]| handles.iter().any(|at| at.is_focused(window));
        let typing = |field: &Entity<TextInput>| field.read(cx).focus_handle(cx).is_focused(window);
        for which in Which::ALL {
            let settings = &self.settings;
            let output = settings.output.of(which);
            let [position, margins] = which.items();
            let field = output.fields.iter().position(typing);
            let focused = if let Some(at) = field {
                Some([position, margins][at / MARGINS])
            } else if output.custom_row.is_focused(window) {
                Some(position - 1)
            } else {
                match which {
                    Which::Main if any(&settings.language_rows) => Some(LANGUAGE_ITEM),
                    Which::Main if any(&settings.rows) => Some(position - 1),
                    Which::Main => settings.fonts.default_focused(window).then_some(FONT_ITEM),
                    Which::Stage => self.stage.focused_item(window),
                }
            };
            let output = self.settings.output.of_mut(which);
            if let Some(item) = focused.filter(|_| focused != output.focused)
                && window.last_input_was_keyboard()
            {
                output.scroll.scroll_to_item(item);
            }
            output.focused = focused;
        }
    }

    /// The monitor an output is on by what is chosen so far, without a position.
    fn drafted_monitor(&self, which: Which, cx: &App) -> Option<&MonitorInfo> {
        let settings = &self.settings;
        let audience = settings.draft.as_ref().and_then(Option::as_deref);
        match which {
            Which::Main => settings.monitor_of(audience),
            Which::Stage => {
                let stage = self.stage.draft.as_ref()?.monitor.as_deref();
                let place = settings.output.of(Which::Main).drafted(cx);
                let place = place.and_then(|(place, _)| place);
                settings::stage_monitor(stage, audience, place, settings.monitors.as_deref()?)
            }
        }
    }

    /// Starts from where the output is with the chosen monitor.
    pub(crate) fn choose_place(&mut self, which: Which, cx: &mut Context<Self>) {
        let output = self.settings.output.of(which);
        if output.custom || output.fields.is_empty() {
            return;
        }
        let monitor = self.drafted_monitor(which, cx);
        let place = monitor.map(|monitor| numbers(OutputPlace::of(monitor)));
        // Without a monitor for the stage it would begin over Sela: OK asks.
        let place = place.or((which == Which::Main).then_some([0, 0, 1920, 1080]));
        let place = place.map(|numbers| numbers.map(|number| number.to_string()));
        for (field, number) in output.fields.iter().zip(place.unwrap_or_default()) {
            field.update(cx, |field, cx| {
                let _ = field.set_text(&number, cx);
            });
        }
        self.settings.output.of_mut(which).custom = true;
    }

    /// The arrows of a number.
    fn step_output(
        &mut self,
        (which, at): (Which, usize),
        up: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let output = self.settings.output.of_mut(which);
        let Some(field) = output.fields.get(at).cloned() else {
            return;
        };
        output.wrong = None;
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

    pub(crate) fn send_stage_margins(&mut self) {
        if let Some(output) = &mut self.stage.output {
            output.set_margins(self.settings.current.stage.margins);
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
        which: Which,
        fields: std::ops::Range<usize>,
        fixed: Option<[SharedString; MARGINS]>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let cells = fields.clone().filter_map(|at| {
            let (ids, caption, name) = FIELDS[at];
            let id = ids[which as usize];
            let field = self.settings.output.of(which).fields.get(at)?;
            let value = match &fixed {
                Some(numbers) => {
                    let text = numbers[at - fields.start].clone();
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
                        this.step_output((which, at), up, window, cx);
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

    /// Output Position, to be under the monitors, and Screen Margins. Without
    /// `enabled` they can only be read.
    pub(crate) fn output_fields(
        &self,
        which: Which,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> [gpui::Div; 2] {
        let output = self.settings.output.of(which);
        let custom = output.custom;
        let as_typed = |first: usize| {
            let field = |at: usize| output.fields.get(first + at);
            std::array::from_fn(|at| match field(at) {
                Some(field) => field.read(cx).text().to_owned().into(),
                None => SharedString::default(),
            })
        };
        let monitor = self.drafted_monitor(which, cx);
        let there = monitor.map(|monitor| numbers(OutputPlace::of(monitor)));
        let there = there.map(|numbers| numbers.map(|n| SharedString::from(n.to_string())));
        let fixed = match custom {
            true => (!enabled).then(|| as_typed(0)),
            false => there,
        };
        let margins = (!enabled).then(|| as_typed(MARGINS));
        let part = |heading, hint, row, wrong: Option<Msg>| {
            div()
                .mt_4()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .when(!enabled, |d| d.text_color(rgb(DISABLED)))
                        .child(t!(heading)),
                )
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
            let here = output.wrong.filter(|(_, at)| (*at >= MARGINS) == margins);
            here.map(|(message, _)| message)
        };
        let place = if custom || fixed.is_some() {
            let row = self.output_row(which, 0..MARGINS, fixed, cx);
            let (heading, hint) = (Msg::OutputPositionHeading, Msg::OutputPositionHint);
            part(heading, hint, row, wrong(false))
        } else {
            div()
        };
        let row = self.output_row(which, MARGINS..FIELDS.len(), margins, cx);
        let (heading, hint) = (Msg::ScreenMarginsHeading, Msg::ScreenMarginsHint);
        [place, part(heading, hint, row, wrong(true))]
    }
}
