//! M3-04 public alerts through the real Operator, supervisor and wire. The
//! fake renderer plays them with the renderer's own `Player`, `alerts:<rate>`
//! times faster; at rate 1 a pass takes 10 seconds, so nothing ends by itself.
use super::*;
use crate::operator::Dialog;
use sela::{
    alerts::{Display, template::Template},
    format::Align,
    settings,
    storage::Id,
};

fn open(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
    mode: &'static str,
) -> (VisualTestContext, Entity<Operator>) {
    let (mut cx, operator, _) = with_library(cx, Some(library_with_song(dir)), mode);
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog and settings", |o| {
        o.catalog.len() == 1 && o.settings_loaded()
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "alerts");
    assert!(cx.debug_bounds("alerts-panel").is_some());
    (cx, operator)
}

fn nursery(cx: &mut VisualTestContext, operator: &Entity<Operator>, text: &str) {
    let input = operator.read_with(cx, |o, _| o.alerts.nursery_input.clone());
    input.update(cx, |input, cx| input.set_text("", cx).unwrap());
    cx.update(|window, cx| input.read(cx).focus_handle(cx).focus(window, cx));
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
}

fn new_message(cx: &mut VisualTestContext) {
    click(cx, "alerts-message-menu");
    click(cx, "alerts-new-message");
}

fn message(cx: &mut VisualTestContext, text: &str) {
    new_message(cx);
    cx.simulate_input(text);
    click(cx, "dialog-confirm");
}

fn calls(o: &Operator) -> Vec<&str> {
    o.alerts.nursery.iter().map(|n| n.text.as_str()).collect()
}

/// Text and passes left of every message; 0 for one without an end.
fn messages(o: &Operator) -> Vec<(&str, u8)> {
    let rows = o.alerts.messages.iter();
    rows.map(|m| (m.look.text.as_str(), m.left().unwrap_or(0)))
        .collect()
}

/// The message the renderer says it runs.
fn running(o: &Operator) -> Option<&str> {
    let id = o.output.as_ref()?.alert_report()?.current;
    let row = o.alerts.messages.iter().find(|m| m.id == id)?;
    Some(&row.look.text)
}

/// The renderer has the newest list.
fn delivered(o: &Operator) -> bool {
    let sent = o.alerts.sent.as_ref().map(|list| list.revision);
    sent.is_some()
        && sent
            == o.output
                .as_ref()
                .unwrap()
                .alert_report()
                .map(|r| r.revision)
}

fn note(cx: &mut VisualTestContext, operator: &Entity<Operator>) -> Option<String> {
    cx.run_until_parked();
    operator.read_with(cx, |o, _| o.alerts_note().map(|(text, _)| text))
}

#[gpui::test]
fn typed_text_is_private_until_add_or_ok(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:1");
    // The field has focus: "b" is a letter here, not a command.
    cx.simulate_input("  Bobby\tb ");
    for _ in 0..10 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        std::thread::sleep(Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert!(o.alerts.sent.is_none() && !o.alerts.any() && !o.masks.any());
    });
    assert!(cx.debug_bounds("alerts-on").is_none());
    cx.simulate_keystrokes("enter");
    settle(&mut cx, &operator, "the call on the output", delivered);
    operator.read_with(&cx, |o, _| assert_eq!(calls(o), ["Bobby b"]));
    assert!(cx.debug_bounds("alerts-on").is_some());

    // The panel makes room for the dialog; Cancel throws the text away.
    new_message(&mut cx);
    let shown = operator.read_with(&cx, |o, _| o.dialog.clone());
    assert_eq!(shown, Some(Dialog::AlertMessage));
    assert!(cx.debug_bounds("alerts-panel").is_none());
    cx.simulate_input("Do not send this");
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("alerts-panel").is_some());
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert!(o.alerts.messages.is_empty());
    });
    new_message(&mut cx);
    cx.simulate_input("Move the blue car");
    cx.simulate_keystrokes("enter");
    settle(&mut cx, &operator, "the message running", |o| {
        running(o) == Some("Move the blue car")
    });
    // Escape in the panel closes it; the alerts stay up.
    click(&mut cx, "alerts-more");
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("alerts-panel").is_none());
    assert_control(&mut cx, &operator, Control::Alerts);
    operator.read_with(&cx, |o, _| {
        assert_eq!(calls(o), ["Bobby b"]);
        assert_eq!(messages(o), [("Move the blue car", 4)]);
    });
}

#[gpui::test]
fn several_alerts_run_together_and_the_buttons_steer_them(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:1");
    for text in ["214", "Ada", "77"] {
        nursery(&mut cx, &operator, text);
    }
    for text in ["First", "Second", "Third"] {
        message(&mut cx, text);
    }
    settle(&mut cx, &operator, "all of them up", |o| {
        delivered(o) && running(o) == Some("First")
    });
    click(&mut cx, "alerts-nursery-remove-1");
    operator.read_with(&cx, |o, _| assert_eq!(calls(o), ["214", "77"]));

    // Count and Priority act on the chosen row, Next on the running one.
    click(&mut cx, "alerts-message-2");
    click(&mut cx, "alerts-fewer");
    click(&mut cx, "alerts-priority");
    settle(&mut cx, &operator, "Third first", |o| {
        running(o) == Some("Third")
    });
    click(&mut cx, "alerts-next");
    settle(&mut cx, &operator, "around to First", |o| {
        running(o) == Some("First")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(messages(o), [("First", 3), ("Second", 3), ("Third", 2)]);
    });
    // The last pass taken away removes the message.
    click(&mut cx, "alerts-fewer");
    click(&mut cx, "alerts-fewer");
    operator.read_with(&cx, |o, _| {
        assert_eq!(messages(o), [("First", 3), ("Second", 3)]);
    });

    click(&mut cx, "alerts-hide");
    settle(&mut cx, &operator, "hidden", delivered);
    operator.read_with(&cx, |o, _| {
        assert!(o.alerts.sent.as_ref().unwrap().hidden);
        assert_eq!(messages(o).len(), 2, "hidden messages wait");
    });
    click(&mut cx, "alerts-hide");
    settle(&mut cx, &operator, "shown", delivered);
    operator.read_with(&cx, |o, _| {
        assert!(!o.alerts.sent.as_ref().unwrap().hidden);
    });

    assert_eq!(note(&mut cx, &operator), None);
    click(&mut cx, "mask-black");
    settle(&mut cx, &operator, "black", |o| o.masks.is_on(Mask::Black));
    let said = note(&mut cx, &operator).expect("Black covers them");
    assert!(said.starts_with("Black covers"), "{said}");

    // One over the limit is refused and stays in the field.
    for at in 3..=9 {
        nursery(&mut cx, &operator, &format!("n{at}"));
    }
    operator.read_with(&cx, |o, cx| {
        assert_eq!(calls(o).len(), 8);
        assert_eq!(o.alerts.nursery_input.read(cx).text(), "n9");
    });
    assert_eq!(
        note(&mut cx, &operator).as_deref(),
        Some("8 is the most at one time.")
    );
}

/// Ctrl+N, Ctrl+M and Ctrl+F (EW8-OBS-112). Foldback is off here.
#[gpui::test]
fn alerts_have_keys(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "apply");
    cx.simulate_keystrokes("escape");
    assert!(!operator.read_with(&cx, |o, _| o.alerts.open));
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_keystrokes("4 7 enter");
    assert_eq!(
        operator.read_with(&cx, |o, _| calls(o).len()),
        1,
        "typed into Nursery"
    );
    // A second press does not close it, in the middle of a call; the cursor
    // is still in the box.
    cx.simulate_keystrokes("ctrl-n");
    assert!(operator.read_with(&cx, |o, _| o.alerts.open));
    cx.simulate_keystrokes("ctrl-m");
    assert_eq!(dialog(&mut cx, &operator), Some(Dialog::AlertMessage));
    cx.simulate_keystrokes("H i enter");
    assert_eq!(operator.read_with(&cx, |o, _| messages(o).len()), 1);
    cx.simulate_keystrokes("escape ctrl-f");
    assert_eq!(dialog(&mut cx, &operator), None);
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.live_message.as_deref(),
            Some("Turn on Foldback in Options first")
        );
    });
}

/// The keys mean Live again after a message, also when there can be none.
#[gpui::test]
fn a_slide_number_after_a_message_is_no_nursery_call(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "apply");
    cx.simulate_keystrokes("escape");
    double_click(&mut cx, "song-0");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    cx.run_until_parked();
    for allowed in [true, false] {
        operator.update(&mut cx, |o, _| o.settings.current.alerts.message = allowed);
        cx.simulate_keystrokes("ctrl-m");
        assert_eq!(dialog(&mut cx, &operator).is_some(), allowed);
        if allowed {
            cx.simulate_keystrokes("H i enter");
        }
        cx.run_until_parked();
        cx.simulate_keystrokes("1 enter");
        operator.read_with(&cx, |o, _| {
            assert!(calls(o).is_empty(), "{allowed}");
            assert_eq!(o.alerts.note.is_some(), !allowed);
        });
        cx.simulate_keystrokes("escape");
        assert!(!operator.read_with(&cx, |o, _| o.alerts.open));
    }
}

/// The renderer owns time: finite alerts end while nobody polls.
#[gpui::test]
fn alerts_end_on_time_while_the_operator_stalls(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:100");
    // 3 passes of 0.1 s, and a minute as 0.6 s.
    message(&mut cx, "Three times");
    nursery(&mut cx, &operator, "214");
    settle(&mut cx, &operator, "sent", |o| {
        o.alerts.sent.as_ref().is_some_and(|l| l.nursery.len() == 1) && delivered(o)
    });
    std::thread::sleep(Duration::from_millis(1500));
    // One poll brings everything the renderer said in between.
    settle(&mut cx, &operator, "both gone", |o| !o.alerts.any());
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert!(calls(o).is_empty() && messages(o).is_empty());
    });
    assert!(cx.debug_bounds("alerts-on").is_none());
}

#[gpui::test]
fn alerts_never_come_back_in_a_new_session(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:1");
    nursery(&mut cx, &operator, "214");
    message(&mut cx, "Old message");
    settle(&mut cx, &operator, "running", |o| {
        delivered(o) && running(o).is_some()
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "gone with Live", |o| !o.alerts.any());
    let said = note(&mut cx, &operator).unwrap();
    assert!(said.starts_with("Turn on Live"), "{said}");
    nursery(&mut cx, &operator, "too soon");
    operator.read_with(&cx, |o, _| assert!(calls(o).is_empty()));

    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "a new session", connected);
    for _ in 0..20 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        std::thread::sleep(Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert!(calls(o).is_empty() && messages(o).is_empty());
        assert!(o.alerts.sent.is_none(), "the new output was sent nothing");
    });

    // The renderer process dies: its alerts go, and the panel says so.
    nursery(&mut cx, &operator, "crash");
    settle(&mut cx, &operator, "the loss", |o| !o.alerts.any());
    assert_eq!(
        note(&mut cx, &operator).as_deref(),
        Some("The output stopped, so its alerts were removed.")
    );
}

#[gpui::test]
fn a_refused_list_is_reported(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "reject-alerts");
    nursery(&mut cx, &operator, "214");
    settle(&mut cx, &operator, "the refusal", |o| {
        o.output.as_ref().unwrap().alerts_rejected().is_some()
    });
    operator.update(&mut cx, |o, cx| o.poll(cx));
    assert_eq!(
        note(&mut cx, &operator).as_deref(),
        Some("The output could not show the last change.")
    );
}

#[gpui::test]
fn alert_options_reach_the_running_alerts_and_the_settings_file(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:1");
    nursery(&mut cx, &operator, "214");
    message(&mut cx, "Hello");
    settle(&mut cx, &operator, "sent", delivered);

    // Cancel changes nothing.
    let options = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("alt-e up enter");
        click(cx, "options-tab-alerts");
    };
    options(&mut cx);
    click(&mut cx, "options-alerts-corner-2");
    click(&mut cx, "dialog-cancel");
    let first = operator.read_with(&cx, |o, _| o.settings.current.alerts);
    assert_eq!(first, settings::AlertSettings::default());

    options(&mut cx);
    for knob in [
        "options-alerts-nursery-color-6",
        "options-alerts-nursery-opacity-less",
        "options-alerts-corner-2",
        "options-alerts-remove-more",
        "options-alerts-message",
        // Switched off with its group, so it does nothing.
        "options-alerts-edge-0",
    ] {
        click(&mut cx, knob);
    }
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "the new look", |o| {
        let list = o.alerts.sent.as_ref().unwrap();
        delivered(o) && list.look.corner == sela::alerts::Corner::BottomLeft
    });
    operator.read_with(&cx, |o, _| {
        let list = o.alerts.sent.as_ref().unwrap();
        assert_eq!(list.look.nursery.color, [29, 78, 216]);
        assert_eq!(list.look.nursery.opacity, 90);
        assert_eq!(list.nursery[0].lifetime, Some(Duration::from_secs(75)));
        assert!(list.messages.is_empty(), "message alerts are off");
    });
    let path = settings::path_in(dir.path());
    settle(&mut cx, &operator, "settings written", |_| {
        std::fs::read_to_string(&path).is_ok_and(|text| text.contains("alert_"))
    });
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("alert_")).collect();
    assert_eq!(
        lines,
        [
            "alert_message=0",
            "alert_nursery_box=1d4ed8,90",
            "alert_corner=bottom-left",
            "alert_remove_after=75",
        ]
    );
}

#[gpui::test]
fn the_panel_and_live_stay_inside_a_narrow_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, _) = open(cx, &dir, "alerts:1");
    for width in [1280., 920., 720.] {
        cx.simulate_resize(size(px(width), px(520.)));
        for part in ["alerts-panel", "alerts-next", "live-output"] {
            let bounds = cx.debug_bounds(part).unwrap();
            assert!(
                bounds.left() >= px(0.) && bounds.right() <= px(width),
                "{part} at {width}: {bounds:?}"
            );
        }
    }
}

fn dialog(cx: &mut VisualTestContext, operator: &Entity<Operator>) -> Option<Dialog> {
    operator.read_with(cx, |o, _| o.dialog.clone())
}

fn names(o: &Operator) -> Vec<&str> {
    let list = o.alert_templates.list.iter();
    list.map(|t| t.name.as_str()).collect()
}

fn saved(cx: &mut VisualTestContext, operator: &Entity<Operator>, what: &str, count: usize) {
    settle(cx, operator, what, |o| {
        o.alert_templates.settled() && o.alert_templates.list.len() == count
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_template_is_written_once_and_used_from_the_menu(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:1");
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-templates");
    assert_eq!(dialog(&mut cx, &operator), Some(Dialog::AlertTemplates));
    assert!(cx.debug_bounds("templates-empty").is_some());

    // Name, message, not bold, static on the left, until removed.
    click(&mut cx, "template-add");
    cx.simulate_input("  Men's   group ");
    click(&mut cx, "dialog-confirm");
    let refused = operator.read_with(&cx, |o, _| o.dialog_message.clone());
    assert_eq!(refused.as_deref(), Some("Type a message"));
    // The refusal left the cursor in the message.
    cx.simulate_input("Tonight at 7");
    click(&mut cx, "template-bold");
    click(&mut cx, "template-outline");
    click(&mut cx, "template-align");
    assert!(
        cx.debug_bounds("template-align-0").is_none(),
        "only Static has an alignment"
    );
    click(&mut cx, "template-method");
    click(&mut cx, "template-method-0");
    click(&mut cx, "template-align");
    click(&mut cx, "template-align-0");
    click(&mut cx, "template-count");
    click(&mut cx, "template-count-9");
    click(&mut cx, "dialog-confirm");
    saved(&mut cx, &operator, "the template saved", 1);
    operator.read_with(&cx, |o, _| {
        assert_eq!(names(o), ["Men's group"]);
        assert!(!o.alerts.any(), "saving shows nothing");
    });

    // Use closes the editor and puts it on the output as it was made.
    click(&mut cx, "template-use");
    assert_eq!(dialog(&mut cx, &operator), None);
    settle(&mut cx, &operator, "the message running", |o| {
        running(o) == Some("Tonight at 7")
    });
    operator.read_with(&cx, |o, _| {
        let list = o.alerts.sent.as_ref().unwrap();
        let message = &list.messages[0];
        assert_eq!((message.passes, message.display), (None, Display::Static));
        assert_eq!(message.style.align, Align::Left);
        assert!(message.style.outline.is_some() && message.style.shadow.is_none());
        let face = message.face.as_ref().expect("the bundled face, not bold");
        assert_eq!(face.bytes(), sela::fonts::BUNDLED);
    });
    // It has no count to change; the X takes it away.
    click(&mut cx, "alerts-fewer");
    click(&mut cx, "alerts-more");
    operator.read_with(&cx, |o, _| assert_eq!(messages(o), [("Tonight at 7", 0)]));
    click(&mut cx, "alerts-message-remove-0");
    settle(&mut cx, &operator, "removed", |o| {
        delivered(o) && running(o).is_none()
    });

    // From the keyboard: Down opens the menu on the first template.
    click(&mut cx, "alerts-message-menu");
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("alerts-template-0").is_none());
    assert!(cx.debug_bounds("alerts-panel").is_some(), "only the menu");
    cx.simulate_keystrokes("down");
    assert!(cx.debug_bounds("alerts-template-0").is_some());
    cx.simulate_keystrokes("enter");
    settle(&mut cx, &operator, "running again", |o| {
        running(o) == Some("Tonight at 7")
    });
}

#[gpui::test]
fn templates_are_edited_and_deleted_only_when_confirmed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_song(&dir);
    let template = |id: u8, name: &str, font: Option<&str>| {
        let mut template = Template::new(Id([id; 16]));
        template.name = name.into();
        template.text = format!("Text of {name}");
        template.style.font = font.map(Into::into);
        template
    };
    let mut repo = sela::storage::Repository::open(&path).unwrap();
    for template in [
        template(1, "Kids", Some("No Such Font")),
        template(2, "Car", None),
        template(3, "Choir", None),
    ] {
        repo.save_alert_template(&template).unwrap();
    }
    drop(repo);
    let (mut cx, operator, _) = with_library(cx, Some(path), "alerts:1");
    cx.simulate_resize(size(px(1280.), px(800.)));
    saved(&mut cx, &operator, "the templates", 3);

    // Without Live they can be edited, not used.
    click(&mut cx, "alerts");
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-template-0");
    operator.read_with(&cx, |o, _| assert!(o.alerts.messages.is_empty()));
    click(&mut cx, "alerts-templates");
    click(&mut cx, "template-use");
    assert_eq!(dialog(&mut cx, &operator), Some(Dialog::AlertTemplates));

    // Escape closes an open list, then the page, and changes nothing.
    click(&mut cx, "template-row-1");
    click(&mut cx, "template-edit");
    cx.simulate_input("Changed");
    click(&mut cx, "template-count");
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("template-count-0").is_none());
    assert!(cx.debug_bounds("template-preview").is_some());
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("template-list").is_some());
    operator.read_with(&cx, |o, _| assert_eq!(names(o), ["Car", "Choir", "Kids"]));

    // A new name moves the row; it stays selected.
    click(&mut cx, "template-edit");
    cx.simulate_input("Zion choir");
    cx.simulate_keystrokes("enter");
    settle(&mut cx, &operator, "renamed", |o| {
        o.alert_templates.settled() && names(o) == ["Car", "Kids", "Zion choir"]
    });
    cx.run_until_parked();

    click(&mut cx, "template-delete");
    click(&mut cx, "dialog-cancel");
    operator.read_with(&cx, |o, _| assert_eq!(names(o).len(), 3));
    click(&mut cx, "template-delete");
    click(&mut cx, "dialog-confirm");
    saved(&mut cx, &operator, "deleted", 2);
    operator.read_with(&cx, |o, _| assert_eq!(names(o), ["Car", "Kids"]));

    // The row before it is selected now: Kids, in a font that is not here.
    click(&mut cx, "dialog-cancel");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-template-1");
    settle(&mut cx, &operator, "shown all the same", |o| {
        running(o) == Some("Text of Kids")
    });
    let said = note(&mut cx, &operator).unwrap();
    assert!(said.contains("No Such Font"), "{said}");
}

#[gpui::test]
fn a_countdown_token_is_made_in_the_editor_and_ends_its_message(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    // A minute of the countdown is 100 ms.
    let (mut cx, operator) = open(cx, &dir, "alerts:600");
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-templates");
    click(&mut cx, "template-add");
    cx.simulate_input("Start");
    // The refusal leaves the cursor in the message.
    click(&mut cx, "dialog-confirm");
    cx.simulate_input("Starts in ");
    // Until a token expires, but there is none yet.
    click(&mut cx, "template-count");
    click(&mut cx, "template-count-10");
    click(&mut cx, "dialog-confirm");
    let message =
        |cx: &mut VisualTestContext| operator.read_with(cx, |o, _| o.dialog_message.clone());
    assert!(message(&mut cx).unwrap().starts_with("Put a countdown"));

    // Add… is the only row: Down opens the list on it, Enter presses it.
    click(&mut cx, "template-tokens");
    cx.simulate_keystrokes("down enter");
    cx.simulate_input("Service {");
    click(&mut cx, "token-type");
    click(&mut cx, "token-type-6");
    click(&mut cx, "dialog-confirm");
    assert_eq!(
        message(&mut cx).as_deref(),
        Some("A name cannot have curly brackets")
    );
    cx.simulate_keystrokes("backspace backspace");
    cx.simulate_keystrokes("tab tab ctrl-a");
    cx.simulate_input("5");
    click(&mut cx, "dialog-confirm");
    assert!(message(&mut cx).unwrap().starts_with("Type a length"));
    cx.simulate_input(":00");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "the token saved", |o| {
        o.alert_templates.settled() && o.alert_templates.tokens.len() == 1
    });
    // It is in the message now, and its end is the end of the message.
    click(&mut cx, "dialog-confirm");
    saved(&mut cx, &operator, "the template saved", 1);
    operator.read_with(&cx, |o, _| {
        let template = &o.alert_templates.list[0];
        assert_eq!(template.text, "Starts in {Service}");
        assert_eq!(template.until, Some(o.alert_templates.tokens[0].id));
    });

    click(&mut cx, "template-use");
    settle(&mut cx, &operator, "the message running", |o| {
        running(o) == Some("Starts in {Service}")
    });
    operator.read_with(&cx, |o, _| {
        let message = &o.alerts.sent.as_ref().unwrap().messages[0];
        assert_eq!(message.text, format!("Starts in {}", sela::alerts::MARK));
        assert_eq!((message.passes, message.until), (None, Some(0)));
    });
    settle(&mut cx, &operator, "the end of the countdown", |o| {
        messages(o).is_empty()
    });
}

#[gpui::test]
fn a_text_token_is_asked_for_and_follows_a_new_name(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:1");
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-templates");
    click(&mut cx, "template-add");
    cx.simulate_input("Car");
    click(&mut cx, "dialog-confirm");
    cx.simulate_input("Move  please");
    cx.simulate_keystrokes("home right right right right right");
    click(&mut cx, "template-tokens");
    click(&mut cx, "template-token-add");
    cx.simulate_input("Plate");
    click(&mut cx, "dialog-confirm");
    let tokens = |cx: &mut VisualTestContext, what: &str, names: &[&str]| {
        settle(cx, &operator, what, |o| {
            let list = o.alert_templates.tokens.iter();
            o.alert_templates.settled() && list.map(|t| t.name.as_str()).eq(names.iter().copied())
        });
        cx.run_until_parked();
    };
    tokens(&mut cx, "the token saved", &["Plate"]);
    // Its pencil opens it again; the name in the message changes with it.
    click(&mut cx, "template-tokens");
    click(&mut cx, "template-token-edit-0");
    cx.simulate_input("Car plate");
    click(&mut cx, "dialog-confirm");
    tokens(&mut cx, "the new name", &["Car plate"]);
    click(&mut cx, "dialog-confirm");
    saved(&mut cx, &operator, "the template saved", 1);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.alert_templates.list[0].text, "Move {Car plate} please");
    });
    click(&mut cx, "dialog-cancel");

    // Picked from the menu it asks; Cancel shows nothing.
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-template-0");
    cx.simulate_input("B 1");
    click(&mut cx, "dialog-cancel");
    assert_eq!(dialog(&mut cx, &operator), None);
    operator.read_with(&cx, |o, _| assert!(!o.alerts.any()));
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-template-0");
    click(&mut cx, "dialog-confirm");
    assert_eq!(
        operator
            .read_with(&cx, |o, _| o.dialog_message.clone())
            .as_deref(),
        Some("Type a message")
    );
    cx.simulate_input("B 1234 XY");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "the message running", |o| {
        running(o) == Some("Move B 1234 XY please")
    });

    // Deleting the token asks, and leaves its name in the message.
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-templates");
    click(&mut cx, "template-edit");
    click(&mut cx, "template-tokens");
    click(&mut cx, "template-token-edit-0");
    click(&mut cx, "token-delete");
    click(&mut cx, "dialog-cancel");
    click(&mut cx, "token-delete");
    click(&mut cx, "dialog-confirm");
    tokens(&mut cx, "the token deleted", &[]);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.alert_templates.list[0].text, "Move {Car plate} please");
    });
}

#[gpui::test]
fn services_are_set_in_options_and_a_message_counts_to_one(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir, "alerts:1");
    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-templates");
    click(&mut cx, "template-add");
    cx.simulate_input("Soon");
    click(&mut cx, "dialog-confirm");
    cx.simulate_input("Service in ");
    click(&mut cx, "template-tokens");
    click(&mut cx, "template-token-add");
    cx.simulate_input("Start");
    click(&mut cx, "token-type");
    click(&mut cx, "token-type-2");
    // It has a format and Allow Overrun, but no time of its own.
    assert!(cx.debug_bounds("token-format").is_some());
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "the token saved", |o| {
        o.alert_templates.settled() && o.alert_templates.tokens.len() == 1
    });
    click(&mut cx, "dialog-confirm");
    saved(&mut cx, &operator, "the template saved", 1);
    // Without a service nothing goes out, and the panel says why.
    click(&mut cx, "template-use");
    let said = note(&mut cx, &operator).unwrap();
    assert!(said.starts_with("Add a service"), "{said}");
    operator.read_with(&cx, |o, _| assert!(o.alerts.messages.is_empty()));

    let options = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("alt-e up enter");
        click(cx, "options-section-service-intervals");
    };
    options(&mut cx);
    assert!(cx.debug_bounds("services-none").is_some());
    click(&mut cx, "service-add");
    // Sunday 10 to 12; Up goes to Saturday, then to the times.
    cx.simulate_keystrokes("up tab ctrl-a");
    cx.simulate_input("9:75");
    // OK comes back from another section to the time it cannot read.
    click(&mut cx, "options-section-advanced");
    click(&mut cx, "dialog-confirm");
    let message =
        |cx: &mut VisualTestContext| operator.read_with(cx, |o, _| o.dialog_message.clone());
    assert!(message(&mut cx).unwrap().starts_with("Type a time of day"));
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("9:30");
    // The arrows change the part with the cursor: minutes, then hours.
    cx.simulate_keystrokes("down home up");
    let time = |cx: &VisualTestContext, id: &str| {
        let value = operator.read_with(cx, |o, cx| o.service_time_text(id, cx));
        value.unwrap()
    };
    assert_eq!(time(&cx, "service-start-0"), "10:29:00");
    cx.simulate_keystrokes("tab ctrl-a");
    cx.simulate_input("10.29");
    click(&mut cx, "dialog-confirm");
    assert_eq!(
        message(&mut cx).as_deref(),
        Some("The stop time must differ from the start time")
    );
    cx.simulate_keystrokes("home");
    click(&mut cx, "service-stop-0-up");
    assert_eq!(time(&cx, "service-stop-0"), "11:29:00");
    // A second one is taken out again, by its X.
    click(&mut cx, "service-add");
    click(&mut cx, "service-day-1");
    click(&mut cx, "service-day-1-2");
    click(&mut cx, "service-remove-1");
    click(&mut cx, "dialog-confirm");
    assert_eq!(dialog(&mut cx, &operator), None);
    let path = settings::path_in(dir.path());
    settle(&mut cx, &operator, "settings written", |_| {
        std::fs::read_to_string(&path)
            .is_ok_and(|text| text.contains("\nservice=Sat 10:29:00 11:29:00\n"))
    });

    // Cancel keeps what is stored; Esc closes an open list first.
    options(&mut cx);
    click(&mut cx, "service-remove-0");
    click(&mut cx, "service-add");
    cx.simulate_keystrokes("enter escape");
    assert_eq!(dialog(&mut cx, &operator), Some(Dialog::Options));
    cx.simulate_keystrokes("escape");
    assert_eq!(dialog(&mut cx, &operator), None);
    operator.read_with(&cx, |o, _| assert_eq!(o.settings.current.services.len(), 1));

    click(&mut cx, "alerts-message-menu");
    click(&mut cx, "alerts-template-0");
    settle(&mut cx, &operator, "the message running", |o| {
        running(o) == Some("Service in {Start}")
    });
    operator.read_with(&cx, |o, _| {
        use chrono::{Datelike, TimeZone, Timelike};
        use sela::clocks::{Target, Timer};
        let message = &o.alerts.sent.as_ref().unwrap().messages[0];
        let [
            Timer::Countdown {
                target: Target::Service(_, moment, _),
                ..
            },
        ] = &message.timers[..]
        else {
            panic!("{:?}", message.timers);
        };
        let start = chrono::Local.timestamp_opt(moment.start, 0).unwrap();
        assert_eq!(start.weekday(), chrono::Weekday::Sat);
        assert_eq!((start.hour(), start.minute()), (10, 29));
        assert_eq!(moment.end - moment.start, 3600);
    });
}
