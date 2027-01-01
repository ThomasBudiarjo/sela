//! Live and Preview keyboard navigation, label jumps, status indicators and
//! tile thumbnails (preview-live-navigation).
use super::*;

const QUIET: &str = "Quiet Canticle · Verse 1";

fn on_screen(o: &Operator, label: &str) -> bool {
    o.on_screen() == Some(label)
}

pub(super) fn live_hymn(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
) -> (VisualTestContext, Entity<Operator>) {
    let (mut cx, operator, _) = with_library(cx, Some(library_with_songs(dir)), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, "Signal Hymn");
    add_song(&mut cx, &operator, SECOND_SONG);
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "first item previewed", |o| {
        o.preview.as_ref().is_some_and(|p| p.slides.len() == 3)
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    (cx, operator)
}

/// Go Live moved the Schedule on (EW8-OBS-082): the first item again.
fn back_to_the_hymn(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    click(cx, "schedule-item-0");
    settle(cx, operator, "the hymn previewed again", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.slides.len() == 3 && p.resolved.is_some())
    });
}

#[gpui::test]
fn arrows_home_end_move_live_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    click(&mut cx, "preview-slide-1");
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "chorus", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    cx.simulate_keystrokes("right");
    settle(&mut cx, &operator, "bridge", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(submitted(o), sent, "Right stops at the last slide");
        assert_eq!(o.live.as_ref().unwrap().title, "Signal Hymn");
    });
    cx.simulate_keystrokes("left");
    settle(&mut cx, &operator, "chorus again", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    cx.simulate_keystrokes("end");
    settle(&mut cx, &operator, "end", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
    cx.simulate_keystrokes("home");
    settle(&mut cx, &operator, "home", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
    assert_eq!(
        operator.read_with(&cx, |o, _| o.preview_slide),
        0,
        "Live keys never move the Preview selection"
    );
}

/// EW8-OBS-080: N and Space step forward, P and Backspace back, only while the
/// Live pane has the focus.
#[gpui::test]
fn plain_keys_step_slides_in_the_live_pane_only(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    click(&mut cx, "preview-slide-0");
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    cx.run_until_parked();
    for (key, label) in [
        ("n", "Signal Hymn · Chorus"),
        ("space", "Signal Hymn · Bridge"),
        ("p", "Signal Hymn · Chorus"),
        ("backspace", "Signal Hymn · Verse 1"),
    ] {
        cx.simulate_keystrokes(key);
        settle(&mut cx, &operator, key, |o| on_screen(o, label));
    }

    let sent = operator.read_with(&cx, |o, _| submitted(o));
    click(&mut cx, "preview-slide-0");
    cx.simulate_keystrokes("n space right left");
    let input = operator.read_with(&cx, |o, _| o.search_input.clone());
    cx.update(|window, cx| input.read(cx).focus_handle(cx).focus(window, cx));
    cx.simulate_keystrokes("n p backspace p space n");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
    cx.update(|_, cx| assert_eq!(input.read(cx).text(), "np n"));
}

/// EW8-OBS-049: Home/End with a Preview slide focused select there and leave
/// the audience alone.
#[gpui::test]
fn home_and_end_in_preview_select_there_and_never_move_live(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    click(&mut cx, "preview-slide-1");
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "chorus", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    cx.run_until_parked();
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    back_to_the_hymn(&mut cx, &operator);
    click(&mut cx, "preview-slide-1");
    cx.simulate_keystrokes("end");
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
    cx.simulate_keystrokes("home");
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 0);
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
}

/// EW8-OBS-081: a double-click in Songs hands the keys to Live and starts from
/// the slide chosen in Preview; one in Preview keeps the focus there.
#[gpui::test]
fn double_clicks_go_live_with_the_observed_focus(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    let focused = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| operator.read(cx).live_focus.is_focused(window))
    };
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    settle(&mut cx, &operator, "library song previewed", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.entry.is_none() && p.resolved.is_some())
    });
    click(&mut cx, "preview-slide-1");
    double_click(&mut cx, row);
    settle(&mut cx, &operator, "the chosen slide", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    assert!(focused(&mut cx));

    double_click(&mut cx, "preview-slide-2");
    settle(&mut cx, &operator, "bridge", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
    assert!(!focused(&mut cx));
}

/// EW8-OBS-082: Go Live selects and previews the next schedule item, so Page
/// Down walks the schedule; the last item stays selected and goes live again.
/// Page Up goes back one item (Sela's rule) and Page Down continues from there.
#[gpui::test]
fn go_live_walks_the_schedule_and_page_up_goes_back(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    let ids: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    let at = |o: &Operator, live: usize, selected: usize| {
        o.live.as_ref().and_then(|l| l.entry) == Some(ids[live])
            && o.selected_entry == Some(ids[selected])
    };
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "hymn, canticle next", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
            && at(o, 0, 1)
            && o.preview.as_ref().and_then(|p| p.entry) == Some(ids[1])
    });
    cx.simulate_keystrokes("right right");
    settle(&mut cx, &operator, "hymn bridge", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "canticle, the last", |o| {
        on_screen(o, QUIET) && at(o, 1, 1)
    });
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    assert!(operator.read_with(&cx, |o, _| on_screen(o, QUIET) && at(o, 1, 1)));

    cx.simulate_keystrokes("pageup");
    settle(&mut cx, &operator, "back to the hymn", |o| {
        on_screen(o, "Signal Hymn · Verse 1") && at(o, 0, 1)
    });
    cx.simulate_keystrokes("pageup");
    cx.run_until_parked();
    assert!(
        operator.read_with(&cx, |o, _| on_screen(o, "Signal Hymn · Verse 1")
            && at(o, 0, 1))
    );
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "canticle again", |o| {
        on_screen(o, QUIET)
    });
}

/// Page Down again before Preview has the next item means that item, never the
/// one still shown; a third press means the one after it.
#[gpui::test]
fn quick_page_downs_count_even_before_preview_catches_up(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    add_song(&mut cx, &operator, "Signal Hymn");
    let ids: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "hymn ready", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.entry == Some(ids[0]) && p.resolved.is_some())
    });
    let parked = operator.update(&mut cx, |o, _| o.worker.take());
    cx.simulate_keystrokes("pagedown pagedown");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.live.as_ref().unwrap().entry, Some(ids[0]));
        assert_eq!(o.live_entry_on_load, Some(ids[1]));
    });
    operator.update(&mut cx, |o, _| o.worker = parked);
    settle(&mut cx, &operator, "the second item", |o| {
        on_screen(o, QUIET) && o.selected_entry == Some(ids[2])
    });

    back_to_the_hymn(&mut cx, &operator);
    let parked = operator.update(&mut cx, |o, _| o.worker.take());
    cx.simulate_keystrokes("pagedown pagedown pagedown");
    operator.update(&mut cx, |o, _| o.worker = parked);
    settle(&mut cx, &operator, "the third item", |o| {
        o.live.as_ref().unwrap().entry == Some(ids[2])
    });
}

/// EW8-OBS-082: a double-click on a schedule item is Go Live. One on a Preview
/// slide, or a library song, leaves the Schedule where it is.
#[gpui::test]
fn only_a_schedule_go_live_moves_the_schedule_on(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    let ids: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    double_click(&mut cx, "preview-slide-1");
    settle(&mut cx, &operator, "chorus", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| o.selected_entry),
        Some(ids[0])
    );

    // The slide chosen in Preview is the one that goes live.
    click(&mut cx, "preview-slide-2");
    double_click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "bridge", |o| {
        on_screen(o, "Signal Hymn · Bridge") && o.selected_entry == Some(ids[1])
    });

    // Not in Preview yet: it goes live as soon as it is.
    settle(&mut cx, &operator, "canticle previewed", |o| {
        o.preview.as_ref().and_then(|p| p.entry) == Some(ids[1])
    });
    double_click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "the hymn from its start", |o| {
        on_screen(o, "Signal Hymn · Verse 1") && o.selected_entry == Some(ids[1])
    });
    cx.run_until_parked();
    assert!(cx.update(|window, cx| operator.read(cx).live_focus.is_focused(window)));
}

/// Options › Advanced › "Advance Schedule after Go Live is pressed"
/// (EW8-OBS-056). Off, no way of going live moves the Schedule or Preview.
#[gpui::test]
fn the_schedule_stays_put_while_its_advance_is_turned_off(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    settle(&mut cx, &operator, "settings", |o| o.settings_loaded());
    let ids: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    let flip = |cx: &mut VisualTestContext, close: &'static str| {
        cx.simulate_keystrokes("alt-e up enter");
        click(cx, "options-section-advanced");
        assert!(cx.debug_bounds("options-advanced-page").is_some());
        assert!(cx.debug_bounds("options-tab-general").is_none());
        click(cx, "options-advance-schedule");
        click(cx, close);
        cx.run_until_parked();
    };
    let stored =
        || std::fs::read_to_string(sela::settings::path_in(dir.path())).unwrap_or_default();
    let stays = |o: &Operator| {
        o.selected_entry == Some(ids[0]) && o.preview.as_ref().and_then(|p| p.entry) == Some(ids[0])
    };

    flip(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "choice written", |_| {
        stored().contains("advance_schedule=0\n")
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "by the button", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    cx.run_until_parked();
    assert!(operator.read_with(&cx, |o, _| stays(o)));
    click(&mut cx, "preview-slide-1");
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "by Page Down", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    cx.run_until_parked();
    assert!(operator.read_with(&cx, |o, _| stays(o)));
    click(&mut cx, "preview-slide-2");
    double_click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "by a double-click", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
    cx.run_until_parked();
    assert!(operator.read_with(&cx, |o, _| stays(o)));

    // Cancel drops the edit; OK turns the advance on again for the next one.
    flip(&mut cx, "dialog-cancel");
    assert!(operator.read_with(&cx, |o, _| o.settings.current.hold_schedule));
    flip(&mut cx, "dialog-confirm");
    assert!(operator.read_with(&cx, |o, _| stays(o)), "OK moves nothing");
    settle(&mut cx, &operator, "default is not written", |_| {
        !stored().contains("advance_schedule")
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the Schedule moves on again", |o| {
        o.selected_entry == Some(ids[1])
    });
}

#[gpui::test]
fn the_go_live_button_hands_the_page_keys_to_live(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "hymn verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "canticle", |o| on_screen(o, QUIET));
    cx.simulate_keystrokes("pageup");
    settle(&mut cx, &operator, "back to the hymn", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
}

#[gpui::test]
fn label_keys_jump_live_and_ignore_unknown_labels_and_text_fields(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    cx.simulate_keystrokes("c enter");
    settle(&mut cx, &operator, "chorus", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    cx.simulate_keystrokes("shift-b enter");
    settle(&mut cx, &operator, "bridge", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
    cx.simulate_keystrokes("v 1 enter");
    settle(&mut cx, &operator, "verse again", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    cx.simulate_keystrokes("v 2 enter");
    cx.simulate_keystrokes("t enter");
    cx.run_until_parked();
    assert_eq!(
        operator.read_with(&cx, |o, _| submitted(o)),
        sent,
        "unknown labels change nothing"
    );

    // Typing into the search field never jumps.
    cx.update(|window, cx| {
        operator
            .read(cx)
            .search_input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx)
    });
    cx.simulate_keystrokes("c enter");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
    assert!(operator.read_with(&cx, |o, _| on_screen(o, "Signal Hymn · Verse 1")));
}

#[gpui::test]
fn a_number_and_enter_send_that_slide_of_the_live_item(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("2 enter");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), 0, "not live");
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    for (keys, label) in [
        ("3 enter", "Signal Hymn · Bridge"),
        ("1 enter", "Signal Hymn · Verse 1"),
        ("2 enter", "Signal Hymn · Chorus"),
    ] {
        cx.simulate_keystrokes(keys);
        settle(&mut cx, &operator, keys, |o| on_screen(o, label));
    }
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    cx.simulate_keystrokes("4 enter");
    cx.simulate_keystrokes("1 2 enter");
    cx.run_until_parked();
    assert_eq!(
        operator.read_with(&cx, |o, _| submitted(o)),
        sent,
        "no such slide"
    );
    // The number is the newest command: what still loads does not come after.
    let parked = operator.update(&mut cx, |o, _| o.worker.take());
    double_click(&mut cx, "schedule-item-0");
    assert!(operator.read_with(&cx, |o, _| o.live_entry_on_load.is_some()));
    operator.update(&mut cx, |o, _| {
        o.jump_slide(3);
        assert_eq!(o.live_entry_on_load, None);
        o.worker = parked;
    });
    settle(&mut cx, &operator, "the bridge", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
}

/// A key typed long ago is no part of what is typed now.
#[gpui::test]
fn slide_keys_are_forgotten_after_a_second(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    for typed in ["3", "c", "shift-b"] {
        cx.simulate_keystrokes(typed);
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(
            operator.read_with(&cx, |o, _| submitted(o)),
            sent,
            "{typed}"
        );
    }
    // The second digit has its own second.
    cx.simulate_keystrokes("1");
    cx.executor().advance_clock(Duration::from_millis(700));
    cx.simulate_keystrokes("2");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.simulate_keystrokes("enter");
    // The end of a number the item does not have is no number.
    cx.simulate_keystrokes("3 0 2 enter");
    cx.simulate_keystrokes("v 3 1 enter");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
    cx.simulate_keystrokes("c");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.simulate_keystrokes("3 enter");
    settle(&mut cx, &operator, "slide 3, not Chorus 3", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
}

/// A digit nobody finished: the focus still comes to Live.
#[gpui::test]
fn a_forgotten_digit_does_not_keep_the_focus_from_live(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = super::item_look::open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    click(&mut cx, "schedule-item-0");
    click(&mut cx, "go-live");
    cx.simulate_keystrokes("3");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    let in_live = |cx: &mut VisualTestContext| {
        let focus = operator.read_with(cx, |o, _| o.live_focus.clone());
        cx.update(|window, _| focus.is_focused(window))
    };
    assert!(!in_live(&mut cx), "the number can still be finished");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert!(in_live(&mut cx));
}

/// Digits in a text field are text.
#[gpui::test]
fn numbers_in_a_text_field_move_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    let field = operator.read_with(&cx, |o, cx| o.search_input.read(cx).focus_handle(cx));
    cx.update(|window, cx| field.focus(window, cx));
    cx.simulate_keystrokes("2 enter");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
}

/// What still loads for Live gives way to a newer key.
#[gpui::test]
fn label_and_edge_keys_end_a_waiting_go_live(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("pagedown");
    // The Schedule moved on, so the first item must load again to go live.
    settle(&mut cx, &operator, "verse, and the second item", |o| {
        let shown = o.preview.as_ref().and_then(|item| item.entry);
        on_screen(o, "Signal Hymn · Verse 1") && shown.is_some() && shown == o.selected_entry
    });
    assert!(operator.read_with(&cx, |o, _| o.selected_entry
        != Some(o.schedule.entries()[0].id)));
    let keys: [fn(&mut Operator); 2] = [|o| o.jump_label('c', None), |o| o.live_edge(true)];
    for key in keys {
        let parked = operator.update(&mut cx, |o, _| o.worker.take());
        double_click(&mut cx, "schedule-item-0");
        operator.update(&mut cx, |o, _| {
            assert!(o.live_entry_on_load.is_some());
            key(o);
            assert_eq!(o.live_entry_on_load, None);
            o.worker = parked;
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
fn presenter_remote_keys_black_and_period_toggle_the_mask(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    cx.simulate_keystrokes("b");
    settle(&mut cx, &operator, "Black", |o| {
        confirmed_mask(o) == Some(Layer::Black)
    });
    cx.simulate_keystrokes(".");
    settle(&mut cx, &operator, "unmasked", |o| {
        confirmed_mask(o) == Some(Layer::None)
    });
}

#[gpui::test]
fn go_live_under_a_mask_keeps_the_mask_until_it_is_turned_off(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    cx.simulate_keystrokes("ctrl-b");
    settle(&mut cx, &operator, "Black", |o| {
        confirmed_mask(o) == Some(Layer::Black)
    });
    back_to_the_hymn(&mut cx, &operator);
    click(&mut cx, "preview-slide-2");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "bridge under Black", |o| {
        on_screen(o, "Signal Hymn · Bridge")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(confirmed_mask(o), Some(Layer::Black));
        assert!(o.masks.is_on(Mask::Black));
        assert_eq!(o.indicator(Mask::Black), Indicator::On);
    });
    cx.simulate_keystrokes("ctrl-b");
    settle(&mut cx, &operator, "unmasked", |o| {
        confirmed_mask(o) == Some(Layer::None)
    });
    assert!(operator.read_with(&cx, |o, _| on_screen(o, "Signal Hymn · Bridge")));
}

fn library_with_twelve_slides(dir: &tempfile::TempDir) -> std::path::PathBuf {
    let path = dir.path().join("library.sqlite");
    let sections = (1..=12)
        .map(|n| Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: format!("Verse {n}"),
            lyrics: format!("Line of verse {n}"),
            format: Default::default(),
            background: None,
        })
        .collect();
    Repository::open(&path)
        .unwrap()
        .save_song(
            None,
            Song {
                masters: Default::default(),
                title: "Long Hymn".into(),
                authors: String::new(),
                copyright: String::new(),
                license: String::new(),
                administrator: String::new(),
                song_number: String::new(),
                variants: Vec::new(),
                sections,
                master: None,
                looping: false,
            },
        )
        .unwrap();
    path
}

#[gpui::test]
fn rapid_next_presses_end_on_the_right_slide_in_order(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_twelve_slides(&dir)), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "preview", |o| {
        o.preview.as_ref().is_some_and(|p| p.slides.len() == 12)
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "first slide", |o| {
        on_screen(o, "Long Hymn · Verse 1")
    });
    cx.simulate_keystrokes("right right right right right right right right right right");
    settle(&mut cx, &operator, "slide 11", |o| {
        on_screen(o, "Long Hymn · Verse 11") && o.pending_cues.is_empty()
    });
    // Nothing older arrives afterwards.
    for _ in 0..40 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        std::thread::sleep(Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert!(on_screen(o, "Long Hymn · Verse 11"));
        assert_eq!(o.live_slide, Some(10));
    });
}

#[gpui::test]
fn a_full_preparation_lane_holds_the_newest_press_instead_of_dropping_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_twelve_slides(&dir)), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "preview", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "first slide", |o| {
        on_screen(o, "Long Hymn · Verse 1")
    });
    let (open, preparer) = gated_preparer(Default::default());
    operator.update(&mut cx, |o, _| o.cue_preparer = Some(preparer));
    cx.simulate_keystrokes("right right right right right right");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.pending_cues.len(), sela::preparation::cue::LIVE_DEPTH);
        assert_eq!(
            o.requested_slide(),
            Some(6),
            "every press counted, the newest is held"
        );
    });
    after_a_long_wait(&mut cx, &operator);
    assert!(operator.read_with(&cx, |o, _| has_line(o, "◌ Preparing the slide…")));
    for _ in 0..8 {
        let _ = open.send(());
    }
    settle(&mut cx, &operator, "slide 7", |o| {
        on_screen(o, "Long Hymn · Verse 7") && o.deferred_send.is_none()
    });
}

#[gpui::test]
fn indicators_for_preparing_failed_and_disconnected_are_separate(cx: &mut TestAppContext) {
    use sela::preparation::cue::{Built, CuePreparer};
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| {
        on_screen(o, "Signal Hymn · Verse 1")
    });
    operator.read_with(&cx, |o, _| {
        for text in [
            "◌ Preparing the slide…",
            "✕ Failed: the slide was not applied",
            "⚠ Disconnected from the audience output",
        ] {
            assert!(!has_line(o, text), "{text} is not shown while confirmed");
        }
    });

    let (open, preparer) = gated_preparer(Default::default());
    operator.update(&mut cx, |o, _| o.cue_preparer = Some(preparer));
    cx.simulate_keystrokes("right");
    assert!(
        operator.read_with(&cx, |o, _| !has_line(o, "◌ Preparing the slide…")),
        "a quick step stays quiet"
    );
    after_a_long_wait(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert!(has_line(o, "◌ Preparing the slide…"));
        assert!(has_line(o, "On screen: Signal Hymn · Verse 1"));
    });
    open.send(()).unwrap();
    settle(&mut cx, &operator, "chorus", |o| {
        on_screen(o, "Signal Hymn · Chorus")
    });
    assert!(operator.read_with(&cx, |o, _| !has_line(o, "◌ Preparing the slide…")));

    let failing = CuePreparer::with_builder(|_, _| -> Result<Built, _> {
        Err(sela::scene::PrepareError::InvalidScene)
    })
    .unwrap();
    operator.update(&mut cx, |o, _| o.cue_preparer = Some(failing));
    cx.simulate_keystrokes("right");
    settle(&mut cx, &operator, "failure shown", |o| {
        has_line(o, "✕ Failed: the slide was not applied")
    });
    operator.read_with(&cx, |o, _| {
        assert!(has_line(o, "On screen: Signal Hymn · Chorus"));
        assert!(!has_line(o, "◌ Preparing the slide…"));
    });

    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(&mut cx.cx, Some(library_with_song(&dir)), "exit");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "loss", |o| {
        matches!(
            o.output.as_ref().map(|out| out.status()),
            Some(Status::Lost(_))
        )
    });
    assert!(operator.read_with(&cx, |o, _| has_line(
        o,
        "⚠ Disconnected from the audience output"
    )));
}

/// The intermittent i18n-windows.py failure: the audience window exists
/// before the renderer reports Ready, and a Go Live in that gap is refused
/// with a message, never queued or shown. Callers must wait for the
/// connected status before pressing Go Live.
#[gpui::test]
fn go_live_before_the_renderer_is_ready_is_refused_and_reported(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_song(&dir)), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "preview", |o| o.preview.is_some());
    click(&mut cx, "live-output");
    operator.read_with(&cx, |o, _| assert!(!connected(o)));
    cx.simulate_keystrokes("pagedown");
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.live_message.as_deref(),
            Some("Live output is still starting")
        );
        assert!(o.live.is_none(), "nothing is queued for later");
    });
    settle(&mut cx, &operator, "output connection", connected);
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert!(o.live.is_none() && o.on_screen().is_none());
        assert!(has_line(o, "Live output 640×360"));
    });
}

#[gpui::test]
fn schedule_home_end_and_preview_up_down_move_selections_only(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    let ids: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("end");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.selected_entry),
        Some(ids[1])
    );
    cx.simulate_keystrokes("home");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.selected_entry),
        Some(ids[0])
    );
    settle(&mut cx, &operator, "hymn previewed", |o| {
        o.preview.as_ref().is_some_and(|p| p.slides.len() == 3)
    });
    click(&mut cx, "preview-slide-1");
    cx.simulate_keystrokes("down");
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
    cx.simulate_keystrokes("down");
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
    cx.simulate_keystrokes("up up up");
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 0);
    assert!(operator.read_with(&cx, |o, _| o.live.is_none()));
}

#[gpui::test]
fn image_backgrounds_show_as_tile_thumbnails(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_background_song(&dir)), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "thumbnails", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| o.thumbnail(&p.slides[0]).is_some() && o.tile_images.len() == 2)
    });
    operator.read_with(&cx, |o, _| {
        let slides = &o.preview.as_ref().unwrap().slides;
        let thumb = o.thumbnail(&slides[0]).expect("verse image decoded");
        let bgra = thumb.as_bytes(0).unwrap();
        assert_eq!(
            &bgra[..4],
            &[210, 110, 30, 255],
            "the tile shows the image's pixels"
        );
        assert!(
            o.thumbnail(&slides[1]).is_none(),
            "missing image stays black"
        );
        assert!(
            o.thumbnail(&slides[2]).is_none(),
            "colors need no thumbnail"
        );
    });
}

/// M1-03c: with one monitor Ctrl+Space works from a text field and with a
/// dialog open, since the output may cover either.
#[gpui::test]
fn ctrl_space_switches_an_output_on_the_same_monitor_from_anywhere(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = Some(library_with_songs(&dir));
    let (mut cx, operator, _) = with_library(cx, library, "one-monitor");
    cx.simulate_resize(size(px(1280.), px(800.)));
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    let front = |o: &Operator| o.output.as_ref().unwrap().front();
    let told = |o: &Operator| {
        let line = sela::t!(sela::i18n::Msg::OneMonitor);
        o.live_lines().iter().any(|(text, _)| text == line)
    };
    operator.read_with(&cx, |o, _| assert!(front(o) == Some(false) && told(o)));

    cx.update(|window, cx| {
        let field = operator.read(cx).search_input.clone();
        field.read(cx).focus_handle(cx).focus(window, cx);
    });
    cx.simulate_keystrokes("ctrl-space");
    settle(&mut cx, &operator, "in front", |o| front(o) == Some(true));
    operator.read_with(&cx, |o, _| assert!(!told(o)));

    operator.update(&mut cx, |o, cx| {
        o.dialog = Some(crate::operator::Dialog::ResetSongs);
        cx.notify();
    });
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(300));
    cx.simulate_keystrokes("ctrl-space");
    settle(&mut cx, &operator, "aside", |o| front(o) == Some(false));

    // Held down: one switch, however long it repeats.
    let start = Instant::now() + Duration::from_secs(1);
    operator.update(&mut cx, |o, _| {
        for repeat in 0..20 {
            o.switch_output(start + Duration::from_millis(33) * repeat);
        }
    });
    settle(&mut cx, &operator, "in front once", |o| {
        front(o) == Some(true)
    });
    std::thread::sleep(Duration::from_millis(100));
    settle(&mut cx, &operator, "still in front", |_| true);
    operator.read_with(&cx, |o, _| assert_eq!(front(o), Some(true)));
}
