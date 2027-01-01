//! The Alerts panel under its toolbar button (M3-04): nursery calls and
//! messages over the audience output. The panel is not modal, so slides and
//! masks stay in reach while it is open.
//!
//! This side only holds what is wanted. The renderer counts passes and time
//! (`sela::alerts::Player`) and reports back; a finished alert leaves the list
//! here. What is typed stays private until Add or OK. Alerts belong to one
//! output session: they end with it and never come back by themselves.
use super::controls::{Look, dialog_surface, dialog_title};
use super::*;
use crate::text_input;
use sela::{
    alerts::{self, AlertList, Display, Jump, Message, Nursery, template::Template, token::Filled},
    fonts::{Face, Resolved},
    format::Align,
};

mod templates;
pub(crate) use templates::{AlertTemplates, TemplateJob};

const PANEL_W: f32 = 380.;
const NURSERY_BYTES: usize = 256;
const MESSAGE_BYTES: usize = alerts::MAX_MESSAGE_CHARS * 4;

gpui::actions!(sela_alerts, [CloseAlerts]);

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([gpui::KeyBinding::new(
        "escape",
        CloseAlerts,
        Some("SelaAlerts"),
    )]);
}

pub(crate) struct NurseryRow {
    pub(crate) id: u32,
    pub(crate) text: String,
    remove: FocusHandle,
}

pub(crate) struct MessageRow {
    pub(crate) id: u32,
    /// The text, with the names of its timers, and how it is shown. `passes`
    /// counts all passes asked for, `done` the ones the renderer has finished.
    pub(crate) look: Template,
    /// The text as sent.
    filled: Filled,
    done: u8,
    /// `None`: the bundled bold face.
    face: Option<Face>,
    synth_bold: bool,
    synth_italic: bool,
    select: FocusHandle,
    remove: FocusHandle,
}

impl MessageRow {
    /// `None`: until it is removed.
    pub(crate) fn left(&self) -> Option<u8> {
        Some(self.look.passes?.saturating_sub(self.done))
    }

    fn message(&self, automatic: [u8; 3]) -> Message {
        let look = &self.look;
        // EW offers the alignment for Static only; the others stand centered.
        let align = if look.display == Display::Static {
            look.align
        } else {
            Align::Center
        };
        Message {
            id: self.id,
            text: self.filled.text.clone(),
            passes: look.passes,
            display: look.display,
            style: sela::scene::TextStyle {
                synth_bold: self.synth_bold,
                synth_italic: self.synth_italic,
                ..look.style.text(automatic, align)
            },
            face: self.face.clone(),
            timers: self.filled.timers.clone(),
            until: self.filled.until,
        }
    }
}

pub(crate) struct AlertsState {
    pub(crate) open: bool,
    pub(crate) nursery: Vec<NurseryRow>,
    pub(crate) messages: Vec<MessageRow>,
    pub(crate) hidden: bool,
    jump: Option<Jump>,
    /// The message the renderer runs, by its last report.
    pub(crate) current: Option<u32>,
    pub(crate) selected: Option<u32>,
    last_id: u32,
    revision: u64,
    /// The list the output was given last.
    pub(crate) sent: Option<Arc<AlertList>>,
    session: u64,
    pub(crate) note: Option<String>,
    pub(crate) nursery_input: Entity<TextInput>,
    pub(crate) message_input: Option<Entity<TextInput>>,
}

impl AlertsState {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let nursery_input = cx.new(|cx| {
            TextInput::new("", false, NURSERY_BYTES, Control::PANEL_TAB, cx)
                .expect("empty text is valid")
        });
        Self {
            open: false,
            nursery: Vec::new(),
            messages: Vec::new(),
            hidden: false,
            jump: None,
            current: None,
            selected: None,
            last_id: 0,
            revision: 0,
            sent: None,
            session: 0,
            note: None,
            nursery_input,
            message_input: None,
        }
    }

    fn is_empty(&self) -> bool {
        self.nursery.is_empty() && self.messages.is_empty()
    }

    fn next_id(&mut self) -> u32 {
        self.last_id += 1;
        self.last_id
    }

    /// Something is up on the output, or waits for its turn.
    pub(crate) fn any(&self) -> bool {
        !self.nursery.is_empty() || (!self.messages.is_empty() && !self.hidden)
    }

    /// The message the buttons act on: the chosen one, else the running one.
    fn target(&self) -> Option<usize> {
        let id = self.selected.or(self.current);
        self.messages
            .iter()
            .position(|m| Some(m.id) == id)
            .or((!self.messages.is_empty()).then_some(0))
    }

    fn run(&mut self, id: u32) {
        let turn = self.jump.map_or(0, |jump| jump.turn) + 1;
        self.jump = Some(Jump { turn, id });
        self.hidden = false;
    }

    fn clear(&mut self) {
        self.nursery.clear();
        self.messages.clear();
        self.hidden = false;
        self.jump = None;
        self.current = None;
        self.selected = None;
        self.sent = None;
    }

    /// Drops what the renderer has finished and takes over its counts.
    fn follow(&mut self, report: alerts::Report) -> bool {
        let Some(sent) = self.sent.clone().filter(|s| s.revision == report.revision) else {
            return false;
        };
        let mut changed = false;
        for (at, call) in sent.nursery.iter().enumerate() {
            if report.expired & (1 << at) != 0 {
                let before = self.nursery.len();
                self.nursery.retain(|row| row.id != call.id);
                changed |= before != self.nursery.len();
            }
        }
        for (message, done) in sent.messages.iter().zip(report.done) {
            if let Some(row) = self.messages.iter_mut().find(|row| row.id == message.id)
                && row.done != done
            {
                row.done = done;
                changed = true;
            }
        }
        for (at, message) in sent.messages.iter().enumerate() {
            if report.over & (1 << at) != 0 {
                let before = self.messages.len();
                self.messages.retain(|row| row.id != message.id);
                changed |= before != self.messages.len();
            }
        }
        self.messages.retain(|row| row.left() != Some(0));
        if self
            .selected
            .is_some_and(|id| !self.messages.iter().any(|row| row.id == id))
        {
            self.selected = None;
        }
        let current = (report.current != 0).then_some(report.current);
        changed |= self.current != current;
        self.current = current;
        changed
    }
}

impl Operator {
    fn alerts_ready(&self) -> bool {
        matches!(
            self.output.as_ref().map(Supervisor::status),
            Some(Status::Connected { .. })
        )
    }

    /// Follows the renderer's report and sends the list when it differs from
    /// the one the output has.
    pub(crate) fn poll_alerts(&mut self) -> bool {
        let status = self.output.as_ref().map(Supervisor::status);
        let state = &mut self.alerts;
        if state.session != self.output_session {
            state.session = self.output_session;
            state.clear();
            state.note = None;
            return true;
        }
        let extent = match status {
            Some(Status::Connected { extent, .. }) => extent,
            Some(Status::Lost(_)) => {
                if state.is_empty() && state.sent.is_none() {
                    return false;
                }
                if !state.is_empty() {
                    state.note = Some(t!(Msg::AlertsLost).into());
                }
                state.clear();
                return true;
            }
            Some(Status::Starting) | None => return false,
        };
        let Some(output) = self.output.as_mut() else {
            return false;
        };
        let mut changed = output.alert_report().is_some_and(|r| state.follow(r));
        if let Some((revision, _)) = output.alerts_rejected()
            // Of another size it is sent again below.
            && state.sent.as_ref().is_some_and(|s| s.revision == revision && s.extent == extent)
            && state.note.is_none()
        {
            state.note = Some(t!(Msg::AlertsRefused).into());
            changed = true;
        }
        let options = &self.settings.current.alerts;
        let lifetime = options
            .auto_remove
            .then(|| Duration::from_secs(u64::from(options.remove_after)));
        let list = AlertList {
            revision: state.revision,
            extent,
            look: options.look,
            nursery: state
                .nursery
                .iter()
                .filter(|_| options.nursery)
                .map(|row| Nursery {
                    id: row.id,
                    text: row.text.clone(),
                    lifetime,
                })
                .collect(),
            messages: state
                .messages
                .iter()
                .filter(|_| options.message)
                .map(|row| row.message(options.look.message.text_color()))
                .collect(),
            hidden: state.hidden,
            jump: state.jump,
        };
        let known = match &state.sent {
            Some(sent) => **sent == list,
            // A new session starts without alerts.
            None => list.nursery.is_empty() && list.messages.is_empty(),
        };
        if known {
            return changed;
        }
        state.revision += 1;
        let list = Arc::new(AlertList {
            revision: state.revision,
            ..list
        });
        // Refused only while the surface changes; the next poll sends again.
        if output.set_alerts(list.clone(), Instant::now()).is_ok() {
            state.sent = Some(list);
        }
        true
    }

    /// Ctrl+N: an open panel stays open.
    pub(crate) fn show_alerts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            return;
        }
        if !self.alerts.open {
            return self.toggle_alerts(window, cx);
        }
        let input = self.alerts.nursery_input.read(cx).focus_handle(cx);
        input.focus(window, cx);
    }

    /// Ctrl+M: the window for a message. The cursor is not put into Nursery, or
    /// a slide number typed after it would go out as a call.
    pub(crate) fn alert_message_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            return;
        }
        if !self.alerts.open {
            self.alerts.open = true;
            self.alerts.note = None;
            self.alert_templates.close_menu();
        }
        self.open_alert_message(window, cx);
    }

    pub(crate) fn toggle_alerts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.alerts.open = !self.alerts.open;
        self.alerts.note = None;
        self.alert_templates.close_menu();
        if self.alerts.open {
            let input = self.alerts.nursery_input.read(cx).focus_handle(cx);
            input.focus(window, cx);
        } else {
            self.controls[Control::Alerts].focus(window, cx);
        }
        cx.notify();
    }

    /// Add: the typed text is on the output from now on.
    pub(crate) fn add_nursery_alert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.alerts.nursery_input.clone();
        input.read(cx).focus_handle(cx).focus(window, cx);
        let text = alerts::clean(input.read(cx).text(), alerts::MAX_NURSERY_CHARS);
        if text.is_empty() || !self.alerts_ready() || !self.settings.current.alerts.nursery {
            return;
        }
        if self.alerts.nursery.len() == alerts::MAX_NURSERY {
            self.alerts.note = Some(t!(Msg::AlertsFull, count = alerts::MAX_NURSERY));
            return;
        }
        let row = NurseryRow {
            id: self.alerts.next_id(),
            text,
            remove: panel_focus(cx),
        };
        self.alerts.nursery.push(row);
        self.alerts.note = None;
        input.update(cx, |input, cx| {
            let _ = input.set_text("", cx);
        });
        self.poll_alerts();
    }

    /// "Add simple message alert…": the text stays private to this dialog
    /// until OK.
    pub(crate) fn open_alert_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.alert_templates.menu_open() {
            self.close_template_menu(window, cx);
        }
        if self.dialog.is_some() || !self.alerts_ready() {
            return;
        }
        if !self.settings.current.alerts.message {
            self.alerts.note = Some(t!(Msg::AlertsMessagesOff).into());
            return;
        }
        if self.alerts.messages.len() == alerts::MAX_MESSAGES {
            self.alerts.note = Some(t!(Msg::AlertsFull, count = alerts::MAX_MESSAGES));
            return;
        }
        let input = cx.new(|cx| {
            let mut input = TextInput::new("", false, MESSAGE_BYTES, DIALOG_TAB_INDEX, cx)
                .expect("empty text is valid");
            input.set_accessible("alert-message-input", t!(Msg::AlertsMessage));
            input
        });
        self.alerts.note = None;
        self.alerts.message_input = Some(input.clone());
        self.open_dialog(Dialog::AlertMessage, window, cx);
        input.read(cx).focus_handle(cx).focus(window, cx);
    }

    pub(crate) fn confirm_alert_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self
            .alerts
            .message_input
            .take()
            .map(|input| alerts::clean(input.read(cx).text(), alerts::MAX_MESSAGE_CHARS))
            .unwrap_or_default();
        self.close_dialog(window, cx);
        if text.is_empty() {
            return;
        }
        // Only its looks count; it is in no library.
        let look = Template::new(storage::Id([0; 16]));
        let resolved = Resolved::bundled(&look.style.format());
        let filled = Filled {
            label: text.clone(),
            text,
            ..Filled::default()
        };
        self.add_message(look, filled, resolved, cx);
    }

    /// Puts a message with its font on the output.
    fn add_message(
        &mut self,
        mut look: Template,
        filled: Filled,
        resolved: Resolved,
        cx: &mut Context<Self>,
    ) {
        if !self.alerts_ready() || !self.settings.current.alerts.message {
            return;
        }
        if self.alerts.messages.len() == alerts::MAX_MESSAGES {
            self.alerts.note = Some(t!(Msg::AlertsFull, count = alerts::MAX_MESSAGES));
            return;
        }
        let format = look.style.format();
        // One list carries a bounded amount of font data.
        let mut faces = vec![resolved.face()];
        for face in self.alerts.messages.iter().filter_map(|m| m.face.as_ref()) {
            if !faces.contains(&face) {
                faces.push(face);
            }
        }
        let bytes: usize = faces.iter().map(|face| face.bytes().len()).sum();
        let resolved = if bytes > alerts::MAX_FACE_BYTES {
            Resolved::bundled(&format)
        } else {
            resolved
        };
        self.alerts.note = resolved.warning().map(|_| {
            t!(
                Msg::AlertsFontMissing,
                name = format.font.as_deref().unwrap_or_default()
            )
        });
        // The renderer has the bundled bold face itself.
        let bold = sela::format::SlideFormat {
            bold: Some(true),
            ..Default::default()
        };
        let own = resolved.face() != Resolved::bundled(&bold).face();
        look.text = filled.label.clone();
        let row = MessageRow {
            id: self.alerts.next_id(),
            look,
            filled,
            done: 0,
            face: own.then(|| resolved.face().clone()),
            synth_bold: resolved.synth_bold(),
            synth_italic: resolved.synth_italic(),
            select: panel_focus(cx),
            remove: panel_focus(cx),
        };
        self.alerts.messages.push(row);
        self.alerts.hidden = false;
        self.poll_alerts();
    }

    /// The buttons under the running messages.
    pub(crate) fn steer_alerts(&mut self, control: Control) {
        let state = &mut self.alerts;
        let Some(at) = state.target() else {
            return;
        };
        match control {
            Control::AlertHide => state.hidden = !state.hidden,
            Control::AlertMore => {
                let row = &mut state.messages[at];
                if row.left().is_some_and(|left| left < alerts::MAX_PASSES) {
                    row.look.passes = row.look.passes.map(|passes| passes.saturating_add(1));
                }
            }
            Control::AlertFewer => {
                let row = &mut state.messages[at];
                row.look.passes = row.look.passes.map(|passes| passes - 1);
                if row.left() == Some(0) {
                    let id = state.messages.remove(at).id;
                    state.selected = state.selected.filter(|selected| *selected != id);
                }
            }
            Control::AlertPriority => state.run(state.messages[at].id),
            Control::AlertNext => {
                let running = state
                    .messages
                    .iter()
                    .position(|m| Some(m.id) == state.current)
                    .unwrap_or(0);
                let next = (running + 1) % state.messages.len();
                state.run(state.messages[next].id);
            }
            _ => return,
        }
        self.poll_alerts();
    }

    /// A line about why nothing shows, or what just went wrong.
    pub(crate) fn alerts_note(&self) -> Option<(String, Color)> {
        let options = &self.settings.current.alerts;
        if let Some(note) = &self.alerts.note {
            Some((note.clone(), ERROR))
        } else if !self.alerts_ready() {
            Some((t!(Msg::AlertsNeedLive).into(), MUTED))
        } else if !options.nursery && !options.message {
            Some((t!(Msg::AlertsOff).into(), MUTED))
        } else if self.alerts.any() && self.masks.is_on(Mask::Black) {
            Some((t!(Msg::AlertsUnderBlack).into(), WARNING))
        } else {
            None
        }
    }

    /// The Alerts button with its panel under it.
    pub(crate) fn alerts_button(
        &self,
        icon: Option<&'static [u8]>,
        pad: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let toggled = if self.alerts.open {
            Toggled::True
        } else {
            Toggled::False
        };
        div()
            .relative()
            .flex_shrink_0()
            .child(
                self.look_button(
                    Control::Alerts,
                    "alerts",
                    t!(Msg::ToolbarAlerts),
                    Look::Plain,
                    icon,
                    cx,
                )
                .aria_toggled(toggled)
                .px(px(pad))
                .text_color(rgb(TEXT))
                .when(self.alerts.open, |d| d.bg(rgb(SELECTED_ROW)))
                // A red dot while alerts are on the output, panel open or not.
                .when(self.alerts.any(), |d| {
                    d.child(
                        div()
                            .debug_selector(|| "alerts-on".into())
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(ON_SCREEN)),
                    )
                }),
            )
            // Below menus (priority 1). Deferred drawing would also cover a
            // dialog, so the panel waits until the dialog is closed.
            .when(self.alerts.open && self.dialog.is_none(), |d| {
                d.child(
                    div()
                        .absolute()
                        .top(gpui::relative(1.))
                        .right_0()
                        .child(deferred(self.alerts_panel(cx))),
                )
            })
            .into_any_element()
    }

    fn alerts_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = self.settings.current.alerts;
        let ready = self.alerts_ready();
        let (nursery_on, message_on) = (ready && options.nursery, ready && options.message);
        self.alerts.nursery_input.update(cx, |input, _| {
            input.set_placeholder(t!(Msg::AlertsNurseryPlaceholder));
            input.set_accessible("alerts-nursery-input", t!(Msg::AlertsNurseryField));
        });
        let heading = |msg: Msg| {
            div()
                .flex_1()
                .font_weight(FontWeight::MEDIUM)
                .child(t!(msg))
        };
        let empty = |id: &'static str, msg: Msg| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .role(Role::Label)
                .aria_label(t!(msg))
                .aria_value(t!(msg))
                .accessibility_id(id)
                .h(px(CONTROL_H + 6.))
                .flex()
                .items_center()
                .text_color(rgb(MUTED))
                .child(t!(msg))
        };
        let nursery = div()
            .p(px(PANE_PAD_X))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(heading(Msg::AlertsNursery))
                    .child(
                        div()
                            .w(px(140.))
                            // The field keeps Enter to itself; here it means Add.
                            .capture_action(cx.listener(
                                |this, _: &text_input::Enter, window, cx| {
                                    cx.stop_propagation();
                                    this.add_nursery_alert(window, cx);
                                    cx.notify();
                                },
                            ))
                            .child(self.alerts.nursery_input.clone()),
                    )
                    .child(
                        self.look_button(
                            Control::AlertAdd,
                            "alerts-add",
                            t!(Msg::AlertsAdd),
                            Look::Secondary,
                            None,
                            cx,
                        )
                        .when(!nursery_on, |d| mark_disabled(d).text_color(rgb(DISABLED))),
                    ),
            )
            .map(|d| {
                if self.alerts.nursery.is_empty() {
                    return d.child(empty("alerts-no-nursery", Msg::AlertsNoNursery));
                }
                d.child(div().flex().flex_wrap().gap_2().children(
                    self.alerts.nursery.iter().enumerate().map(|(at, row)| {
                        let id = row.id;
                        div()
                            .debug_selector(move || format!("alerts-nursery-{at}"))
                            .pl_3()
                            .pr_1()
                            .h(px(34.))
                            .flex()
                            .items_center()
                            .gap_1()
                            .rounded(px(RADIUS))
                            .border_1()
                            .border_color(rgb(FIELD_BORDER))
                            .bg(rgb(FIELD))
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(row.text.clone()),
                            )
                            .child(self.alert_remove(
                                ("alerts-nursery-remove", at),
                                &row.text,
                                &row.remove,
                                move |this| this.alerts.nursery.retain(|row| row.id != id),
                                cx,
                            ))
                    }),
                ))
            });
        let target = self.alerts.target();
        let mut rows = Vec::new();
        for (at, row) in self.alerts.messages.iter().enumerate() {
            let (id, running) = (row.id, self.alerts.current == Some(row.id));
            let shown = running && !self.alerts.hidden;
            let text = &row.look.text;
            let timed = row.filled.until.is_some();
            let label = match (row.left(), shown) {
                (None, true) if timed => t!(Msg::AlertsCurrentTimed, name = text),
                (None, false) if timed => t!(Msg::AlertsWaitingTimed, name = text),
                (Some(left), true) => t!(Msg::AlertsCurrentRow, name = text, count = left),
                (Some(left), false) => t!(Msg::AlertsWaitingRow, name = text, count = left),
                (None, true) => t!(Msg::AlertsCurrentEndless, name = text),
                (None, false) => t!(Msg::AlertsWaitingEndless, name = text),
            };
            let selected = target == Some(at);
            let key = row.select.clone();
            let click = row.select.clone();
            let row = div()
                .flex()
                .items_center()
                .rounded(px(RADIUS))
                .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
                .child(
                    div()
                        .id(("alerts-message", at))
                        .debug_selector(move || format!("alerts-message-{at}"))
                        .role(Role::ListItem)
                        .accessibility_id(format!("alerts-message-{at}"))
                        .aria_label(label)
                        .aria_selected(selected)
                        .track_focus(&row.select)
                        .key_context("SelaControl")
                        .flex_1()
                        .min_w_0()
                        .h(px(CONTROL_H + 2.))
                        .flex()
                        .items_center()
                        .rounded(px(RADIUS))
                        .cursor_pointer()
                        .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                        .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                            if key.is_focused(window) {
                                window.prevent_default();
                                this.alerts.selected = Some(id);
                                cx.notify();
                            }
                        }))
                        .on_click(
                            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                                if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                    return;
                                }
                                click.focus(window, cx);
                                this.alerts.selected = Some(id);
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .w(px(22.))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .text_size(px(TEXT_TILE))
                                .text_color(rgb(ON_SCREEN_TEXT))
                                .child(if shown { "\u{25b6}" } else { "" }),
                        )
                        .child(
                            div()
                                .w(px(52.))
                                .flex_shrink_0()
                                .text_color(rgb(MUTED))
                                .child(match row.left() {
                                    Some(left) => left.to_string(),
                                    None if timed => "0:00".into(),
                                    None => "\u{221e}".into(),
                                }),
                        )
                        .child(div().flex_1().truncate().child(text.clone())),
                )
                .child(self.alert_remove(
                    ("alerts-message-remove", at),
                    text,
                    &row.remove,
                    move |this| {
                        this.alerts.messages.retain(|row| row.id != id);
                        this.alerts.selected = this.alerts.selected.filter(|s| *s != id);
                    },
                    cx,
                ));
            rows.push(row);
        }
        let any = !self.alerts.messages.is_empty();
        let steer = |control, id, label: &'static str, cx: &mut Context<Self>| {
            let useful = match control {
                Control::AlertNext => self.alerts.messages.len() > 1,
                // There is no count to change on one without an end.
                Control::AlertMore | Control::AlertFewer => {
                    target.is_some_and(|at| self.alerts.messages[at].left().is_some())
                }
                _ => true,
            };
            let on = message_on && any && useful;
            self.look_button(control, id, label, Look::Secondary, None, cx)
                .px_2()
                .when(!on, |d| mark_disabled(d).text_color(rgb(DISABLED)))
        };
        let messages = div()
            .p(px(PANE_PAD_X))
            .flex()
            .flex_col()
            .gap_2()
            .border_t_1()
            .border_color(rgb(BORDER))
            .child(div().flex().child(self.message_menu(message_on, cx)))
            .map(|d| {
                if !any {
                    return d.child(empty("alerts-no-messages", Msg::AlertsNoMessages));
                }
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .pl(px(22.))
                                .pb_1()
                                .text_size(px(TEXT_CAPTION))
                                .text_color(rgb(MUTED))
                                .child(div().w(px(52.)).child(t!(Msg::AlertsCount)))
                                .child(t!(Msg::AlertsMessage)),
                        )
                        .children(rows),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(steer(
                        Control::AlertHide,
                        "alerts-hide",
                        if self.alerts.hidden {
                            t!(Msg::AlertsShow)
                        } else {
                            t!(Msg::AlertsHide)
                        },
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(
                        steer(Control::AlertMore, "alerts-more", "+", cx)
                            .aria_label(t!(Msg::AlertsMore)),
                    )
                    .child(
                        steer(Control::AlertFewer, "alerts-fewer", "\u{2212}", cx)
                            .aria_label(t!(Msg::AlertsFewer)),
                    )
                    .child(steer(
                        Control::AlertPriority,
                        "alerts-priority",
                        t!(Msg::AlertsPriority),
                        cx,
                    ))
                    .child(steer(
                        Control::AlertNext,
                        "alerts-next",
                        t!(Msg::AlertsNext),
                        cx,
                    )),
            );
        let note = self.alerts_note().map(|(note, color)| {
            div()
                .id("alerts-note")
                .debug_selector(|| "alerts-note".into())
                .role(Role::Status)
                .aria_label(note.clone())
                .accessibility_id("alerts-note")
                .px(px(PANE_PAD_X))
                .py_2()
                .border_t_1()
                .border_color(rgb(BORDER))
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(color))
                .child(note)
        });
        div()
            .id("alerts-panel")
            .debug_selector(|| "alerts-panel".into())
            .role(Role::Group)
            .aria_label(t!(Msg::ToolbarAlerts))
            .accessibility_id("alerts-panel")
            .key_context("SelaAlerts")
            .on_action(cx.listener(|this, _: &CloseAlerts, window, cx| {
                if this.alert_templates.menu_open() {
                    this.close_template_menu(window, cx);
                    cx.notify();
                } else {
                    this.toggle_alerts(window, cx);
                }
            }))
            .occlude()
            .mt_1()
            .w(px(PANEL_W))
            .flex()
            .flex_col()
            .rounded(px(RADIUS_PANEL))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE))
            .shadow_md()
            .child(nursery)
            .child(messages)
            .children(note)
            .into_any_element()
    }

    /// The X of one alert.
    fn alert_remove(
        &self,
        id: (&'static str, usize),
        name: &str,
        focus: &FocusHandle,
        remove: impl Fn(&mut Self) + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (key, click) = (focus.clone(), focus.clone());
        let label = t!(Msg::AlertsRemove, name = name);
        // The focused X is about to go, so focus moves to the field that stays.
        let gone = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            remove(this);
            let input = this.alerts.nursery_input.read(cx).focus_handle(cx);
            input.focus(window, cx);
            this.poll_alerts();
            cx.notify();
        };
        div()
            .id(id)
            .debug_selector(move || format!("{}-{}", id.0, id.1))
            .role(Role::Button)
            .accessibility_id(format!("{}-{}", id.0, id.1))
            .aria_label(label)
            .track_focus(focus)
            .key_context("SelaControl")
            .flex_shrink_0()
            .size(px(CONTROL_H))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS))
            .text_color(rgb(MUTED))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(HOVER)).text_color(rgb(TEXT)))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                if key.is_focused(window) {
                    window.prevent_default();
                    gone(this, window, cx);
                }
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        return;
                    }
                    click.focus(window, cx);
                    gone(this, window, cx);
                }),
            )
            .child("\u{2715}")
    }

    pub(crate) fn alert_message_overlay(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if self.dialog != Some(Dialog::AlertMessage) {
            return None;
        }
        let input = self.alerts.message_input.clone()?;
        let dialog = dialog_surface()
            .id("alert-message-dialog")
            .debug_selector(|| "alert-message-dialog".into())
            .role(Role::Dialog)
            .aria_label(t!(Msg::AlertsNewHeading))
            .aria_description(t!(Msg::AlertsNewHint))
            .accessibility_id("alert-message-dialog")
            .w(px(460.))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            // The field keeps Enter to itself; here it means OK.
            .capture_action(cx.listener(|this, _: &text_input::Enter, window, cx| {
                cx.stop_propagation();
                this.confirm_alert_message(window, cx);
                cx.notify();
            }))
            .child(dialog_title(t!(Msg::AlertsNewHeading)))
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::AlertsNewHint)),
            )
            .child(input)
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .mt_1()
                    .justify_end()
                    .gap_2()
                    .child(self.dialog_button(
                        Control::DialogConfirm,
                        "dialog-confirm",
                        t!(Msg::ButtonOk),
                        Look::Primary,
                        cx,
                    ))
                    .child(self.dialog_button(
                        Control::DialogCancel,
                        "dialog-cancel",
                        t!(Msg::ButtonCancel),
                        Look::Secondary,
                        cx,
                    )),
            )
            .into_any_element();
        Some(self.modal("alert-message-backdrop", dialog, cx))
    }
}

/// Focus of a control inside the panel; in the order they are drawn.
fn panel_focus(cx: &mut App) -> FocusHandle {
    cx.focus_handle()
        .tab_index(Control::PANEL_TAB)
        .tab_stop(true)
}
