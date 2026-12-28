//! M5-01 / M2-05: what the slide tiles of Preview and Live cost per operator
//! frame, and that tiles scrolled out of view keep their place, focus and
//! accessibility while they are not drawn in full.
use super::*;
use crate::ui::theme::{PANE_FOOTER_H, PANE_HEADER_H};
use gpui::Pixels;

fn long_song(sections: usize, lines: usize) -> Song {
    let line = "Heavy lyric line for slow preparation";
    Song {
        title: "Long Hymn".into(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        variants: Vec::new(),
        sections: (0..sections)
            .map(|n| Section {
                id: SectionId::allocate(),
                label: format!("Verse {}", n + 1),
                lyrics: (0..lines)
                    .map(|l| format!("{line} {l}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
                format: Default::default(),
                background: None,
            })
            .collect(),
        master: None,
    }
}

/// The song in Preview and live through the fake audience.
fn long_song_live(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
    sections: usize,
    lines: usize,
) -> (VisualTestContext, Entity<Operator>) {
    let path = dir.path().join("library.sqlite");
    Repository::open(&path)
        .unwrap()
        .save_song(None, long_song(sections, lines))
        .unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(path), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    // Direct calls: a release build has no debug selectors to click.
    operator.update(&mut cx, |o, _| o.toggle_output());
    settle(&mut cx, &operator, "output connection", connected);
    operator.update(&mut cx, |o, cx| o.select_song(0, cx));
    settle(&mut cx, &operator, "faces resolved", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    operator.update(&mut cx, |o, _| o.go_live());
    settle(&mut cx, &operator, "on screen", |o| o.on_screen().is_some());
    (cx, operator)
}

/// The song in Preview only, so its tiles are the only ones on screen.
fn long_song_previewed(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
    sections: usize,
) -> (VisualTestContext, Entity<Operator>) {
    let path = dir.path().join("library.sqlite");
    let mut repository = Repository::open(&path).unwrap();
    repository.save_song(None, long_song(sections, 4)).unwrap();
    let mut short = long_song(3, 4);
    short.title = "Short Hymn".into();
    repository.save_song(None, short).unwrap();
    drop(repository);
    let (mut cx, operator, _) = with_library(cx, Some(path), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    preview(&mut cx, &operator, "Long Hymn");
    (cx, operator)
}

fn preview(cx: &mut VisualTestContext, operator: &Entity<Operator>, title: &'static str) {
    let row = song_row(cx, operator, title);
    click(cx, row);
    settle(cx, operator, "song in Preview", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.title == title && p.resolved.is_some())
    });
}

fn bounds(cx: &mut VisualTestContext, kind: &str, index: usize) -> Option<gpui::Bounds<Pixels>> {
    cx.debug_bounds(Box::leak(format!("{kind}-{index}").into_boxed_str()))
}

fn scroll(cx: &mut VisualTestContext, by: f32) {
    let position = cx.debug_bounds("Preview").unwrap().center();
    cx.simulate_mouse_move(position, None, Default::default());
    cx.simulate_event(gpui::ScrollWheelEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(by))),
        ..Default::default()
    });
}

/// How many of the `count` tiles are drawn in full; every one that shows in
/// the pane must be.
fn drawn(cx: &mut VisualTestContext, count: usize) -> usize {
    let pane = cx.debug_bounds("Preview").unwrap();
    (0..count)
        .filter(|&n| {
            let place = bounds(cx, "preview-slide", n).expect("every tile keeps its place");
            let full = bounds(cx, "tile-box", n).is_some();
            assert!(
                full || !place.intersects(&pane),
                "tile {n} at {place:?} shows in {pane:?} but is not drawn"
            );
            full
        })
        .count()
}

#[gpui::test]
fn only_tiles_near_the_viewport_are_drawn_at_every_scroll_position(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, _) = long_song_previewed(cx, &dir, 60);
    let last = bounds(&mut cx, "preview-slide", 59).unwrap();
    assert!(drawn(&mut cx, 60) < 20, "tiles far below are not drawn");
    assert!(bounds(&mut cx, "tile-box", 59).is_none());

    // Each check looks at the very frame the wheel event produced.
    for step in [-1., -131., -133., -400., -777., -5000., 90., 1000.] {
        scroll(&mut cx, step);
        assert!(drawn(&mut cx, 60) < 20);
    }
    scroll(&mut cx, -50_000.);
    assert!(bounds(&mut cx, "tile-box", 59).is_some());
    assert!(bounds(&mut cx, "tile-box", 0).is_none());

    // Back at the top nothing has moved.
    scroll(&mut cx, 50_000.);
    assert_eq!(bounds(&mut cx, "preview-slide", 59), Some(last));
    assert!(bounds(&mut cx, "tile-box", 0).is_some());
}

#[gpui::test]
fn resizing_and_a_shorter_item_leave_no_gap(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = long_song_previewed(cx, &dir, 60);
    scroll(&mut cx, -50_000.);
    for (width, height) in [(1000., 500.), (2400., 1500.), (900., 1400.)] {
        cx.simulate_resize(size(px(width), px(height)));
        drawn(&mut cx, 60);
    }
    cx.simulate_resize(size(px(1280.), px(800.)));
    scroll(&mut cx, -50_000.);
    preview(&mut cx, &operator, "Short Hymn");
    assert_eq!(
        drawn(&mut cx, 3),
        3,
        "scrolled past the end of a short item"
    );

    // Rows stay together whatever the number of slides.
    let first = bounds(&mut cx, "preview-slide", 0).unwrap();
    let below = bounds(&mut cx, "preview-slide", 2).unwrap();
    assert_eq!(below.top() - first.bottom(), px(8.));
}

/// A focused slide that scrolled out of view still owns the keyboard.
#[gpui::test]
fn a_focused_slide_out_of_view_keeps_the_keyboard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = long_song_previewed(cx, &dir, 60);
    click(&mut cx, "preview-slide-1");
    scroll(&mut cx, -50_000.);
    assert!(bounds(&mut cx, "tile-box", 1).is_none(), "scrolled out");
    cx.simulate_keystrokes("down down up");
    operator.read_with(&cx, |o, _| assert_eq!(o.preview_slide, 2));
    // Tab goes on to the next slide, drawn or not.
    cx.simulate_keystrokes("tab enter");
    operator.read_with(&cx, |o, _| assert_eq!(o.preview_slide, 3));
}

/// Milliseconds of whole operator frames (build, layout, paint; no GPU
/// submission), sorted.
fn frame_costs(cx: &mut VisualTestContext, frames: usize) -> Vec<f64> {
    let mut costs: Vec<f64> = (0..frames + 10)
        .map(|_| {
            cx.update(|window, cx| {
                window.refresh();
                let started = Instant::now();
                let drawn = window.draw(cx);
                let spent = started.elapsed();
                drawn.clear(cx);
                spent.as_secs_f64() * 1000.
            })
        })
        .skip(10)
        .collect();
    costs.sort_by(f64::total_cmp);
    costs
}

/// Prints numbers, asserts nothing: a shared machine must not fail a build.
/// `cargo test --locked --release --bin sela slide_tile_frame_cost -- --ignored --nocapture`
#[test]
#[ignore = "measurement: run in a release build on an idle machine"]
fn slide_tile_frame_cost() {
    for (name, sections, lines) in [
        ("usual, 6 x 4 lines", 6, 4),
        ("long, 40 x 4 lines", 40, 4),
        ("heavy, 100 x 28 lines", 100, 28),
    ] {
        let mut cx = TestAppContext::build_with_text_system(
            gpui::TestDispatcher::new(0),
            None,
            gpui_platform::current_platform(true).text_system(),
        );
        let dir = tempfile::tempdir().unwrap();
        let (mut visual, operator) = long_song_live(&mut cx, &dir, sections, lines);
        let slides = operator.read_with(&visual, |o, _| o.live.as_ref().unwrap().slides.len());
        let costs = frame_costs(&mut visual, 100);
        println!(
            "{name}: {slides} slides per pane, frame p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            costs[50], costs[95], costs[99]
        );
        drop((visual, operator));
        cx.quit();
    }
}

/// The slide's whole tile is inside its pane's list.
fn in_view(cx: &mut VisualTestContext, pane: &'static str, kind: &str, index: usize) -> bool {
    cx.run_until_parked();
    let pane = cx.debug_bounds(pane).unwrap();
    let tile = bounds(cx, kind, index).unwrap();
    tile.top() >= pane.top() + px(PANE_HEADER_H)
        && tile.bottom() <= pane.bottom() - px(PANE_FOOTER_H)
}

/// EW8-OBS-084: each list scrolls just enough to show its current slide when
/// the slide changes, and leaves scrolling by hand alone until then.
#[gpui::test]
fn slide_lists_follow_the_current_slide(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = long_song_live(cx, &dir, 60, 2);
    cx.run_until_parked();
    assert!(in_view(&mut cx, "Preview", "preview-slide", 0));
    assert!(!in_view(&mut cx, "Preview", "preview-slide", 59));

    click(&mut cx, "preview-slide-0");
    cx.simulate_keystrokes("end");
    assert!(in_view(&mut cx, "Preview", "preview-slide", 59));
    cx.simulate_keystrokes("up");
    assert!(in_view(&mut cx, "Preview", "preview-slide", 58));

    // By hand to the top: it stays there until the slide changes again.
    scroll(&mut cx, 100_000.);
    cx.run_until_parked();
    assert!(in_view(&mut cx, "Preview", "preview-slide", 0));
    cx.simulate_keystrokes("up");
    assert!(in_view(&mut cx, "Preview", "preview-slide", 57));
    assert!(
        !in_view(&mut cx, "Live", "live-slide", 59),
        "the other list does not move"
    );

    // The status lines above the list come and go while a cue is prepared, so
    // look once the slide is on screen.
    for (last, index, label) in [
        (true, 59, "Long Hymn · Verse 60"),
        (false, 0, "Long Hymn · Verse 1"),
    ] {
        operator.update(&mut cx, |o, cx| {
            o.live_edge(last);
            cx.notify();
        });
        settle(&mut cx, &operator, label, |o| o.on_screen() == Some(label));
        assert!(in_view(&mut cx, "Live", "live-slide", index), "{label}");
    }
}
