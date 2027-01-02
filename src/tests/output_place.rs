//! Screen Margins, Custom Position and "Show live screen on startup" in Options
//! (M1-16a, EW8-OBS-056).
use super::settings_ui::{file, open_options, scroll_options, start, start_loading};
use super::*;
use crate::operator::Dialog;
use sela::{i18n::Msg, output_place, settings};

/// Types over what a number has.
fn number(cx: &mut VisualTestContext, field: &'static str, text: &str) {
    // The numbers are below the lists.
    scroll_options(cx, -2000.);
    click(cx, field);
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.simulate_input(text);
    cx.run_until_parked();
}

fn ok(cx: &mut VisualTestContext) {
    click(cx, "dialog-confirm");
    cx.run_until_parked();
}

fn wrong(cx: &VisualTestContext, operator: &Entity<Operator>) -> Option<Msg> {
    operator.read_with(cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Options), "still open");
        o.settings
            .output
            .of(crate::operator::Which::Main)
            .wrong
            .map(|(message, _)| message)
    })
}

fn session(cx: &VisualTestContext, operator: &Entity<Operator>) -> u64 {
    operator.read_with(cx, |o, _| o.output_session)
}

fn stored(dir: &tempfile::TempDir, text: &str) {
    std::fs::write(
        settings::path_in(dir.path()),
        format!("sela-settings 1\n{text}"),
    )
    .unwrap();
}

#[gpui::test]
fn margins_reach_the_output_that_is_on_and_the_slide_is_sent_for_them(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = start(cx, &dir, settings::default_writer());
    settle(&mut cx, &operator, "catalog", |o| !o.catalog.is_empty());
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "preview", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    let before = session(&cx, &operator);
    let sent = operator.read_with(&cx, |o, _| submitted(o));

    open_options(&mut cx);
    number(&mut cx, "screen-right", "0");
    cx.simulate_keystrokes("down");
    number(&mut cx, "screen-left", "40");
    number(&mut cx, "screen-bottom", "35");
    cx.simulate_keystrokes("up");
    assert!(operator.read_with(&cx, |o, _| o.output_extent == Some(FAKE_EXTENT)));
    ok(&mut cx);
    let margins = output_place::margins([40, 0, 0, 36]).unwrap();
    let inside = output_place::inside(margins, FAKE_EXTENT).1;
    settle(
        &mut cx,
        &operator,
        "the slide for the smaller picture",
        |o| o.output_extent == Some(inside) && submitted(o) > sent && o.on_screen().is_some(),
    );
    assert_eq!(session(&cx, &operator), before, "the output stays");
    settle(&mut cx, &operator, "file", |_| {
        file(&dir).is_some_and(|text| text.contains("screen_margins=40,0,0,36\n"))
    });
    // Tiles have the shape of the picture, not of the monitor.
    let monitor = Extent {
        width: 1920,
        height: 1080,
    };
    let inner = output_place::inside(margins, monitor).1;
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.settings.audience_extent(), Some(inner));
    });
    // The next session has them from the start.
    click(&mut cx, "live-output");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "again", |o| {
        o.output_extent == Some(inside)
    });
}

#[gpui::test]
fn a_number_that_cannot_be_is_pointed_at_and_cancel_forgets_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = start(cx, &dir, settings::default_writer());
    let top = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| o.settings.current.screen_margins.top)
    };
    for wrong in ["2001", "-1", "1.5", ""] {
        open_options(&mut cx);
        number(&mut cx, "screen-top", wrong);
        scroll_options(&mut cx, 2000.);
        // From another page it comes back to the number, and into sight.
        click(&mut cx, "options-section-advanced");
        ok(&mut cx);
        let bad = Some(Msg::ScreenMarginBad);
        assert_eq!(self::wrong(&cx, &operator), bad, "{wrong}");
        let (page, message) = ("options-dialog", "output-message");
        let [page, message] = [page, message].map(|id| cx.debug_bounds(id).unwrap());
        assert!(message.bottom() < page.bottom() - px(48.), "{message:?}");
        // It is selected, so typing replaces it.
        cx.simulate_input("7");
        ok(&mut cx);
        assert_eq!(top(&cx), 7, "{wrong}");
        open_options(&mut cx);
        number(&mut cx, "screen-top", "9");
        click(&mut cx, "dialog-cancel");
        assert_eq!(top(&cx), 7);
    }
    open_options(&mut cx);
    click(&mut cx, "options-monitor-3");
    cx.run_until_parked();
    for (field, text, wanted) in [
        ("output-left", "40000", Msg::OutputPlaceBad),
        ("output-left", "9000", Msg::PlaceNowhere),
        ("output-width", "119", Msg::OutputPlaceBad),
        ("output-height", "x", Msg::OutputPlaceBad),
        ("output-height", "8192", Msg::PlaceLarge),
    ] {
        number(&mut cx, "output-left", "0");
        number(&mut cx, "output-width", "8192");
        number(&mut cx, "output-height", "1000");
        number(&mut cx, field, text);
        ok(&mut cx);
        assert_eq!(wrong(&cx, &operator), Some(wanted), "{field} {text}");
    }
    // Another choice, and the number does not count.
    click(&mut cx, "options-monitor-1");
    cx.run_until_parked();
    assert_eq!(wrong(&cx, &operator), None);
    ok(&mut cx);
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
}

#[gpui::test]
fn a_custom_position_starts_at_the_monitor_and_moves_the_output(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, slot) = start(cx, &dir, settings::default_writer());
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    let before = session(&cx, &operator);

    open_options(&mut cx);
    // Shown, and not to be edited.
    number(&mut cx, "output-left", "5");
    click(&mut cx, "options-monitor-3");
    cx.run_until_parked();
    number(&mut cx, "output-width", "1280");
    ok(&mut cx);
    assert_eq!(slot.get(), "at:1920,0,1280,1080");
    assert!(session(&cx, &operator) > before, "another session");
    settle(&mut cx, &operator, "the output there", connected);
    settle(&mut cx, &operator, "file", |_| {
        file(&dir).is_some_and(|text| text.contains("output_place=1920,0,1280,1080\n"))
    });

    let wide = Extent {
        width: 1280,
        height: 1080,
    };
    let extent =
        |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.settings.audience_extent());
    assert_eq!(extent(&cx), Some(wide));

    // OK with nothing changed leaves it alone, and so does another monitor below it.
    let before = session(&cx, &operator);
    open_options(&mut cx);
    ok(&mut cx);
    assert_eq!(session(&cx, &operator), before);
    open_options(&mut cx);
    click(&mut cx, "options-monitor-1");
    ok(&mut cx);
    assert_eq!(slot.get(), r"name:\\.\DISPLAY5");
    assert!(session(&cx, &operator) > before);
    settle(&mut cx, &operator, "file without it", |_| {
        file(&dir).is_some_and(|text| !text.contains("output_place"))
    });
    // From the monitor chosen last, also before OK.
    open_options(&mut cx);
    click(&mut cx, "options-monitor-2");
    click(&mut cx, "options-monitor-1");
    click(&mut cx, "options-monitor-3");
    ok(&mut cx);
    assert_eq!(slot.get(), "at:0,0,1920,1080");
}

#[gpui::test]
fn a_stored_position_no_monitor_shows_stays_with_a_note(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    stored(&dir, "output_place=9000,0,1280,720\n");
    let (mut cx, operator, slot) = start(cx, &dir, settings::default_writer());
    let note = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.settings_note());
    assert_eq!(note(&cx).as_deref(), Some(sela::t!(Msg::PlaceNowhere)));
    assert_eq!(slot.get(), "at:9000,0,1280,720");
    open_options(&mut cx);
    ok(&mut cx);
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
    assert!(
        file(&dir)
            .unwrap()
            .contains("output_place=9000,0,1280,720\n")
    );
    // Without an answer about the monitors nothing is said.
    operator.update(&mut cx, |o, _| o.monitors_scanned(Vec::new()));
    assert!(note(&cx).is_some(), "the monitors known before count");
    operator.update(&mut cx, |o, _| {
        o.settings.monitors = None;
        o.monitors_scanned(Vec::new());
        assert!(o.settings.monitors.is_some(), "an answer, if an empty one");
    });
    assert_eq!(note(&cx), None);
}

#[gpui::test]
fn a_monitor_that_is_gone_does_not_matter_under_a_custom_position(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    stored(&dir, "output_monitor=GONE\noutput_place=0,0,1280,720\n");
    let (cx, operator, _) = start(cx, &dir, settings::default_writer());
    assert_eq!(operator.read_with(&cx, |o, _| o.settings_note()), None);
}

#[gpui::test]
fn live_output_starts_with_sela_when_asked_to(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut vcx, operator, _) = start(cx, &dir, settings::default_writer());
    assert!(operator.read_with(&vcx, |o, _| o.output.is_none()), "off");
    open_options(&mut vcx);
    click(&mut vcx, "options-section-advanced");
    vcx.run_until_parked();
    click(&mut vcx, "options-live-on-start");
    ok(&mut vcx);
    settle(&mut vcx, &operator, "file", |_| {
        file(&dir).is_some_and(|text| text.contains("live_on_start=1\n"))
    });
    let monitors = operator.read_with(&vcx, |o, _| o.settings.monitors.clone().unwrap());
    operator.update(&mut vcx, |o, _| o.monitors_scanned(monitors.clone()));
    assert!(
        operator.read_with(&vcx, |o, _| o.output.is_none()),
        "the next time"
    );
    drop(vcx);

    let (mut vcx, operator, _) = start(cx, &dir, settings::default_writer());
    settle(&mut vcx, &operator, "on by itself", connected);
    // Turned off by hand it stays off, whatever is found later.
    click(&mut vcx, "live-output");
    operator.update(&mut vcx, |o, _| o.monitors_scanned(monitors));
    assert!(operator.read_with(&vcx, |o, _| o.output.is_none()));
}

#[gpui::test]
fn live_output_used_before_the_settings_are_read_is_left_as_it_is(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = tempfile::tempdir().unwrap();
    stored(&dir, "live_on_start=1\n");
    let gate = Arc::new(AtomicBool::new(false));
    let (mut cx, operator, _) = start_loading(cx, &dir, settings::default_writer(), gate.clone());
    click(&mut cx, "live-output");
    click(&mut cx, "live-output");
    gate.store(true, Ordering::SeqCst);
    settle(&mut cx, &operator, "settings", |o| o.settings_loaded());
    assert!(operator.read_with(&cx, |o, _| o.settings.current.live_on_start));
    assert!(operator.read_with(&cx, |o, _| o.output.is_none()));
}

#[gpui::test]
fn live_output_starts_once_both_the_settings_and_the_monitors_are_known(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicBool, Ordering};
    for settings_last in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        stored(&dir, "live_on_start=1\n");
        let gate = Arc::new(AtomicBool::new(false));
        let (mut cx, operator, _) =
            start_loading(cx, &dir, settings::default_writer(), gate.clone());
        assert!(operator.read_with(&cx, |o, _| o.output.is_none()));
        // As if `sela --list-monitors` had not answered yet.
        let monitors = operator.update(&mut cx, |o, _| match settings_last {
            true => None,
            false => o.settings.monitors.take(),
        });
        gate.store(true, Ordering::SeqCst);
        settle(&mut cx, &operator, "settings", |o| o.settings_loaded());
        if let Some(monitors) = monitors {
            assert!(operator.read_with(&cx, |o, _| o.output.is_none()));
            operator.update(&mut cx, |o, _| o.monitors_scanned(monitors));
        }
        settle(&mut cx, &operator, "on by itself", connected);
    }
}

#[gpui::test]
fn tab_keeps_the_number_in_sight(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, _, _) = start(cx, &dir, settings::default_writer());
    cx.simulate_resize(size(px(760.), px(460.)));
    open_options(&mut cx);
    click(&mut cx, "options-language-id");
    click(&mut cx, "options-language-en");
    let in_sight = |cx: &mut VisualTestContext, id: &'static str| {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let page = cx.debug_bounds("options-dialog").unwrap();
        let at = cx.debug_bounds(id).unwrap();
        let inside = at.top() > page.top() + px(44.) && at.bottom() < page.bottom() - px(48.);
        assert!(inside, "{id} {at:?} in {page:?}");
    };
    // English has the keyboard; then Indonesian, the monitors and Custom Position.
    cx.simulate_keystrokes("tab tab tab tab tab enter");
    for field in [
        "output-left",
        "output-top",
        "output-width",
        "output-height",
        "screen-left",
    ] {
        cx.simulate_keystrokes("tab");
        in_sight(&mut cx, field);
    }
    cx.simulate_keystrokes("tab tab tab tab");
    in_sight(&mut cx, "options-default-font");
    // And all the way back.
    for _ in 0..13 {
        cx.simulate_keystrokes("shift-tab");
    }
    in_sight(&mut cx, "options-language-id");
}

#[gpui::test]
fn a_monitor_connected_after_the_start_is_found_by_options(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = start(cx, &dir, settings::default_writer());
    // As if there had been one monitor when Sela started.
    let first = operator.read_with(&cx, |o, _| {
        o.settings.monitors.as_ref().unwrap()[..1].to_vec()
    });
    operator.update(&mut cx, |o, _| o.monitors_scanned(first));
    open_options(&mut cx);
    let count = |o: &Operator| o.settings.monitors.as_ref().map(Vec::len);
    settle(&mut cx, &operator, "both", |o| count(o) == Some(2));
}

#[gpui::test]
fn margins_read_after_live_output_came_on_reach_it(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = tempfile::tempdir().unwrap();
    stored(&dir, "screen_margins=40,0,0,0\n");
    let gate = Arc::new(AtomicBool::new(false));
    let (mut cx, operator, _) = start_loading(cx, &dir, settings::default_writer(), gate.clone());
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "without margins", |o| {
        o.output_extent == Some(FAKE_EXTENT)
    });
    gate.store(true, Ordering::SeqCst);
    settle(&mut cx, &operator, "with margins", |o| {
        o.output_extent.is_some_and(|extent| extent.width == 600)
    });
}

#[gpui::test]
fn a_logo_asked_for_while_the_margins_change_comes(cx: &mut TestAppContext) {
    use sela::masks::{Layer, Mask};
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    std::fs::write(images.join("logo.png"), png(4, 2, [200, 10, 10, 255])).unwrap();
    std::fs::write(dir.path().join("logo.txt"), "logo.png\n").unwrap();
    let (mut cx, operator, _) = start(cx, &dir, settings::default_writer());
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "logo", |o| {
        connected(o) && o.logo_ready()
    });
    // The output has the margins, and its answer is on the way.
    operator.update(&mut cx, |o, _| {
        o.settings.current.screen_margins = output_place::margins([40, 0, 0, 0]).unwrap();
        o.send_margins();
        o.toggle_mask(Mask::Logo);
        o.sync_show(Instant::now());
    });
    settle(&mut cx, &operator, "the logo", |o| {
        confirmed_mask(o) == Some(Layer::Logo)
    });
    // One that is up stays until the one of the new size is there.
    operator.update(&mut cx, |o, _| {
        o.settings.current.screen_margins = Default::default();
        o.send_margins();
    });
    settle(&mut cx, &operator, "the larger logo", |o| {
        assert_eq!(confirmed_mask(o), Some(Layer::Logo));
        assert_eq!(o.wire_layer(), Layer::Logo);
        o.output_extent == Some(FAKE_EXTENT) && o.logo_ready()
    });
}

#[gpui::test]
fn the_row_with_the_keyboard_stays_the_same_when_a_monitor_is_found(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = start(cx, &dir, settings::default_writer());
    let all = operator.read_with(&cx, |o, _| o.settings.monitors.clone().unwrap());
    open_options(&mut cx);
    cx.run_until_parked();
    operator.update(&mut cx, |o, cx| {
        o.monitors_scanned(all[..1].to_vec());
        cx.notify();
    });
    cx.run_until_parked();
    // Custom Position is the row after the only monitor and has the keyboard.
    click(&mut cx, "options-monitor-1");
    click(&mut cx, "options-monitor-2");
    operator.update(&mut cx, |o, cx| {
        o.monitors_scanned(all);
        cx.notify();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    ok(&mut cx);
    let place = operator.read_with(&cx, |o, _| o.settings.current.output_place);
    assert!(place.is_some(), "Enter on Custom Position chose a monitor");
}
