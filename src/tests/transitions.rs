//! Options › Main Output › Transitions (M0-07e). How a transition looks is
//! tested in `transition.rs` and `audience/`; the output itself in
//! `scripts/transitions-x11.py`.
use super::*;
use sela::{
    settings,
    transition::{Direction, Kind, Transition, Transitions},
};

fn open(cx: &mut TestAppContext, dir: &tempfile::TempDir) -> (VisualTestContext, Entity<Operator>) {
    let (mut cx, operator, _) = with_library(cx, Some(library_with_song(dir)), "ack");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "the settings", |o| o.settings_loaded());
    (cx, operator)
}

fn page(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("alt-e up enter");
    click(cx, "options-tab-transitions");
    assert!(cx.debug_bounds("options-transitions-page").is_some());
}

fn edited(operator: &Entity<Operator>, cx: &VisualTestContext) -> Transitions {
    operator.read_with(cx, |o, _| o.settings.transitions.draft.unwrap())
}

#[gpui::test]
fn each_row_is_edited_by_itself_and_kept_with_ok(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    page(&mut cx);
    click(&mut cx, "options-transition-black");
    click(&mut cx, "options-transition-kind");
    click(&mut cx, "options-transition-kind-0");
    click(&mut cx, "dialog-cancel");
    let kept = operator.read_with(&cx, |o, _| o.settings.current.transitions);
    assert_eq!(kept, Transitions::default(), "Cancel keeps nothing");

    page(&mut cx);
    // Blend has no direction and nothing that moves.
    assert!(cx.debug_bounds("options-transition-direction").is_none());
    assert!(cx.debug_bounds("options-transition-fade-in").is_none());
    click(&mut cx, "options-transition-kind");
    click(&mut cx, "options-transition-kind-2");
    click(&mut cx, "options-transition-direction");
    click(&mut cx, "options-transition-direction-3");
    click(&mut cx, "options-transition-fade-out");
    click(&mut cx, "options-transition-lock");
    click(&mut cx, "options-transition-logo");
    assert!(cx.debug_bounds("options-transition-lock").is_none());
    click(&mut cx, "options-transition-kind");
    click(&mut cx, "options-transition-kind-0");
    // Nothing is left to set for None.
    assert!(cx.debug_bounds("options-transition-duration").is_none());
    let wanted = Transitions {
        slide: Transition {
            direction: Direction::Up,
            fade_out: true,
            lock: true,
            ..Transition::default().with_kind(Kind::Cover)
        },
        logo: Transition::default().with_kind(Kind::None),
        ..Transitions::default()
    };
    assert_eq!(edited(&operator, &cx), wanted);
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "saved", |o| o.settings_idle());
    let kept = operator.read_with(&cx, |o, _| o.settings.current.transitions);
    assert_eq!(kept, wanted);
    let stored = settings::peek(&settings::path_in(dir.path())).unwrap();
    assert_eq!(stored.transitions, wanted);
}

#[gpui::test]
fn the_sliders_follow_the_keys_and_every_change_is_played(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    page(&mut cx);
    let playing =
        |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.settings.transitions.playing());
    assert!(!playing(&cx));
    // From the chosen row: its three neighbours, the kind, Play, Duration.
    click(&mut cx, "options-transition-slide");
    assert!(!playing(&cx), "a click elsewhere is no release of a slider");
    cx.simulate_keystrokes("tab tab tab tab tab tab right right");
    assert_eq!(edited(&operator, &cx).slide.duration, 600);
    assert!(playing(&cx));
    cx.simulate_keystrokes("tab home");
    assert_eq!(edited(&operator, &cx).slide.ease, 0);
    cx.simulate_keystrokes("end left");
    assert_eq!(edited(&operator, &cx).slide.ease, 95);
    // Over after its time and the moment the new picture stands.
    cx.executor().advance_clock(Duration::from_millis(1250));
    cx.run_until_parked();
    assert!(playing(&cx));
    for _ in 0..10 {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
    }
    assert!(!playing(&cx));
    click(&mut cx, "options-transition-play");
    assert!(playing(&cx));
    // Nobody sees it on another page or without the dialog.
    for leave in ["options-tab-general", "dialog-cancel"] {
        page(&mut cx);
        click(&mut cx, "options-transition-play");
        assert!(playing(&cx));
        click(&mut cx, leave);
        cx.executor().advance_clock(Duration::from_millis(20));
        cx.run_until_parked();
        assert!(!playing(&cx), "{leave}");
        if leave != "dialog-cancel" {
            click(&mut cx, "dialog-cancel");
        }
    }
}
