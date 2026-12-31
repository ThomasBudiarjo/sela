//! video-playback: video slide backgrounds go live through the pin check
//! and the renderer's first-frame gate, the Live transport follows the
//! renderer's reports, missing videos substitute black like images, and the
//! Media tab lists, imports and thumbnails videos off the UI thread
//! (M2-02, M2-03, M2-05 basic). The fake renderer stands in for the real
//! one here (it refuses a video whose file is gone, like the first-frame
//! gate); `scripts/video-x11.py` drives the real audience and FFmpeg.
use super::*;
use crate::operator::{MediaLocator, SettingsConfig};
use sela::background::{Background, VideoRef};
use sela::media::backend::Availability;
use sela::media::ffmpeg::{Located, NotFound, Source};
use sela::playback::{MediaAction, PlayState};
use std::path::PathBuf;
use std::sync::mpsc;

pub(super) const MOTION: &str = "Motion Hymn";
pub(super) const STILL: &str = "Still Hymn";

/// A located FFmpeg whose executables are never run by these tests (the
/// fake renderer does not decode).
pub(super) fn located() -> Located {
    Located {
        source: Source::Dev,
        dir: PathBuf::from("/sela-test/ffmpeg/bin"),
        ffmpeg: PathBuf::from("/sela-test/ffmpeg/bin/ffmpeg"),
        ffprobe: PathBuf::from("/sela-test/ffmpeg/bin/ffprobe"),
        version: "n8.1.3-test".into(),
        refused: Vec::new(),
    }
}

/// "Motion Hymn": Verse 1, Chorus, Verse 2 over the profile video `motion.mp4`
/// as the song master, then a Bridge whose own background is a missing
/// video; "Still Hymn": one slide on a color.
pub(super) fn library_with_video_song(dir: &tempfile::TempDir) -> (PathBuf, VideoRef) {
    let videos = sela::videos::videos_dir(dir.path());
    std::fs::create_dir_all(&videos).unwrap();
    // The operator only pins and checks the bytes; nothing decodes them here.
    std::fs::write(videos.join("motion.mp4"), b"original motion clip bytes").unwrap();
    let video = sela::videos::video_ref(dir.path(), "motion.mp4").unwrap();
    let section = |label: &str, background| Section {
        elements: Default::default(),
        id: SectionId::allocate(),
        label: label.into(),
        lyrics: format!("{label} original line"),
        format: Default::default(),
        background,
    };
    let song = |title: &str, sections, master| Song {
        masters: Default::default(),
        title: title.into(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        variants: Vec::new(),
        sections,
        master,
        looping: false,
    };
    let path = dir.path().join("library.sqlite");
    let mut repository = Repository::open(&path).unwrap();
    let missing = VideoRef {
        name: "gone.mp4".into(),
        ..video.clone()
    };
    repository
        .save_song(
            None,
            song(
                MOTION,
                vec![
                    section("Verse 1", None),
                    section("Chorus", None),
                    section("Verse 2", None),
                    section("Bridge", Some(Background::video(missing))),
                ],
                Some(Background::video(video.clone())),
            ),
        )
        .unwrap();
    repository
        .save_song(
            None,
            song(
                STILL,
                vec![section("Verse 1", None)],
                Some(Background::color([20, 30, 90])),
            ),
        )
        .unwrap();
    (path, video)
}

pub(super) fn open_with(
    cx: &mut TestAppContext,
    library: PathBuf,
    locator: MediaLocator,
) -> (VisualTestContext, Entity<Operator>) {
    open_with_renderer(cx, library, locator, "apply")
}

/// `open_with` and a fake renderer in `mode` (see `fake_audience_child`).
pub(super) fn open_with_renderer(
    cx: &mut TestAppContext,
    library: PathBuf,
    locator: MediaLocator,
    mode: &'static str,
) -> (VisualTestContext, Entity<Operator>) {
    let config = SettingsConfig {
        media_locator: Some(locator),
        ..Default::default()
    };
    let (mut cx, operator, _) = with_settings(cx, Some(library), mode, config);
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() >= 2);
    (cx, operator)
}

pub(super) fn ready(o: &Operator) -> bool {
    matches!(o.media_backend.availability, Availability::Ready(_))
}

pub(super) fn live_version(o: &Operator) -> Option<sela::scene::ContentVersion> {
    match o.output.as_ref()?.live() {
        LiveState::Confirmed(version) => Some(version),
        LiveState::Unknown => None,
    }
}

pub(super) fn media_state(o: &Operator) -> Option<PlayState> {
    o.output
        .as_ref()
        .and_then(|output| output.media_status())
        .map(|status| status.state)
}

/// Live output on, `title` previewed.
pub(super) fn preview(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    title: &'static str,
) {
    if operator.read_with(cx, |o, _| o.output.is_none()) {
        click(cx, "live-output");
        settle(cx, operator, "output connection", connected);
    }
    let row = song_row(cx, operator, title);
    click(cx, row);
    settle(cx, operator, "preview", |o| {
        o.preview.as_ref().is_some_and(|item| item.title == title)
    });
}

#[gpui::test]
fn a_video_slide_goes_live_after_its_pin_check_and_the_transport_follows_the_renderer(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let (library, video) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "video playing", |o| {
        o.live_slide == Some(0) && media_state(o) == Some(PlayState::Playing)
    });
    // The cue carried the checked absolute path of the pinned file.
    let checked = operator.read_with(&cx, |o, _| {
        o.video
            .checked
            .iter()
            .find(|(k, _)| **k == video)
            .map(|(_, v)| v.result.clone())
    });
    let path = checked.expect("checked").expect("present");
    assert!(path.is_absolute() && path.ends_with("Resources/Videos/motion.mp4"));
    cx.run_until_parked();
    assert!(cx.debug_bounds("video-transport").is_some());
    assert!(cx.debug_bounds("video-position").is_some());
    // The report's sound note reaches the transport row (M2-04).
    let line = operator.read_with(&cx, |o, _| {
        crate::operator::video::transport_line(o.output.as_ref().unwrap().media_status())
    });
    assert_eq!(line, "Playing · 0:00 / 0:10 · No sound output");
    assert_eq!(
        operator.read_with(&cx, |o, _| o
            .live_video()
            .map(|(v, _, repeat, _)| (v, repeat))),
        Some((video.clone(), true))
    );
    // Pause: the button sends Pause, the report says Paused.
    click(&mut cx, "video-play-pause");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.output.as_ref().unwrap().media_pending()),
        Some(MediaAction::Pause)
    );
    settle(&mut cx, &operator, "paused", |o| {
        media_state(o) == Some(PlayState::Paused)
    });
    // Play, then Restart, each acknowledged by the renderer's report.
    click(&mut cx, "video-play-pause");
    settle(&mut cx, &operator, "playing", |o| {
        media_state(o) == Some(PlayState::Playing)
            && o.output.as_ref().unwrap().media_pending().is_none()
    });
    click(&mut cx, "video-restart");
    settle(&mut cx, &operator, "restart applied", |o| {
        o.output.as_ref().unwrap().media_pending().is_none()
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| o.output.as_ref().unwrap().media_rejected()),
        None
    );
    // The same toggle as the button, called directly.
    operator.update(&mut cx, |o, _| o.toggle_video_playback());
    settle(&mut cx, &operator, "paused by action", |o| {
        media_state(o) == Some(PlayState::Paused)
    });
}

fn place(o: &Operator) -> Option<Duration> {
    Some(o.output.as_ref()?.media_status()?.position)
}

/// Presses at `from` of the slider's width, moves to `to` and holds.
pub(super) fn hold(
    cx: &mut VisualTestContext,
    slider: &'static str,
    from: f32,
    to: f32,
) -> gpui::Point<gpui::Pixels> {
    let track = cx.debug_bounds(slider).unwrap();
    let at = |share: f32| {
        // The knob is 12 px wide and stays inside.
        let travel = track.size.width - px(12.);
        gpui::point(track.origin.x + px(6.) + travel * share, track.center().y)
    };
    cx.simulate_mouse_down(at(from), gpui::MouseButton::Left, Default::default());
    for share in [(from + to) / 2., to] {
        cx.simulate_mouse_move(at(share), gpui::MouseButton::Left, Default::default());
    }
    at(to)
}

#[gpui::test]
fn a_video_of_its_own_can_be_sent_to_any_place(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    // Behind a song it repeats: no place, nothing to stop.
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "behind a song", |o| place(o).is_some());
    cx.run_until_parked();
    assert!(cx.debug_bounds("video-seek").is_none());
    assert!(cx.debug_bounds("video-stop").is_none());

    click(&mut cx, "Media");
    click(&mut cx, "media-category-videos");
    settle(&mut cx, &operator, "listed", |o| o.video.listed.len() == 1);
    cx.run_until_parked();
    double_click(&mut cx, "video-0");
    settle(&mut cx, &operator, "on its own", |o| {
        o.live_video().is_some_and(|(_, _, repeat, _)| !repeat) && place(o).is_some()
    });
    cx.run_until_parked();
    // Of ten seconds. Nothing is sent before the release.
    let before = operator.read_with(&cx, |o, _| submitted(o));
    let at = hold(&mut cx, "video-seek", 0.1, 0.7);
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), before);
    cx.simulate_mouse_up(at, gpui::MouseButton::Left, Default::default());
    let asked = operator.read_with(&cx, |o, _| o.output.as_ref().unwrap().media_pending());
    let Some(MediaAction::Seek(to)) = asked else {
        panic!("{asked:?}");
    };
    assert!(
        to.abs_diff(Duration::from_secs(7)) < Duration::from_millis(50),
        "{to:?}"
    );
    settle(&mut cx, &operator, "seven seconds", |o| {
        place(o).is_some_and(|p| p.as_secs_f32().round() == 7.)
    });
    // The pointer left the focus alone, so an arrow key still changes slides.
    let seek = operator.read_with(&cx, |o, _| o.controls[Control::VideoSeek].clone());
    cx.update(|window, _| assert!(!seek.is_focused(window)));
    // Two quick steps back add up, though the first is not reported yet.
    cx.update(|window, cx| seek.focus(window, cx));
    cx.simulate_keystrokes("left left");
    settle(&mut cx, &operator, "the start", |o| {
        place(o) == Some(Duration::ZERO)
    });
    cx.simulate_keystrokes("end");
    settle(&mut cx, &operator, "the end", |o| {
        place(o) == Some(Duration::from_secs(10))
    });
    click(&mut cx, "video-stop");
    settle(&mut cx, &operator, "stopped", |o| {
        media_state(o) == Some(PlayState::Paused) && place(o) == Some(Duration::ZERO)
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| o.output.as_ref().unwrap().media_rejected()),
        None
    );
}

#[gpui::test]
fn the_volume_is_set_for_the_output_and_outlives_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    let level =
        |cx: &VisualTestContext| operator.read_with(cx, |o, _| (o.level.percent, o.level.muted));
    // Set before there is an output, sent as soon as there is one.
    let at = hold(&mut cx, "output-volume", 1., 0.4);
    assert_eq!(level(&cx), (40, false), "heard while it moves");
    cx.simulate_mouse_up(at, gpui::MouseButton::Left, Default::default());
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "sent", |o| {
        o.output.as_ref().unwrap().counters().applied == 1
    });
    click(&mut cx, "output-mute");
    assert_eq!(level(&cx), (40, true));
    settle(&mut cx, &operator, "muted", |o| {
        o.output.as_ref().unwrap().counters().applied == 2
    });
    // Off and on again: still muted.
    click(&mut cx, "live-output");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "sent again", |o| {
        o.output.as_ref().unwrap().counters().applied == 1
    });
    assert_eq!(level(&cx), (40, true));
    // Moving it asks to hear something.
    let volume = operator.read_with(&cx, |o, _| o.controls[Control::Volume].clone());
    cx.update(|window, cx| volume.focus(window, cx));
    cx.simulate_keystrokes("right");
    assert_eq!(level(&cx), (45, false));
}

#[gpui::test]
fn a_missing_video_substitutes_black_with_a_warning_and_no_transport(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "preview-slide-3");
    click(&mut cx, "go-live");
    // The Go Live check asks first (tests/video_assets.rs covers Cancel).
    settle(&mut cx, &operator, "go live warning", |o| {
        o.dialog == Some(crate::operator::Dialog::GoLiveMissing)
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "bridge live", |o| {
        o.live_slide == Some(3) && live_version(o).is_some()
    });
    let message = operator.read_with(&cx, |o, _| o.live_message.clone());
    assert_eq!(
        message.as_deref(),
        Some("Background video ‘gone’ is missing; showing black")
    );
    cx.run_until_parked();
    assert!(cx.debug_bounds("video-transport").is_none());
    assert_eq!(operator.read_with(&cx, |o, _| o.live_video()), None);
    // Transport commands are refused locally: nothing reaches the renderer.
    operator.update(&mut cx, |o, _| o.toggle_video_playback());
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.live_message.as_deref(),
            Some("The live slide has no video")
        );
        assert_eq!(o.output.as_ref().unwrap().media_pending(), None);
    });
}

#[gpui::test]
fn without_ffmpeg_a_video_slide_goes_live_black_with_the_unavailable_warning(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(
        &mut *cx,
        library,
        Arc::new(|| Err(NotFound { tried: Vec::new() })),
    );
    settle(&mut cx, &operator, "refused", |o| {
        matches!(o.media_backend.availability, Availability::Unavailable(_))
    });
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "go live warning", |o| {
        o.dialog == Some(crate::operator::Dialog::GoLiveMissing)
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "slide live", |o| {
        o.live_slide == Some(0) && live_version(o).is_some()
    });
    assert_eq!(
        operator
            .read_with(&cx, |o, _| o.live_message.clone())
            .as_deref(),
        Some("Background video ‘motion’ cannot play because video is unavailable; showing black")
    );
    assert_eq!(operator.read_with(&cx, |o, _| o.live_video()), None);
    // Preview names the same problem before anything goes live.
    assert!(
        operator
            .read_with(&cx, |o, _| o.preview_warning())
            .is_some_and(|w| w.contains("video is unavailable"))
    );
}

#[gpui::test]
fn a_video_cue_waits_for_the_ffmpeg_lookup_and_never_replaces_the_scene_meanwhile(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (sender, receiver) = mpsc::channel::<Result<Located, NotFound>>();
    let receiver = std::sync::Mutex::new(receiver);
    let locator: MediaLocator = Arc::new(move || {
        receiver
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(20))
            .unwrap_or(Err(NotFound { tried: Vec::new() }))
    });
    let (mut cx, operator) = open_with(&mut *cx, library, locator);
    preview(&mut cx, &operator, STILL);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "still live", |o| {
        live_version(o).is_some()
    });
    let still = operator.read_with(&cx, |o, _| live_version(o));
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "go-live");
    // The file check passes; FFmpeg is still being located: the cue waits,
    // the scene stays.
    settle(&mut cx, &operator, "cue deferred", |o| {
        !o.assets.is_held() && o.deferred_send.is_some()
    });
    for _ in 0..20 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
    }
    operator.read_with(&cx, |o, _| {
        assert_eq!(live_version(o), still, "nothing replaced the live scene");
        assert!(o.deferred_send.is_some(), "the video cue is deferred");
    });
    sender.send(Ok(located())).unwrap();
    settle(&mut cx, &operator, "video live", |o| {
        media_state(o) == Some(PlayState::Playing)
    });
    assert_ne!(operator.read_with(&cx, |o, _| live_version(o)), still);
}

#[gpui::test]
fn a_video_the_renderer_cannot_open_keeps_the_previous_scene(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, video) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    preview(&mut cx, &operator, STILL);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "still live", |o| {
        live_version(o).is_some()
    });
    let still = operator.read_with(&cx, |o, _| live_version(o));
    // The pin is checked while Motion Hymn is previewed...
    preview(&mut cx, &operator, MOTION);
    settle(&mut cx, &operator, "pin checked", |o| {
        o.video.checked.contains(&video)
    });
    // ...and again for the Go Live cue; the file goes away after that
    // check but before the renderer opens it, so the renderer cannot open
    // it and refuses the cue (the fake mirrors the first-frame gate). The
    // Go Live file check is not under test here and would race the
    // deletion, so it is switched off.
    operator.update(&mut cx, |o, _| o.assets.worker = None);
    operator.update(&mut cx, |o, _| o.go_live());
    assert!(operator.read_with(&cx, |o, _| o.deferred_send.is_some()));
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let fresh = operator.update(&mut cx, |o, _| {
            let request = o.video.cue_request;
            let (pinned, checked) = o.video.checks.as_ref().unwrap().poll()?;
            let fresh = checked.fresh_for(request) && pinned == video;
            o.video.checked.insert(pinned, checked, 0);
            fresh.then_some(())
        });
        if fresh.is_some() {
            break;
        }
        assert!(Instant::now() < end, "bounded wait for the Go Live check");
        std::thread::sleep(Duration::from_millis(2));
    }
    std::fs::remove_file(sela::videos::videos_dir(dir.path()).join("motion.mp4")).unwrap();
    operator.update(&mut cx, |o, _| o.retry_deferred());
    settle(&mut cx, &operator, "renderer refusal", |o| {
        o.output.as_ref().unwrap().rejected().is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(live_version(o), still, "the previous scene stays live");
        assert_eq!(o.live_video(), None);
    });
}

/// A video that played once is checked again for every cue: replaced
/// bytes or a deleted file after an earlier, successful check substitute
/// black with the warning instead of reaching the renderer (PP-VP-08).
#[gpui::test]
fn a_video_replaced_or_deleted_after_it_played_is_caught_on_the_next_go_live(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let (library, video) = library_with_video_song(&dir);
    let file = sela::videos::videos_dir(dir.path()).join("motion.mp4");
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    let go_live = |cx: &mut VisualTestContext, title: &'static str| {
        preview(cx, &operator, title);
        click(cx, "go-live");
        settle(cx, &operator, "slide live", |o| {
            o.on_air.as_ref().is_some_and(|item| item.title == title)
                && o.deferred_send.is_none()
                && o.pending_cues.is_empty()
                && live_version(o).is_some()
        });
    };
    go_live(&mut cx, MOTION);
    settle(&mut cx, &operator, "video playing", |o| {
        media_state(o) == Some(PlayState::Playing)
    });
    assert!(operator.read_with(&cx, |o, _| o.video.checked.contains(&video)));
    go_live(&mut cx, STILL);
    // A poster of the pinned clip, as the thumbnailer would have made it.
    let poster =
        sela::videos::ThumbKey::Pinned(video.clone(), Default::default(), sela::images::TILE, 0);
    let has_poster = |o: &Operator| {
        o.video.thumb_cache.iter().any(|(key, image)| {
            matches!(key, sela::videos::ThumbKey::Pinned(v, ..) if *v == video) && image.is_some()
        })
    };
    operator.update(&mut cx, |o, _| {
        let pixels = image::RgbaImage::new(sela::images::TILE.width, sela::images::TILE.height);
        let image = Arc::new(gpui::RenderImage::new(vec![image::Frame::new(pixels)]));
        o.video.thumb_cache.insert(poster.clone(), Some(image), 0);
    });
    assert!(operator.read_with(&cx, |o, _| has_poster(o)));
    // Same name, other bytes: the earlier check must not stand. The Go
    // Live check asks first; going live anyway shows black.
    std::fs::write(&file, b"another clip under the same name").unwrap();
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "go live warning", |o| {
        o.dialog == Some(crate::operator::Dialog::GoLiveMissing)
            && o.assets.held_video_problems == [(video.clone(), sela::videos::Substitute::Changed)]
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "slide live", |o| {
        o.on_air.as_ref().is_some_and(|item| item.title == MOTION)
            && o.deferred_send.is_none()
            && o.pending_cues.is_empty()
            && live_version(o).is_some()
    });
    // The tile no longer shows a picture of the pinned clip either.
    assert!(!operator.read_with(&cx, |o, _| has_poster(o)));
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.live_message.as_deref(),
            Some("Background video ‘motion’ was replaced by a different file; showing black")
        );
        assert_eq!(o.live_video(), None, "the replaced bytes never play");
    });
    // Back to the pinned bytes: it plays again, without a warning.
    std::fs::write(&file, b"original motion clip bytes").unwrap();
    go_live(&mut cx, STILL);
    go_live(&mut cx, MOTION);
    settle(&mut cx, &operator, "video playing again", |o| {
        o.live_video().is_some() && o.live_message.is_none()
    });
    // Deleted while live: the next cue (a step to the Chorus, same master
    // video) is black with the missing warning, not a renderer refusal.
    std::fs::remove_file(&file).unwrap();
    click(&mut cx, "live-next");
    settle(&mut cx, &operator, "chorus live", |o| {
        o.live_slide == Some(1) && o.deferred_send.is_none() && o.pending_cues.is_empty()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.live_message.as_deref(),
            Some("Background video ‘motion’ is missing; showing black")
        );
        assert_eq!(o.output.as_ref().unwrap().rejected(), None);
        assert_eq!(o.live_video(), None);
    });
}

#[gpui::test]
fn the_media_tab_lists_videos_by_name_and_imports_off_the_ui_thread(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    click(&mut cx, "Media");
    // Images stays the tab's first view; Videos is one click away.
    assert!(cx.debug_bounds("import-image").is_some());
    click(&mut cx, "media-category-videos");
    settle(&mut cx, &operator, "listed", |o| o.video.listed.len() == 1);
    cx.run_until_parked();
    assert!(cx.debug_bounds("video-0").is_some());
    assert!(cx.debug_bounds("import-video").is_some());
    assert!(cx.debug_bounds("import-image").is_none());
    click(&mut cx, "video-0");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.video.selected.clone()),
        Some("motion.mp4".into())
    );
    // The fake FFmpeg cannot probe: the import is refused with the reason
    // and the folder is unchanged; the UI never waited for it.
    let source = dir.path().join("outside.mp4");
    std::fs::write(&source, b"not really a video").unwrap();
    operator.update(&mut cx, |o, _| o.import_media(vec![source.clone()]));
    assert!(operator.read_with(&cx, |o, _| o.media_files.importing.is_some()));
    settle(&mut cx, &operator, "import reply", |o| {
        o.media_files.importing.is_none()
    });
    let message = operator.read_with(&cx, |o, _| o.media_message.clone().unwrap());
    assert!(message.starts_with("Video import failed:"), "{message}");
    assert_eq!(
        sela::videos::list(dir.path()).unwrap(),
        vec!["motion.mp4".to_owned()]
    );
    // A video imported elsewhere (the Song Editor's Select Media…) shows up
    // when the Videos category is opened again, without a restart.
    std::fs::write(
        sela::videos::videos_dir(dir.path()).join("editor.mp4"),
        b"imported by the song editor",
    )
    .unwrap();
    click(&mut cx, "media-category-images");
    click(&mut cx, "media-category-videos");
    settle(&mut cx, &operator, "rescanned", |o| {
        o.video.listed.len() == 2
    });
}

/// Posters follow the Videos list's scroll position: rows past the first
/// [`WANTED_PICTURES`] get theirs once scrolled into view (M2-05 basic).
#[gpui::test]
fn videos_list_posters_follow_the_rows_scrolled_into_view(cx: &mut TestAppContext) {
    use crate::operator::WANTED_PICTURES;
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let folder = sela::videos::videos_dir(dir.path());
    let total = WANTED_PICTURES + 16;
    for n in 1..total {
        std::fs::write(folder.join(format!("clip {n:03}.mp4")), format!("clip {n}")).unwrap();
    }
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    click(&mut cx, "Media");
    click(&mut cx, "media-category-videos");
    settle(&mut cx, &operator, "listed", |o| {
        o.video.listed.len() == total
    });
    // The fake FFmpeg cannot decode: each wanted poster lands as "none",
    // which is enough to see which rows were asked for.
    let asked = |o: &Operator, index: usize| {
        let key = sela::videos::ThumbKey::File(o.video.listed[index].clone());
        o.video.thumb_cache.contains(&key)
    };
    settle(&mut cx, &operator, "first posters", |o| asked(o, 0));
    assert!(!operator.read_with(&cx, |o, _| asked(o, total - 1)));
    let last = format!("video-{}", total - 1);
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let list = cx.debug_bounds("video-list").expect("video list");
        let row = cx.debug_bounds(Box::leak(last.clone().into_boxed_str()));
        if row.is_some_and(|row| row.bottom() <= list.bottom()) {
            break;
        }
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: list.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-400.))),
            ..Default::default()
        });
        cx.run_until_parked();
        assert!(Instant::now() < end, "scrolled to the last row");
    }
    settle(&mut cx, &operator, "last row's poster", |o| {
        asked(o, total - 1)
    });
}

/// With the pinned development FFmpeg: a real import probes and copies the
/// clip, and its row thumbnail lands from the thumbnail worker.
#[gpui::test]
fn a_real_import_lists_the_video_and_its_thumbnail_lands(cx: &mut TestAppContext) {
    let Ok(found) = sela::media::ffmpeg::locate() else {
        let message = "SKIPPED a_real_import_lists_the_video_and_its_thumbnail_lands: no FFmpeg";
        assert!(
            std::env::var_os("SELA_REQUIRE_FFMPEG").is_none_or(|v| v != "1"),
            "{message}"
        );
        eprintln!("{message}");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let clip = dir.path().join("Sunrise Loop.mkv");
    let status = std::process::Command::new(&found.ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x180:rate=10:duration=1",
        ])
        .args(["-c:v", "ffv1"])
        .arg(&clip)
        .status()
        .unwrap();
    assert!(status.success());
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(move || Ok(found.clone())));
    settle(&mut cx, &operator, "located", ready);
    click(&mut cx, "Media");
    click(&mut cx, "media-category-videos");
    operator.update(&mut cx, |o, _| o.import_media(vec![clip.clone()]));
    settle(&mut cx, &operator, "imported and listed", |o| {
        o.media_files.importing.is_none() && o.video.listed.len() == 2
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| o.media_message.clone()),
        Some("Imported video ‘Sunrise Loop’".into())
    );
    assert_eq!(
        operator.read_with(&cx, |o, _| o.video.selected.clone()),
        Some("Sunrise Loop.mkv".into())
    );
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        let landed = operator.read_with(&cx, |o, _| {
            o.video
                .listed
                .iter()
                .find(|l| l.name == "Sunrise Loop.mkv")
                .and_then(|l| o.video.picture(&sela::videos::ThumbKey::File(l.clone())))
                .is_some()
        });
        if landed {
            break;
        }
        assert!(Instant::now() < end, "the thumbnail landed");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Bounded: never more posters than the cache's entry cap.
    assert!(
        operator.read_with(&cx, |o, _| o.video.thumb_cache.len()) <= sela::videos::THUMB_ENTRIES
    );
}

#[test]
fn the_transport_line_names_state_position_and_sound() {
    use crate::operator::video::transport_line;
    use sela::playback::{AudioState, MediaStatus};
    assert_eq!(transport_line(None), "Starting video…");
    let status = MediaStatus {
        scene: sela::scene::ContentVersion { id: 1, revision: 1 },
        state: PlayState::Paused,
        position: Duration::from_millis(65_400),
        duration: None,
        audio: AudioState::None,
    };
    assert_eq!(transport_line(Some(status)), "Paused · 1:05");
    let failed = MediaStatus {
        audio: AudioState::Failed,
        duration: Some(Duration::from_secs(125)),
        ..status
    };
    assert_eq!(
        transport_line(Some(failed)),
        "Paused · 1:05 / 2:05 · Sound failed; the video plays on silently"
    );
}
