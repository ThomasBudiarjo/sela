//! Options › Slide Labels (M1-16a, EW8-OBS-056, EW8-OBS-120): one row per label
//! with its name, two colors, key and an X, and Add Label below them.

use super::super::controls::{
    DropDown, DropDownEvent, DropDowns, chosen_color, color_choice, color_list, drop_down,
    drop_down_row, mark_disabled, push_button,
};
use super::*;
use crate::{
    SHIFTED,
    song_library::{row_kind, set_labels},
};
use gpui::ScrollHandle;
use sela::labels::{self, EMPTY, Label, Labels, MAX_LABELS, MAX_NAME, OTHER, SCRIPTURE};
use std::sync::LazyLock;

/// All stops of the page have one index: equal ones follow the order on the page.
const LABELS_TAB: isize = DIALOG_TAB_INDEX - 1;
const NAME_W: f32 = 146.;
const COLOR_W: f32 = 64.;
const KEY_W: f32 = 92.;
/// Colors and key of a row.
const FIELDS: [Field; 3] = [Field::Color(0), Field::Color(1), Field::Key];

/// Accessibility ids of the names; `TextInput` keeps a static one.
static NAME_IDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    let ids = (0..MAX_LABELS).map(|row| format!("label-name-{row}"));
    ids.collect()
});

#[derive(Clone, Copy, PartialEq)]
enum Field {
    /// Behind the label (0) and of its text (1), as in `Label::colors`.
    Color(usize),
    Key,
}

impl Field {
    fn id(self) -> &'static str {
        match self {
            Self::Color(0) => "label-fill",
            Self::Color(_) => "label-ink",
            Self::Key => "label-key",
        }
    }

    fn name(self) -> Msg {
        match self {
            Self::Color(0) => Msg::LabelFill,
            Self::Color(_) => Msg::LabelInk,
            Self::Key => Msg::LabelKey,
        }
    }

    /// How many choices it has, and that of `label`; the first is none.
    fn choice(self, label: &Label) -> (usize, usize) {
        match self {
            Self::Color(at) => color_choice(label.colors[at]),
            Self::Key => {
                let at = |key| ('a'..='z').position(|letter| letter == key);
                (27, label.key.and_then(at).map_or(0, |at| at + 1))
            }
        }
    }

    fn choose(self, label: &mut Label, choice: usize) {
        match self {
            Self::Color(at) => label.colors[at] = chosen_color(choice),
            Self::Key => label.key = choice.checked_sub(1).and_then(|at| ('a'..='z').nth(at)),
        }
    }
}

/// As it is pressed.
fn key_text(key: char) -> String {
    let letter = key.to_ascii_uppercase();
    match SHIFTED.contains(&key) {
        true => format!("Shift+{letter}"),
        false => letter.to_string(),
    }
}

struct Row {
    /// The name is that of the field `name`, when there is one.
    label: Label,
    /// The special rows have none.
    name: Option<Entity<TextInput>>,
    picks: [FocusHandle; 3],
    remove: FocusHandle,
}

pub(crate) struct LabelOptions {
    /// Being edited while Options is open.
    rows: Vec<Row>,
    /// Row and field whose list is open.
    lists: DropDowns<(usize, Field)>,
    add: FocusHandle,
    reset: FocusHandle,
    scroll: ScrollHandle,
    /// The row that has the keys.
    focused: Option<usize>,
}

impl LabelOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let stop =
            |cx: &mut Context<Operator>| cx.focus_handle().tab_index(LABELS_TAB).tab_stop(true);
        Self {
            rows: Vec::new(),
            lists: DropDowns::default(),
            add: stop(cx),
            reset: stop(cx),
            scroll: ScrollHandle::new(),
            focused: None,
        }
    }

    fn push(&mut self, label: Label, cx: &mut App) {
        let name = (!label.is_special()).then(|| {
            cx.new(|cx| {
                TextInput::new(&label.name, false, MAX_NAME, LABELS_TAB, cx)
                    .expect("a name is one short line")
            })
        });
        let stop = || cx.focus_handle().tab_index(LABELS_TAB).tab_stop(true);
        self.rows.push(Row {
            label,
            name,
            picks: [stop(), stop(), stop()],
            remove: stop(),
        });
    }

    fn fill(&mut self, labels: &Labels, cx: &mut App) {
        self.close();
        for label in labels.rows() {
            self.push(label.clone(), cx);
        }
    }

    /// The rows as edited, without those that have no name, or what is wrong and
    /// the row to blame.
    fn typed(&self, cx: &App) -> Result<Labels, (Msg, usize)> {
        let mut labels: Vec<Label> = Vec::new();
        for (at, row) in self.rows.iter().enumerate() {
            let mut label = row.label.clone();
            if let Some(name) = &row.name {
                label.name = name.read(cx).text().trim().to_owned();
                if label.name.is_empty() {
                    continue;
                }
                if !labels::name_ok(&label.name) {
                    return Err((Msg::LabelNameBad, at));
                }
                if labels
                    .iter()
                    .any(|known| labels::same_name(&known.name, &label.name))
                {
                    return Err((Msg::LabelNameTwice, at));
                }
            }
            labels.push(label);
        }
        Ok(Labels::new(labels))
    }

    pub(crate) fn close(&mut self) {
        self.rows.clear();
        self.lists = DropDowns::default();
        // From the top the next time.
        self.scroll = ScrollHandle::new();
    }
}

impl Operator {
    /// Starts from the stored table.
    pub(super) fn begin_labels(&mut self, cx: &mut Context<Self>) {
        self.settings.labels.close();
        if self.settings.loaded {
            self.settings.labels.fill(&self.settings.current.labels, cx);
        }
    }

    /// What OK stores; `None` when a name cannot be used.
    pub(super) fn drafted_labels(&self, cx: &App) -> Option<Labels> {
        self.settings.labels.typed(cx).ok()
    }

    /// Before OK: goes to the first name that cannot be used and says why.
    pub(crate) fn check_labels(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Err((message, at)) = self.settings.labels.typed(cx) else {
            return true;
        };
        self.select_options_section(OptionsSection::SlideLabels);
        let options = &self.settings.labels;
        options.scroll.scroll_to_item(at);
        if let Some(name) = &options.rows[at].name {
            name.read(cx).focus_handle(cx).focus(window, cx);
        }
        self.dialog_message = Some(t!(message).into());
        false
    }

    /// Colors and keys follow the stored table from now on.
    pub(super) fn use_labels(&mut self, cx: &mut Context<Self>) {
        let labels = &self.settings.current.labels;
        set_labels(labels.clone());
        crate::bind_label_keys(labels, cx);
        cx.refresh_windows();
    }

    /// Tab goes on below the rows that fit.
    pub(crate) fn reveal_label(&mut self, window: &Window, cx: &App) {
        let options = &mut self.settings.labels;
        let focused = options.rows.iter().position(|row| {
            let name = row.name.as_ref();
            name.is_some_and(|name| name.read(cx).focus_handle(cx).is_focused(window))
                || row.picks.iter().any(|pick| pick.is_focused(window))
                || row.remove.is_focused(window)
        });
        if let Some(at) = focused.filter(|_| focused != options.focused)
            && window.last_input_was_keyboard()
        {
            options.scroll.scroll_to_item(at);
        }
        options.focused = focused;
    }

    /// Esc and Cancel close an open list first. True when they did.
    pub(crate) fn close_label_list(&mut self) -> bool {
        self.settings.labels.lists.open.take().is_some()
    }

    fn add_label(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = &mut self.settings.labels;
        if !self.settings.loaded || options.rows.len() == MAX_LABELS {
            return;
        }
        options.push(Label::named(""), cx);
        options.scroll.scroll_to_bottom();
        let name = options.rows.last().and_then(|row| row.name.clone());
        if let Some(name) = name {
            name.read(cx).focus_handle(cx).focus(window, cx);
        }
        self.dialog_message = None;
    }

    fn remove_label(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let options = &mut self.settings.labels;
        if at >= options.rows.len() {
            return;
        }
        options.rows.remove(at);
        options.lists.open = None;
        // On the X that took its place, so several can go one after another.
        let next = options.rows.get(at).filter(|row| row.name.is_some());
        let next = next.map_or(&options.add, |row| &row.remove).clone();
        next.focus(window, cx);
        self.dialog_message = None;
    }

    fn reset_labels(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.settings.loaded {
            self.settings.labels.fill(&Labels::default(), cx);
            self.dialog_message = None;
        }
    }

    fn label_pick(
        &self,
        at: usize,
        place: usize,
        // With the name as it is typed.
        label: &Label,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let field = FIELDS[place];
        let (id, name) = (field.id(), t!(field.name()));
        let (count, now) = field.choice(label);
        let choose = move |this: &mut Self, choice: usize, _: &mut Context<Self>| {
            if let Some(row) = this.settings.labels.rows.get_mut(at) {
                field.choose(&mut row.label, choice);
            }
            this.settings.labels.lists.open = None;
        };
        let options = &self.settings.labels;
        let list = (options.lists.open == Some((at, field))).then(|| match field {
            Field::Color(_) => color_list(id, t!(Msg::TemplateAutomatic), now, choose, cx),
            Field::Key => key_list(id, now, choose, cx),
        });
        let (value, face) = match field {
            Field::Color(part) => {
                let value = match label.colors[part] {
                    Some([r, g, b]) => format!("#{r:02X}{g:02X}{b:02X}").into(),
                    None => t!(Msg::TemplateAutomatic).into(),
                };
                // What a label looks like, also where Sela chooses the color.
                let kind = row_kind(label);
                let color = [kind.border, kind.ink][part];
                let face = div()
                    .w(px(26.))
                    .h(px(14.))
                    .rounded(px(RADIUS_SMALL))
                    .border_1()
                    .border_color(rgb(FIELD_BORDER))
                    .bg(rgb(color));
                (value, Some(face.into_any_element()))
            }
            Field::Key => {
                let none = || t!(Msg::LabelNoKey).to_owned();
                (label.key.map_or_else(none, key_text).into(), None)
            }
        };
        let spec = DropDown {
            id: format!("{id}-row-{at}"),
            name,
            value,
            face,
            width: [COLOR_W, COLOR_W, KEY_W][place],
            enabled: self.settings.loaded,
            focus: &options.rows[at].picks[place],
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| match event {
            DropDownEvent::Step(down) => {
                if let Some(row) = this.settings.labels.rows.get_mut(at) {
                    let next = if down {
                        (now + 1).min(count - 1)
                    } else {
                        now.saturating_sub(1)
                    };
                    field.choose(&mut row.label, next);
                }
            }
            event => this.settings.labels.lists.handle((at, field), event),
        };
        drop_down(spec, on, cx)
    }

    pub(super) fn labels_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = &self.settings.labels;
        let loaded = self.settings.loaded;
        let column = |width: f32, name: Msg| {
            div()
                .w(px(width))
                .flex_shrink_0()
                .truncate()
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
            .child(column(NAME_W, Msg::LabelName))
            .child(column(COLOR_W, Msg::LabelFill))
            .child(column(COLOR_W, Msg::LabelInk))
            .child(column(KEY_W, Msg::LabelKey));
        let mut rows = Vec::new();
        for (at, row) in options.rows.iter().enumerate() {
            let mut label = row.label.clone();
            let name = match &row.name {
                Some(name) => {
                    label.name = name.read(cx).text().trim().to_owned();
                    name.update(cx, |name, _| {
                        name.set_accessible(&NAME_IDS[at], t!(Msg::LabelName));
                    });
                    name.clone().into_any_element()
                }
                None => {
                    let name = match label.name.as_str() {
                        EMPTY => Msg::LabelNone,
                        OTHER => Msg::LabelOther,
                        _ => Msg::LabelScripture,
                    };
                    let text = div().px_2().truncate().text_color(rgb(MUTED));
                    text.child(t!(name)).into_any_element()
                }
            };
            let named: SharedString = match label.name.as_str() {
                EMPTY => t!(Msg::LabelNone).into(),
                OTHER => t!(Msg::LabelOther).into(),
                SCRIPTURE => t!(Msg::LabelScripture).into(),
                name => name.to_owned().into(),
            };
            let remove = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.remove_label(at, window, cx);
            };
            rows.push(
                div()
                    .id(("label-row", at))
                    .role(Role::Group)
                    .aria_label(named)
                    // As high as the field of a name, also without one.
                    .min_h(px(38.))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .debug_selector(move || format!("label-row-{at}"))
                            .w(px(NAME_W))
                            .flex_shrink_0()
                            .child(name),
                    )
                    .children((0..FIELDS.len()).map(|place| self.label_pick(at, place, &label, cx)))
                    .children(row.name.is_some().then(|| {
                        push_button(
                            format!("label-remove-{at}"),
                            t!(Msg::LabelRemove),
                            &row.remove,
                            None,
                            remove,
                            cx,
                        )
                        .w(px(CONTROL_H))
                        .border_color(rgb(FIELD))
                        .text_color(rgb(MUTED))
                        .child("\u{2715}")
                    })),
            );
        }
        let full = !loaded || options.rows.len() == MAX_LABELS;
        let add = t!(Msg::LabelAdd);
        let add = push_button("label-add", add, &options.add, None, Self::add_label, cx)
            .when(full, |d| d.text_color(rgb(DISABLED)))
            .child(add);
        let reset = t!(Msg::PlaceReset);
        let reset = push_button(
            "label-reset",
            reset,
            &options.reset,
            None,
            Self::reset_labels,
            cx,
        )
        .when(!loaded, |d| d.text_color(rgb(DISABLED)))
        .child(reset);
        let message = self.dialog_message.clone().map(|message| {
            div()
                .id("labels-message")
                .debug_selector(|| "labels-message".into())
                .role(Role::Label)
                // AccessKit names a Label node by its value.
                .aria_label(message.clone())
                .aria_value(message.clone())
                .accessibility_id("labels-message")
                .flex_shrink_0()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(ERROR))
                .child(message)
        });
        div()
            .debug_selector(|| "options-labels-page".into())
            .size_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::LabelsHeading)),
            )
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::LabelsHint)),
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
                            .id("labels-list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&options.scroll)
                            .p_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(rows),
                    ),
            )
            .children(message)
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .justify_end()
                    .gap_2()
                    .child(if loaded { reset } else { mark_disabled(reset) })
                    .child(if full { mark_disabled(add) } else { add }),
            )
            .into_any_element()
    }
}

/// No key, then the letters.
fn key_list(
    id: &'static str,
    now: usize,
    choose: impl Fn(&mut Operator, usize, &mut Context<Operator>) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::AnyElement {
    let none = move |this: &mut Operator, _: &mut Window, cx: &mut Context<Operator>| {
        choose(this, 0, cx);
    };
    let letters = ('a'..='z').enumerate().map(|(at, key)| {
        let choice = at + 1;
        div()
            .id((id, choice))
            .debug_selector(move || format!("{id}-{choice}"))
            .role(Role::MenuItem)
            .aria_label(key_text(key))
            .accessibility_id(format!("{id}-{choice}"))
            .size(px(CONTROL_H - 4.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_SMALL))
            .border_1()
            .border_color(rgb(if choice == now { ACCENT } else { FIELD }))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| {
                choose(this, choice, cx);
                cx.notify();
            }))
            .child(key.to_ascii_uppercase().to_string())
    });
    let letters = letters.collect::<Vec<_>>();
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(drop_down_row(
            format!("{id}-0"),
            t!(Msg::LabelNoKey),
            now == 0,
            none,
            cx,
        ))
        .child(
            div()
                .w(px(7. * (CONTROL_H - 2.)))
                .flex()
                .flex_wrap()
                .gap(px(2.))
                .children(letters),
        )
        .into_any_element()
}
