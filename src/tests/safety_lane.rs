//! M2-03: masks never wait behind a video transport command. Transport
//! travels on its own delivery lane, so Black pressed while a Pause is still
//! unacknowledged is sent at once and lit by its own receipt. The fake
//! renderer holds the Pause (`hold-media:<ms>`) while it presents the mask;
//! `scripts/video-windows.py` drives the real audience.
use super::video_playback::{
    MOTION, located, media_state, open_with_renderer, preview, ready, library_with_video_song,
};
use super::*;
use sela::playback::{MediaAction, PlayState};

/// Long enough that a mask waiting for the Pause receipt would be seen
/// waiting, well inside the 3 s acknowledgment deadline.
const HOLD: &str = "hold-media:1500";

fn media_pending(o: &Operator) -> Option<MediaAction> {
    o.output.as_ref().and_then(|output| output.media_pending())
}

#[gpui::test]
fn black_during_a_held_pause_is_lit_on_its_own_receipt(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) =
        open_with_renderer(&mut *cx, library, Arc::new(|| Ok(located())), HOLD);
    settle(&mut cx, &operator, "located", ready);
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "video playing", |o| {
        o.live_slide == Some(0) && media_state(o) == Some(PlayState::Playing)
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));

    click(&mut cx, "video-play-pause");
    operator.read_with(&cx, |o, _| {
        assert_eq!(media_pending(o), Some(MediaAction::Pause));
        assert_eq!(submitted(o), sent + 1, "the Pause is sent");
    });
    let pressed = Instant::now();
    cx.simulate_keystrokes("ctrl-b");
    operator.read_with(&cx, |o, _| {
        assert!(o.masks.is_on(Mask::Black));
        assert_eq!(submitted(o), sent + 2, "Black is sent without waiting");
        assert_eq!(
            o.indicator(Mask::Black),
            Indicator::Pending,
            "sent is not shown"
        );
    });
    settle(&mut cx, &operator, "Black lit", |o| {
        o.indicator(Mask::Black) == Indicator::On
    });
    let took = pressed.elapsed();
    eprintln!("Black lit during a held Pause: {took:?}");
    operator.read_with(&cx, |o, _| {
        assert_eq!(confirmed_mask(o), Some(Layer::Black));
        assert_eq!(
            media_pending(o),
            Some(MediaAction::Pause),
            "Black was lit before the Pause receipt"
        );
        assert_eq!(
            media_state(o),
            Some(PlayState::Playing),
            "the report still describes the video before the Pause"
        );
        assert!(has_line(o, "Mask: Black"));
    });
    assert!(
        took < Duration::from_millis(1000),
        "Black took {took:?} behind a 1.5 s Pause hold"
    );

    // The Pause then applies on its own receipt; the mask stays.
    settle(&mut cx, &operator, "Pause applied", |o| {
        media_pending(o).is_none() && media_state(o) == Some(PlayState::Paused)
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.indicator(Mask::Black), Indicator::On);
        assert_eq!(
            o.output.as_ref().unwrap().media_rejected(),
            None,
            "the Pause was not refused"
        );
    });
    // Lifting the mask is not held back by a transport command either.
    click(&mut cx, "video-play-pause");
    cx.simulate_keystrokes("ctrl-b");
    settle(&mut cx, &operator, "unmasked during a held Play", |o| {
        o.indicator(Mask::Black) == Indicator::Off && confirmed_mask(o) == Some(Layer::None)
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| media_pending(o)),
        Some(MediaAction::Play)
    );
    settle(&mut cx, &operator, "Play applied", |o| {
        media_pending(o).is_none() && media_state(o) == Some(PlayState::Playing)
    });
}
