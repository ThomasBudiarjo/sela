//! M3-04 public alerts through the real Operator, supervisor and wire. The
//! fake renderer plays them with the renderer's own `Player`, `alerts:<rate>`
//! times faster; at rate 1 a pass takes 10 seconds, so nothing ends by itself.
use super::*;
use crate::operator::Dialog;
use sela::settings;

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

fn message(cx: &mut VisualTestContext, text: &str) {
    click(cx, "alerts-new-message");
    cx.simulate_input(text);
    click(cx, "dialog-confirm");
}

fn calls(o: &Operator) -> Vec<&str> {
    o.alerts.nursery.iter().map(|n| n.text.as_str()).collect()
}

/// Text and passes left of every message.
fn messages(o: &Operator) -> Vec<(&str, u8)> {
    let rows = o.alerts.messages.iter();
    rows.map(|m| (m.text.as_str(), m.left())).collect()
}

/// The message the renderer says it runs.
fn running(o: &Operator) -> Option<&str> {
    let id = o.output.as_ref()?.alert_report()?.current;
    let row = o.alerts.messages.iter().find(|m| m.id == id)?;
    Some(&row.text)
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
    click(&mut cx, "alerts-new-message");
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
    click(&mut cx, "alerts-new-message");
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
        cx.simulate_keystrokes("alt-e enter");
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
