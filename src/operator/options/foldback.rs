//! Options › Foldback › Alerts and Clocks (M3-05, EW8-OBS-097): the clock and
//! the service interval of the stage. Their fonts and background colors, and
//! the message alerts of the same page, are not built yet.

use super::super::controls::{DropDown, DropDownEvent, DropDowns, drop_down, drop_down_row};
use super::song::TAB_HEADER_INDEX;
use super::*;
use sela::{
    alerts::Corner,
    clocks::{self, CLOCKS, Format},
    settings::StageSettings,
};

const CLOCKS_TAB: isize = 820;
const LABEL_W: f32 = 150.;
const PICK_W: f32 = 200.;

const CORNERS: [Msg; 4] = [
    Msg::AlertTopLeft,
    Msg::AlertTopRight,
    Msg::AlertBottomLeft,
    Msg::AlertBottomRight,
];
/// EW's order on this page.
const FORMATS: [Format; 4] = [
    Format::HoursMinutesLastSeconds,
    Format::HoursMinutesSeconds,
    Format::HoursMinutes,
    Format::MinutesSeconds,
];

/// The drop-downs, by distance from `CLOCKS_TAB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    ClockCorner = 1,
    ClockFormat = 2,
    ServiceCorner = 5,
    ServiceFormat = 6,
}

const CLOCK: usize = 0;
const PATTERN: usize = 3;
const SERVICE: usize = 4;
const OVERRUN: usize = 7;

pub(crate) struct ClockOptions {
    /// This tab of Foldback is shown, not General.
    pub(crate) shown: bool,
    tabs: [FocusHandle; 2],
    focus: [FocusHandle; 8],
    lists: DropDowns<Pick>,
    /// The format is in `pattern`.
    custom: bool,
    pattern: Entity<TextInput>,
}

impl ClockOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let stop = |index: isize, cx: &mut Context<Operator>| {
            cx.focus_handle().tab_index(index).tab_stop(true)
        };
        Self {
            shown: false,
            tabs: [0, 1].map(|at| stop(TAB_HEADER_INDEX + at, cx)),
            focus: std::array::from_fn(|at| stop(CLOCKS_TAB + at as isize, cx)),
            lists: DropDowns::default(),
            custom: false,
            pattern: cx.new(|cx| {
                TextInput::new("", false, 256, CLOCKS_TAB + PATTERN as isize, cx)
                    .expect("empty text is valid")
            }),
        }
    }
}

impl Pick {
    /// How many choices it has, and which one is current.
    fn choice(self, options: &ClockOptions, draft: &StageSettings) -> (usize, usize) {
        match self {
            Self::ClockCorner => (4, draft.clock_corner as usize),
            Self::ServiceCorner => (4, draft.service_corner as usize),
            Self::ClockFormat => {
                let known = CLOCKS.iter().position(|known| *known == draft.clock_format);
                let known = known.filter(|_| !options.custom);
                (CLOCKS.len() + 1, known.unwrap_or(CLOCKS.len()))
            }
            Self::ServiceFormat => {
                let at = FORMATS.iter().position(|f| *f == draft.service_format);
                (FORMATS.len(), at.unwrap_or_default())
            }
        }
    }

    fn label(self, choice: usize) -> SharedString {
        match self {
            Self::ClockCorner | Self::ServiceCorner => t!(CORNERS[choice]).into(),
            Self::ClockFormat => match CLOCKS.get(choice) {
                Some(known) => (*known).into(),
                None => t!(Msg::TokenCustom).into(),
            },
            Self::ServiceFormat => FORMATS[choice].name().into(),
        }
    }
}

impl Operator {
    pub(super) fn begin_clocks(&mut self, cx: &mut Context<Self>) {
        let format = self.settings.current.stage.clock_format.clone();
        let options = &mut self.settings.clocks;
        options.shown = false;
        options.lists = DropDowns::default();
        options.custom = !CLOCKS.contains(&format.as_str());
        options.pattern.update(cx, |input, cx| {
            let _ = input.set_text(&format, cx);
        });
    }

    /// Before OK: takes the custom format over, or goes to it and says why not.
    pub(crate) fn check_clock(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.settings.clocks.custom {
            return true;
        }
        let field = self.settings.clocks.pattern.clone();
        let format = field.read(cx).text().trim().to_owned();
        if clocks::is_pattern(&format) {
            self.edit_stage_draft(|draft| draft.clock_format = format);
            return true;
        }
        self.select_options_section(OptionsSection::Foldback);
        self.settings.clocks.shown = true;
        field.read(cx).focus_handle(cx).focus(window, cx);
        self.dialog_message = Some(t!(Msg::TokenPatternBad).into());
        false
    }

    /// Esc and Cancel close an open list first. True when they did.
    pub(crate) fn close_clock_list(&mut self) -> bool {
        self.settings.clocks.lists.open.take().is_some()
    }

    pub(super) fn foldback_tabs(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let options = &self.settings.clocks;
        FOLDBACK_TABS
            .iter()
            .map(|&(msg, slug, available)| {
                if !available {
                    return dead_tab(msg, slug);
                }
                let clocks = slug == "alerts-clocks";
                let choose = move |this: &mut Self| {
                    this.settings.clocks.shown = clocks;
                };
                let focus = &options.tabs[usize::from(clocks)];
                self.page_tab(msg, slug, options.shown == clocks, focus, choose, cx)
            })
            .collect()
    }

    fn choose_clock(&mut self, pick: Pick, choice: usize) {
        let formats = CLOCKS.get(choice).map(|known| (*known).to_owned());
        if pick == Pick::ClockFormat {
            self.settings.clocks.custom = formats.is_none();
        }
        self.dialog_message = None;
        self.edit_stage_draft(|draft| {
            // Each corner holds one of them, so they change places.
            let corners = match pick {
                Pick::ClockCorner => Some((&mut draft.clock_corner, &mut draft.service_corner)),
                Pick::ServiceCorner => Some((&mut draft.service_corner, &mut draft.clock_corner)),
                _ => None,
            };
            if let Some((own, other)) = corners {
                let new = Corner::ALL[choice];
                if *other == new {
                    *other = *own;
                }
                *own = new;
            }
            match pick {
                Pick::ClockFormat => draft.clock_format = formats.unwrap_or_default(),
                Pick::ServiceFormat => draft.service_format = FORMATS[choice],
                _ => {}
            }
        });
    }

    fn clock_pick(
        &self,
        pick: Pick,
        id: &'static str,
        name: Msg,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let options = &self.settings.clocks;
        let draft = self.stage.draft.clone().unwrap_or_default();
        let (count, at) = pick.choice(options, &draft);
        let list = (options.lists.open == Some(pick)).then(|| {
            let rows = (0..count).map(|choice| {
                let choose = move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                    this.choose_clock(pick, choice);
                    this.settings.clocks.lists.open = None;
                };
                let label = pick.label(choice);
                drop_down_row(format!("{id}-{choice}"), label, choice == at, choose, cx)
            });
            div().children(rows).into_any_element()
        });
        let spec = DropDown {
            id: id.into(),
            name: t!(name),
            value: pick.label(at),
            face: None,
            width: PICK_W,
            enabled,
            focus: &options.focus[pick as usize],
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| match event {
            DropDownEvent::Step(true) => this.choose_clock(pick, (at + 1).min(count - 1)),
            DropDownEvent::Step(false) => this.choose_clock(pick, at.saturating_sub(1)),
            event => this.settings.clocks.lists.handle(pick, event),
        };
        let field = drop_down(spec, on, cx);
        labeled(name, enabled, field)
    }

    pub(super) fn clocks_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let draft = self.stage.draft.clone().unwrap_or_default();
        let options = &self.settings.clocks;
        let output = draft.enabled && self.settings.loaded;
        let (clock, service) = (output && draft.clock, output && draft.service);
        options.pattern.update(cx, |input, _| {
            input.set_accessible("options-clock-pattern", t!(Msg::TokenPattern));
            input.set_read_only(!clock);
        });
        let heading = |msg: Msg| {
            div()
                .font_weight(FontWeight::MEDIUM)
                .when(!output, |d| d.text_color(rgb(DISABLED)))
                .child(t!(msg))
        };
        let flip =
            |edit: fn(&mut StageSettings)| move |this: &mut Self| this.edit_stage_draft(edit);
        let no_service = draft.service && self.drafted_services(cx).is_some_and(|s| s.is_empty());
        let note = |text: String, color: Color, id: &'static str| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .role(Role::Label)
                // AccessKit names a Label node by its value.
                .aria_label(text.clone())
                .aria_value(text.clone())
                .accessibility_id(id)
                .pl_2()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(color))
                .child(text)
        };
        div()
            .debug_selector(|| "options-clocks-page".into())
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(
                (!draft.enabled)
                    .then(|| note(t!(Msg::ClocksOff).into(), MUTED, "options-clocks-off")),
            )
            .child(heading(Msg::ClocksHeading))
            .child(self.option_check(
                "options-stage-clock",
                t!(Msg::ClocksEnable),
                (draft.clock, output),
                &options.focus[CLOCK],
                flip(|draft| draft.clock = !draft.clock),
                cx,
            ))
            .child(self.clock_pick(
                Pick::ClockCorner,
                "options-clock-corner",
                Msg::OptionsAlertPlace,
                clock,
                cx,
            ))
            .child(self.clock_pick(
                Pick::ClockFormat,
                "options-clock-format",
                Msg::TokenFormat,
                clock,
                cx,
            ))
            .children(options.custom.then(|| {
                let field = div()
                    .debug_selector(|| "options-clock-pattern-row".into())
                    .w(px(PICK_W))
                    .child(options.pattern.clone());
                labeled(Msg::TokenPattern, clock, field.into_any_element())
            }))
            .children(
                self.dialog_message
                    .clone()
                    .map(|message| note(message, ERROR, "options-clocks-message")),
            )
            .child(heading(Msg::StageServiceHeading).mt_2())
            .child(self.option_check(
                "options-stage-service",
                t!(Msg::StageServiceEnable),
                (draft.service, output),
                &options.focus[SERVICE],
                flip(|draft| draft.service = !draft.service),
                cx,
            ))
            .children((output && no_service).then(|| {
                note(
                    t!(Msg::TokenNoServices).into(),
                    WARNING,
                    "options-clocks-no-service",
                )
            }))
            .child(self.clock_pick(
                Pick::ServiceCorner,
                "options-service-corner",
                Msg::OptionsAlertPlace,
                service,
                cx,
            ))
            .child(self.clock_pick(
                Pick::ServiceFormat,
                "options-service-format",
                Msg::TokenFormat,
                service,
                cx,
            ))
            .child(self.option_check(
                "options-service-overrun",
                t!(Msg::TokenOverrun),
                (draft.service_overrun, service),
                &options.focus[OVERRUN],
                flip(|draft| draft.service_overrun = !draft.service_overrun),
                cx,
            ))
            .into_any_element()
    }
}

fn labeled(name: Msg, enabled: bool, field: gpui::AnyElement) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .pl_2()
        .child(
            div()
                .w(px(LABEL_W))
                .flex_shrink_0()
                .text_color(rgb(if enabled { MUTED } else { DISABLED }))
                .child(t!(name)),
        )
        .child(field)
        .into_any_element()
}
