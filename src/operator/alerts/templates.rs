//! Alert templates (M3-04, EW8-OBS-094): the Message Alert drop-down of the
//! panel, and the Live Alert Editor with its Edit Alert page, laid out as in
//! EasyWorship's manual. Its tokens (M3-05) are in `tokens`.
//!
//! The Edit Alert page draws the message with the raster of the audience
//! output, so a font, a color or an outline is seen before it is public.
use super::*;
use crate::{
    audience::{compositor, text},
    operator::controls::{
        DropDown, DropDownEvent, DropDowns, drop_down, drop_down_row, mark_disabled,
    },
    song_library::palette,
};
use gpui::{UniformListScrollHandle, uniform_list};
use sela::{
    alerts::{
        Display,
        template::{MAX_NAME_CHARS, MAX_TEMPLATES, Style, Template},
        token::{self, MAX_TOKENS, Token},
    },
    arrangement::SectionId,
    format::Align,
    storage::{Command, Id},
};

mod tokens;
use tokens::{FillPage, TokenPage};

const EDITOR_W: f32 = 640.;
const LIST_W: f32 = 200.;
const LIST_H: f32 = 250.;
const MENU_W: f32 = 240.;
const FONT_W: f32 = 160.;
const FONT_ROW_H: f32 = 28.;
const PICK_W: f32 = 170.;
const TOKENS_W: f32 = 88.;
/// The preview is as wide as the screen in small, so a line that fits here
/// fits there; pixels are drawn at twice its size.
const PREVIEW_W: f32 = EDITOR_W - 2. * DIALOG_PAD - 2.;
const PREVIEW_H: Range<f32> = 48.0..116.;
const PREVIEW_SCALE: f32 = 2.;
/// First tab stop of a page; its fields and buttons follow in drawn order.
const TEMPLATE_TAB: isize = DIALOG_TAB_INDEX - 100;
const BUNDLED: &str = "DejaVu Sans";

const ALIGNS: [(Align, Msg); 3] = [
    (Align::Left, Msg::MarginLeft),
    (Align::Center, Msg::OutlineCenter),
    (Align::Right, Msg::MarginRight),
];
const METHODS: [Msg; 3] = [
    Msg::TemplateStatic,
    Msg::TemplateScrolling,
    Msg::TemplateWhenNeeded,
];

#[derive(Clone, Debug)]
pub(crate) enum TemplateJob {
    Load,
    Saved(Id),
    Deleted,
    /// A token saved, or deleted without its id.
    Token(Option<Id>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Font,
    Color,
    Method,
    Count,
    Align,
    Tokens,
    /// Token Name: whose end is the end of the message.
    Until,
}

/// B, I, U, S and O of the formatting row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Toggle {
    Bold,
    Italic,
    Underline,
    Shadow,
    Outline,
}

impl Toggle {
    const ALL: [(Self, &'static str, &'static str, Msg); 5] = [
        (Self::Bold, "template-bold", "B", Msg::TemplateBold),
        (Self::Italic, "template-italic", "I", Msg::TemplateItalic),
        (
            Self::Underline,
            "template-underline",
            "U",
            Msg::TemplateUnderline,
        ),
        (Self::Shadow, "template-shadow", "S", Msg::SectionShadow),
        (Self::Outline, "template-outline", "O", Msg::SectionOutline),
    ];

    fn of(self, style: &mut Style) -> &mut bool {
        match self {
            Self::Bold => &mut style.bold,
            Self::Italic => &mut style.italic,
            Self::Underline => &mut style.underline,
            Self::Shadow => &mut style.shadow,
            Self::Outline => &mut style.outline,
        }
    }
}

pub(crate) struct AlertTemplates {
    /// By name.
    pub(crate) list: Vec<Template>,
    /// By name.
    pub(crate) tokens: Vec<Token>,
    /// The list has to be read from the library.
    stale: bool,
    /// One change waiting for the storage worker.
    change: Option<(Command, TemplateJob)>,
    menu: DropDowns<()>,
    menu_button: FocusHandle,
    menu_rows: Vec<FocusHandle>,
    editor: Option<Editor>,
    /// The change an open page waited for is in the library.
    done: Option<TemplateJob>,
}

struct Editor {
    selected: Option<Id>,
    page: Page,
    rows: Vec<FocusHandle>,
    /// +, −, Use and Edit….
    buttons: [FocusHandle; 4],
    scroll: ScrollHandle,
}

enum Page {
    List,
    Edit(Box<EditPage>),
    /// Asks before the selected template is deleted.
    Delete,
    /// Asks for the Text tokens of a message about to be shown.
    Fill(Box<FillPage>),
}

struct EditPage {
    /// Name and text are in the fields until OK.
    draft: Template,
    name: Entity<TextInput>,
    text: Entity<TextInput>,
    /// The other controls, by distance from the page's first tab stop.
    focus: Vec<FocusHandle>,
    lists: DropDowns<Pick>,
    fonts: UniformListScrollHandle,
    preview: Option<Preview>,
    drawing: Option<Task<()>>,
    /// Display Count is "until a token expires".
    timed: bool,
    /// The countdowns in the message that can end it.
    enders: Vec<(Id, String)>,
    /// The lit row of the open Tokens list (`press_token_row`).
    token_at: Option<usize>,
    /// Add/Edit Token, over this page.
    token: Option<Box<TokenPage>>,
    _typed: Subscription,
}

/// The message as the output draws it, in window pixels.
struct Preview {
    image: Arc<gpui::RenderImage>,
    size: (f32, f32),
    pad: f32,
    /// From the left edge of the band.
    left: f32,
}

impl EditPage {
    fn focus_of(&self, pick: Pick) -> &FocusHandle {
        &self.focus[match pick {
            Pick::Font => 1,
            Pick::Color => 2,
            Pick::Tokens => 8,
            Pick::Method => 11,
            Pick::Count => 12,
            Pick::Align => 13,
            Pick::Until => 14,
        }]
    }

    /// How many choices a drop-down has, and which one is current.
    fn choice(&self, pick: Pick) -> (usize, usize) {
        let draft = &self.draft;
        match pick {
            Pick::Font => {
                let catalog = fonts::shared().catalog();
                let families = catalog.as_ref().map_or(&[][..], |c| c.families());
                let at = draft.style.font.as_ref();
                let at = at.and_then(|font| families.iter().position(|f| f == font));
                (families.len() + 1, at.map_or(0, |at| at + 1))
            }
            Pick::Color => {
                let colors: Vec<[u8; 3]> = palette().into_iter().flatten().collect();
                let at = draft.style.color;
                let at = at.and_then(|color| colors.iter().position(|c| *c == color));
                (colors.len() + 1, at.map_or(0, |at| at + 1))
            }
            Pick::Method => (Display::ALL.len(), draft.display as usize),
            Pick::Count => {
                let at = draft.passes.map_or(ENDLESS, |passes| passes as usize - 1);
                (UNTIL + 1, if self.timed { UNTIL } else { at })
            }
            Pick::Align => {
                let at = ALIGNS.iter().position(|(align, _)| *align == draft.align);
                (ALIGNS.len(), at.unwrap_or_default())
            }
            Pick::Until => {
                let at = self
                    .enders
                    .iter()
                    .position(|(id, _)| Some(*id) == draft.until);
                (self.enders.len(), at.unwrap_or_default())
            }
            // Not a choice; its list is handled apart.
            Pick::Tokens => (1, 0),
        }
    }

    fn choose(&mut self, pick: Pick, choice: usize) {
        let draft = &mut self.draft;
        match pick {
            Pick::Font => {
                let catalog = fonts::shared().catalog();
                draft.style.font = choice
                    .checked_sub(1)
                    .and_then(|at| catalog?.families().get(at).cloned());
            }
            Pick::Color => {
                draft.style.color = choice
                    .checked_sub(1)
                    .and_then(|at| palette().into_iter().flatten().nth(at));
            }
            Pick::Method => draft.display = Display::ALL[choice],
            Pick::Count => {
                self.timed = choice == UNTIL;
                draft.passes = (choice < ENDLESS).then_some(choice as u8 + 1);
                draft.until = None;
                self.pick_ender();
            }
            Pick::Align => draft.align = ALIGNS[choice].0,
            Pick::Until => draft.until = self.enders.get(choice).map(|(id, _)| *id),
            Pick::Tokens => {}
        }
    }

    /// The first countdown in the message, when it waits for none of them.
    fn pick_ender(&mut self) {
        let known = |id: &Id| self.enders.iter().any(|(ender, _)| ender == id);
        if self.timed && !self.draft.until.as_ref().is_some_and(known) {
            self.draft.until = self.enders.first().map(|(id, _)| *id);
        }
    }

    fn label(&self, pick: Pick) -> SharedString {
        let (_, at) = self.choice(pick);
        match pick {
            Pick::Font => match &self.draft.style.font {
                Some(font) => font.clone().into(),
                None => BUNDLED.into(),
            },
            Pick::Color => match self.draft.style.color {
                Some([r, g, b]) => format!("#{r:02X}{g:02X}{b:02X}").into(),
                None => t!(Msg::TemplateAutomatic).into(),
            },
            Pick::Method => t!(METHODS[at]).into(),
            Pick::Count => count_label(at),
            Pick::Align => t!(ALIGNS[at].1).into(),
            Pick::Until => {
                let ender = self.enders.get(at).filter(|_| self.timed);
                ender.map_or_else(SharedString::default, |(_, name)| name.clone().into())
            }
            Pick::Tokens => t!(Msg::TokenList).into(),
        }
    }
}

/// Places in the Display Count list after 1 to 9.
const ENDLESS: usize = alerts::MAX_PASSES as usize;
const UNTIL: usize = ENDLESS + 1;

fn count_label(choice: usize) -> SharedString {
    match choice {
        ENDLESS => t!(Msg::TemplateEndless).into(),
        UNTIL => t!(Msg::TemplateUntil).into(),
        times => (times + 1).to_string().into(),
    }
}

/// The message as `output` shows it, in small and in the audience's raster;
/// of a scrolling one the start.
fn draw_preview(
    template: &Template,
    tokens: &[Token],
    automatic: [u8; 3],
    output: Extent,
) -> Option<Preview> {
    // More than the preview is wide.
    let still = template.display == Display::Static;
    let kept = if still { usize::MAX } else { 150 };
    let text = token::example(&template.text, tokens);
    let text: String = text.chars().take(kept).collect();
    let resolved = fonts::shared().resolve(&template.style.format());
    let align = if still { template.align } else { Align::Center };
    let style = sela::scene::TextStyle {
        synth_bold: resolved.synth_bold(),
        synth_italic: resolved.synth_italic(),
        ..template.style.text(automatic, align)
    };
    let small = PREVIEW_W * PREVIEW_SCALE / output.width as f32;
    let spec = text::StripSpec {
        font: resolved.face().bytes(),
        face_index: resolved.face().index(),
        font_size: alerts::message_size(output) * small,
        style: &style,
        scale: output.height as f32 / slides::REFERENCE_HEIGHT as f32 * small,
        wrap: still.then(|| alerts::still_width(output) * small),
        tabular: true,
    };
    let strip = text::strip(&text, &spec).ok()?;
    let blend = compositor::Blend::from_style(&style);
    let pixels = compositor::blend_clear(&strip.layers.coverage(), &blend);
    let (width, height) = (strip.width + 2 * strip.pad, strip.height + 2 * strip.pad);
    let buffer = image::RgbaImage::from_raw(width, height, pixels)?;
    let own = |pixels: u32| pixels as f32 / PREVIEW_SCALE;
    let room = alerts::still_width(output) * small / PREVIEW_SCALE;
    let edge = (PREVIEW_W - room) / 2.;
    let spare = room - own(strip.width);
    let fits = still || (template.display == Display::WhenNeeded && spare >= 0.);
    Some(Preview {
        image: Arc::new(gpui::RenderImage::new([image::Frame::new(buffer)])),
        size: (own(strip.width), own(strip.height)),
        pad: own(strip.pad),
        left: match align {
            Align::Center if fits => edge + spare / 2.,
            Align::Right if fits => edge + spare,
            _ => edge,
        },
    })
}

impl AlertTemplates {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            list: Vec::new(),
            tokens: Vec::new(),
            stale: true,
            change: None,
            menu: DropDowns::default(),
            menu_button: panel_focus(cx),
            menu_rows: Vec::new(),
            editor: None,
            done: None,
        }
    }

    fn get(&self, id: Id) -> Option<&Template> {
        self.list.iter().find(|t| t.id == id)
    }

    fn selected(&self) -> Option<&Template> {
        self.get(self.editor.as_ref()?.selected?)
    }

    fn page(&mut self) -> Option<&mut EditPage> {
        match &mut self.editor.as_mut()?.page {
            Page::Edit(page) => Some(page),
            _ => None,
        }
    }

    pub(super) fn menu_open(&self) -> bool {
        self.menu.open.is_some()
    }

    pub(super) fn close_menu(&mut self) {
        self.menu.open = None;
    }

    /// Nothing waits for the library.
    #[cfg(test)]
    pub(crate) fn settled(&self) -> bool {
        !self.stale && self.change.is_none() && self.done.is_none()
    }
}

impl Operator {
    // -----------------------------------------------------------------------
    // Library

    /// The next storage request: a change, else the list.
    pub(crate) fn take_template_job(&mut self) -> Option<(Command, Request)> {
        let state = &mut self.alert_templates;
        let (command, job) = match state.change.take() {
            Some(change) => change,
            None if std::mem::take(&mut state.stale) => (Command::AlertBook, TemplateJob::Load),
            None => return None,
        };
        Some((command, Request::AlertTemplates(job)))
    }

    fn templates_busy(&self) -> bool {
        self.alert_templates.change.is_some()
            || matches!(
                &self.request,
                Some(Request::AlertTemplates(
                    TemplateJob::Saved(_) | TemplateJob::Deleted | TemplateJob::Token(_)
                ))
            )
    }

    pub(crate) fn templates_replied(
        &mut self,
        job: TemplateJob,
        reply: Result<Reply, storage::Error>,
    ) {
        match reply {
            Ok(Reply::AlertBook(book)) => {
                self.alert_templates.list = book.templates;
                self.alert_templates.tokens = book.tokens;
                if let TemplateJob::Saved(_) | TemplateJob::Token(_) = job {
                    self.alert_templates.done = Some(job);
                }
            }
            Ok(_) => {}
            Err(error) => {
                let message = match error {
                    storage::Error::Conflict => t!(Msg::TokenNameTaken).into(),
                    storage::Error::Budget if matches!(job, TemplateJob::Token(_)) => {
                        t!(Msg::TokensFull, max = MAX_TOKENS)
                    }
                    storage::Error::Missing => t!(Msg::TemplateGone).into(),
                    storage::Error::Budget => t!(Msg::TemplatesFull, max = MAX_TEMPLATES),
                    error => t!(Msg::TemplatesFailed, error = format!("{error:?}")),
                };
                if self.dialog == Some(Dialog::AlertTemplates) {
                    self.dialog_message = Some(message);
                } else {
                    self.alerts.note = Some(message);
                }
                // Whatever happened, show what the library holds.
                self.alert_templates.stale = !matches!(job, TemplateJob::Load);
            }
        }
    }

    fn change_templates(&mut self, command: Command, job: TemplateJob, cx: &mut Context<Self>) {
        self.dialog_message = None;
        self.alert_templates.change = Some((command, job));
        self.poll(cx);
    }

    // -----------------------------------------------------------------------
    // Showing one

    /// Shows a template, after asking for the texts it leaves open.
    fn use_template(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(template) = self.alert_templates.get(id).cloned() else {
            return;
        };
        if !self.ask_texts(&template, window, cx) {
            self.show_template(template, Vec::new(), cx);
        }
    }

    // -----------------------------------------------------------------------
    // Message Alert ▾

    pub(super) fn close_template_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.alert_templates.menu.open = None;
        self.alert_templates.menu_button.focus(window, cx);
    }

    /// The items' focus: the templates, then the two commands.
    fn menu_items(&self) -> Vec<FocusHandle> {
        let state = &self.alert_templates;
        let rows = state.menu_rows.iter().take(state.list.len()).cloned();
        rows.chain([
            self.controls[Control::AlertNew].clone(),
            self.controls[Control::AlertTemplates].clone(),
        ])
        .collect()
    }

    fn step_menu(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.menu_items();
        let at = items.iter().position(|item| item.is_focused(window));
        let next = match at {
            None if forward => 0,
            None => items.len() - 1,
            Some(at) if forward => (at + 1) % items.len(),
            Some(at) => (at + items.len() - 1) % items.len(),
        };
        items[next].focus(window, cx);
        cx.notify();
    }

    fn message_menu_event(
        &mut self,
        event: DropDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.alert_templates.menu.handle((), event);
        if let DropDownEvent::Step(_) = event {
            self.alert_templates.menu.open = Some(());
        }
        if self.alert_templates.menu_open() {
            while self.alert_templates.menu_rows.len() < self.alert_templates.list.len() {
                self.alert_templates.menu_rows.push(panel_focus(cx));
            }
            self.menu_items()[0].focus(window, cx);
        }
    }

    /// "Message Alert ▾" over the running messages.
    pub(super) fn message_menu(&self, on: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let state = &self.alert_templates;
        let list = state.menu_open().then(|| {
            let rows = state.list.iter().enumerate().map(|(at, template)| {
                let (id, focus) = (template.id, state.menu_rows[at].clone());
                let key = focus.clone();
                let run = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    if on {
                        this.close_template_menu(window, cx);
                        this.use_template(id, window, cx);
                    }
                };
                drop_down_row(
                    format!("alerts-template-{at}"),
                    template.name.clone(),
                    false,
                    run,
                    cx,
                )
                .track_focus(&focus)
                .key_context("SelaControl")
                .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                .when(!on, |d| mark_disabled(d).text_color(rgb(DISABLED)))
                .on_action(cx.listener(
                    move |this, _: &ActivateControl, window, cx| {
                        if key.is_focused(window) {
                            window.prevent_default();
                            run(this, window, cx);
                            cx.notify();
                        }
                    },
                ))
            });
            let templates = div()
                .id("alerts-template-list")
                .max_h(px(8. * CONTROL_H))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(rows);
            div()
                .id("alerts-message-list")
                .role(Role::Menu)
                .aria_label(t!(Msg::AlertsMessages))
                .accessibility_id("alerts-message-list")
                .key_context("SelaPopupMenu")
                .on_action(cx.listener(|this, _: &MenuNext, window, cx| {
                    this.step_menu(true, window, cx);
                }))
                .on_action(cx.listener(|this, _: &MenuPrevious, window, cx| {
                    this.step_menu(false, window, cx);
                }))
                .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                    this.step_menu(true, window, cx);
                }))
                .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
                    this.step_menu(false, window, cx);
                }))
                .w(px(MENU_W))
                .flex()
                .flex_col()
                .when(!state.list.is_empty(), |d| {
                    d.child(templates)
                        .child(div().flex_shrink_0().my_1().h(px(1.)).bg(rgb(BORDER)))
                })
                .child(
                    self.menu_button(
                        Control::AlertNew,
                        "alerts-new-message",
                        t!(Msg::AlertsNewMessage),
                        cx,
                    )
                    .px_2()
                    .when(!on, |d| mark_disabled(d).text_color(rgb(DISABLED))),
                )
                .child(
                    self.menu_button(
                        Control::AlertTemplates,
                        "alerts-templates",
                        t!(Msg::AlertsTemplates),
                        cx,
                    )
                    .px_2(),
                )
                .into_any_element()
        });
        let spec = DropDown {
            id: "alerts-message-menu".into(),
            name: t!(Msg::AlertsMessages),
            value: t!(Msg::AlertsMessages).into(),
            face: None,
            width: 150.,
            enabled: true,
            focus: &state.menu_button,
            list,
        };
        drop_down(spec, Self::message_menu_event, cx)
    }

    // -----------------------------------------------------------------------
    // Live Alert Editor

    /// "Create/Edit alert template…". Needs no Live output.
    pub(crate) fn open_alert_templates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.alert_templates.menu_open() {
            self.close_template_menu(window, cx);
        }
        if self.dialog.is_some() || self.worker.is_none() {
            return;
        }
        self.open_template_dialog(window, cx);
        self.focus_template_list(window, cx);
    }

    fn open_template_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_dialog(Dialog::AlertTemplates, window, cx);
        let stop = |at: isize, cx: &mut Context<Self>| {
            cx.focus_handle()
                .tab_index(TEMPLATE_TAB + at)
                .tab_stop(true)
        };
        self.alert_templates.editor = Some(Editor {
            selected: self.alert_templates.list.first().map(|t| t.id),
            page: Page::List,
            rows: Vec::new(),
            buttons: std::array::from_fn(|at| stop(1 + at as isize, cx)),
            scroll: ScrollHandle::new(),
        });
    }

    /// The selected row, or + while there is none.
    fn focus_template_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.alert_templates;
        let Some(editor) = &mut state.editor else {
            return;
        };
        while editor.rows.len() < state.list.len() {
            let row = cx.focus_handle().tab_index(TEMPLATE_TAB).tab_stop(true);
            editor.rows.push(row);
        }
        let at = state
            .list
            .iter()
            .position(|t| Some(t.id) == editor.selected);
        match at {
            Some(at) => {
                editor.scroll.scroll_to_item(at);
                editor.rows[at].focus(window, cx);
            }
            None => editor.buttons[0].focus(window, cx),
        }
        cx.notify();
    }

    fn select_template(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.alert_templates.editor {
            editor.selected = Some(id);
        }
        self.dialog_message = None;
        self.focus_template_list(window, cx);
    }

    fn step_template(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let state = &self.alert_templates;
        let selected = state.editor.as_ref().and_then(|e| e.selected);
        let Some(at) = state.list.iter().position(|t| Some(t.id) == selected) else {
            return;
        };
        let next = if forward {
            (at + 1).min(state.list.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        self.select_template(state.list[next].id, window, cx);
    }

    /// +, −, Use and Edit…, by place in `Editor::buttons`.
    fn press_template_button(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.templates_busy() || !self.template_button_enabled(at) {
            return;
        }
        self.dialog_message = None;
        let selected = self.alert_templates.selected().cloned();
        match (at, selected) {
            (0, _) => self.edit_template(Template::new(SectionId::allocate().0), window, cx),
            (1, Some(_)) => {
                if let Some(editor) = &mut self.alert_templates.editor {
                    editor.page = Page::Delete;
                }
                self.controls[Control::DialogCancel].focus(window, cx);
            }
            (2, Some(template)) => {
                self.close_dialog(window, cx);
                self.use_template(template.id, window, cx);
            }
            (3, Some(template)) => self.edit_template(template, window, cx),
            _ => {}
        }
        cx.notify();
    }

    fn template_button_enabled(&self, at: usize) -> bool {
        let selected = self.alert_templates.selected().is_some();
        match at {
            0 => self.alert_templates.list.len() < MAX_TEMPLATES,
            2 => selected && self.alerts_ready() && self.settings.current.alerts.message,
            _ => selected,
        }
    }

    fn edit_template(&mut self, draft: Template, window: &mut Window, cx: &mut Context<Self>) {
        let focus: Vec<FocusHandle> = (0..15)
            .map(|at| {
                cx.focus_handle()
                    .tab_index(TEMPLATE_TAB + at)
                    .tab_stop(true)
            })
            .collect();
        let field = |text: &str, max: usize, tab, id, name, cx: &mut Context<Self>| {
            cx.new(|cx| {
                // Room to type past the limit, so it can be named.
                let bytes = 2 * max * char::MAX.len_utf8();
                let mut input = TextInput::new(text, false, bytes, TEMPLATE_TAB + tab, cx)
                    .expect("a stored template holds single lines");
                input.set_accessible(id, name);
                input
            })
        };
        let name = field(
            &draft.name,
            MAX_NAME_CHARS,
            0,
            "template-name",
            t!(Msg::TemplateName),
            cx,
        );
        let text = field(
            &draft.text,
            alerts::MAX_MESSAGE_CHARS,
            10,
            "template-text",
            t!(Msg::AlertsMessage),
            cx,
        );
        name.update(cx, |name, cx| name.select_all(cx));
        name.read(cx).focus_handle(cx).focus(window, cx);
        let typed = cx.observe(&text, |this, _, cx| this.draw_template(cx));
        if let Some(editor) = &mut self.alert_templates.editor {
            editor.page = Page::Edit(Box::new(EditPage {
                timed: draft.until.is_some(),
                enders: Vec::new(),
                token_at: None,
                token: None,
                draft,
                name,
                text,
                focus,
                lists: DropDowns::default(),
                fonts: UniformListScrollHandle::new(),
                preview: None,
                drawing: None,
                _typed: typed,
            }));
        }
        self.draw_template(cx);
    }

    /// Draws the preview again, off the UI thread; a newer call replaces the
    /// one before it.
    fn draw_template(&mut self, cx: &mut Context<Self>) {
        let automatic = self.settings.current.alerts.look.message.text_color();
        let output = self.slide_extent();
        let tokens = self.alert_templates.tokens.clone();
        let Some(page) = self.alert_templates.page() else {
            return;
        };
        let template = Template {
            text: alerts::clean(page.text.read(cx).text(), alerts::MAX_MESSAGE_CHARS),
            ..page.draft.clone()
        };
        let enders = token::used(&template.text, &tokens).into_iter();
        page.enders = enders
            .filter(|token| token.kind.expires())
            .map(|token| (token.id, token.name.clone()))
            .collect();
        page.pick_ender();
        let draw = cx.background_executor().spawn(async move {
            (!template.text.is_empty())
                .then(|| draw_preview(&template, &tokens, automatic, output))
                .flatten()
        });
        page.drawing = Some(cx.spawn(async move |this, cx| {
            let preview = draw.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(page) = this.alert_templates.page()
                    && let Some(old) = std::mem::replace(&mut page.preview, preview)
                {
                    cx.drop_image(old.image, None);
                }
                cx.notify();
            });
        }));
    }

    /// Ends the Edit Alert page, or the whole editor with its dialog.
    fn drop_template_page(&mut self, cx: &mut Context<Self>) {
        if let Some(old) = self
            .alert_templates
            .page()
            .and_then(|page| page.preview.take())
        {
            cx.drop_image(old.image, None);
        }
        if let Some(editor) = &mut self.alert_templates.editor {
            editor.page = Page::List;
        }
    }

    pub(crate) fn close_template_editor(&mut self, cx: &mut Context<Self>) {
        self.drop_template_page(cx);
        self.alert_templates.editor = None;
    }

    /// OK on the Edit Alert page, Yes on the question.
    pub(crate) fn confirm_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.templates_busy() {
            return;
        }
        let Some(editor) = &self.alert_templates.editor else {
            return;
        };
        match &editor.page {
            Page::List => {}
            Page::Fill(_) => self.confirm_texts(window, cx),
            Page::Edit(page) if page.token.is_some() => self.confirm_token(window, cx),
            Page::Delete => {
                let Some(id) = editor.selected else { return };
                let list = &self.alert_templates.list;
                let at = list.iter().position(|t| t.id == id).unwrap_or_default();
                // The row that takes its place, else the one before it.
                let next = list.get(at + 1).or(at.checked_sub(1).map(|at| &list[at]));
                let next = next.map(|t| t.id);
                self.change_templates(Command::DeleteAlertTemplate(id), TemplateJob::Deleted, cx);
                if let Some(editor) = &mut self.alert_templates.editor {
                    editor.selected = next;
                    editor.page = Page::List;
                }
                self.focus_template_list(window, cx);
            }
            Page::Edit(page) => {
                let line =
                    |input: &Entity<TextInput>| alerts::clean(input.read(cx).text(), usize::MAX);
                let template = Template {
                    name: line(&page.name),
                    text: line(&page.text),
                    ..page.draft.clone()
                };
                let long = |text: &str, max| {
                    (text.chars().count() > max).then(|| t!(Msg::ProfileNameTooLong, max = max))
                };
                let refusal = if template.name.is_empty() {
                    Some((t!(Msg::CollectionNameEmpty).into(), &page.name))
                } else if let Some(message) = long(&template.name, MAX_NAME_CHARS) {
                    Some((message, &page.name))
                } else if template.text.is_empty() {
                    Some((t!(Msg::TemplateTextEmpty).into(), &page.text))
                } else {
                    long(&template.text, alerts::MAX_MESSAGE_CHARS)
                        .map(|message| (message, &page.text))
                };
                if let Some((message, field)) = refusal {
                    field.read(cx).focus_handle(cx).focus(window, cx);
                    self.dialog_message = Some(message);
                    return;
                }
                if page.timed && page.enders.is_empty() {
                    page.text.read(cx).focus_handle(cx).focus(window, cx);
                    self.dialog_message = Some(t!(Msg::TemplateNoCountdown).into());
                    return;
                }
                let id = template.id;
                self.change_templates(
                    Command::SaveAlertTemplate(template),
                    TemplateJob::Saved(id),
                    cx,
                );
            }
        }
    }

    /// Back to the list once the library holds the template. Called from
    /// `render`, which has the window.
    pub(crate) fn finish_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.alert_templates.done.take() {
            Some(TemplateJob::Saved(id)) => {
                let page = self.alert_templates.page();
                if page.is_some_and(|p| p.draft.id == id) {
                    self.drop_template_page(cx);
                    self.select_template(id, window, cx);
                }
            }
            Some(TemplateJob::Token(id)) => self.finish_token(id, window, cx),
            _ => {}
        }
    }

    /// Esc, Cancel, No and Close: an open list, the page, then the dialog.
    pub(crate) fn leave_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave_token(window, cx) {
            return;
        }
        if let Some(page) = self.alert_templates.page()
            && page.lists.open.is_some()
        {
            page.lists.open = None;
            return;
        }
        self.dialog_message = None;
        match &self.alert_templates.editor {
            Some(editor) if !matches!(editor.page, Page::List | Page::Fill(_)) => {
                self.drop_template_page(cx);
                self.focus_template_list(window, cx);
            }
            _ => self.close_dialog(window, cx),
        }
    }

    fn pick_event(
        &mut self,
        pick: Pick,
        event: DropDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let last_token = 2 * self.alert_templates.tokens.len();
        let Some(page) = self.alert_templates.page() else {
            return;
        };
        if pick == Pick::Tokens {
            // A list of commands: the arrows light a row, Enter presses it.
            let open = page.lists.open == Some(pick);
            match (event, page.token_at) {
                (DropDownEvent::Step(forward), at) => {
                    page.token_at = Some(match at.filter(|_| open) {
                        Some(at) if forward => (at + 1).min(last_token),
                        Some(at) => at.saturating_sub(1),
                        None => 0,
                    });
                    page.lists.open = Some(pick);
                }
                (DropDownEvent::Toggle, Some(at)) if open => self.press_token_row(at, window, cx),
                (event, _) => {
                    page.token_at = None;
                    page.lists.handle(pick, event);
                }
            }
            return;
        }
        let (count, at) = page.choice(pick);
        match event {
            DropDownEvent::Step(forward) => {
                let next = if forward {
                    (at + 1).min(count - 1)
                } else {
                    at.saturating_sub(1)
                };
                self.choose_pick(pick, next, false, cx);
            }
            event => {
                page.lists.handle(pick, event);
                if page.lists.open == Some(Pick::Font) {
                    page.fonts.scroll_to_item(at, gpui::ScrollStrategy::Center);
                }
            }
        }
    }

    fn choose_pick(&mut self, pick: Pick, choice: usize, close: bool, cx: &mut Context<Self>) {
        if let Some(page) = self.alert_templates.page() {
            page.choose(pick, choice);
            if close {
                page.lists.open = None;
            }
        }
        if pick != Pick::Count {
            self.draw_template(cx);
        }
    }

    pub(crate) fn alert_templates_overlay(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if self.dialog != Some(Dialog::AlertTemplates) {
            return None;
        }
        let state = &mut self.alert_templates;
        let editor = state.editor.as_mut()?;
        while editor.rows.len() < state.list.len() {
            let row = cx.focus_handle().tab_index(TEMPLATE_TAB).tab_stop(true);
            editor.rows.push(row);
        }
        let ok = |this: &Self, label, look, cx: &mut Context<Self>| {
            this.dialog_button(Control::DialogConfirm, "dialog-confirm", label, look, cx)
        };
        let cancel = |this: &Self, label, cx: &mut Context<Self>| {
            let id = "dialog-cancel";
            this.dialog_button(Control::DialogCancel, id, label, Look::Secondary, cx)
        };
        let editor = self.alert_templates.editor.as_ref()?;
        let (heading, width, body, buttons) = match &editor.page {
            Page::List => (
                t!(Msg::TemplatesHeading).to_string(),
                EDITOR_W,
                self.templates_page(editor, cx),
                vec![cancel(self, t!(Msg::PreflightClose), cx)],
            ),
            Page::Fill(page) => {
                let (heading, body) = self.texts_body(page);
                let buttons = vec![
                    ok(self, t!(Msg::ButtonOk), Look::Primary, cx),
                    cancel(self, t!(Msg::ButtonCancel), cx),
                ];
                (heading, 420., body, buttons)
            }
            Page::Edit(page) => match &page.token {
                Some(token) => {
                    let (heading, width, body, asks) = self.token_body(token, cx);
                    let buttons = if asks {
                        vec![
                            ok(self, t!(Msg::ConfirmYes), Look::Secondary, cx)
                                .text_color(rgb(ERROR)),
                            cancel(self, t!(Msg::ButtonNo), cx),
                        ]
                    } else {
                        vec![
                            ok(self, t!(Msg::ButtonOk), Look::Primary, cx),
                            cancel(self, t!(Msg::ButtonCancel), cx),
                        ]
                    };
                    (heading, width, body, buttons)
                }
                None => (
                    t!(Msg::TemplateEditHeading).to_string(),
                    EDITOR_W,
                    self.template_page(page, cx),
                    vec![
                        ok(self, t!(Msg::ButtonOk), Look::Primary, cx),
                        cancel(self, t!(Msg::ButtonCancel), cx),
                    ],
                ),
            },
            Page::Delete => {
                let name = self.alert_templates.selected().map(|t| t.name.clone());
                (
                    t!(Msg::TemplateDelete, name = name.unwrap_or_default()),
                    400.,
                    div()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(t!(Msg::TemplateDeleteNote))
                        .into_any_element(),
                    vec![
                        ok(self, t!(Msg::ConfirmYes), Look::Secondary, cx).text_color(rgb(ERROR)),
                        cancel(self, t!(Msg::ButtonNo), cx),
                    ],
                )
            }
        };
        let panel = dialog_surface()
            .id("templates-dialog")
            .debug_selector(|| "templates-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading.clone())
            .accessibility_id("templates-dialog")
            .w(px(width))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            // The fields keep Enter to themselves; here it means OK.
            .capture_action(cx.listener(|this, _: &text_input::Enter, window, cx| {
                cx.stop_propagation();
                this.confirm_template(window, cx);
                cx.notify();
            }))
            .child(dialog_title(heading))
            .child(body)
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("templates-message")
                    .debug_selector(|| "templates-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("templates-message")
                    .flex_shrink_0()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(ERROR))
                    .child(message)
            }))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .mt_1()
                    .justify_end()
                    .gap_2()
                    .children(buttons),
            )
            .into_any_element();
        Some(self.modal("templates-backdrop", panel, cx))
    }

    /// One of +, −, Use and Edit….
    fn template_button(
        &self,
        editor: &Editor,
        at: usize,
        id: &'static str,
        label: &'static str,
        name: Msg,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let enabled = self.template_button_enabled(at);
        let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.press_template_button(at, window, cx);
        };
        push_button(id, t!(name), &editor.buttons[at], None, press, cx)
            .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
            .child(label)
    }

    /// The templates with + and − under them, and what the selected one says.
    fn templates_page(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::AnyElement {
        let state = &self.alert_templates;
        let rows = state.list.iter().enumerate().map(|(at, template)| {
            let id = template.id;
            let selected = editor.selected == Some(id);
            div()
                .id(("template-row", at))
                .debug_selector(move || format!("template-row-{at}"))
                .role(Role::ListItem)
                .aria_label(template.name.clone())
                .aria_selected(selected)
                .accessibility_id(format!("template-row-{at}"))
                .track_focus(&editor.rows[at])
                .key_context("SelaControl")
                .h(px(CONTROL_H))
                .px_2()
                .flex()
                .flex_shrink_0()
                .items_center()
                .rounded(px(RADIUS))
                .cursor_pointer()
                .map(|d| match selected {
                    true => d.bg(rgb(SELECTED_ROW)),
                    false => d.hover(|d| d.bg(rgb(HOVER))),
                })
                .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                    window.prevent_default();
                    this.select_template(id, window, cx);
                }))
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            this.select_template(id, window, cx);
                        }
                    }),
                )
                .child(div().min_w_0().truncate().child(template.name.clone()))
        });
        let list = div()
            .id("template-list")
            .debug_selector(|| "template-list".into())
            .role(Role::List)
            .aria_label(t!(Msg::TemplatesHeading))
            .accessibility_id("template-list")
            .key_context("SelaPopupMenu")
            .on_action(cx.listener(|this, _: &MenuNext, window, cx| {
                this.step_template(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MenuPrevious, window, cx| {
                this.step_template(false, window, cx);
            }))
            .flex_1()
            .min_h_0()
            .p(px(SPACE_XS))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&editor.scroll)
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(FIELD_BORDER))
            .bg(rgb(FIELD))
            .children(rows);
        let sign = |at, id, sign, name, cx: &mut Context<Self>| {
            self.template_button(editor, at, id, sign, name, cx)
                .px_0()
                .w(px(CONTROL_H + 2.))
        };
        let left = div()
            .w(px(LIST_W))
            .flex_shrink_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(list)
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(sign(0, "template-add", "+", Msg::TemplateAdd, cx))
                    .child(sign(
                        1,
                        "template-delete",
                        "\u{2212}",
                        Msg::TemplateRemove,
                        cx,
                    )),
            );
        let right = div().flex_1().min_w_0().min_h_0().flex().flex_col().gap_2();
        let right = match state.selected() {
            None => right.child(
                div()
                    .id("templates-empty")
                    .debug_selector(|| "templates-empty".into())
                    .role(Role::Label)
                    .aria_label(t!(Msg::TemplatesEmpty))
                    .aria_value(t!(Msg::TemplatesEmpty))
                    .accessibility_id("templates-empty")
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::TemplatesEmpty)),
            ),
            Some(template) => right
                .child(caption(Msg::TemplateName))
                .child(
                    div()
                        .flex_shrink_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(template.name.clone()),
                )
                .child(caption(Msg::AlertsMessage).mt_1())
                .child(
                    div()
                        .id("template-message")
                        .debug_selector(|| "template-message".into())
                        .role(Role::Label)
                        .aria_label(template.text.clone())
                        .aria_value(template.text.clone())
                        .accessibility_id("template-message")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p_2()
                        .rounded(px(RADIUS))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .child(template.text.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_between()
                        .child(
                            self.template_button(
                                editor,
                                2,
                                "template-use",
                                t!(Msg::TemplateUse),
                                Msg::TemplateUse,
                                cx,
                            )
                            .min_w(px(76.)),
                        )
                        .child(
                            self.template_button(
                                editor,
                                3,
                                "template-edit",
                                t!(Msg::ProfileEdit),
                                Msg::ProfileEdit,
                                cx,
                            )
                            .min_w(px(76.)),
                        ),
                ),
        };
        div()
            .flex()
            .min_h_0()
            .h(px(LIST_H))
            .gap(px(SPACE_L))
            .child(left)
            .child(right)
            .into_any_element()
    }

    fn template_pick(
        &self,
        page: &EditPage,
        pick: Pick,
        id: &'static str,
        name: Msg,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (count, at) = page.choice(pick);
        let list = (page.lists.open == Some(pick)).then(|| match pick {
            Pick::Font => self.font_list(page, count, at, cx),
            Pick::Color => self.color_list(at, cx),
            Pick::Tokens => self.token_list(page, cx),
            _ => {
                let label = |choice: usize| -> SharedString {
                    match pick {
                        Pick::Method => t!(METHODS[choice]).into(),
                        Pick::Align => t!(ALIGNS[choice].1).into(),
                        Pick::Until => page.enders[choice].1.clone().into(),
                        _ => count_label(choice),
                    }
                };
                let rows = (0..count).map(|choice| {
                    let choose = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                        this.choose_pick(pick, choice, true, cx);
                    };
                    drop_down_row(
                        format!("{id}-{choice}"),
                        label(choice),
                        choice == at,
                        choose,
                        cx,
                    )
                });
                div().children(rows).into_any_element()
            }
        });
        let automatic = self.settings.current.alerts.look.message.text_color();
        let face = (pick == Pick::Color).then(|| {
            let [r, g, b] = page.draft.style.color.unwrap_or(automatic).map(u32::from);
            div()
                .w(px(26.))
                .h(px(14.))
                .rounded(px(RADIUS_SMALL))
                .border_1()
                .border_color(rgb(FIELD_BORDER))
                .bg(rgb(r << 16 | g << 8 | b))
                .into_any_element()
        });
        let spec = DropDown {
            id: id.into(),
            name: t!(name),
            value: page.label(pick),
            face,
            width: match pick {
                Pick::Font => FONT_W,
                Pick::Color => 62.,
                Pick::Tokens => TOKENS_W,
                _ => PICK_W,
            },
            enabled,
            focus: page.focus_of(pick),
            list,
        };
        let on = move |this: &mut Self, event, window: &mut Window, cx: &mut Context<Self>| {
            this.pick_event(pick, event, window, cx);
        };
        drop_down(spec, on, cx)
    }

    /// The installed families, each with a sample in itself. Only the rows in
    /// view are drawn, so only their fonts are loaded.
    fn font_list(
        &self,
        page: &EditPage,
        count: usize,
        at: usize,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        div()
            .w(px(340.))
            .h(px(FONT_ROW_H * count.min(9) as f32))
            .child(
                uniform_list(
                    "template-fonts",
                    count,
                    cx.processor(move |_, range: Range<usize>, _, cx| {
                        let catalog = fonts::shared().catalog();
                        let families = catalog.as_ref().map_or(&[][..], |c| c.families());
                        range
                            .filter_map(|choice| {
                                let (name, family) = match choice.checked_sub(1) {
                                    None => {
                                        (t!(Msg::BundledFont, name = BUNDLED), BUNDLED.to_owned())
                                    }
                                    Some(at) => {
                                        let family = families.get(at)?.clone();
                                        (family.clone(), family)
                                    }
                                };
                                let choose =
                                    move |this: &mut Self,
                                          _: &mut Window,
                                          cx: &mut Context<Self>| {
                                        this.choose_pick(Pick::Font, choice, true, cx);
                                    };
                                let sample = div()
                                    .flex_shrink_0()
                                    .w(px(120.))
                                    .truncate()
                                    .text_size(px(15.))
                                    .font_family(SharedString::from(family.clone()))
                                    .child(family);
                                Some(
                                    drop_down_row(
                                        format!("template-font-{choice}"),
                                        name,
                                        choice == at,
                                        choose,
                                        cx,
                                    )
                                    .w_full()
                                    .h(px(FONT_ROW_H))
                                    .child(sample),
                                )
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&page.fonts)
                .size_full(),
            )
            .into_any_element()
    }

    /// Automatic, then the swatches of the song editor.
    fn color_list(&self, at: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let rows = palette();
        let columns = rows[0].len();
        let swatches = rows.into_iter().enumerate().map(|(row, colors)| {
            let cells = colors.into_iter().enumerate().map(|(column, color)| {
                let choice = 1 + row * columns + column;
                let [r, g, b] = color;
                let name = format!("#{r:02X}{g:02X}{b:02X}");
                let [r, g, b] = color.map(u32::from);
                div()
                    .id(("template-color", choice))
                    .debug_selector(move || format!("template-color-{choice}"))
                    .role(Role::MenuItem)
                    .aria_label(name)
                    .accessibility_id(format!("template-color-{choice}"))
                    .size(px(18.))
                    .rounded(px(RADIUS_SMALL))
                    .border_1()
                    .border_color(rgb(if choice == at { ACCENT } else { FIELD_BORDER }))
                    .when(choice == at, |d| d.border_2())
                    .bg(rgb(r << 16 | g << 8 | b))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_pick(Pick::Color, choice, true, cx);
                        cx.notify();
                    }))
            });
            div().flex().gap(px(2.)).children(cells.collect::<Vec<_>>())
        });
        let swatches = swatches.collect::<Vec<_>>();
        let choose = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            this.choose_pick(Pick::Color, 0, true, cx);
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(drop_down_row(
                "template-color-0".into(),
                t!(Msg::TemplateAutomatic),
                at == 0,
                choose,
                cx,
            ))
            .child(div().p_1().flex().flex_col().gap(px(2.)).children(swatches))
            .into_any_element()
    }

    /// The Edit Alert page.
    fn template_page(&self, page: &EditPage, cx: &mut Context<Self>) -> gpui::AnyElement {
        let style = &page.draft.style;
        let toggles = Toggle::ALL
            .into_iter()
            .enumerate()
            .map(|(at, (toggle, id, letter, name))| {
                let on = *toggle.of(&mut style.clone());
                let press = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    if let Some(page) = this.alert_templates.page() {
                        let value = toggle.of(&mut page.draft.style);
                        *value = !*value;
                    }
                    this.draw_template(cx);
                };
                push_button(id, t!(name), &page.focus[3 + at], Some(on), press, cx)
                    .px_0()
                    .w(px(CONTROL_H + 2.))
                    .map(|d| match toggle {
                        Toggle::Bold => d.font_weight(FontWeight::BOLD),
                        Toggle::Italic => d.italic(),
                        Toggle::Underline => d.underline(),
                        Toggle::Shadow | Toggle::Outline => d,
                    })
                    .child(letter)
            })
            .collect::<Vec<_>>();
        let reset = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            if let Some(page) = this.alert_templates.page() {
                page.draft.style = Style::default();
            }
            this.draw_template(cx);
        };
        let format = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(self.template_pick(
                page,
                Pick::Font,
                "template-font",
                Msg::SectionFont,
                true,
                cx,
            ))
            .child(self.template_pick(
                page,
                Pick::Color,
                "template-color",
                Msg::ColorLabel,
                true,
                cx,
            ))
            .children(toggles)
            .child(self.template_pick(
                page,
                Pick::Tokens,
                "template-tokens",
                Msg::TokenList,
                true,
                cx,
            ))
            .child(
                push_button(
                    "template-reset",
                    t!(Msg::TemplateReset),
                    &page.focus[9],
                    None,
                    reset,
                    cx,
                )
                .child(t!(Msg::TemplateReset)),
            );
        let field = |name: Msg, pick: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(110.))
                        .flex_shrink_0()
                        .text_color(rgb(MUTED))
                        .child(t!(name)),
                )
                .child(pick)
        };
        let still = page.draft.display == Display::Static;
        div()
            .id("template-page")
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(caption(Msg::TemplateName))
            .child(page.name.clone())
            .child(caption(Msg::AlertsMessage).mt_1())
            .child(format)
            .child(page.text.clone())
            .child(self.template_preview(page))
            .child(
                div()
                    .mt_1()
                    .flex()
                    .flex_wrap()
                    .gap_x_4()
                    .gap_y_2()
                    .child(field(
                        Msg::TemplateMethod,
                        self.template_pick(
                            page,
                            Pick::Method,
                            "template-method",
                            Msg::TemplateMethod,
                            true,
                            cx,
                        ),
                    ))
                    .child(field(
                        Msg::TemplateCount,
                        self.template_pick(
                            page,
                            Pick::Count,
                            "template-count",
                            Msg::TemplateCount,
                            true,
                            cx,
                        ),
                    ))
                    .child(field(
                        Msg::TemplateAlign,
                        self.template_pick(
                            page,
                            Pick::Align,
                            "template-align",
                            Msg::TemplateAlign,
                            still,
                            cx,
                        ),
                    ))
                    .child(field(
                        Msg::TemplateUntilToken,
                        self.template_pick(
                            page,
                            Pick::Until,
                            "template-until",
                            Msg::TemplateUntilToken,
                            page.timed && !page.enders.is_empty(),
                            cx,
                        ),
                    )),
            )
            .into_any_element()
    }

    /// The message on the band it will have.
    fn template_preview(&self, page: &EditPage) -> gpui::AnyElement {
        let backing = self.settings.current.alerts.look.message;
        let [r, g, b] = backing.color.map(u32::from);
        let lines = page.preview.as_ref().map_or(0., |p| p.size.1 + SPACE_M);
        let band = lines.clamp(PREVIEW_H.start, PREVIEW_H.end);
        let picture = page.preview.as_ref().map(|preview| {
            let (width, height) = preview.size;
            gpui::img(preview.image.clone())
                .absolute()
                .left(px(preview.left - preview.pad))
                .top(px(((band - height) / 2.).max(SPACE_XS) - preview.pad))
                .w(px(width + 2. * preview.pad))
                .h(px(height + 2. * preview.pad))
        });
        div()
            .id("template-preview")
            .debug_selector(|| "template-preview".into())
            .role(Role::Image)
            .aria_label(t!(Msg::PanePreview))
            .accessibility_id("template-preview")
            .relative()
            .flex_shrink_0()
            .h(px(band))
            .overflow_hidden()
            .rounded(px(RADIUS))
            .bg(rgb(r << 16 | g << 8 | b))
            .children(picture)
            .into_any_element()
    }
}

fn caption(msg: Msg) -> gpui::Div {
    div()
        .flex_shrink_0()
        .text_size(px(TEXT_SMALL))
        .text_color(rgb(MUTED))
        .child(t!(msg))
}

/// An outlined button of the editor; `on` makes it a toggle.
fn push_button(
    id: &'static str,
    label: &'static str,
    focus: &FocusHandle,
    on: Option<bool>,
    press: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::Stateful<gpui::Div> {
    let click_focus = focus.clone();
    let lit = on == Some(true);
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(Role::Button)
        .aria_label(label)
        .when_some(on, |d, on| {
            d.aria_toggled(if on { Toggled::True } else { Toggled::False })
        })
        .accessibility_id(id)
        .track_focus(focus)
        .key_context("SelaControl")
        .flex_shrink_0()
        .h(px(CONTROL_H + 2.))
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(rgb(if lit { ACCENT } else { FIELD_BORDER }))
        .bg(rgb(if lit { SELECTED_ROW } else { FIELD }))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(HOVER)))
        .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
        .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
            window.prevent_default();
            press(this, window, cx);
            cx.notify();
        }))
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                    click_focus.focus(window, cx);
                    press(this, window, cx);
                    cx.notify();
                }
            }),
        )
}
