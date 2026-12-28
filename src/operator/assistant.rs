//! The assistant panel (M6-01): a conversation at the right edge of the
//! operator window, in Sela's own style. The agent itself runs on its thread
//! (`sela::assistant::agent`); this file shows it, keeps its settings and
//! answers the tools that need the window (`screen`).
mod screen;

use super::*;
use gpui::{AnyWindowHandle, KeyBinding};
use sela::assistant::{
    ToolResult, Turn,
    agent::{Config, Event, Run},
    http::{Network, Transport},
    provider::{self, Endpoint, PRESETS, Settings},
    threads::{self, Thread},
};
use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError, mpsc::SyncSender},
};

gpui::actions!(
    sela_assistant,
    [ToggleAssistant, AssistantSend, AssistantStop, AssistantNew]
);

pub(crate) const ASSISTANT_W: f32 = 380.;
/// First tab index of the panel, after every list.
pub(crate) const TAB: isize = 3000;
const MAX_MESSAGE: usize = 64 * 1024;
/// Longest a window tool may wait for something to load, and for Preview and
/// Live to settle after it.
const LOAD_TIME: Duration = Duration::from_secs(10);
const SETTLE_TIME: Duration = Duration::from_secs(5);
/// How long Stop waits for the turn to end by itself.
const STOP_TIME: Duration = Duration::from_millis(700);

/// What the panel shows, in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Line {
    User(String),
    Assistant(String),
    Tool {
        id: String,
        title: String,
        output: String,
        state: ToolState,
        open: bool,
    },
    Note(String),
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolState {
    Running,
    Done,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    Chat,
    Settings,
    History,
}

struct Pending {
    call: sela::assistant::ToolCall,
    answer: SyncSender<ToolResult>,
    progress: screen::Progress,
    since: Instant,
    settling: bool,
}

pub(crate) struct AssistantState {
    pub(crate) open: bool,
    pub(crate) view: View,
    pub(crate) settings: Settings,
    key: Option<String>,
    search_key: Option<String>,
    /// Shared with the running turn: a change applies to its next request.
    endpoint: Arc<Mutex<Endpoint>>,
    pub(crate) transport: Arc<dyn Transport>,
    run: Option<Run>,
    pub(crate) thread: Option<Thread>,
    pub(crate) lines: Vec<Line>,
    pub(crate) queue: VecDeque<String>,
    status: Option<String>,
    pending: VecDeque<Pending>,
    pub(crate) input: Entity<TextInput>,
    address: Entity<TextInput>,
    model: Entity<TextInput>,
    models: Vec<String>,
    note: Option<(String, bool)>,
    history: Vec<(u64, String)>,
    window: Option<AnyWindowHandle>,
    scroll: ScrollHandle,
    keys_read: bool,
    /// Stop was pressed then; a provider that stays silent is left behind.
    stopping: Option<Instant>,
    task: Option<Task<()>>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `search_songs` and its main argument, as "Search songs · harbor".
fn tool_title(call: &sela::assistant::ToolCall) -> String {
    let mut title = call.name.replace('_', " ");
    if let Some(first) = title.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let argument = call.input.as_ref().ok().and_then(|input| {
        [
            "query",
            "title",
            "name",
            "reference",
            "url",
            "command",
            "action",
        ]
        .iter()
        .find_map(|name| input[*name].as_str())
        .filter(|text| !text.is_empty())
    });
    match argument {
        Some(text) => format!("{title} · {}", text.chars().take(80).collect::<String>()),
        None => title,
    }
}

/// A saved conversation as the panel shows it.
fn lines_of(turns: &[Turn]) -> Vec<Line> {
    let mut lines = Vec::new();
    for turn in turns {
        match turn {
            Turn::User(text) => lines.push(Line::User(text.clone())),
            Turn::Assistant(reply) => {
                if !reply.text.trim().is_empty() {
                    lines.push(Line::Assistant(reply.text.trim().into()));
                }
                lines.extend(reply.calls.iter().map(|call| Line::Tool {
                    id: call.id.clone(),
                    title: tool_title(call),
                    output: String::new(),
                    state: ToolState::Running,
                    open: false,
                }));
            }
            Turn::Results(results) => {
                for result in results {
                    finish_tool(&mut lines, result);
                }
            }
        }
    }
    lines
}

fn finish_tool(lines: &mut [Line], result: &ToolResult) {
    for line in lines.iter_mut().rev() {
        if let Line::Tool {
            id, output, state, ..
        } = line
            && *id == result.id
            && *state == ToolState::Running
        {
            *output = result.output.clone();
            *state = if result.failed {
                ToolState::Failed
            } else {
                ToolState::Done
            };
            return;
        }
    }
}

pub(crate) fn bind_keys(cx: &mut App) {
    // The panel's message box sends with Enter, like other chats; the text
    // field's own Enter (a new line) moves to Shift+Enter.
    const BOX: &str = "SelaAssistantBox > SelaTextInput";
    cx.bind_keys([
        KeyBinding::new("enter", AssistantSend, Some(BOX)),
        KeyBinding::new("shift-enter", crate::text_input::Enter, Some(BOX)),
        KeyBinding::new("escape", AssistantStop, Some("SelaAssistant")),
        KeyBinding::new("ctrl-n", AssistantNew, Some("SelaAssistant")),
        KeyBinding::new("ctrl-shift-a", ToggleAssistant, Some("Sela")),
    ]);
}

impl AssistantState {
    pub(crate) fn new(profile: Option<&Path>, cx: &mut Context<Operator>) -> Self {
        let mut field = |text: &str, lines: bool, max: usize, index: isize| {
            cx.new(|cx| TextInput::new(text, lines, max, index, cx).expect("short text is valid"))
        };
        let settings = profile.map(Settings::load).unwrap_or_default();
        let input = field("", true, MAX_MESSAGE, TAB + 50);
        let address = field(&settings.base_url(), false, 2048, TAB + 40);
        let model = field(&settings.model(), false, 512, TAB + 41);
        input.update(cx, |input, _| {
            input.set_placeholder(t!(Msg::AssistantPlaceholder));
            input.set_accessible("assistant-input", t!(Msg::AssistantPlaceholder));
        });
        address.update(cx, |input, _| {
            input.set_accessible("assistant-address", t!(Msg::AssistantAddress));
        });
        model.update(cx, |input, _| {
            input.set_accessible("assistant-model", t!(Msg::AssistantModel));
        });
        Self {
            open: settings.open,
            view: View::Chat,
            endpoint: Arc::new(Mutex::new(settings.endpoint(None))),
            settings,
            key: None,
            search_key: None,
            transport: Arc::new(Network::new()),
            run: None,
            thread: None,
            lines: Vec::new(),
            queue: VecDeque::new(),
            status: None,
            pending: VecDeque::new(),
            input,
            address,
            model,
            models: Vec::new(),
            note: None,
            history: Vec::new(),
            window: None,
            scroll: ScrollHandle::new(),
            keys_read: false,
            stopping: None,
            task: None,
        }
    }

    pub(crate) fn running(&self) -> bool {
        self.run.is_some()
    }

    fn apply(&self) {
        *locked(&self.endpoint) = self.settings.endpoint(self.key.clone());
    }

    fn credential(&self) -> String {
        provider::credential(self.settings.preset().id, &self.settings.base_url())
    }

    fn ready(&self) -> bool {
        (self.key.is_some() || !self.settings.preset().needs_key)
            && self.settings.endpoint(self.key.clone()).problem().is_none()
    }

    #[cfg(test)]
    pub(crate) fn key_for_test(&self) -> Option<&str> {
        self.key.as_deref()
    }

    #[cfg(test)]
    pub(crate) fn set_key(&mut self, key: &str) {
        self.keys_read = true;
        self.key = Some(key.into());
        self.apply();
    }
}

impl Operator {
    pub(crate) fn assistant_width(&self, window: &Window) -> f32 {
        if self.assistant.open {
            ASSISTANT_W.min(f32::from(window.viewport_size().width) / 2.)
        } else {
            0.
        }
    }

    pub(crate) fn toggle_assistant(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.assistant.open = !self.assistant.open;
        self.assistant.settings.open = self.assistant.open;
        self.save_assistant_settings(cx);
        if self.assistant.open {
            let input = self.assistant.input.read(cx).focus_handle(cx);
            input.focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Reads the chosen provider's key; `first` also reads the search key and
    /// opens the settings when there is nothing to work with.
    fn read_assistant_key(&mut self, first: bool, cx: &mut Context<Self>) {
        self.assistant.key = None;
        self.assistant.apply();
        let name = self.assistant.credential();
        let key = cx.read_credentials(&name);
        let search = first.then(|| cx.read_credentials(provider::SEARCH_CREDENTIAL));
        let text = |found: Option<(String, Vec<u8>)>| {
            found.and_then(|(_, bytes)| String::from_utf8(bytes).ok())
        };
        self.assistant.task = Some(cx.spawn(async move |this, cx| {
            let key = key.await;
            let search = match search {
                Some(search) => search.await.ok().map(text),
                None => None,
            };
            let _ = this.update(cx, |this, cx| {
                let assistant = &mut this.assistant;
                if let Some(search) = search {
                    assistant.search_key = search;
                }
                // The provider may have changed while the store answered.
                if assistant.credential() == name {
                    match key {
                        Ok(found) => assistant.key = text(found),
                        Err(error) => {
                            assistant.note =
                                Some((t!(Msg::AssistantKeyFailed, error = error), true));
                        }
                    }
                    assistant.apply();
                }
                if first && !assistant.ready() {
                    assistant.view = View::Settings;
                }
                cx.notify();
            });
        }));
    }

    fn paste_assistant_key(&mut self, search: bool, cx: &mut Context<Self>) {
        // The key belongs to the address as it is typed now.
        self.keep_assistant_fields(cx);
        let text = cx.read_from_clipboard().and_then(|c| c.text());
        let key = text.map(|text| text.trim().to_owned()).filter(|key| {
            (8..=1024).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
        });
        let Some(key) = key else {
            self.assistant.note = Some((t!(Msg::AssistantClipboardEmpty).into(), true));
            return cx.notify();
        };
        self.store_assistant_key(search, Some(key), cx);
    }

    fn store_assistant_key(&mut self, search: bool, key: Option<String>, cx: &mut Context<Self>) {
        let name = if search {
            provider::SEARCH_CREDENTIAL.to_owned()
        } else {
            self.assistant.credential()
        };
        let stored = match &key {
            Some(key) => cx.write_credentials(&name, "sela", key.as_bytes()),
            None => cx.delete_credentials(&name),
        };
        if search {
            self.assistant.search_key = key;
        } else {
            self.assistant.key = key;
            self.assistant.apply();
        }
        self.assistant.note = None;
        self.assistant.task = Some(cx.spawn(async move |this, cx| {
            if let Err(error) = stored.await {
                let _ = this.update(cx, |this, cx| {
                    let text = t!(Msg::AssistantKeyFailed, error = error);
                    this.assistant.note = Some((text, true));
                    cx.notify();
                });
            }
        }));
        cx.notify();
    }

    fn choose_provider(&mut self, id: &str, cx: &mut Context<Self>) {
        self.keep_assistant_fields(cx);
        self.assistant.settings.provider = id.into();
        self.assistant.models.clear();
        self.assistant.note = None;
        let (address, model) = (
            self.assistant.settings.base_url(),
            self.assistant.settings.model(),
        );
        for (input, text) in [
            (&self.assistant.address, address),
            (&self.assistant.model, model),
        ] {
            input.update(cx, |input, cx| {
                let _ = input.set_text(&text, cx);
            });
        }
        self.read_assistant_key(false, cx);
        self.save_assistant_settings(cx);
    }

    /// The typed address and model become the provider's choice.
    fn keep_assistant_fields(&mut self, cx: &mut Context<Self>) {
        let typed = |input: &Entity<TextInput>| input.read(cx).text().trim().to_owned();
        let (address, model) = (typed(&self.assistant.address), typed(&self.assistant.model));
        let before = self.assistant.credential();
        let choice = self.assistant.settings.choice();
        choice.base_url = address;
        choice.model = model;
        if self.assistant.credential() != before {
            // Another server: its own key, never the last one's.
            self.read_assistant_key(false, cx);
        }
        self.assistant.apply();
    }

    fn save_assistant_settings(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self.profile.clone() else {
            return;
        };
        let settings = self.assistant.settings.clone();
        cx.background_executor()
            .spawn(async move {
                let _ = settings.save(&profile);
            })
            .detach();
    }

    fn load_assistant_models(&mut self, cx: &mut Context<Self>) {
        self.keep_assistant_fields(cx);
        let endpoint = self.assistant.settings.endpoint(self.assistant.key.clone());
        let transport = self.assistant.transport.clone();
        self.assistant.note = Some((t!(Msg::AssistantLoadingModels).into(), false));
        let list = cx
            .background_executor()
            .spawn(async move { endpoint.models(&*transport) });
        self.assistant.task = Some(cx.spawn(async move |this, cx| {
            let list = list.await;
            let _ = this.update(cx, |this, cx| {
                this.assistant.note = Some(match list {
                    Ok(models) => {
                        let count = models.len();
                        this.assistant.models = models;
                        (t!(Msg::AssistantModels, count = count), false)
                    }
                    Err(error) => (t!(Msg::AssistantFailed, error = error), true),
                });
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn show_assistant_history(&mut self, cx: &mut Context<Self>) {
        self.assistant.view = View::History;
        let Some(profile) = self.profile.clone() else {
            return;
        };
        let list = cx
            .background_executor()
            .spawn(async move { threads::list(&profile) });
        self.assistant.task = Some(cx.spawn(async move |this, cx| {
            let list = list.await;
            let _ = this.update(cx, |this, cx| {
                this.assistant.history = list;
                cx.notify();
            });
        }));
    }

    fn open_assistant_thread(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(thread) = self
            .profile
            .as_deref()
            .and_then(|profile| threads::load(profile, id))
        {
            self.new_assistant_thread(cx);
            self.assistant.lines = lines_of(&thread.turns);
            self.assistant.thread = Some(thread);
            self.assistant.scroll.scroll_to_bottom();
        }
    }

    pub(crate) fn new_assistant_thread(&mut self, cx: &mut Context<Self>) {
        if self.assistant.view == View::Settings {
            self.keep_assistant_fields(cx);
            self.save_assistant_settings(cx);
        }
        self.assistant.stopping = None;
        // Dropping the run stops it; what it did stays done.
        self.assistant.run = None;
        self.assistant.pending.clear();
        self.assistant.queue.clear();
        self.assistant.thread = None;
        self.assistant.lines.clear();
        self.assistant.status = None;
        self.assistant.view = View::Chat;
        cx.notify();
    }

    fn send_assistant(&mut self, cx: &mut Context<Self>) {
        let text = self.assistant.input.read(cx).text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        if !self.assistant.ready() {
            self.assistant.view = View::Settings;
            return cx.notify();
        }
        self.assistant.input.update(cx, |input, cx| {
            let _ = input.set_text("", cx);
        });
        if self.assistant.running() {
            self.assistant.queue.push_back(text);
        } else {
            self.start_assistant(text);
        }
        cx.notify();
    }

    pub(crate) fn start_assistant(&mut self, text: String) {
        let assistant = &mut self.assistant;
        assistant.apply();
        assistant.lines.push(Line::User(text.clone()));
        let thread = assistant.thread.get_or_insert_with(|| Thread::new(&text));
        thread.turns.push(Turn::User(text));
        let started = Run::start(Config {
            endpoint: assistant.endpoint.clone(),
            search_key: assistant.search_key.clone(),
            library: self.library.clone(),
            screen: screen::tools(),
            turns: thread.turns.clone(),
            transport: assistant.transport.clone(),
        });
        match started {
            Ok(run) => {
                assistant.run = Some(run);
                assistant.status = Some(t!(Msg::AssistantThinking).into());
            }
            Err(error) => assistant
                .lines
                .push(Line::Error(t!(Msg::AssistantFailed, error = error))),
        }
        assistant.scroll.scroll_to_bottom();
    }

    fn stop_assistant(&mut self, cx: &mut Context<Self>) {
        if let Some(run) = &self.assistant.run {
            run.stop();
            self.assistant.stopping = Some(Instant::now());
            self.assistant.status = Some(t!(Msg::AssistantStopping).into());
            cx.notify();
        }
    }

    pub(crate) fn poll_assistant(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        // Bounded, so that a fast stream cannot hold the window up.
        for _ in 0..64 {
            let Some(event) = self.assistant.run.as_ref().and_then(Run::poll) else {
                break;
            };
            changed = true;
            self.assistant_event(event, cx);
        }
        if self.assistant.running()
            && self
                .assistant
                .stopping
                .is_some_and(|at| at.elapsed() > STOP_TIME)
        {
            // The conversation goes on from its last whole step, with the
            // text that had arrived.
            let assistant = &mut self.assistant;
            if let (Some(Line::Assistant(text)), Some(thread)) =
                (assistant.lines.last(), &mut assistant.thread)
            {
                thread.turns.push(Turn::Assistant(sela::assistant::Reply {
                    text: text.clone(),
                    calls: Vec::new(),
                    raw: Default::default(),
                    origin: String::new(),
                }));
            }
            self.assistant_event(Event::Finished(Ok(())), cx);
            changed = true;
        }
        if changed {
            self.assistant.scroll.scroll_to_bottom();
        }
        if !self.assistant.pending.is_empty()
            && let Some(window) = self.assistant.window
        {
            // Some commands need the window, which is not at hand here.
            let operator = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, cx| {
                    let _ = operator.update(cx, |this, cx| this.answer_screen(window, cx));
                });
            });
        }
        changed
    }

    fn assistant_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let assistant = &mut self.assistant;
        match event {
            Event::Text(text) => {
                assistant.status = Some(t!(Msg::AssistantWorking).into());
                match assistant.lines.last_mut() {
                    Some(Line::Assistant(line)) => line.push_str(&text),
                    _ => {
                        let text = text.trim_start();
                        if !text.is_empty() {
                            assistant.lines.push(Line::Assistant(text.into()));
                        }
                    }
                }
            }
            Event::Thinking => assistant.status = Some(t!(Msg::AssistantThinking).into()),
            Event::Searching => assistant.status = Some(t!(Msg::AssistantSearching).into()),
            Event::Tool(call) => {
                assistant.status = Some(t!(Msg::AssistantWorking).into());
                assistant.lines.push(Line::Tool {
                    title: tool_title(&call),
                    id: call.id,
                    output: String::new(),
                    state: ToolState::Running,
                    open: false,
                });
            }
            Event::ToolDone(result) => finish_tool(&mut assistant.lines, &result),
            Event::Screen(call, answer) => assistant.pending.push_back(Pending {
                call,
                answer,
                progress: Default::default(),
                since: Instant::now(),
                settling: false,
            }),
            Event::LibraryChanged => {
                self.catalog_stale = true;
                self.themes.stale = true;
            }
            Event::Retrying {
                error, attempt, of, ..
            } => {
                assistant.status = Some(t!(
                    Msg::AssistantRetrying,
                    error = error,
                    attempt = attempt,
                    of = of
                ));
            }
            Event::Compacted => assistant
                .lines
                .push(Line::Note(t!(Msg::AssistantCompacted).into())),
            Event::Turns(turns) => {
                if let Some(thread) = &mut assistant.thread {
                    thread.turns = turns;
                    if let Some(profile) = self.profile.clone() {
                        let thread = thread.clone();
                        cx.background_executor()
                            .spawn(async move {
                                let _ = threads::save(&profile, &thread);
                            })
                            .detach();
                    }
                }
            }
            Event::Finished(result) => {
                assistant.run = None;
                assistant.status = None;
                assistant.pending.clear();
                for line in &mut assistant.lines {
                    if let Line::Tool { state, .. } = line
                        && *state == ToolState::Running
                    {
                        *state = ToolState::Failed;
                    }
                }
                // Waiting messages follow a turn that ended well. After Stop
                // or an error the operator decides.
                let hold = result.is_err() | assistant.stopping.take().is_some();
                if let Err(error) = result {
                    let text = t!(Msg::AssistantFailed, error = error);
                    assistant.lines.push(Line::Error(text));
                }
                if !hold && let Some(next) = assistant.queue.pop_front() {
                    self.start_assistant(next);
                }
            }
        }
    }

    /// Works on the first waiting window tool.
    pub(crate) fn answer_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut pending) = self.assistant.pending.pop_front() else {
            return;
        };
        let answer = if pending.settling {
            (self.screen_settled() || pending.since.elapsed() > SETTLE_TIME)
                .then(|| Ok(self.state_text()))
        } else {
            let input = pending.call.input.clone().unwrap_or_default();
            let name = pending.call.name.clone();
            match self.screen_step(&name, &input, &mut pending.progress, window, cx) {
                screen::Step::Done(result) => Some(result),
                screen::Step::Settle => {
                    pending.settling = true;
                    pending.since = Instant::now();
                    None
                }
                screen::Step::Wait if pending.since.elapsed() > LOAD_TIME => {
                    Some(Err("Sela did not finish loading it in time".into()))
                }
                screen::Step::Wait => None,
            }
        };
        match answer {
            Some(result) => {
                let failed = result.is_err();
                let _ = pending.answer.try_send(ToolResult {
                    id: pending.call.id,
                    output: result.unwrap_or_else(|problem| problem),
                    failed,
                });
            }
            None => self.assistant.pending.push_front(pending),
        }
        cx.notify();
    }

    pub(crate) fn assistant_panel(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if !self.assistant.open {
            return None;
        }
        if self.assistant.window.is_none() {
            self.assistant.window = Some(window.window_handle());
            if !std::mem::replace(&mut self.assistant.keys_read, true) {
                self.read_assistant_key(true, cx);
            }
        }
        let body = match self.assistant.view {
            View::Chat => self.assistant_chat(cx),
            View::Settings => self.assistant_settings(cx),
            View::History => self.assistant_history(cx),
        };
        let header = div()
            .h(px(PANE_HEADER_H))
            .flex_shrink_0()
            .flex()
            .items_center()
            .px(px(PANE_PAD_X))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::AssistantTitle)),
            )
            .child(self.panel_button(
                "assistant-new",
                t!(Msg::AssistantNewChat),
                1,
                cx,
                |this, _, cx| this.new_assistant_thread(cx),
            ))
            .child(self.panel_button(
                "assistant-history",
                t!(Msg::AssistantHistory),
                2,
                cx,
                |this, _, cx| {
                    if this.assistant.view == View::History {
                        this.assistant.view = View::Chat;
                    } else {
                        this.show_assistant_history(cx);
                    }
                },
            ))
            .child(self.panel_button(
                "assistant-settings",
                t!(Msg::AssistantSettings),
                3,
                cx,
                |this, _, cx| {
                    if this.assistant.view == View::Settings {
                        this.keep_assistant_fields(cx);
                        this.save_assistant_settings(cx);
                        this.assistant.view = View::Chat;
                    } else {
                        this.assistant.view = View::Settings;
                    }
                },
            ));
        Some(
            div()
                .debug_selector(|| "assistant-panel".into())
                .key_context("SelaAssistant")
                .on_action(cx.listener(|this, _: &AssistantSend, _, cx| this.send_assistant(cx)))
                .on_action(cx.listener(|this, _: &AssistantStop, _, cx| this.stop_assistant(cx)))
                .on_action(
                    cx.listener(|this, _: &AssistantNew, _, cx| this.new_assistant_thread(cx)),
                )
                .occlude()
                .absolute()
                .top(px(MENU_BAR_H))
                .bottom_0()
                .right_0()
                .w(px(self.assistant_width(window)))
                .flex()
                .flex_col()
                .border_l_1()
                .border_color(rgb(BORDER))
                .bg(rgb(CHROME))
                .child(header)
                .child(body),
        )
    }

    fn panel_button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        order: isize,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let label = label.into();
        controls::chrome_button(id, label.clone())
            .role(Role::Button)
            .aria_label(label)
            .accessibility_id(id)
            .tab_index(TAB + order)
            .px_2()
            .text_size(px(TEXT_SMALL))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
            .on_click(cx.listener(move |this, _, window, cx| {
                run(this, window, cx);
                cx.notify();
            }))
    }

    fn assistant_chat(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let lines: Vec<gpui::AnyElement> = self
            .assistant
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| self.assistant_line(index, line, cx))
            .collect();
        let empty = lines.is_empty();
        let running = self.assistant.running();
        let queued = self.assistant.queue.front().map(|text| {
            let first: String = text.lines().next().unwrap_or("").chars().take(80).collect();
            div()
                .flex()
                .items_center()
                .px(px(PANE_PAD_X))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(t!(Msg::AssistantQueued, text = first)),
                )
                .child(self.panel_button(
                    "assistant-send-now",
                    t!(Msg::AssistantSendNow),
                    60,
                    cx,
                    |this, _, _| match &this.assistant.run {
                        Some(run) => run.end_at_next_step(),
                        None => {
                            if let Some(next) = this.assistant.queue.pop_front() {
                                this.start_assistant(next);
                            }
                        }
                    },
                ))
        });
        let settings = &self.assistant.settings;
        let model = format!("{} · {}", settings.preset().name, settings.model());
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("assistant-lines")
                    .role(Role::List)
                    .aria_label(t!(Msg::AssistantTitle))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.assistant.scroll)
                    .bg(rgb(SURFACE))
                    .p(px(PANE_PAD_X))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_S))
                    .when(empty, |d| {
                        d.child(
                            div()
                                .text_color(rgb(MUTED))
                                .child(t!(Msg::AssistantWelcome)),
                        )
                    })
                    .children(lines),
            )
            .children(self.assistant.status.clone().map(|status| {
                div()
                    .debug_selector(|| "assistant-status".into())
                    .px(px(PANE_PAD_X))
                    .py_1()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(status)
            }))
            .children(queued)
            .child(
                div()
                    .flex_shrink_0()
                    .p(px(SPACE_S))
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_XS))
                    .child(
                        div()
                            .debug_selector(|| "assistant-box".into())
                            .key_context("SelaAssistantBox")
                            .h(px(84.))
                            .flex()
                            .bg(rgb(SURFACE))
                            .child(self.assistant.input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(TEXT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .child(model),
                            )
                            .when(running, |d| {
                                d.child(self.panel_button(
                                    "assistant-stop",
                                    t!(Msg::AssistantStop),
                                    62,
                                    cx,
                                    |this, _, cx| this.stop_assistant(cx),
                                ))
                            })
                            .child(self.panel_button(
                                "assistant-send",
                                t!(Msg::AssistantSend),
                                61,
                                cx,
                                |this, _, cx| this.send_assistant(cx),
                            )),
                    ),
            )
            .into_any_element()
    }

    fn assistant_line(
        &self,
        index: usize,
        line: &Line,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let text = |text: &str| div().w_full().child(SharedString::from(text.to_owned()));
        let row = div()
            .id(("assistant-line", index))
            .role(Role::ListItem)
            .w_full()
            .flex_shrink_0();
        match line {
            Line::User(said) => row
                .aria_label(said.clone())
                .p(px(SPACE_S))
                .rounded(px(RADIUS))
                .bg(rgb(SELECTED_ROW))
                .child(text(said)),
            Line::Assistant(said) => row.aria_label(said.clone()).child(text(said)),
            Line::Note(note) => row
                .aria_label(note.clone())
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(text(note)),
            Line::Error(error) => row
                .debug_selector(|| "assistant-error".into())
                .aria_label(error.clone())
                .text_color(rgb(ERROR))
                .child(text(error)),
            Line::Tool {
                title,
                output,
                state,
                open,
                ..
            } => {
                let (mark, color) = match state {
                    ToolState::Running => ("◌", MUTED),
                    ToolState::Done => ("✓", MUTED),
                    ToolState::Failed => ("✕", ERROR),
                };
                let shown = open.then(|| output.chars().take(4_000).collect::<String>());
                row.aria_label(format!("{mark} {title}"))
                    .cursor_pointer()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(color))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(mark)
                            .child(div().flex_1().min_w_0().truncate().child(title.clone())),
                    )
                    .children(shown.map(|output| {
                        div()
                            .mt_1()
                            .p(px(SPACE_S))
                            .rounded(px(RADIUS))
                            .bg(rgb(CHROME))
                            .child(text(&output))
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(Line::Tool { open, .. }) = this.assistant.lines.get_mut(index) {
                            *open = !*open;
                            cx.notify();
                        }
                    }))
            }
        }
        .into_any_element()
    }

    fn assistant_settings(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let caption = |text: &'static str| {
            div()
                .mt(px(SPACE_S))
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(MUTED))
                .child(text)
        };
        let choice = |id: String, label: String, chosen: bool| {
            div()
                .id(SharedString::from(id.clone()))
                .debug_selector(move || id.clone())
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .aria_selected(chosen)
                .px_2()
                .py_1()
                .rounded(px(RADIUS))
                .cursor_pointer()
                .when(chosen, |d| d.bg(rgb(SELECTED_ROW)))
                .hover(|d| d.bg(rgb(HOVER)))
                .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                .child(div().truncate().child(label))
        };
        let current = self.assistant.settings.preset().id;
        let providers: Vec<_> = PRESETS
            .iter()
            .enumerate()
            .map(|(i, preset)| {
                let id = format!("assistant-provider-{}", preset.id);
                choice(id, preset.name.into(), preset.id == current)
                    .tab_index(TAB + 10 + i as isize)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.choose_provider(preset.id, cx);
                        cx.notify();
                    }))
            })
            .collect();
        let typed = self.assistant.model.read(cx).text().trim().to_lowercase();
        let exact = self
            .assistant
            .models
            .iter()
            .any(|m| m.to_lowercase() == typed);
        let models: Vec<_> = self
            .assistant
            .models
            .iter()
            .filter(|m| exact || m.to_lowercase().contains(&typed))
            .take(200)
            .map(|model| {
                let chosen = model.to_lowercase() == typed;
                let name = model.clone();
                choice(format!("assistant-model-{model}"), model.clone(), chosen)
                    .tab_index(TAB + 43)
                    .text_size(px(TEXT_SMALL))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.assistant.model.update(cx, |input, cx| {
                            let _ = input.set_text(&name, cx);
                        });
                        this.keep_assistant_fields(cx);
                        this.save_assistant_settings(cx);
                        cx.notify();
                    }))
            })
            .collect();
        let key_row = |this: &Self, search: bool, cx: &mut Context<Self>| {
            let (key, ids, order) = if search {
                (
                    &this.assistant.search_key,
                    ["assistant-search-paste", "assistant-search-remove"],
                    47,
                )
            } else {
                (
                    &this.assistant.key,
                    ["assistant-key-paste", "assistant-key-remove"],
                    45,
                )
            };
            // Only the end is ever shown.
            let state = match key {
                Some(key) => t!(Msg::AssistantKeySaved, end = &key[key.len() - 4..]),
                None => t!(Msg::AssistantKeyMissing).to_owned(),
            };
            div()
                .flex()
                .items_center()
                .child(div().flex_1().min_w_0().truncate().child(state))
                .when(key.is_some(), |d| {
                    d.child(this.panel_button(
                        ids[1],
                        t!(Msg::AssistantRemoveKey),
                        order + 1,
                        cx,
                        move |this, _, cx| this.store_assistant_key(search, None, cx),
                    ))
                })
                .child(this.panel_button(
                    ids[0],
                    t!(Msg::AssistantPasteKey),
                    order,
                    cx,
                    move |this, _, cx| this.paste_assistant_key(search, cx),
                ))
        };
        let note = self.assistant.note.clone().map(|(text, error)| {
            div()
                .debug_selector(|| "assistant-note".into())
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(if error { ERROR } else { MUTED }))
                .child(text)
        });
        div()
            .id("assistant-settings-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(PANE_PAD_X))
            .flex()
            .flex_col()
            .gap(px(SPACE_XS))
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::AssistantPrivacy)),
            )
            .child(caption(t!(Msg::AssistantProvider)))
            .children(providers)
            .child(caption(t!(Msg::AssistantAddress)))
            .child(div().h(px(32.)).child(self.assistant.address.clone()))
            .child(caption(t!(Msg::AssistantKey)))
            .child(key_row(self, false, cx))
            .child(caption(t!(Msg::AssistantModel)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .h(px(32.))
                            .child(self.assistant.model.clone()),
                    )
                    .child(self.panel_button(
                        "assistant-load-models",
                        t!(Msg::AssistantLoadModels),
                        42,
                        cx,
                        |this, _, cx| this.load_assistant_models(cx),
                    )),
            )
            .children(note)
            .children(models)
            .child(caption(t!(Msg::AssistantSearchKey)))
            .child(key_row(self, true, cx))
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::AssistantSearchNote)),
            )
            .child(div().flex().child(self.panel_button(
                "assistant-done",
                t!(Msg::AssistantDone),
                49,
                cx,
                |this, _, cx| {
                    this.keep_assistant_fields(cx);
                    this.save_assistant_settings(cx);
                    this.assistant.view = View::Chat;
                },
            )))
            .into_any_element()
    }

    fn assistant_history(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let rows: Vec<_> = self
            .assistant
            .history
            .iter()
            .enumerate()
            .map(|(i, (id, title))| {
                let id = *id;
                div()
                    .id(("assistant-thread", i))
                    .debug_selector(move || format!("assistant-thread-{i}"))
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .tab_index(TAB + 10)
                    .px_2()
                    .py_1()
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                    .child(div().truncate().child(title.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_assistant_thread(id, cx)))
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .id("assistant-history-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(SPACE_S))
            .when(empty, |d| {
                d.text_color(rgb(MUTED)).child(t!(Msg::AssistantNoHistory))
            })
            .children(rows)
            .into_any_element()
    }
}
