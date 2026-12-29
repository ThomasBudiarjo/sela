//! Tokens of the alert editor (M3-05, EW8-OBS-096): the Tokens drop-down of
//! Edit Alert, the Add/Edit Token page, and the page that asks for a message's
//! Text tokens each time it is used.
use super::*;
use crate::operator::controls::check_box;
use sela::{
    alerts::token::{self, Filled, Kind, Token},
    clocks::{self, CLOCKS, Format, Now, length, spelled, time_of_day},
    services::{Part, Services},
};

const TOKEN_W: f32 = 420.;
const LABEL_W: f32 = 120.;
/// As wide as the fields.
const TOKEN_PICK_W: f32 = TOKEN_W - 2. - 2. * DIALOG_PAD - LABEL_W - 8.;
const TOKEN_LIST_W: f32 = 260.;
/// EW's types, in its order.
const KINDS: [Msg; 7] = [
    Msg::TokenText,
    Msg::TokenClock,
    Msg::TokenServiceStart,
    Msg::TokenServiceEnd,
    Msg::TokenServiceEither,
    Msg::TokenTime,
    Msg::TokenPeriod,
];

/// Place of Countdown to Specific Time in `KINDS`; the timer follows it, the
/// countdowns to a service come before it.
const TIME: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TokenPick {
    Kind,
    Clock,
    Format,
}

pub(super) struct TokenPage {
    id: Id,
    /// As the library has it; `None` for a new one.
    pub(super) stored: Option<Token>,
    name: Entity<TextInput>,
    kind: usize,
    /// Place in `CLOCKS`; past its end, `pattern` holds the format.
    clock: usize,
    pattern: Entity<TextInput>,
    time: Entity<TextInput>,
    period: Entity<TextInput>,
    format: Format,
    overrun: bool,
    lists: DropDowns<TokenPick>,
    /// Type, format, Allow Overrun and Delete.
    focus: [FocusHandle; 4],
    /// Asks before it is deleted.
    deleting: bool,
    sample: Option<String>,
    reading: Option<Task<()>>,
    _typed: Vec<Subscription>,
}

/// The Text tokens of a template about to be used.
pub(super) struct FillPage {
    template: Template,
    fields: Vec<(Token, Entity<TextInput>)>,
}

/// A field as `clean` leaves it, however long.
fn line(input: &Entity<TextInput>, cx: &App) -> String {
    alerts::clean(input.read(cx).text(), usize::MAX)
}

impl TokenPage {
    /// The token as typed, or why it is none and the field to blame.
    fn token(&self, cx: &App) -> Result<Token, (String, &Entity<TextInput>)> {
        let refuse = |message: String, field| Err((message, field));
        let name = line(&self.name, cx);
        if name.is_empty() {
            return refuse(t!(Msg::CollectionNameEmpty).into(), &self.name);
        }
        if name.chars().count() > token::MAX_NAME_CHARS {
            let max = token::MAX_NAME_CHARS;
            return refuse(t!(Msg::ProfileNameTooLong, max = max), &self.name);
        }
        if !token::is_name(&name) {
            return refuse(t!(Msg::TokenNameBad).into(), &self.name);
        }
        let Some(kind) = self.kind(cx) else {
            let (message, field) = match self.kind {
                1 => (Msg::TokenPatternBad, &self.pattern),
                TIME => (Msg::TokenTimeBad, &self.time),
                _ => (Msg::TokenPeriodBad, &self.period),
            };
            return refuse(t!(message).into(), field);
        };
        let id = self.id;
        Ok(Token { id, name, kind })
    }

    /// The type with its settings, once they make sense.
    fn kind(&self, cx: &App) -> Option<Kind> {
        let (format, overrun) = (self.format, self.overrun);
        Some(match self.kind {
            0 => Kind::Text,
            1 => {
                let known = CLOCKS.get(self.clock).map(|known| (*known).to_owned());
                let pattern = known.unwrap_or_else(|| line(&self.pattern, cx));
                Kind::Clock(Some(pattern).filter(|p| clocks::is_pattern(p))?)
            }
            2..TIME => Kind::Service {
                part: Part::ALL[self.kind - 2],
                format,
                overrun,
            },
            TIME => Kind::Time {
                second: time_of_day(self.time.read(cx).text())?,
                format,
                overrun,
            },
            _ => Kind::Period {
                seconds: length(self.period.read(cx).text())?,
                format,
                overrun,
            },
        })
    }

    /// How many choices a drop-down has, and which one is current.
    fn choice(&self, pick: TokenPick) -> (usize, usize) {
        match pick {
            TokenPick::Kind => (KINDS.len(), self.kind),
            TokenPick::Clock => (CLOCKS.len() + 1, self.clock),
            TokenPick::Format => (Format::ALL.len(), self.format as usize),
        }
    }

    fn choose(&mut self, pick: TokenPick, choice: usize) {
        match pick {
            TokenPick::Kind => self.kind = choice,
            TokenPick::Clock => self.clock = choice,
            TokenPick::Format => self.format = Format::ALL[choice],
        }
    }
}

fn token_label(pick: TokenPick, choice: usize) -> SharedString {
    match pick {
        TokenPick::Kind => t!(KINDS[choice]).into(),
        TokenPick::Clock => match CLOCKS.get(choice) {
            Some(known) => (*known).into(),
            None => t!(Msg::TokenCustom).into(),
        },
        TokenPick::Format => Format::ALL[choice].name().into(),
    }
}

impl Operator {
    pub(in crate::operator) fn services(&self) -> Services {
        Services {
            list: self.settings.current.services.clone(),
            language: i18n::language(),
        }
    }

    fn token_page(&mut self) -> Option<&mut TokenPage> {
        self.alert_templates.page()?.token.as_deref_mut()
    }

    // -----------------------------------------------------------------------
    // Tokens ▾

    /// The rows of the open list are the tokens, each with its pencil, then
    /// Add…; `at` counts them all.
    pub(super) fn press_token_row(
        &mut self,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let token = self.alert_templates.tokens.get(at / 2).cloned();
        if let Some(page) = self.alert_templates.page() {
            page.lists.open = None;
        }
        match token {
            Some(token) if at.is_multiple_of(2) => self.insert_token(&token.name, window, cx),
            token => self.edit_token(token, window, cx),
        }
    }

    /// Puts `{name}` where the cursor is in the message.
    fn insert_token(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.alert_templates.page() else {
            return;
        };
        let input = page.text.clone();
        input.update(cx, |input, cx| {
            let at = input.selection();
            let text = input.text();
            let start = format!("{}{{{name}}}", &text[..at.start]);
            let whole = format!("{start}{}", &text[at.end..]);
            if input.set_text(&whole, cx).is_ok() {
                input.set_cursor(start.len(), cx);
            }
        });
        input.read(cx).focus_handle(cx).focus(window, cx);
    }

    pub(super) fn token_list(&self, page: &EditPage, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tokens = &self.alert_templates.tokens;
        let lit = move |at: usize| page.token_at == Some(at);
        let press = |at| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.press_token_row(at, window, cx);
            }
        };
        let rows = tokens.iter().enumerate().map(|(at, token)| {
            let edit = t!(Msg::TokenEdit, name = token.name);
            div()
                .flex()
                .items_center()
                .child(
                    drop_down_row(
                        format!("template-token-{at}"),
                        token.name.clone(),
                        false,
                        press(2 * at),
                        cx,
                    )
                    .flex_1()
                    .min_w_0()
                    .when(lit(2 * at), |d| d.bg(rgb(FOCUS_BG))),
                )
                .child(
                    drop_down_row(
                        format!("template-token-edit-{at}"),
                        "\u{270e}",
                        false,
                        press(2 * at + 1),
                        cx,
                    )
                    .aria_label(edit)
                    .text_color(rgb(MUTED))
                    .when(lit(2 * at + 1), |d| d.bg(rgb(FOCUS_BG))),
                )
        });
        let last = 2 * tokens.len();
        div()
            .w(px(TOKEN_LIST_W))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("template-token-list")
                    .max_h(px(8. * CONTROL_H))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .when(!tokens.is_empty(), |d| {
                d.child(div().flex_shrink_0().my_1().h(px(1.)).bg(rgb(BORDER)))
            })
            .child(
                drop_down_row(
                    "template-token-add".into(),
                    t!(Msg::TokenAdd),
                    false,
                    press(last),
                    cx,
                )
                .when(lit(last), |d| d.bg(rgb(FOCUS_BG))),
            )
            .into_any_element()
    }

    // -----------------------------------------------------------------------
    // Add/Edit Token

    fn edit_token(&mut self, stored: Option<Token>, window: &mut Window, cx: &mut Context<Self>) {
        let field = |text: &str, tab, id, name, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut input = TextInput::new(text, false, 256, TEMPLATE_TAB + tab, cx)
                    .expect("a stored token holds single lines");
                input.set_accessible(id, name);
                input
            })
        };
        let (mut kind, mut clock, mut pattern) = (0, 0, String::new());
        let (mut second, mut seconds) = (10 * 3600, 5 * 60);
        let (mut format, mut overrun) = (Format::default(), false);
        match stored.as_ref().map(|token| &token.kind) {
            None | Some(Kind::Text) => {}
            Some(Kind::Clock(own)) => {
                kind = 1;
                let known = CLOCKS.iter().position(|known| known == own);
                clock = known.unwrap_or(CLOCKS.len());
                if known.is_none() {
                    pattern = own.clone();
                }
            }
            Some(Kind::Service {
                part,
                format: f,
                overrun: o,
            }) => (kind, format, overrun) = (2 + *part as usize, *f, *o),
            Some(Kind::Time {
                second: at,
                format: f,
                overrun: o,
            }) => (kind, second, format, overrun) = (TIME, *at, *f, *o),
            Some(Kind::Period {
                seconds: s,
                format: f,
                overrun: o,
            }) => (kind, seconds, format, overrun) = (TIME + 1, *s, *f, *o),
        }
        let name = stored.as_ref().map_or("", |token| &token.name);
        let name = field(name, 0, "token-name", t!(Msg::CollectionName), cx);
        let pattern = field(&pattern, 5, "token-pattern", t!(Msg::TokenPattern), cx);
        let time = field(&spelled(second), 2, "token-time", t!(Msg::TokenAt), cx);
        let period = field(&spelled(seconds), 2, "token-period", t!(Msg::TokenAt), cx);
        let typed = [&name, &pattern, &time, &period]
            .map(|input| cx.observe(input, |this, _, cx| this.read_sample(cx)));
        name.update(cx, |name, cx| name.select_all(cx));
        name.read(cx).focus_handle(cx).focus(window, cx);
        let page = TokenPage {
            id: stored.as_ref().map_or(SectionId::allocate().0, |t| t.id),
            stored,
            name,
            kind,
            clock,
            pattern,
            time,
            period,
            format,
            overrun,
            lists: DropDowns::default(),
            focus: [1, 4, 6, 7].map(|at| {
                cx.focus_handle()
                    .tab_index(TEMPLATE_TAB + at)
                    .tab_stop(true)
            }),
            deleting: false,
            sample: None,
            reading: None,
            _typed: typed.into(),
        };
        self.dialog_message = None;
        if let Some(edit) = self.alert_templates.page() {
            edit.token = Some(Box::new(page));
        }
        self.read_sample(cx);
    }

    /// What the token would show now. The clock and its zone are read off the
    /// UI thread.
    fn read_sample(&mut self, cx: &mut Context<Self>) {
        let services = self.services();
        let kind = match &self.alert_templates.editor {
            Some(Editor {
                page: Page::Edit(page),
                ..
            }) => page.token.as_ref().map(|token| token.kind(cx)),
            _ => None,
        };
        let (Some(kind), Some(page)) = (kind, self.token_page()) else {
            return;
        };
        let read = cx.background_executor().spawn(async move {
            let timer = kind?.timer(&services, &chrono::Local::now())?;
            Some(timer.read(Now::local(), Duration::ZERO).text)
        });
        page.reading = Some(cx.spawn(async move |this, cx| {
            let sample = read.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(page) = this.token_page() {
                    page.sample = sample;
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn confirm_token(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.token_page() else {
            return;
        };
        if page.deleting {
            page.deleting = false;
            let id = page.id;
            let job = TemplateJob::Token(None);
            self.change_templates(Command::DeleteAlertToken(id), job, cx);
            return;
        }
        let Some(Page::Edit(edit)) = self.alert_templates.editor.as_ref().map(|e| &e.page) else {
            return;
        };
        let Some(page) = &edit.token else { return };
        match page.token(cx) {
            Ok(token) => {
                let job = TemplateJob::Token(Some(token.id));
                self.change_templates(Command::SaveAlertToken(token), job, cx);
            }
            Err((message, field)) => {
                field.read(cx).focus_handle(cx).focus(window, cx);
                self.dialog_message = Some(message);
            }
        }
    }

    /// Back to Edit Alert once the library has the change. A new token goes
    /// into the message; a new name takes the place of the old one.
    pub(super) fn finish_token(
        &mut self,
        id: Option<Id>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = id.and_then(|id| {
            let tokens = &self.alert_templates.tokens;
            tokens.iter().find(|t| t.id == id).cloned()
        });
        let Some(edit) = self.alert_templates.page() else {
            return;
        };
        let Some(page) = edit.token.take() else {
            return;
        };
        let text = edit.text.clone();
        match (saved, page.stored) {
            (Some(token), None) => self.insert_token(&token.name, window, cx),
            (Some(token), Some(old)) => text.update(cx, |input, cx| {
                let new = token::renamed(input.text(), &old, &token.name);
                if new != input.text() {
                    let _ = input.set_text(&new, cx);
                }
            }),
            (None, _) => {}
        }
        text.read(cx).focus_handle(cx).focus(window, cx);
        self.draw_template(cx);
    }

    /// Esc, Cancel and No on the token page. True when it had a use for it.
    pub(super) fn leave_token(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.token_page() else {
            return false;
        };
        if page.lists.open.is_some() {
            page.lists.open = None;
            return true;
        }
        self.dialog_message = None;
        let Some(page) = self.token_page() else {
            return false;
        };
        if page.deleting {
            page.deleting = false;
            page.focus[3].focus(window, cx);
        } else if let Some(edit) = self.alert_templates.page() {
            edit.token = None;
            edit.text.read(cx).focus_handle(cx).focus(window, cx);
        }
        true
    }

    fn token_pick_event(&mut self, pick: TokenPick, event: DropDownEvent, cx: &mut Context<Self>) {
        let Some(page) = self.token_page() else {
            return;
        };
        let (count, at) = page.choice(pick);
        match event {
            DropDownEvent::Step(true) => page.choose(pick, (at + 1).min(count - 1)),
            DropDownEvent::Step(false) => page.choose(pick, at.saturating_sub(1)),
            event => page.lists.handle(pick, event),
        }
        self.read_sample(cx);
    }

    fn token_drop_down(
        &self,
        page: &TokenPage,
        pick: TokenPick,
        id: &'static str,
        name: Msg,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (count, at) = page.choice(pick);
        let list = (page.lists.open == Some(pick)).then(|| {
            let rows = (0..count).map(|choice| {
                let choose = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    if let Some(page) = this.token_page() {
                        page.choose(pick, choice);
                        page.lists.open = None;
                    }
                    this.dialog_message = None;
                    this.read_sample(cx);
                };
                drop_down_row(
                    format!("{id}-{choice}"),
                    token_label(pick, choice),
                    choice == at,
                    choose,
                    cx,
                )
            });
            div().children(rows).into_any_element()
        });
        let spec = DropDown {
            id: id.into(),
            name: t!(name),
            value: token_label(pick, at),
            face: None,
            width: TOKEN_PICK_W,
            enabled: true,
            focus: &page.focus[usize::from(pick != TokenPick::Kind)],
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, cx: &mut Context<Self>| {
            this.token_pick_event(pick, event, cx);
        };
        drop_down(spec, on, cx)
    }

    /// Heading, width, body and whether it asks before a deletion.
    pub(super) fn token_body(
        &self,
        page: &TokenPage,
        cx: &mut Context<Self>,
    ) -> (String, f32, gpui::AnyElement, bool) {
        if page.deleting {
            let name = page.stored.as_ref().map_or("", |token| &token.name);
            let note = div()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(t!(Msg::TokenDeleteNote));
            let heading = t!(Msg::TokenDeleteAsk, name = name);
            return (heading, 400., note.into_any_element(), true);
        }
        let row = |name: Msg, field: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(LABEL_W))
                        .flex_shrink_0()
                        .text_color(rgb(MUTED))
                        .child(t!(name)),
                )
                .child(div().flex_1().min_w_0().child(field))
        };
        let input = |input: &Entity<TextInput>| input.clone().into_any_element();
        let kind = self.token_drop_down(page, TokenPick::Kind, "token-type", Msg::TokenType, cx);
        let body = div()
            .id("token-page")
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(row(Msg::CollectionName, input(&page.name)))
            .child(row(Msg::TokenType, kind));
        let hint = |text: String| {
            div()
                .id("token-sample")
                .debug_selector(|| "token-sample".into())
                .role(Role::Label)
                .aria_label(text.clone())
                .aria_value(text.clone())
                .accessibility_id("token-sample")
                .pl(px(LABEL_W + 8.))
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(text)
        };
        let body = match page.kind {
            0 => body.child(hint(t!(Msg::TokenTextHint).into())),
            1 => {
                let format = self.token_drop_down(
                    page,
                    TokenPick::Clock,
                    "token-clock",
                    Msg::TokenFormat,
                    cx,
                );
                body.child(row(Msg::TokenFormat, format))
                    .when(page.clock == CLOCKS.len(), |d| {
                        d.child(row(Msg::TokenPattern, input(&page.pattern)))
                    })
            }
            countdown => {
                let time = match countdown {
                    2..TIME => None,
                    TIME => Some(&page.time),
                    _ => Some(&page.period),
                };
                let format = self.token_drop_down(
                    page,
                    TokenPick::Format,
                    "token-format",
                    Msg::TokenFormat,
                    cx,
                );
                body.children(time.map(|time| row(Msg::TokenAt, input(time))))
                    .child(row(Msg::TokenFormat, format))
                    .child(self.overrun_box(page, cx))
            }
        };
        let no_service = (2..TIME).contains(&page.kind) && self.services().list.is_empty();
        let sample = page.sample.clone().filter(|_| page.kind > 0);
        let sample = if no_service {
            Some(t!(Msg::TokenNoServices).into())
        } else {
            sample.map(|text| t!(Msg::TokenSample, text = text))
        };
        let body = body.children(sample.map(hint));
        let body = body.when(page.stored.is_some(), |d| {
            let ask = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if let Some(page) = this.token_page() {
                    page.deleting = true;
                }
                this.dialog_message = None;
                this.controls[Control::DialogCancel].focus(window, cx);
            };
            let label = t!(Msg::MenuDelete);
            d.child(
                div().flex().mt_1().child(
                    push_button("token-delete", label, &page.focus[3], None, ask, cx)
                        .text_color(rgb(ERROR))
                        .child(label),
                ),
            )
        });
        let heading = t!(Msg::TokenHeading).to_string();
        (heading, TOKEN_W, body.into_any_element(), false)
    }

    fn overrun_box(&self, page: &TokenPage, cx: &mut Context<Self>) -> impl IntoElement {
        let on = page.overrun;
        let flip = |this: &mut Self, cx: &mut Context<Self>| {
            if let Some(page) = this.token_page() {
                page.overrun = !page.overrun;
            }
            cx.notify();
        };
        let focus = page.focus[2].clone();
        div()
            .id("token-overrun")
            .debug_selector(|| "token-overrun".into())
            .role(Role::CheckBox)
            .aria_label(t!(Msg::TokenOverrun))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .accessibility_id("token-overrun")
            .track_focus(&page.focus[2])
            .key_context("SelaControl")
            .ml(px(LABEL_W + 8.))
            .h(px(CONTROL_H))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS))
            .cursor_pointer()
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                window.prevent_default();
                flip(this, cx);
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        focus.focus(window, cx);
                        flip(this, cx);
                    }
                }),
            )
            .child(check_box(on, true))
            .child(t!(Msg::TokenOverrun))
    }

    // -----------------------------------------------------------------------
    // Text tokens of a message about to be used

    /// Opens the page that asks for them. False when the message has none.
    pub(super) fn ask_texts(
        &mut self,
        template: &Template,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let blanks: Vec<Token> = token::used(&template.text, &self.alert_templates.tokens)
            .into_iter()
            .filter(|token| token.kind == Kind::Text)
            .cloned()
            .collect();
        if blanks.is_empty() {
            return false;
        }
        let fields: Vec<_> = blanks
            .into_iter()
            .enumerate()
            .map(|(at, token)| {
                let input = cx.new(|cx| {
                    let tab = TEMPLATE_TAB + at as isize;
                    TextInput::new("", false, MESSAGE_BYTES, tab, cx).expect("empty text is valid")
                });
                (token, input)
            })
            .collect();
        self.open_template_dialog(window, cx);
        fields[0].1.read(cx).focus_handle(cx).focus(window, cx);
        if let Some(editor) = &mut self.alert_templates.editor {
            editor.page = Page::Fill(Box::new(FillPage {
                template: template.clone(),
                fields,
            }));
        }
        true
    }

    pub(super) fn confirm_texts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Page::Fill(page)) = self.alert_templates.editor.as_ref().map(|e| &e.page) else {
            return;
        };
        let mut typed = Vec::new();
        for (token, input) in &page.fields {
            let text = line(input, cx);
            if text.is_empty() {
                input.read(cx).focus_handle(cx).focus(window, cx);
                self.dialog_message = Some(t!(Msg::TemplateTextEmpty).into());
                return;
            }
            typed.push((token.id, text));
        }
        // The message is measured with its texts; a timer counts as its mark.
        let now = chrono::Utc::now();
        let tokens = &self.alert_templates.tokens;
        let services = self.services();
        let filled = token::fill(&page.template.text, tokens, &typed, None, &services, &now);
        if filled.text.chars().count() > alerts::MAX_MESSAGE_CHARS {
            let max = alerts::MAX_MESSAGE_CHARS;
            let first = page.fields[0].1.clone();
            first.read(cx).focus_handle(cx).focus(window, cx);
            self.dialog_message = Some(t!(Msg::ProfileNameTooLong, max = max));
            return;
        }
        let template = page.template.clone();
        self.close_dialog(window, cx);
        self.show_template(template, typed, cx);
    }

    pub(super) fn texts_body(&self, page: &FillPage) -> (String, gpui::AnyElement) {
        let fields = page.fields.iter().enumerate().map(|(at, (token, input))| {
            div()
                .debug_selector(move || format!("template-fill-{at}"))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(token.name.clone()),
                )
                .child(input.clone())
        });
        let body = div()
            .id("template-fill")
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .children(fields);
        let heading = t!(Msg::TemplateFill, name = page.template.name);
        (heading, body.into_any_element())
    }

    /// Puts a template on the output, once its font and the time are read.
    pub(super) fn show_template(
        &mut self,
        template: Template,
        typed: Vec<(Id, String)>,
        cx: &mut Context<Self>,
    ) {
        self.alerts.note = None;
        let format = template.style.format();
        let tokens = self.alert_templates.tokens.clone();
        let services = self.services();
        let used = token::used(&template.text, &tokens);
        let service = |token: &&Token| matches!(token.kind, Kind::Service { .. });
        if services.list.is_empty() && used.iter().any(service) {
            self.alerts.note = Some(t!(Msg::TokenNoServices).into());
            return;
        }
        if format.font.is_none() && used.is_empty() {
            let text = template.text.clone();
            let filled = Filled {
                label: text.clone(),
                text,
                ..Filled::default()
            };
            self.add_message(template, filled, fonts::Resolved::bundled(&format), cx);
            return;
        }
        let session = self.output_session;
        let read = cx.background_executor().spawn(async move {
            let now = chrono::Local::now();
            let until = template.until;
            let filled = token::fill(&template.text, &tokens, &typed, until, &services, &now);
            (template, filled, fonts::shared().resolve(&format))
        });
        cx.spawn(async move |this, cx| {
            let (template, filled, resolved) = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.output_session == session {
                    this.add_message(template, filled, resolved, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
