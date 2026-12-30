//! M6-01: the assistant panel over a scripted provider. The agent loop, the
//! library and the operator are real; only the network is not.
use super::*;
use crate::operator::assistant::{ASSISTANT_W, Line, ToolState, View};
use sela::assistant::http::{Request, Response, Transport};
use serde_json::{Value, json};
use std::{collections::VecDeque, sync::Mutex};

#[derive(Default)]
struct Script {
    answers: Mutex<VecDeque<Value>>,
    asked: Mutex<Vec<Value>>,
}

impl Transport for Script {
    fn send(&self, request: Request) -> Result<Response, String> {
        let body = request.body.expect("only the provider is asked");
        self.asked
            .lock()
            .unwrap()
            .push(serde_json::from_slice(&body).unwrap());
        // Without an answer the reply hangs until the operator stops it.
        let waited = std::time::Instant::now();
        let answer = loop {
            if let Some(answer) = self.answers.lock().unwrap().pop_front() {
                break answer;
            }
            if waited.elapsed() > Duration::from_secs(20) {
                return Err("no answer was scripted".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        };
        Ok(Response {
            status: 200,
            retry_after: None,
            content_type: String::new(),
            body: Box::new(std::io::Cursor::new(format!("data: {answer}\n\n"))),
        })
    }
}

impl Script {
    /// The model says something and ends its turn.
    fn says(&self, text: &str) {
        self.answers
            .lock()
            .unwrap()
            .push_back(json!({"choices":[{"delta":{"content":text},"finish_reason":"stop"}]}));
    }
    /// The model calls tools.
    fn calls(&self, calls: &[(&str, Value)]) {
        let calls: Vec<Value> = calls
            .iter()
            .enumerate()
            .map(|(i, (name, input))| {
                json!({"index":i,"id":format!("{name}-{i}"),
                       "function":{"name":name,"arguments":input.to_string()}})
            })
            .collect();
        self.answers.lock().unwrap().push_back(
            json!({"choices":[{"delta":{"tool_calls":calls},"finish_reason":"tool_calls"}]}),
        );
    }
    /// The tool results of request `n`, as the model got them.
    fn results(&self, n: usize) -> Vec<String> {
        self.asked.lock().unwrap()[n]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .take_while(|m| m["role"] == "tool")
            .map(|m| m["content"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }
}

fn panel(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
) -> (VisualTestContext, Entity<Operator>, Arc<Script>) {
    let (mut cx, operator, _) = with_library(cx, Some(library_with_songs(dir)), "apply");
    cx.simulate_resize(size(px(1440.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    let script = Arc::new(Script::default());
    operator.update(&mut cx, |o, _| {
        o.assistant.transport = script.clone();
        o.assistant.settings.provider = "openai".into();
        o.assistant.settings.choice().model = "test".into();
        o.assistant.set_key("test-key-1234");
    });
    click(&mut cx, "assistant");
    cx.run_until_parked();
    (cx, operator, script)
}

fn say(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
}

fn finished(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    settle(cx, operator, "the assistant to finish", |o| {
        !o.assistant.running()
    });
}

fn tools(o: &Operator) -> Vec<ToolState> {
    let state = |line: &Line| match line {
        Line::Tool { state, .. } => Some(*state),
        _ => None,
    };
    o.assistant.lines.iter().filter_map(state).collect()
}

fn song_id(o: &Operator, title: &str) -> String {
    let (version, _) = o.catalog.iter().find(|(_, t)| t == title).unwrap();
    sela::assistant::library::hex(&version.id.0)
}

#[gpui::test]
fn a_song_is_added_scheduled_and_sent_live_from_the_chat(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, script) = panel(cx, &dir);
    let song = json!({ "title": "Morning Test", "slides": [
        { "label": "Verse 1", "lyrics": "One\nTwo" }, { "label": "Chorus", "lyrics": "Three" } ] });
    script.calls(&[("save_song", song)]);
    say(&mut cx, "add a song b");
    settle(&mut cx, &operator, "the new song listed", |o| {
        o.catalog.iter().any(|(_, title)| title == "Morning Test")
    });
    let id = operator.read_with(&cx, |o, _| song_id(o, "Morning Test"));
    script.calls(&[
        ("schedule_add", json!({ "song_ids": [id] })),
        ("go_live", json!({ "item": 1 })),
    ]);
    settle(&mut cx, &operator, "both answered", |o| {
        tools(o).len() == 3 && !tools(o).contains(&ToolState::Running)
    });
    script.calls(&[
        ("set_output", json!({ "live_output": true })),
        ("go_live", json!({ "item": 1, "slide": 2 })),
        ("set_output", json!({ "black": true })),
    ]);
    script.says("Done.");
    finished(&mut cx, &operator);

    operator.read_with(&cx, |o, _| {
        assert!(!o.masks.is_on(Mask::Clear) && o.masks.is_on(Mask::Black));
        assert_eq!(o.on_screen(), Some("Morning Test · Chorus"));
        assert_eq!(o.schedule.entries().len(), 1);
        assert_eq!(
            o.assistant.lines.first(),
            Some(&Line::User("add a song b".into()))
        );
        assert_eq!(
            o.assistant.lines.last(),
            Some(&Line::Assistant("Done.".into()))
        );
        use ToolState::{Done, Failed};
        assert_eq!(tools(o), [Done, Done, Failed, Done, Done, Done]);
    });
    assert!(script.results(2)[1].contains("Live output is off"));
    // The answer comes after the renderer acknowledged the slide and mask.
    let last: Value = serde_json::from_str(&script.results(3)[2]).unwrap();
    assert_eq!(last["congregation_sees"], "Morning Test · Chorus");
    assert_eq!(last["masks"]["black"], true);
    assert_eq!(last["schedule"]["items"][0]["live"], true);
}

#[gpui::test]
fn typing_in_the_panel_never_reaches_live(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, script) = panel(cx, &dir);
    cx.simulate_input("b.");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("c");
    cx.simulate_keystrokes("space pagedown ctrl-b");
    operator.read_with(&cx, |o, cx| {
        assert_eq!(o.assistant.input.read(cx).text(), "b.\nc ");
        assert!(!o.masks.any());
    });
    // Enter sends, a second message waits, Esc stops and keeps it waiting.
    cx.simulate_keystrokes("enter");
    say(&mut cx, "later");
    operator.read_with(&cx, |o, cx| {
        assert_eq!(o.assistant.input.read(cx).text(), "");
        assert_eq!(o.assistant.lines, [Line::User("b.\nc".into())]);
        assert_eq!(o.assistant.queue, ["later"]);
    });
    script.says("first");
    script.says("second");
    finished(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert!(o.assistant.queue.is_empty());
        assert_eq!(
            o.assistant.lines.last(),
            Some(&Line::Assistant("second".into()))
        );
    });
}

#[gpui::test]
fn the_panel_takes_its_own_room(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _script) = panel(cx, &dir);
    let panel = cx.debug_bounds("assistant-panel").unwrap();
    assert_eq!(panel.size.width, px(ASSISTANT_W));
    for pane in ["Live", "go-live", "live-output"] {
        assert!(
            cx.debug_bounds(pane).unwrap().right() <= panel.left(),
            "{pane}"
        );
    }
    cx.simulate_keystrokes("ctrl-shift-a");
    cx.run_until_parked();
    assert!(cx.debug_bounds("assistant-panel").is_none());
    assert!(!operator.read_with(&cx, |o, _| o.assistant.open));
    assert!(cx.debug_bounds("Live").unwrap().right() > px(1439.));
}

#[gpui::test]
fn a_key_is_pasted_unseen_and_stays_with_its_server(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _script) = panel(cx, &dir);
    click(&mut cx, "assistant-settings");
    cx.run_until_parked();
    cx.update(|_, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(" new-key-9876 \n".into()))
    });
    click(&mut cx, "assistant-key-paste");
    let key = |o: &Operator| o.assistant.settings.endpoint(None).origin();
    let before = operator.read_with(&cx, |o, _| key(o));
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.assistant.key_for_test(), Some("new-key-9876"))
    });

    // Another provider: another address, and not this key.
    click(&mut cx, "assistant-provider-ollama");
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_ne!(key(o), before);
        assert_eq!(o.assistant.key_for_test(), None);
        assert_eq!(o.assistant.view, View::Settings);
    });
    let saved = std::fs::read_to_string(dir.path().join("assistant.json")).unwrap();
    assert!(saved.contains("ollama") && !saved.contains("9876"));
}

#[gpui::test]
fn the_model_can_run_every_kind_of_window_tool(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, script) = panel(cx, &dir);
    let (hymn, quiet) = operator.read_with(&cx, |o, _| {
        (song_id(o, "Signal Hymn"), song_id(o, SECOND_SONG))
    });
    let file = dir.path().join("Made here.selaschedule");
    script.calls(&[
        ("schedule_add", json!({ "song_ids": [hymn, quiet] })),
        (
            "schedule_edit",
            json!({ "action": "move", "item": 2, "to": 1 }),
        ),
        ("schedule_file", json!({ "action": "new" })),
        ("schedule_file", json!({ "action": "save", "path": file })),
        ("schedule_edit", json!({ "action": "remove", "item": 1 })),
        (
            "schedule_file",
            json!({ "action": "open", "path": file, "discard": true }),
        ),
        ("show_in_preview", json!({ "song_id": hymn, "slide": 3 })),
        ("show_in_preview", json!({ "item": 9 })),
        (
            "save_song",
            json!({ "song_id": hymn, "title": "Signal Hymn II" }),
        ),
        ("update_schedule_songs", json!({})),
        ("list_commands", json!({})),
        ("run_command", json!({ "command": "TabThemes" })),
        ("run_command", json!({ "command": "bar-live-black" })),
        ("run_command", json!({ "command": "nope" })),
        ("no_such_tool", json!({})),
    ]);
    script.says("ok");
    say(&mut cx, "go");
    finished(&mut cx, &operator);
    let results = script.results(1);
    let state = |n: usize| serde_json::from_str::<Value>(&results[n]).unwrap();
    assert_eq!(state(1)["schedule"]["items"][0]["title"], SECOND_SONG);
    assert!(results[2].contains("unsaved changes"));
    assert!(file.exists(), "{}", results[3]);
    assert_eq!(state(4)["schedule"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(
        state(5)["schedule"]["items"].as_array().unwrap().len(),
        2,
        "{}",
        results[5]
    );
    assert_eq!(state(6)["preview"]["slide"], 3);
    assert!(results[7].contains("there is no item 9"));
    assert_eq!(results[9], r#"{"updated_items":1}"#);
    assert!(results[10].contains("bar-file-export"));
    assert!(results[13].contains("no command") && results[14].contains("no tool"));
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.tab, 4);
        assert!(o.masks.is_on(Mask::Black));
        assert!(
            o.schedule
                .entries()
                .iter()
                .any(|e| e.title == "Signal Hymn II")
        );
    });
}

#[gpui::test]
fn stop_ends_the_turn_and_a_new_chat_starts_clean(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, script) = panel(cx, &dir);
    script.calls(&[("get_state", json!({}))]);
    say(&mut cx, "look");
    settle(&mut cx, &operator, "the tool", |o| {
        tools(o) == [ToolState::Done]
    });
    // The provider hangs; Stop ends the turn anyway and a waiting message
    // stays until the operator sends it.
    say(&mut cx, "next");
    cx.simulate_keystrokes("escape");
    finished(&mut cx, &operator);
    assert_eq!(
        operator.read_with(&cx, |o, _| o.assistant.queue.clone()),
        ["next"]
    );
    script.says("too late");
    script.says("sure");
    click(&mut cx, "assistant-send-now");
    finished(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let Some(Line::Assistant(last)) = o.assistant.lines.last() else {
            panic!("{:?}", o.assistant.lines)
        };
        assert!(["sure", "too late"].contains(&last.as_str()));
        assert!(o.assistant.queue.is_empty());
    });
    settle(&mut cx, &operator, "saved", |_| {
        !sela::assistant::threads::list(dir.path()).is_empty()
    });
    click(&mut cx, "assistant-new");
    operator.read_with(&cx, |o, _| assert!(o.assistant.lines.is_empty()));
    click(&mut cx, "assistant-history");
    settle(&mut cx, &operator, "the list", |o| {
        o.assistant.view == View::History
    });
    cx.run_until_parked();
    click(&mut cx, "assistant-thread-0");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.assistant.view, View::Chat);
        assert_eq!(o.assistant.lines[0], Line::User("look".into()));
        assert_eq!(tools(o), [ToolState::Done]);
    });
}

#[gpui::test]
fn scripture_is_looked_up_shown_and_scheduled(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, script) = panel(cx, &dir);
    script.calls(&[
        (
            "show_scripture",
            json!({ "reference": "John 3:16", "add_to_schedule": true }),
        ),
        ("show_scripture", json!({ "reference": "John 99:1" })),
        (
            "show_scripture",
            json!({ "reference": "John 3:16", "translation": "NOPE" }),
        ),
    ]);
    script.says("ok");
    say(&mut cx, "john three sixteen");
    finished(&mut cx, &operator);
    let results = script.results(1);
    let state: Value = serde_json::from_str(&results[0]).unwrap();
    assert!(
        state["preview"]["title"]
            .as_str()
            .unwrap()
            .starts_with("John 3:16")
    );
    assert!(state["schedule"]["items"][0].get("song_id").is_none());
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.schedule.entries().len(), 1);
        assert_eq!(
            tools(o),
            [ToolState::Done, ToolState::Failed, ToolState::Failed]
        );
    });
    assert!(results[2].contains("installed translations"));

    operator.update(&mut cx, |o, _| {
        o.settings.current.no_scripture_tab = true;
    });
    script.calls(&[("show_scripture", json!({ "reference": "John 3:17" }))]);
    script.says("ok");
    say(&mut cx, "john three seventeen");
    finished(&mut cx, &operator);
    let results = script.results(3);
    assert!(results[0].contains("turned off"), "{results:?}");
}

#[gpui::test]
fn an_open_panel_is_open_again_after_a_restart(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _script) = panel(cx, &dir);
    settle(&mut cx, &operator, "saved", |_| {
        sela::assistant::provider::Settings::load(dir.path()).open
    });
    let library = dir.path().join("library.sqlite");
    let (mut cx, operator, _) = with_library(&mut cx.cx, Some(library), "apply");
    cx.run_until_parked();
    assert!(cx.debug_bounds("assistant-panel").is_some());
    // The test store holds no key, so the panel asks for one.
    settle(&mut cx, &operator, "settings shown", |o| {
        o.assistant.view == View::Settings
    });
}

#[gpui::test]
fn a_new_schedule_waits_for_words_typed_for_an_item(cx: &mut TestAppContext) {
    use super::item_edit::{edit, retitle};
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, script) = panel(cx, &dir);
    add_song(&mut cx, &operator, "Signal Hymn");
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    retitle(&mut editor_cx, &editor, "Typed");
    // Closed and opened, the panel has the keys again.
    click(&mut cx, "assistant");
    click(&mut cx, "assistant");
    cx.run_until_parked();
    script.calls(&[("schedule_file", json!({ "action": "new", "discard": true }))]);
    script.says("done");
    say(&mut cx, "start a new schedule");
    finished(&mut cx, &operator);
    assert!(cx.read(crate::song_library::editor_prompt_open));
    operator.read_with(&cx, |o, _| assert_eq!(o.schedule.entries().len(), 1));
}
