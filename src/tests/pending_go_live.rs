//! M1-10: a Go Live whose song is still loading (EW8-OBS-066b, PP-W02-04).
//! The load is held or refused with an exclusive lock on the real library,
//! which is what a backup tool or a virus scanner does to it.
use super::*;

fn lock_library(path: &std::path::Path) -> rusqlite::Connection {
    let blocker = rusqlite::Connection::open(path).unwrap();
    blocker.execute_batch("BEGIN EXCLUSIVE").unwrap();
    blocker
}

/// Signal Hymn live on Verse 1 through the fake audience.
fn hymn_live(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
) -> (VisualTestContext, Entity<Operator>, std::path::PathBuf) {
    let path = library_with_songs(dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    settle(&mut cx, &operator, "faces resolved", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.slides.len() == 3 && p.resolved.is_some())
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "verse on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Verse 1")
    });
    (cx, operator, path)
}

fn canticle_to_live(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    operator.update(cx, |o, _| {
        let row = canticle_row(o);
        o.song_to_live(row);
    });
}

fn canticle_previewed(o: &Operator) -> bool {
    o.preview
        .as_ref()
        .is_some_and(|p| p.title == SECOND_SONG && p.resolved.is_some())
}

/// The operator saw the load fail and moved on. When the library answers
/// again the song may fill Preview, but it must not take the screen.
#[gpui::test]
fn a_failed_library_go_live_never_goes_live_once_the_library_recovers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, path) = hymn_live(cx, &dir);

    let blocker = lock_library(&path);
    canticle_to_live(&mut cx, &operator);
    settle(&mut cx, &operator, "the load error", |o| {
        o.library_error.is_some()
    });
    operator.update(&mut cx, |o, _| o.click_live(1, false));
    settle(&mut cx, &operator, "chorus on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Chorus")
    });

    drop(blocker);
    settle(
        &mut cx,
        &operator,
        "the song in Preview",
        canticle_previewed,
    );
    poll_for(&mut cx, &operator, 40);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.library_error, None, "the message ends with the load");
        assert_eq!(o.live.as_ref().unwrap().title, "Signal Hymn");
        assert_eq!(o.on_screen(), Some("Signal Hymn · Chorus"));
    });

    // A new request after the failure works as usual.
    canticle_to_live(&mut cx, &operator);
    settle(&mut cx, &operator, "the library song on screen", |o| {
        o.on_screen() == Some("Quiet Canticle · Verse 1")
    });
}

/// The same for Page Down in Live, which waits for its entry's preview.
#[gpui::test]
fn a_failed_page_down_never_goes_live_once_the_library_recovers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, path) = hymn_live(cx, &dir);
    add_song(&mut cx, &operator, "Signal Hymn");
    add_song(&mut cx, &operator, SECOND_SONG);
    let first = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "first entry previewed", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.entry == Some(first) && p.resolved.is_some())
    });
    // The library is locked before the Schedule moves on, so the next entry
    // cannot reach Preview yet.
    let blocker = lock_library(&path);
    click(&mut cx, "go-live");
    operator.update(&mut cx, |o, _| {
        assert_eq!(o.live.as_ref().unwrap().entry, Some(first));
        o.go_live_requested();
    });
    settle(&mut cx, &operator, "the load error", |o| {
        o.library_error.is_some()
    });
    drop(blocker);
    settle(
        &mut cx,
        &operator,
        "the entry in Preview",
        canticle_previewed,
    );
    poll_for(&mut cx, &operator, 40);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.live.as_ref().unwrap().entry, Some(first));
        assert_eq!(o.on_screen(), Some("Signal Hymn · Verse 1"));
    });

    // Page Down again sends the entry the Schedule moved on to.
    operator.update(&mut cx, |o, _| o.go_live_requested());
    settle(&mut cx, &operator, "the second entry on screen", |o| {
        o.on_screen() == Some("Quiet Canticle · Verse 1")
    });
}

/// The newest command wins (EW8-OBS-066b): a Live slide clicked while a Songs
/// double-click still loads stays on screen, and Black stays on throughout.
/// The song only fills Preview.
#[gpui::test]
fn a_newer_live_click_ends_a_library_go_live_that_is_still_loading(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = hymn_live(cx, &dir);
    cx.simulate_keystrokes("ctrl-b");
    settle(&mut cx, &operator, "Black acknowledged", |o| {
        confirmed_mask(o) == Some(Layer::Black)
    });

    let parked = operator.update(&mut cx, |o, _| o.worker.take());
    canticle_to_live(&mut cx, &operator);
    operator.update(&mut cx, |o, _| o.click_live(1, false));
    settle(&mut cx, &operator, "the newer click on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Chorus")
    });

    operator.update(&mut cx, |o, _| o.worker = parked);
    settle(
        &mut cx,
        &operator,
        "the song in Preview",
        canticle_previewed,
    );
    poll_for(&mut cx, &operator, 40);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.live.as_ref().unwrap().title, "Signal Hymn");
        assert_eq!(o.on_screen(), Some("Signal Hymn · Chorus"));
        assert_eq!(confirmed_mask(o), Some(Layer::Black));
    });

    // The other way round, the double-click is the newest.
    operator.update(&mut cx, |o, _| o.click_live(0, false));
    canticle_to_live(&mut cx, &operator);
    settle(&mut cx, &operator, "the library song on screen", |o| {
        o.on_screen() == Some("Quiet Canticle · Verse 1")
    });
}
