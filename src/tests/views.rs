//! The other two views of the window (M1-02f, EW8-OBS-111).
use super::item_look::{Open, behind, done, navy, open, open_with, rest, show, tab, two_orders};
use super::*;
use crate::operator::MediaUse;
use gpui::{MouseButton, MouseDownEvent, MouseUpEvent};
use sela::{masks::Layer, settings::WindowView, storage::MediaFile};

/// The hymn (three slides) twice and the canticle, the output on, in `view`.
fn viewed(cx: &mut TestAppContext, row: &'static str) -> Open {
    let opened = open(cx);
    in_view(opened, row)
}

fn in_view((mut cx, operator, dir): Open, row: &'static str) -> Open {
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    choose(&mut cx, row);
    (cx, operator, dir)
}

fn choose(cx: &mut VisualTestContext, row: &'static str) {
    click(cx, "bar-view");
    click(cx, row);
    cx.run_until_parked();
}

fn on_screen(cx: &mut VisualTestContext, operator: &Entity<Operator>, label: &str, item: usize) {
    settle(cx, operator, label, |o| {
        let live = o.live.as_ref().and_then(|item| item.entry);
        o.on_screen() == Some(label) && live == Some(o.schedule.entries()[item].id)
    });
    cx.run_until_parked();
}

fn selected(cx: &VisualTestContext, operator: &Entity<Operator>) -> Option<usize> {
    operator.read_with(cx, |o, _| {
        let entries = o.schedule.entries().iter();
        entries
            .map(|e| Some(e.id))
            .position(|id| id == o.selected_entry)
    })
}

/// A song of the library in Preview.
fn library(cx: &mut VisualTestContext, operator: &Entity<Operator>, title: &str) {
    let row = song_row(cx, operator, title);
    click(cx, row);
    settle(cx, operator, title, |o| {
        let shown = o.preview.as_ref().filter(|p| p.entry.is_none());
        shown.is_some_and(|p| p.title == title && p.resolved.is_some())
    });
    cx.run_until_parked();
}

fn contiguous(cx: &mut VisualTestContext) {
    click(cx, "schedule-view");
    click(cx, "schedule-view-contiguous");
    cx.run_until_parked();
}

#[gpui::test]
fn one_pane_previews_an_item_and_sends_the_slide_that_is_clicked(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    assert!(cx.debug_bounds("Preview").is_none() && cx.debug_bounds("Live").is_none());
    assert!(cx.debug_bounds("output-pane").is_some());
    show(&mut cx, &operator, "schedule-item-0");
    assert_eq!(
        operator.read_with(&cx, |o, _| submitted(o)),
        0,
        "only shown"
    );

    click(&mut cx, "combined-slide-1");
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);
    assert_eq!(
        selected(&cx, &operator),
        Some(0),
        "the pane keeps the live item"
    );
    // The keys drive Live, and the pane goes with it.
    cx.simulate_keystrokes("right");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);

    // Another item in the pane leaves the audience alone.
    show(&mut cx, &operator, "schedule-item-2");
    assert!(cx.debug_bounds("combined-slide-1").is_none(), "one verse");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    click(&mut cx, "combined-slide-0");
    on_screen(&mut cx, &operator, "Quiet Canticle · Verse 1", 2);
}

#[gpui::test]
fn go_live_in_one_pane_walks_through_the_schedule(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    for (item, title) in [(0, "Signal Hymn"), (1, "Signal Hymn"), (2, SECOND_SONG)] {
        cx.simulate_keystrokes("pagedown");
        on_screen(&mut cx, &operator, &format!("{title} · Verse 1"), item);
        assert_eq!(selected(&cx, &operator), Some(item));
    }
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Quiet Canticle · Verse 1", 2);
    // A double-click names its item, also when that is live already.
    double_click(&mut cx, "schedule-item-0");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    rest(&mut cx, &operator);
    double_click(&mut cx, "schedule-item-0");
    rest(&mut cx, &operator);
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
}

#[gpui::test]
fn a_double_click_in_one_pane_lifts_black(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "mask-black");
    click(&mut cx, "combined-slide-1");
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);
    assert!(
        operator.read_with(&cx, |o, _| o.masks.any()),
        "one click keeps it"
    );
    double_click(&mut cx, "combined-slide-2");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    settle(&mut cx, &operator, "the mask is off", |o| !o.masks.any());
}

#[gpui::test]
fn contiguous_shows_the_whole_schedule_and_the_arrows_go_through_it(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    // High enough for all three items.
    cx.simulate_resize(size(px(1280.), px(1400.)));
    show(&mut cx, &operator, "schedule-item-0");
    contiguous(&mut cx);
    settle(&mut cx, &operator, "read", |o| {
        let mut entries = o.schedule.entries().iter();
        entries.all(|entry| o.item_slides.item(entry.id).is_some())
    });
    rest(&mut cx, &operator);
    for slide in [
        "combined-slide-0-2",
        "combined-slide-1-0",
        "combined-slide-2-0",
    ] {
        assert!(cx.debug_bounds(slide).is_some(), "{slide}");
    }
    click(&mut cx, "combined-slide-0-2");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    cx.simulate_keystrokes("right");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 1);
    cx.simulate_keystrokes("left");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    click(&mut cx, "combined-slide-2-0");
    on_screen(&mut cx, &operator, "Quiet Canticle · Verse 1", 2);
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    cx.simulate_keystrokes("right");
    rest(&mut cx, &operator);
    assert_eq!(
        operator.read_with(&cx, |o, _| submitted(o)),
        sent,
        "the end"
    );

    // The line above an item only selects it; a library song is shown alone.
    click(&mut cx, "combined-item-1");
    rest(&mut cx, &operator);
    assert_eq!(selected(&cx, &operator), Some(1));
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
    library(&mut cx, &operator, SECOND_SONG);
    assert!(cx.debug_bounds("combined-slide-0").is_some());
    assert!(cx.debug_bounds("combined-slide-0-0").is_none());
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
}

#[gpui::test]
fn arrows_stop_at_the_ends_of_an_item_without_contiguous(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "combined-slide-2");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    cx.simulate_keystrokes("right");
    rest(&mut cx, &operator);
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    // Contiguous belongs to one pane for both: elsewhere it does nothing.
    contiguous(&mut cx);
    choose(&mut cx, "bar-view-preview-live");
    cx.simulate_keystrokes("right");
    rest(&mut cx, &operator);
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    click(&mut cx, "schedule-view");
    click(&mut cx, "schedule-view-contiguous");
    assert!(
        operator.read_with(&cx, |o, _| o.settings.current.contiguous),
        "not here"
    );
}

#[gpui::test]
fn preview_beside_the_resources_adds_plays_and_tries_themes(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-resource");
    assert!(cx.debug_bounds("Preview").is_none() && cx.debug_bounds("Live").is_some());
    library(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "preview-forward");
    assert_eq!(
        operator.read_with(&cx, |o, _| (o.preview_slide, submitted(o))),
        (1, 0)
    );
    click(&mut cx, "preview-play");
    settle(&mut cx, &operator, "live", |o| {
        o.on_screen() == Some("Signal Hymn · Chorus")
    });

    // One click on a theme tries it, a double-click goes live with it.
    let navy = navy().background;
    tab(&mut cx, "Themes");
    let behind = |o: &Operator| o.preview.as_ref().unwrap().slides[0].background.clone();
    click(&mut cx, "theme-1");
    settle(&mut cx, &operator, "tried", |o| behind(o) == navy);
    let live = |o: &Operator| o.live.as_ref().unwrap().slides[0].background.clone();
    assert_ne!(operator.read_with(&cx, |o, _| live(o)), navy);
    click(&mut cx, "preview-add");
    rest(&mut cx, &operator);
    assert_eq!(
        operator.read_with(&cx, |o, _| o.schedule.entries().len()),
        4
    );
    tab(&mut cx, "Songs");
    library(&mut cx, &operator, SECOND_SONG);
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-1");
    settle(&mut cx, &operator, "live with it", |o| {
        o.on_screen() == Some("Quiet Canticle · Verse 1") && live(o) == navy
    });

    // An item of the Schedule keeps its theme until a double-click.
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "theme-1");
    rest(&mut cx, &operator);
    assert_ne!(operator.read_with(&cx, |o, _| behind(o)), navy);
    double_click(&mut cx, "theme-1");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    assert_eq!(operator.read_with(&cx, |o, _| live(o)), navy);
}

/// The slides of Preview are gone in the other views, and with them their
/// focus: the keys must still reach the window.
#[gpui::test]
fn the_keys_work_after_the_view_changed(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-preview-live");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "preview-slide-0");
    choose(&mut cx, "bar-view-resource");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.view()),
        WindowView::ResourcePreview
    );
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
}

/// Contiguous in a window that has room for the three items.
fn all_in_view((mut cx, operator, dir): Open, row: &'static str) -> Open {
    cx.simulate_resize(size(px(1280.), px(1400.)));
    show(&mut cx, &operator, row);
    contiguous(&mut cx);
    settle(&mut cx, &operator, "read", |o| {
        let mut entries = o.schedule.entries().iter();
        entries.all(|entry| o.item_slides.item(entry.id).is_some())
    });
    rest(&mut cx, &operator);
    (cx, operator, dir)
}

/// What is asked for has time to arrive.
fn wait(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    for _ in 0..10 {
        settle(cx, operator, "at rest", done);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn press(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>, click_count: usize) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Default::default(),
        click_count,
        first_mouse: false,
    });
}

fn let_go(cx: &mut VisualTestContext, position: gpui::Point<gpui::Pixels>, click_count: usize) {
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: Default::default(),
        click_count,
    });
    cx.run_until_parked();
}

fn click_at(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>, click_count: usize) {
    press(cx, at, click_count);
    let_go(cx, at, click_count);
}

/// The first click brings the item into Preview, and its arrangements above the
/// list: the second one is over another slide then.
#[gpui::test]
fn both_clicks_of_a_double_click_are_for_one_slide(cx: &mut TestAppContext) {
    let opened = open_with(cx, "apply", two_orders, None);
    let opened = in_view(opened, "bar-view-combined");
    let (mut cx, operator, _dir) = all_in_view(opened, "schedule-item-2");
    operator.update(&mut cx, |o, cx| {
        o.settings.current.live_text = true;
        cx.notify();
    });
    cx.run_until_parked();
    click(&mut cx, "mask-black");
    let chorus = cx.debug_bounds("combined-slide-0-1").unwrap();
    let at = chorus.origin + gpui::point(px(20.), px(6.));
    click_at(&mut cx, at, 1);
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);
    rest(&mut cx, &operator);
    let moved = cx.debug_bounds("combined-slide-0-1").unwrap();
    assert!(!moved.contains(&at), "{chorus:?} {moved:?}");
    click_at(&mut cx, at, 2);
    settle(&mut cx, &operator, "the mask is off", |o| !o.masks.any());
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);

    // A second click whose first one was not on a slide is for none.
    let head = cx.debug_bounds("combined-item-1").unwrap().center();
    click_at(&mut cx, head, 1);
    wait(&mut cx, &operator);
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    let slide = cx.debug_bounds("combined-slide-1-0").unwrap().center();
    click_at(&mut cx, slide, 2);
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
}

#[gpui::test]
fn the_output_picture_is_what_the_renderer_confirmed(cx: &mut TestAppContext) {
    let opened = open_with(cx, "reject-scene:2", |_| (), None);
    let (mut cx, operator, _dir) = in_view(opened, "bar-view-combined");
    let shown = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| {
            let (slide, layer) = o.output_shown();
            (slide.map(|given| given.slide), layer)
        })
    };
    show(&mut cx, &operator, "schedule-item-0");
    assert_eq!(shown(&cx), (None, Layer::None));
    click(&mut cx, "combined-slide-0");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    assert!(cx.debug_bounds("output-picture").is_some());
    assert_eq!(shown(&cx), (Some(0), Layer::None));
    click(&mut cx, "combined-slide-1");
    settle(&mut cx, &operator, "refused", |o| {
        o.output.as_ref().unwrap().rejected().is_some()
    });
    assert_eq!(shown(&cx), (Some(0), Layer::None));
    click(&mut cx, "combined-slide-2");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    assert_eq!(shown(&cx), (Some(2), Layer::None));
    for (button, layer, slide) in [
        ("mask-black", Layer::Black, None),
        ("mask-black", Layer::None, Some(2)),
        ("mask-clear", Layer::Clear, Some(2)),
    ] {
        click(&mut cx, button);
        settle(&mut cx, &operator, button, |o| o.output_shown().1 == layer);
        assert_eq!(shown(&cx), (slide, layer), "{button}");
    }
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "off", |o| o.output_shown().0.is_none());
}

fn position(o: &Operator, id: Option<sela::schedule::EntryId>) -> Option<usize> {
    let mut entries = o.schedule.entries().iter();
    entries.position(|entry| Some(entry.id) == id)
}

/// Preview has the old look when the key is pressed.
#[gpui::test]
fn go_live_right_after_a_change_sends_the_changed_item(cx: &mut TestAppContext) {
    let opened = open_with(cx, "apply", two_orders, None);
    let (mut cx, operator, _dir) = in_view(opened, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    rest(&mut cx, &operator);
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "combined-slide-0");
    cx.simulate_keystrokes("pagedown");
    let ground = navy().background;
    settle(&mut cx, &operator, "with its theme", |o| {
        let live = o.live.as_ref().filter(|item| item.entry.is_some());
        live.is_some_and(|item| item.slides[0].background == ground)
    });
    operator.read_with(&cx, |o, _| {
        let live = o.live.as_ref().unwrap().entry;
        assert_eq!(position(o, live), Some(0));
        assert_eq!(position(o, o.selected_entry), Some(0));
    });
}

/// Next has no slide to go to: what waits still goes live. With one, the newer
/// command wins.
#[gpui::test]
fn next_ends_a_waiting_go_live_only_when_it_shows_a_slide(cx: &mut TestAppContext) {
    for (from, wins) in [
        ("Signal Hymn · Bridge", false),
        ("Signal Hymn · Verse 1", true),
    ] {
        let (mut cx, operator, _dir) = viewed(&mut cx.clone(), "bar-view-preview-live");
        tab(&mut cx, "Media");
        drag(&mut cx, "image-0", "schedule-item-2");
        settle(&mut cx, &operator, "stored", done);
        show(&mut cx, &operator, "schedule-item-0");
        cx.simulate_keystrokes("pagedown");
        on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
        if !wins {
            cx.simulate_keystrokes("end");
        }
        on_screen(&mut cx, &operator, from, 0);
        show(&mut cx, &operator, "schedule-item-2");
        rest(&mut cx, &operator);
        cx.simulate_keystrokes("pagedown");
        assert!(operator.read_with(&cx, |o, _| o.assets.is_held()));
        click(&mut cx, "live-next");
        wait(&mut cx, &operator);
        match wins {
            true => on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0),
            false => on_screen(&mut cx, &operator, "Quiet Canticle · Verse 1", 2),
        }
    }
}

#[gpui::test]
fn a_slide_of_the_live_item_chosen_in_the_schedule_goes_live(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "schedule-arrow-0");
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    rest(&mut cx, &operator);
    settle(&mut cx, &operator, "open", |o| {
        let id = o.schedule.entries()[0].id;
        o.item_slides.item(id).is_some()
    });
    cx.run_until_parked();
    click(&mut cx, "schedule-slide-0-2");
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    // The selection goes with Live again.
    click(&mut cx, "live-previous");
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 1);
}

/// The same while another item is in the pane.
#[gpui::test]
fn a_slide_chosen_of_the_live_item_stays_when_it_comes_back(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    cx.simulate_resize(size(px(1280.), px(1400.)));
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "schedule-arrow-0");
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    settle(&mut cx, &operator, "open", |o| {
        let id = o.schedule.entries()[0].id;
        o.item_slides.item(id).is_some()
    });
    show(&mut cx, &operator, "schedule-item-2");
    click(&mut cx, "schedule-slide-0-2");
    rest(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
}

/// Home, End and the label keys come after a Go Live that still waits, for its
/// song or for its picture.
#[gpui::test]
fn a_newer_key_for_live_ends_a_waiting_go_live(cx: &mut TestAppContext) {
    for (key, slide) in [
        ("end", "Signal Hymn · Bridge"),
        ("c enter", "Signal Hymn · Chorus"),
    ] {
        for picture in [false, true] {
            let (mut cx, operator, _dir) = viewed(&mut cx.clone(), "bar-view-preview-live");
            if picture {
                tab(&mut cx, "Media");
                drag(&mut cx, "image-0", "schedule-item-2");
                settle(&mut cx, &operator, "stored", done);
            }
            show(&mut cx, &operator, "schedule-item-0");
            cx.simulate_keystrokes("pagedown");
            on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
            match picture {
                true => show(&mut cx, &operator, "schedule-item-2"),
                false => click(&mut cx, "schedule-item-2"),
            }
            click(&mut cx, "go-live");
            let waits = |o: &Operator| o.waits_to_go_live() || o.assets.is_held();
            assert!(operator.read_with(&cx, |o, _| waits(o)), "{picture}");
            cx.simulate_keystrokes(key);
            wait(&mut cx, &operator);
            on_screen(&mut cx, &operator, slide, 0);
        }
    }
}

/// The library song that an item of the Schedule has too, and one that was
/// corrected since Preview showed it.
#[gpui::test]
fn go_live_on_a_library_song_waits_for_that_song(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-preview-live");
    // Nothing is in Preview yet.
    operator.update(&mut cx, |o, _| {
        o.preview = None;
        o.clear_entry_selection();
        o.selected_song = None;
    });
    let hymn = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, hymn);
    click(&mut cx, "go-live");
    let from_library = |label: &'static str| {
        move |o: &Operator| {
            let live = o.live.as_ref();
            live.is_some_and(|item| item.entry.is_none()) && o.on_screen() == Some(label)
        }
    };
    settle(
        &mut cx,
        &operator,
        "the first",
        from_library("Signal Hymn · Verse 1"),
    );
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "preview-slide-2");
    let hymn = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, hymn);
    click(&mut cx, "go-live");
    wait(&mut cx, &operator);
    settle(
        &mut cx,
        &operator,
        "the song",
        from_library("Signal Hymn · Verse 1"),
    );

    click(&mut cx, "preview-slide-2");
    let old = operator.read_with(&cx, |o, _| o.preview.as_ref().unwrap().version);
    let library = operator.read_with(&cx, |o, _| o.library.clone().unwrap());
    let mut repository = Repository::open(&library).unwrap();
    let mut song = repository.song(old).unwrap();
    song.sections[2].lyrics = "Corrected bridge".into();
    repository.save_song(Some(old), song).unwrap();
    operator.update(&mut cx, |o, _| o.catalog_stale = true);
    settle(&mut cx, &operator, "the new head", |o| {
        o.selected_song.is_some_and(|song| song != old)
    });
    click(&mut cx, "go-live");
    settle(
        &mut cx,
        &operator,
        "slide 3",
        from_library("Signal Hymn · Bridge"),
    );
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.live.as_ref().unwrap().slides[2].text, "Corrected bridge");
    });
}

/// Pressed twice before Preview has the item.
#[gpui::test]
fn a_second_go_live_stays_where_the_schedule_would(cx: &mut TestAppContext) {
    let views = ["bar-view-preview-live", "bar-view-combined"];
    for (view, held) in views.into_iter().flat_map(|v| [(v, true), (v, false)]) {
        let (mut cx, operator, _dir) = viewed(&mut cx.clone(), view);
        operator.update(&mut cx, |o, _| o.settings.current.hold_schedule = held);
        show(&mut cx, &operator, "schedule-item-2");
        click(&mut cx, "schedule-item-0");
        if !held {
            cx.simulate_keystrokes("shift-down");
        }
        let item = if held { 0 } else { 1 };
        cx.simulate_keystrokes("pagedown pagedown");
        wait(&mut cx, &operator);
        on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", item);
    }
}

/// Fewer slides than when one was chosen: the first one was not asked for.
#[gpui::test]
fn a_library_song_with_other_slides_does_not_go_live_by_itself(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-preview-live");
    library(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "preview-slide-2");
    let old = operator.read_with(&cx, |o, _| o.preview.as_ref().unwrap().version);
    let path = operator.read_with(&cx, |o, _| o.library.clone().unwrap());
    let mut repository = Repository::open(&path).unwrap();
    let mut song = repository.song(old).unwrap();
    song.sections.truncate(2);
    repository.save_song(Some(old), song).unwrap();
    operator.update(&mut cx, |o, _| o.catalog_stale = true);
    settle(&mut cx, &operator, "the new head", |o| {
        o.selected_song.is_some_and(|song| song != old)
    });
    click(&mut cx, "go-live");
    assert!(operator.read_with(&cx, |o, _| o.waits_to_go_live()));
    settle(&mut cx, &operator, "two slides", |o| {
        o.preview
            .as_ref()
            .is_some_and(|item| item.slides.len() == 2)
    });
    wait(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert!(o.live.is_none());
        assert_eq!(
            o.live_message,
            Some("This item has other slides now · choose the slide again".into())
        );
    });
}

/// The list is read again after the Go Live, and the song has a new version.
#[gpui::test]
fn a_waiting_library_song_goes_live_as_it_is_now(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-preview-live");
    library(&mut cx, &operator, "Signal Hymn");
    let old = operator.read_with(&cx, |o, _| o.preview.as_ref().unwrap().version);
    library(&mut cx, &operator, "Quiet Canticle");
    let path = operator.read_with(&cx, |o, _| o.library.clone().unwrap());
    let mut repository = Repository::open(&path).unwrap();
    let mut song = repository.song(old).unwrap();
    song.sections[0].lyrics = "Corrected verse".into();
    repository.save_song(Some(old), song).unwrap();
    operator.update(&mut cx, |o, _| o.catalog_stale = true);
    // Pictures of slides are read before the list.
    settle(&mut cx, &operator, "the list being read", |o| {
        matches!(o.request, Some(crate::operator::Request::Catalog))
    });
    operator.update(&mut cx, |o, _| {
        o.selected_song = Some(old);
        o.go_live_pressed();
        assert!(o.waits_to_go_live());
    });
    settle(&mut cx, &operator, "the corrected song", |o| {
        let live = o.live.as_ref();
        live.is_some_and(|item| item.slides[0].text == "Corrected verse")
    });
}

/// Chosen in Preview, before both are one pane.
#[gpui::test]
fn a_slide_chosen_of_the_live_item_stays_in_the_other_view(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-preview-live");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "go-live");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "preview-slide-2");
    choose(&mut cx, "bar-view-combined");
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
}

/// A file still being read is what Go Live means, not the item after the live
/// one; and a newer command for Live comes instead of it.
#[gpui::test]
fn a_file_being_read_goes_live_unless_something_newer_does(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    let sun = || MediaFile::Image("Sun.png".into());
    let newer: [fn(&mut Operator); 4] = [
        |o| o.live_edge(true),
        |o| o.jump_label('c', None),
        |o| o.step_live(true),
        |o| o.click_live(1, false),
    ];
    for command in newer {
        operator.update(&mut cx, |o, _| {
            o.select_media(sun(), MediaUse::Live);
            o.live_on_load = Some(o.catalog[0].0);
            command(o);
            assert!(!o.media_items.going_live() && !o.waits_to_go_live());
        });
        // It is still what was chosen for Preview.
        settle(&mut cx, &operator, "the picture in Preview", |o| {
            o.preview.as_ref().is_some_and(|item| item.title == "Sun")
        });
        show(&mut cx, &operator, "schedule-item-0");
        operator.update(&mut cx, |o, _| o.live_edge(false));
        on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    }
    operator.update(&mut cx, |o, _| {
        o.select_media(sun(), MediaUse::Preview);
        o.go_live_pressed();
        o.go_live_pressed();
    });
    settle(&mut cx, &operator, "the picture", |o| {
        o.live.as_ref().is_some_and(|item| item.entry.is_none())
    });
}

/// An item or a song chosen again while a file is read is newer than the file.
#[gpui::test]
fn what_is_chosen_again_goes_live_and_not_the_file_before(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-preview-live");
    let sun = || MediaFile::Image("Sun.png".into());
    show(&mut cx, &operator, "schedule-item-2");
    operator.update(&mut cx, |o, _| {
        o.select_media(sun(), MediaUse::Live);
        o.select_entry(o.schedule.entries()[2].id);
        o.go_live_pressed();
    });
    wait(&mut cx, &operator);
    on_screen(&mut cx, &operator, "Quiet Canticle · Verse 1", 2);
    library(&mut cx, &operator, "Signal Hymn");
    operator.update(&mut cx, |o, cx| {
        o.select_media(sun(), MediaUse::Live);
        o.select_song_version(o.selected_song.unwrap(), cx);
        o.go_live_pressed();
    });
    wait(&mut cx, &operator);
    settle(&mut cx, &operator, "the song", |o| {
        o.on_screen() == Some("Signal Hymn · Verse 1")
    });
}

/// So is a slide that is clicked, in Preview or in the combined pane.
#[gpui::test]
fn a_slide_clicked_is_newer_than_a_file_being_read(cx: &mut TestAppContext) {
    for view in ["bar-view-preview-live", "bar-view-combined"] {
        let (mut cx, operator, _dir) = viewed(&mut cx.clone(), view);
        library(&mut cx, &operator, "Signal Hymn");
        let sun = MediaFile::Image("Sun.png".into());
        operator.update(&mut cx, |o, _| o.select_media(sun, MediaUse::Live));
        match view {
            "bar-view-combined" => click(&mut cx, "combined-slide-1"),
            _ => click(&mut cx, "preview-slide-1"),
        }
        wait(&mut cx, &operator);
        cx.simulate_keystrokes("pagedown");
        wait(&mut cx, &operator);
        operator.read_with(&cx, |o, _| {
            assert_eq!(o.preview.as_ref().unwrap().title, "Signal Hymn", "{view}");
            assert_eq!(o.on_screen(), Some("Signal Hymn · Chorus"), "{view}");
        });
    }
}

/// A slide chosen of another item says nothing about the live one.
#[gpui::test]
fn the_live_item_comes_back_at_its_live_slide(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-preview-live");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "go-live");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    cx.simulate_keystrokes("end");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    show(&mut cx, &operator, "schedule-item-1");
    click(&mut cx, "preview-slide-1");
    show(&mut cx, &operator, "schedule-item-0");
    choose(&mut cx, "bar-view-combined");
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
}

/// Its picture is still checked when another item is to go live.
#[gpui::test]
fn a_newer_go_live_ends_one_that_checks_its_picture(cx: &mut TestAppContext) {
    for library in [false, true] {
        let (mut cx, operator, _dir) = viewed(&mut cx.clone(), "bar-view-preview-live");
        tab(&mut cx, "Media");
        drag(&mut cx, "image-0", "schedule-item-2");
        settle(&mut cx, &operator, "stored", done);
        show(&mut cx, &operator, "schedule-item-2");
        click(&mut cx, "go-live");
        operator.update(&mut cx, |o, _| {
            assert!(o.assets.is_held(), "{library}");
            match library {
                false => o.select_entry(o.schedule.entries()[1].id),
                true => {
                    o.clear_entry_selection();
                    o.selected_song = Some(o.catalog[0].0);
                }
            }
            o.go_live_pressed();
            assert!(o.waits_to_go_live() && !o.assets.is_held(), "{library}");
        });
    }
}

/// Right on the last slide is newer than a Go Live that checks its picture.
#[gpui::test]
fn stepping_into_the_next_item_ends_a_held_go_live(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "schedule-item-2");
    settle(&mut cx, &operator, "stored", done);
    show(&mut cx, &operator, "schedule-item-0");
    contiguous(&mut cx);
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    cx.simulate_keystrokes("end");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    show(&mut cx, &operator, "schedule-item-2");
    operator.update(&mut cx, |o, _| {
        o.go_live_pressed();
        assert!(o.assets.is_held());
        o.step_into_next(true);
        assert!(!o.assets.is_held());
    });
    wait(&mut cx, &operator);
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 1);
}

/// The new order lands while the button is down.
#[gpui::test]
fn a_click_that_began_on_another_order_sends_nothing(cx: &mut TestAppContext) {
    let opened = open_with(cx, "apply", two_orders, None);
    let (mut cx, operator, _dir) = in_view(opened, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    let at = cx.debug_bounds("combined-slide-1").unwrap().center();
    click(&mut cx, "preview-arrangement");
    press(&mut cx, at, 1);
    rest(&mut cx, &operator);
    let_go(&mut cx, at, 1);
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), 0);
}

/// The key comes before Preview has what was just selected.
#[gpui::test]
fn go_live_means_what_was_just_selected(cx: &mut TestAppContext) {
    for view in ["bar-view-preview-live", "bar-view-combined"] {
        let (mut cx, operator, _dir) = viewed(&mut cx.clone(), view);
        show(&mut cx, &operator, "schedule-item-0");
        click(&mut cx, "schedule-item-2");
        cx.simulate_keystrokes("pagedown");
        on_screen(&mut cx, &operator, "Quiet Canticle · Verse 1", 2);
        library(&mut cx, &operator, SECOND_SONG);
        let hymn = song_row(&mut cx, &operator, "Signal Hymn");
        click(&mut cx, hymn);
        click(&mut cx, "go-live");
        settle(&mut cx, &operator, "the song", |o| {
            o.on_screen() == Some("Signal Hymn · Verse 1")
        });
        assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), 2);
    }
}

/// The output was turned off and on: the audience has nothing, so Go Live sends
/// this item and not the next.
#[gpui::test]
fn go_live_sends_the_item_again_to_a_new_output(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    click(&mut cx, "live-output");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
}

/// The picture is of what the renderer was given, not of what the item and the
/// options are by now.
#[gpui::test]
fn the_output_picture_stays_as_it_was_sent(cx: &mut TestAppContext) {
    let copyright = |song: &mut sela::storage::Song| song.copyright = "1999 Somebody".into();
    let opened = open_with(cx, "apply", copyright, None);
    let (mut cx, operator, dir) = in_view(opened, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "combined-slide-0");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    operator.update(&mut cx, |o, _| {
        let look = |o: &Operator| o.look_given(o.output_shown().0.unwrap(), (100., 60.));
        let before = look(o);
        o.settings.current.copyright.display ^= true;
        assert!(before.is_some() && before == look(o));
    });

    // The file is gone, and the operator goes live with black behind the words.
    show(&mut cx, &operator, "schedule-item-2");
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "schedule-item-0");
    settle(&mut cx, &operator, "stored", done);
    for file in std::fs::read_dir(sela::images::images_dir(dir.path())).unwrap() {
        let _ = std::fs::remove_file(file.unwrap().path());
    }
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "combined-slide-1");
    settle(&mut cx, &operator, "asked", |o| o.dialog.is_some());
    click(&mut cx, "dialog-confirm");
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);
    operator.read_with(&cx, |o, _| {
        let given = o.output_shown().0.unwrap();
        assert_eq!((given.slide, &given.item.slides[1].background), (1, &None));
        assert!(o.live.as_ref().unwrap().slides[1].background.is_some());
    });
}

/// The second of two cues is refused: the audience has the look of the first.
#[gpui::test]
fn the_output_picture_has_the_look_of_its_own_cue(cx: &mut TestAppContext) {
    let opened = open_with(cx, "reject-scene:2", |_| (), None);
    let (mut cx, operator, _dir) = in_view(opened, "bar-view-resource");
    library(&mut cx, &operator, "Signal Hymn");
    let plain = operator.read_with(&cx, |o, _| o.preview.clone().unwrap());
    tab(&mut cx, "Themes");
    click(&mut cx, "theme-1");
    let ground = navy().background;
    settle(&mut cx, &operator, "with the theme", |o| {
        let shown = o.preview.as_ref().filter(|p| p.resolved.is_some());
        shown.is_some_and(|p| p.slides[0].background == ground)
    });
    operator.update(&mut cx, |o, _| {
        let themed = o.preview.replace(plain);
        o.start_go_live(false);
        o.preview = themed;
        o.start_go_live(false);
    });
    settle(&mut cx, &operator, "refused", |o| {
        o.output.as_ref().unwrap().rejected().is_some() && o.output_shown().0.is_some()
    });
    operator.read_with(&cx, |o, _| {
        let given = o.output_shown().0.unwrap();
        assert_eq!(given.item.slides[0].background, None);
    });
}

/// An older request does not come after a newer click.
#[gpui::test]
fn a_click_in_one_pane_ends_what_was_asked_before(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    library(&mut cx, &operator, "Signal Hymn");
    let canticle = song_row(&mut cx, &operator, SECOND_SONG);
    double_click(&mut cx, canticle);
    click(&mut cx, "combined-slide-1");
    settle(&mut cx, &operator, "the slide", |o| {
        o.on_screen() == Some("Signal Hymn · Chorus")
    });
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), 1);
}

/// The buttons of Preview beside the resources are only there.
#[gpui::test]
fn the_keys_work_after_a_button_of_preview_is_gone(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-resource");
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "preview-forward");
    choose(&mut cx, "bar-view-combined");
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);
}

/// Each item gets its height when it is read: the live slide stays in view and
/// in its place meanwhile.
#[gpui::test]
fn the_list_stays_where_it_is_while_items_are_read(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    for _ in 0..29 {
        click(&mut cx, "add-to-schedule");
    }
    let last = operator.update(&mut cx, |o, cx| {
        let last = o.schedule.entries().last().unwrap().id;
        o.select_entry(last);
        cx.notify();
        last
    });
    settle(&mut cx, &operator, "last", |o| {
        let shown = o.preview.as_ref().filter(|p| p.entry == Some(last));
        shown.is_some_and(|p| p.resolved.is_some())
    });
    cx.run_until_parked();
    click(&mut cx, "combined-slide-0");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 31);
    contiguous(&mut cx);
    let read = |o: &Operator| {
        let entries = o.schedule.entries().iter();
        entries
            .filter(|e| o.item_slides.item(e.id).is_some())
            .count()
    };
    assert!(operator.read_with(&cx, |o, _| read(o)) < 30);
    let mut tops = Vec::new();
    for _ in 0..200 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        let pane = cx.debug_bounds("Combined").unwrap();
        let slide = cx.debug_bounds("combined-slide-31-0").expect("in view");
        assert!(slide.top() > pane.top() && slide.top() < pane.bottom());
        tops.push(slide.top());
        if operator.read_with(&cx, |o, _| read(o)) == 32 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(operator.read_with(&cx, |o, _| read(o)), 32);
    assert!(tops.iter().all(|top| *top == tops[0]), "{tops:?}");
    // Another item comes into view, and only what is in view is drawn.
    show(&mut cx, &operator, "schedule-item-0");
    assert!(cx.debug_bounds("combined-slide-0-0").is_some());
    assert!(cx.debug_bounds("combined-slide-31-0").is_none());
}

#[gpui::test]
fn a_theme_that_does_not_apply_sends_nothing(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-resource");
    library(&mut cx, &operator, "Signal Hymn");
    // As a search leaves it.
    operator.update(&mut cx, |o, _| o.selected_song = None);
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-1");
    wait(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(submitted(o), 0);
        assert!(o.themes.message.as_ref().unwrap().1, "says why");
    });
}

#[gpui::test]
fn the_arrows_pass_an_item_that_cannot_be_read(cx: &mut TestAppContext) {
    let opened = viewed(cx, "bar-view-combined");
    let (mut cx, operator, _dir) = opened;
    let gone = sela::storage::Version {
        id: sela::storage::Id([7; 16]),
        revision: 1,
    };
    operator.update(&mut cx, |o, cx| {
        o.schedule.insert(1, gone, "Gone".into()).unwrap();
        cx.notify();
    });
    show(&mut cx, &operator, "schedule-item-0");
    contiguous(&mut cx);
    settle(&mut cx, &operator, "refused", |o| {
        o.has_no_slides(o.schedule.entries()[1].id)
    });
    click(&mut cx, "combined-slide-0-2");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    cx.simulate_keystrokes("right");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 2);
    cx.simulate_keystrokes("left");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    // The live item is not in the Schedule any more: there is none beside it.
    let first = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    operator.update(&mut cx, |o, _| o.schedule.remove(first));
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    cx.simulate_keystrokes("right");
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
}

/// A storage reply put another song into Preview after the list was drawn.
#[gpui::test]
fn a_click_on_a_song_that_was_replaced_sends_nothing(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    library(&mut cx, &operator, SECOND_SONG);
    let canticle = operator.read_with(&cx, |o, _| o.preview.clone().unwrap());
    library(&mut cx, &operator, "Signal Hymn");
    let at = cx.debug_bounds("combined-slide-0").unwrap().center();
    press(&mut cx, at, 1);
    operator.update(&mut cx, |o, cx| {
        o.selected_song = Some(canticle.version);
        o.preview = Some(canticle);
        cx.notify();
    });
    cx.run_until_parked();
    let_go(&mut cx, at, 1);
    wait(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), 0);
}

#[gpui::test]
fn quick_keys_do_what_the_last_one_says(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    show(&mut cx, &operator, "schedule-item-0");
    cx.simulate_keystrokes("pagedown");
    on_screen(&mut cx, &operator, "Signal Hymn · Verse 1", 0);
    cx.simulate_keystrokes("pagedown pagedown");
    on_screen(&mut cx, &operator, "Quiet Canticle · Verse 1", 2);

    let opened = viewed(&mut cx.clone(), "bar-view-combined");
    let (mut cx, operator, _dir) = all_in_view(opened, "schedule-item-0");
    click(&mut cx, "combined-slide-0-2");
    on_screen(&mut cx, &operator, "Signal Hymn · Bridge", 0);
    cx.simulate_keystrokes("right left");
    wait(&mut cx, &operator);
    on_screen(&mut cx, &operator, "Signal Hymn · Chorus", 0);

    // With the advance off, Go Live stays on its item.
    choose(&mut cx, "bar-view-combined");
    operator.update(&mut cx, |o, _| o.settings.current.hold_schedule = true);
    show(&mut cx, &operator, "schedule-item-0");
    for _ in 0..2 {
        cx.simulate_keystrokes("pagedown");
        wait(&mut cx, &operator);
    }
    assert_eq!(selected(&cx, &operator), Some(0));
}

#[gpui::test]
fn what_is_dropped_goes_to_the_item_under_it(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-combined");
    // Summary has no pictures, so the Schedule has not read the new item.
    click(&mut cx, "schedule-view");
    click(&mut cx, "schedule-view-summary");
    add_song(&mut cx, &operator, "Signal Hymn");
    show(&mut cx, &operator, "schedule-item-3");
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "combined-slide-1");
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(behind(o), ["black", "navy", "black"]);
    });

    let opened = viewed(&mut cx.clone(), "bar-view-combined");
    let (mut cx, operator, _dir) = all_in_view(opened, "schedule-item-0");
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "combined-item-1");
    wait(&mut cx, &operator);
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "combined-item-2");
    wait(&mut cx, &operator);
    settle(&mut cx, &operator, "changed", |o| {
        let back = |at: usize| {
            let item = o.item_slides.item(o.schedule.entries()[at].id).unwrap();
            item.slides[0].background.clone()
        };
        back(0).is_none() && back(1).is_some() && back(2) == navy().background
    });
}

#[gpui::test]
fn the_plus_adds_what_preview_shows_on_every_tab(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = viewed(cx, "bar-view-resource");
    library(&mut cx, &operator, SECOND_SONG);
    for (count, name) in [(4, "Media"), (5, "Themes"), (6, "Songs")] {
        tab(&mut cx, name);
        click(&mut cx, "preview-add");
        wait(&mut cx, &operator);
        operator.read_with(&cx, |o, _| {
            let titles = entry_titles(o);
            assert_eq!(
                (titles.len(), &*titles[count - 1]),
                (count, SECOND_SONG),
                "{name}"
            );
        });
    }
}

/// WCAG AA for the text colors on every surface they are used on.
#[test]
fn text_colors_stay_readable_on_their_surfaces() {
    use crate::ui::theme::*;
    fn luminance(color: u32) -> f32 {
        let [_, r, g, b] = color.to_be_bytes().map(|c| {
            let c = f32::from(c) / 255.;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    let contrast = |a: u32, b: u32| {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    let mut pairs = vec![
        (TEXT, CANVAS),
        (TEXT, CHROME),
        (TEXT, SURFACE),
        (TEXT, FIELD),
        (TEXT, HOVER),
        (TEXT, SELECTED_ROW),
        (CANVAS_TEXT, CANVAS),
        (MUTED, CHROME),
        (MUTED, SURFACE),
        (WARNING, CHROME),
        (ERROR, CHROME),
        (DISCONNECTED, CHROME),
        (FOCUS_TEXT, FOCUS_BG),
        (ON_SCREEN_TEXT, SURFACE),
        (ON_SCREEN_TEXT, SELECTED_ROW),
        (ON_SCREEN_TEXT, MASK_ON),
        (ON_FILL, ACCENT),
        (ON_FILL, ON_SCREEN),
    ];
    for label in ["Verse", "Chorus", "Bridge", "Ending", "Intro"] {
        let kind = crate::song_library::kind(label);
        pairs.extend([(kind.ink, kind.bar), (kind.ink, kind.border)]);
    }
    // Every color a label can get, with text that Sela chooses.
    for fill in crate::song_library::palette().concat() {
        let mut label = sela::labels::Label::named("Reff");
        label.colors[0] = Some(fill);
        let kind = crate::song_library::row_kind(&label);
        pairs.push((kind.ink, kind.bar));
    }
    for dark in [false, true] {
        let name = if dark { "dark" } else { "light" };
        let at = |color: Color| if dark { color.dark } else { color.light };
        for (text, surface) in &pairs {
            let (text, surface) = (at(*text), at(*surface));
            let found = contrast(text, surface);
            assert!(
                found >= 4.5,
                "{name}: {text:06x} on {surface:06x}: {found:.2}"
            );
        }
        for border in [ON_SCREEN_BORDER, CHOSEN_BORDER] {
            let found = contrast(at(border), at(CANVAS));
            assert!(found >= 3., "{name}: {border:?}: {found:.2}");
        }
    }
}
