//! Options › Service Intervals (M3-05, EW8-OBS-097): one row per service with
//! its day, start and stop time and an X, and Add Service Interval below them.

use super::super::controls::{
    DropDown, DropDownEvent, DropDowns, drop_down, drop_down_row, mark_disabled, push_button,
};
use super::*;
use crate::{text_input, ui::icons};
use gpui::ScrollHandle;
use sela::{
    clocks::{DAY, spelled, time_of_day},
    services::{DAYS, MAX_SERVICES, Service},
};
use std::sync::LazyLock;

/// Tab stops per row: day, start, stop and X.
const STOPS: isize = 4;
const SERVICES_TAB: isize = DIALOG_TAB_INDEX - STOPS * MAX_SERVICES as isize - 1;
const DAY_W: f32 = 116.;
const TIME_W: f32 = 112.;
const ARROW_W: f32 = 18.;

const DAY_NAMES: [Msg; 7] = [
    Msg::DayMonday,
    Msg::DayTuesday,
    Msg::DayWednesday,
    Msg::DayThursday,
    Msg::DayFriday,
    Msg::DaySaturday,
    Msg::DaySunday,
];

/// What EW's Add puts in: Sunday from 10 to 12.
const NEW: Service = Service {
    day: DAYS[6],
    start: 10 * 3600,
    stop: 12 * 3600,
};

/// Accessibility ids of the times; `TextInput` keeps a static one.
static TIME_IDS: LazyLock<Vec<[String; 2]>> = LazyLock::new(|| {
    (0..MAX_SERVICES)
        .map(|row| ["start", "stop"].map(|name| format!("service-{name}-{row}")))
        .collect()
});

struct Row {
    /// Place in `DAYS`.
    day: usize,
    /// Start and stop.
    times: [Entity<TextInput>; 2],
    pick: FocusHandle,
    remove: FocusHandle,
}

pub(crate) struct ServiceOptions {
    /// Being edited while Options is open.
    rows: Vec<Row>,
    /// Whose list of days is open.
    lists: DropDowns<usize>,
    add: FocusHandle,
    scroll: ScrollHandle,
}

impl ServiceOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        Self {
            rows: Vec::new(),
            lists: DropDowns::default(),
            add: cx
                .focus_handle()
                .tab_index(DIALOG_TAB_INDEX - 1)
                .tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }

    fn push(&mut self, service: Service, cx: &mut App) {
        let time = |second, cx: &mut App| {
            cx.new(|cx| {
                TextInput::new(&spelled(second), false, 32, SERVICES_TAB, cx)
                    .expect("a time is one short line")
            })
        };
        self.rows.push(Row {
            day: service.day.num_days_from_monday() as usize,
            times: [time(service.start, cx), time(service.stop, cx)],
            pick: cx.focus_handle().tab_stop(true),
            remove: cx.focus_handle().tab_stop(true),
        });
        self.number(cx);
    }

    /// Gives every row the tab stops and ids of its place.
    fn number(&mut self, cx: &mut App) {
        for (at, row) in self.rows.iter_mut().enumerate() {
            let tab = SERVICES_TAB + at as isize * STOPS;
            row.pick = row.pick.clone().tab_index(tab);
            row.remove = row.remove.clone().tab_index(tab + 3);
            let names = [Msg::ServiceStart, Msg::ServiceStop];
            for (stop, time) in row.times.iter().enumerate() {
                time.update(cx, |time, _| {
                    time.set_tab_index(tab + 1 + stop as isize);
                    time.set_accessible(&TIME_IDS[at][stop], t!(names[stop]));
                });
            }
        }
    }

    /// The services as typed, or what is wrong and the field to blame.
    fn typed(&self, cx: &App) -> Result<Vec<Service>, (Msg, usize, Entity<TextInput>)> {
        let mut services = Vec::new();
        for (at, row) in self.rows.iter().enumerate() {
            let mut seconds = [0; 2];
            for (second, time) in seconds.iter_mut().zip(&row.times) {
                *second = time_of_day(time.read(cx).text())
                    .ok_or_else(|| (Msg::TokenTimeBad, at, time.clone()))?;
            }
            let [start, stop] = seconds;
            if start == stop {
                return Err((Msg::ServiceSame, at, row.times[1].clone()));
            }
            let day = DAYS[row.day];
            services.push(Service { day, start, stop });
        }
        Ok(services)
    }

    pub(crate) fn close(&mut self) {
        self.rows.clear();
        self.lists = DropDowns::default();
    }
}

/// `second` with its hours, minutes or seconds (`part` 0 to 2) one on or back.
fn stepped(second: u32, part: usize, up: bool) -> u32 {
    let by = [3600, 60, 1][part];
    (second + if up { by } else { DAY - by }) % DAY
}

#[cfg(test)]
impl Operator {
    pub(crate) fn service_time_text(&self, id: &str, cx: &App) -> Option<String> {
        let rows = self
            .settings
            .services
            .rows
            .iter()
            .flat_map(|row| &row.times);
        let mut times = rows.map(|time| time.read(cx));
        let time = times.find(|time| time.accessible().is_some_and(|(known, _)| known == id));
        time.map(|time| time.text().to_owned())
    }
}

impl Operator {
    /// Starts from the stored services.
    pub(super) fn begin_services(&mut self, cx: &mut Context<Self>) {
        self.settings.services.close();
        for service in self.settings.current.services.clone() {
            self.settings.services.push(service, cx);
        }
    }

    /// What OK stores; `None` when a time makes no sense.
    pub(super) fn drafted_services(&self, cx: &App) -> Option<Vec<Service>> {
        self.settings.services.typed(cx).ok()
    }

    /// Before OK: goes to the first time that makes no sense and says so.
    pub(crate) fn check_services(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Err((message, row, field)) = self.settings.services.typed(cx) else {
            return true;
        };
        self.select_options_section(OptionsSection::ServiceIntervals);
        self.settings.services.scroll.scroll_to_item(row);
        field.read(cx).focus_handle(cx).focus(window, cx);
        self.dialog_message = Some(t!(message).into());
        false
    }

    /// Esc and Cancel close an open list of days first. True when they did.
    pub(crate) fn close_service_list(&mut self) -> bool {
        self.settings.services.lists.open.take().is_some()
    }

    fn add_service(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = &mut self.settings.services;
        if !self.settings.loaded || options.rows.len() == MAX_SERVICES {
            return;
        }
        options.push(NEW, cx);
        let last = options.rows.len() - 1;
        options.scroll.scroll_to_item(last);
        options.rows[last].pick.focus(window, cx);
        self.dialog_message = None;
    }

    fn remove_service(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let options = &mut self.settings.services;
        if row >= options.rows.len() {
            return;
        }
        options.rows.remove(row);
        options.lists.open = None;
        options.number(cx);
        // On the X that took its place, so several can go one after another.
        let next = options.rows.get(row).or(options.rows.last());
        let next = next.map_or(&options.add, |row| &row.remove).clone();
        next.focus(window, cx);
        self.dialog_message = None;
    }

    /// The arrows of a time change the part the cursor is in.
    fn step_service(
        &mut self,
        (row, stop): (usize, usize),
        up: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.settings.services.rows.get(row) else {
            return;
        };
        let time = row.times[stop].clone();
        time.update(cx, |time, cx| {
            let Some(second) = time_of_day(time.text()) else {
                return;
            };
            let before = &time.text()[..time.selection().start];
            let part = before.matches([':', '.']).count().min(2);
            let next = spelled(stepped(second, part, up));
            if time.set_text(&next, cx).is_ok() {
                time.set_cursor(3 * part, cx);
            }
        });
        time.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn service_day(
        &self,
        at: usize,
        row: &Row,
        lists: &DropDowns<usize>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let choose = move |this: &mut Self, day: usize| {
            if let Some(row) = this.settings.services.rows.get_mut(at) {
                row.day = day;
            }
        };
        let list = (lists.open == Some(at)).then(|| {
            let rows = DAY_NAMES.iter().enumerate().map(|(day, name)| {
                let press = move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                    choose(this, day);
                    this.settings.services.lists.open = None;
                };
                let id = format!("service-day-{at}-{day}");
                drop_down_row(id, t!(*name), day == row.day, press, cx)
            });
            div().children(rows).into_any_element()
        });
        let spec = DropDown {
            id: format!("service-day-{at}"),
            name: t!(Msg::ServiceDay),
            value: t!(DAY_NAMES[row.day]).into(),
            face: None,
            width: DAY_W,
            enabled: true,
            focus: &row.pick,
            list,
        };
        let day = row.day;
        let on = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| match event {
            DropDownEvent::Step(true) => choose(this, (day + 1).min(DAYS.len() - 1)),
            DropDownEvent::Step(false) => choose(this, day.saturating_sub(1)),
            event => this.settings.services.lists.handle(at, event),
        };
        drop_down(spec, on, cx)
    }

    /// A time with the two arrows EW has beside it; the arrow keys do the same.
    fn service_time(
        &self,
        place: (usize, usize),
        time: &Entity<TextInput>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let (row, stop) = place;
        let name = t!([Msg::ServiceStart, Msg::ServiceStop][stop]);
        let arrow = |up: bool, cx: &mut Context<Self>| {
            let (step, label, icon) = if up {
                ("up", t!(Msg::OptionsMore, name = name), icons::CHEVRON_UP)
            } else {
                let label = t!(Msg::OptionsLess, name = name);
                ("down", label, icons::CHEVRON_DOWN)
            };
            let id = format!("{}-{step}", TIME_IDS[row][stop]);
            let selector = id.clone();
            div()
                .id(SharedString::from(id.clone()))
                .debug_selector(move || selector)
                .role(Role::Button)
                .aria_label(label)
                .accessibility_id(id)
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(RADIUS_SMALL))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(HOVER)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.step_service(place, up, window, cx);
                }))
                .child(icons::icon(icon, MUTED).size(px(10.)))
        };
        div()
            .w(px(TIME_W))
            .flex_shrink_0()
            .flex()
            .capture_action(cx.listener(move |this, _: &text_input::Up, window, cx| {
                cx.stop_propagation();
                this.step_service(place, true, window, cx);
            }))
            .capture_action(cx.listener(move |this, _: &text_input::Down, window, cx| {
                cx.stop_propagation();
                this.step_service(place, false, window, cx);
            }))
            .child(div().flex_1().min_w_0().child(time.clone()))
            .child(
                div()
                    .w(px(ARROW_W))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .child(arrow(true, cx))
                    .child(arrow(false, cx)),
            )
    }

    pub(super) fn services_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = &self.settings.services;
        let loaded = self.settings.loaded;
        let column = |width: f32, name: Msg| {
            div()
                .w(px(width))
                .flex_shrink_0()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(t!(name))
        };
        let head = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .px_2()
            .h(px(CONTROL_H))
            .bg(rgb(CHROME))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(column(DAY_W, Msg::ServiceDay))
            .child(column(TIME_W, Msg::ServiceStart))
            .child(column(TIME_W, Msg::ServiceStop));
        let mut rows = Vec::new();
        for (at, row) in options.rows.iter().enumerate() {
            let label = t!(Msg::ServiceRemove);
            let remove = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.remove_service(at, window, cx);
            };
            rows.push(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(self.service_day(at, row, &options.lists, cx))
                    .child(self.service_time((at, 0), &row.times[0], cx))
                    .child(self.service_time((at, 1), &row.times[1], cx))
                    .child(
                        push_button(
                            format!("service-remove-{at}"),
                            label,
                            &row.remove,
                            None,
                            remove,
                            cx,
                        )
                        .w(px(CONTROL_H))
                        .border_color(rgb(FIELD))
                        .text_color(rgb(MUTED))
                        .child("\u{2715}"),
                    ),
            );
        }
        let empty = (loaded && rows.is_empty()).then(|| {
            div()
                .debug_selector(|| "services-none".into())
                .text_color(rgb(MUTED))
                .child(t!(Msg::ServicesNone))
        });
        let full = !loaded || options.rows.len() == MAX_SERVICES;
        let add = t!(Msg::ServiceAdd);
        let add = push_button(
            "service-add",
            add,
            &options.add,
            None,
            Self::add_service,
            cx,
        )
        .min_w(px(72.))
        .when(full, |d| d.text_color(rgb(DISABLED)))
        .child(add);
        div()
            .debug_selector(|| "options-services-page".into())
            .size_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::ServicesHeading)),
            )
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::ServicesHint)),
            )
            .child(
                div()
                    .mt_1()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(FIELD))
                    .overflow_hidden()
                    .child(head)
                    .child(
                        div()
                            .id("services-list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&options.scroll)
                            .p_2()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(rows)
                            .children(empty),
                    ),
            )
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("services-message")
                    .debug_selector(|| "services-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("services-message")
                    .flex_shrink_0()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(ERROR))
                    .child(message)
            }))
            .child(div().flex().flex_shrink_0().justify_end().child(if full {
                mark_disabled(add)
            } else {
                add
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_steps_by_its_part_and_wraps_at_midnight() {
        assert_eq!(stepped(36_000, 0, true), 39_600);
        assert_eq!(stepped(36_000, 1, false), 35_940);
        assert_eq!(stepped(0, 2, false), DAY - 1);
        assert_eq!(stepped(23 * 3600 + 60, 0, true), 60);
    }
}
