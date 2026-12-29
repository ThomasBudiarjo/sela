//! Images and videos as items of their own (M2-06): Preview, Live and the
//! Schedule straight from the Media tab, without a song in the library.
use super::video_playback::{
    MOTION, library_with_video_song, located, media_state, open_with, preview, ready,
};
use super::*;
use crate::operator::{Category, Dialog, MediaUse};
use sela::background::{Aspect, Plan};
use sela::playback::PlayState;

/// The Media tab on Videos, with one listed.
fn videos(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    settle(cx, operator, "located", ready);
    click(cx, "Media");
    click(cx, "media-category-videos");
    settle(cx, operator, "listed", |o| o.video.listed.len() == 1);
    cx.run_until_parked();
}

fn titles(o: &Operator) -> Vec<String> {
    let entries = o.schedule.entries().iter();
    entries.map(|entry| entry.title.clone()).collect()
}

fn previewed(o: &Operator, title: &str) -> bool {
    o.preview.as_ref().is_some_and(|item| item.title == title)
}

#[gpui::test]
fn a_video_goes_from_its_row_to_preview_live_and_the_schedule(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, video) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    videos(&mut cx, &operator);
    assert!(cx.debug_bounds("add-to-schedule").is_some());
    click(&mut cx, "add-to-schedule");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.schedule_message.clone()),
        Some("Select an image or a video first".into())
    );

    click(&mut cx, "video-0");
    settle(&mut cx, &operator, "preview", |o| previewed(o, "motion"));
    operator.read_with(&cx, |o, _| {
        let item = o.preview.as_ref().unwrap();
        assert_eq!(item.slides.len(), 1);
        // The whole picture, once: not the settings of a background.
        assert_eq!(
            sela::background::plan(item.slides[0].background.as_ref()),
            Plan::Video(&video, Aspect::Maintain, false)
        );
    });

    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    double_click(&mut cx, "video-0");
    settle(&mut cx, &operator, "live", |o| o.live_video().is_some());
    // Wherever it stood, Go Live plays it again.
    click(&mut cx, "video-play-pause");
    settle(&mut cx, &operator, "paused", |o| {
        media_state(o) == Some(PlayState::Paused)
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "played again", |o| {
        media_state(o) == Some(PlayState::Playing)
    });

    click(&mut cx, "add-to-schedule");
    settle(&mut cx, &operator, "added", |o| titles(o) == ["motion"]);
    // The second time before the first.
    let first = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    drag(&mut cx, "video-0", "schedule-item-0");
    settle(&mut cx, &operator, "dropped", |o| titles(o).len() == 2);
    operator.read_with(&cx, |o, _| {
        let entries = o.schedule.entries();
        assert_eq!(entries[1].id, first);
        assert_eq!(entries[0].version, entries[1].version, "stored once");
        assert_eq!(o.catalog.len(), 2, "Songs does not list it");
    });
}

#[gpui::test]
fn go_live_right_after_a_click_waits_for_the_clicked_video(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    videos(&mut cx, &operator);
    click(&mut cx, "Songs");
    preview(&mut cx, &operator, "Still Hymn");
    click(&mut cx, "Media");
    // Preview still has the song when Go Live is pressed.
    operator.update(&mut cx, |o, cx| {
        o.video.selected = Some("motion.mp4".into());
        let file = o.selected_media().unwrap();
        o.want_media(file, MediaUse::Preview);
        assert!(previewed(o, "Still Hymn"));
        o.go_live_requested();
        assert!(o.live.is_none());
        cx.notify();
    });
    settle(&mut cx, &operator, "the video on screen", |o| {
        o.live_video().is_some()
    });

    // A newer selection wins over a file that is still being read.
    operator.update(&mut cx, |o, _| {
        let file = o.selected_media().unwrap();
        o.want_media(file, MediaUse::Live);
        o.selected_song = Some(o.catalog[1].0);
    });
    let song = operator.read_with(&cx, |o, _| o.catalog[1].1.clone());
    settle(&mut cx, &operator, "the song", move |o| previewed(o, &song));
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.live.as_ref().unwrap().title, "motion");
    });
}

#[gpui::test]
fn an_image_is_shown_whole_and_a_deleted_one_says_so(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    std::fs::write(images.join("Easter Sunday.png"), png(4, 3, [9, 9, 9, 255])).unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    click(&mut cx, "Media");
    settle(&mut cx, &operator, "listed", |o| o.images.len() == 1);
    cx.run_until_parked();
    click(&mut cx, "image-0");
    settle(&mut cx, &operator, "preview", |o| {
        previewed(o, "Easter Sunday")
    });
    operator.read_with(&cx, |o, _| {
        let slide = &o.preview.as_ref().unwrap().slides[0];
        let plan = sela::background::plan(slide.background.as_ref());
        assert!(matches!(plan, Plan::Image(_, Aspect::Maintain)));
    });

    std::fs::remove_file(images.join("Easter Sunday.png")).unwrap();
    click(&mut cx, "add-to-schedule");
    settle(&mut cx, &operator, "the reason", |o| {
        let message = o.media_message.as_deref().unwrap_or_default();
        message.starts_with("“Easter Sunday” cannot be shown:")
    });
    assert!(operator.read_with(&cx, |o, _| titles(o).is_empty()));
}

/// Files dragged from a file manager and let go over `selector`.
fn drop_files(cx: &mut VisualTestContext, paths: Vec<std::path::PathBuf>, selector: &'static str) {
    use gpui::{ExternalPaths, FileDropEvent};
    let position = cx.debug_bounds(selector).unwrap().center();
    cx.simulate_event(FileDropEvent::Entered {
        position,
        paths: ExternalPaths(paths.into_iter().collect()),
    });
    cx.simulate_event(FileDropEvent::Submit { position });
}

#[gpui::test]
fn many_files_come_in_together_and_a_bad_one_stops_none(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let from = tempfile::tempdir().unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = from.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    click(&mut cx, "Media");
    let first = file("a.png", &png(2, 2, [1, 1, 1, 255]));
    let second = file("b.png", &png(2, 2, [2, 2, 2, 255]));
    let mut picked = vec![
        first,
        file("broken.png", b"not a picture"),
        file("notes.txt", b"words"),
        file("clip.mp4", b"not a video"),
        second,
    ];
    drop_files(&mut cx, picked.clone(), "library-detail");
    settle(&mut cx, &operator, "listed", |o| {
        !o.media_files.busy() && o.images == ["a.png", "b.png"]
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.media_message.as_deref(),
            Some("Imported 2 of 5 files"),
            "{:?}",
            o.media_files.notes
        );
        let names = ["broken.png: ", "notes.txt: ", "clip.mp4: "];
        assert_eq!(o.media_files.notes.len(), names.len());
        for (note, name) in o.media_files.notes.iter().zip(names) {
            assert!(note.starts_with(name), "{note}");
        }
        // Some of them are images, so the open list stays.
        assert_eq!(o.video.category, Category::Images);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("import-notes").is_some());

    // One more kind than fits under the list, and the Videos list opens.
    picked.clear();
    for n in 0..6 {
        picked.push(file(&format!("clip {n}.mp4"), b"not a video"));
    }
    drop_files(&mut cx, picked, "library-detail");
    settle(&mut cx, &operator, "refused", |o| !o.media_files.busy());
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.video.category, Category::Videos);
        assert_eq!(o.media_message.as_deref(), Some("Imported 0 of 6 files"));
        assert_eq!(o.media_files.notes.len(), 5);
        assert_eq!(o.media_files.notes[4], "2 more were not imported");
    });
}

#[gpui::test]
fn cancelling_an_import_of_many_leaves_the_rest_out(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    let picked: Vec<_> = (0..3)
        .map(|n| {
            let path = dir.path().join(format!("photo {n}.png"));
            std::fs::write(&path, png(1500, 1500, [n, 0, 0, 255])).unwrap();
            path
        })
        .collect();
    click(&mut cx, "Media");
    operator.update(&mut cx, |o, _| {
        o.import_media(picked);
        o.cancel_import();
    });
    settle(&mut cx, &operator, "ended", |o| !o.media_files.busy());
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.media_message.as_deref(),
            Some("Import cancelled; 0 of 3 files were added")
        );
        assert!(o.media_files.notes.is_empty(), "{:?}", o.media_files.notes);
    });
    let managed = sela::images::images_dir(dir.path());
    assert_eq!(std::fs::read_dir(managed).map_or(0, |d| d.count()), 0);
}

#[gpui::test]
fn deleting_a_file_says_what_shows_it_and_spares_what_is_on_screen(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    for (name, shade) in [("dawn.png", 10), ("dusk.png", 20), ("logo.png", 30)] {
        std::fs::write(images.join(name), png(4, 3, [shade, 0, 0, 255])).unwrap();
    }
    let (library, _) = library_with_video_song(&dir);
    let video = sela::videos::path(dir.path(), "motion.mp4");
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    videos(&mut cx, &operator);
    click(&mut cx, "video-0");
    settle(&mut cx, &operator, "preview", |o| previewed(o, "motion"));
    click(&mut cx, "add-to-schedule");
    settle(&mut cx, &operator, "added", |o| titles(o) == ["motion"]);

    // The song and the schedule are named. No keeps the file.
    right_click(&mut cx, "video-0");
    cx.run_until_parked();
    assert!(cx.debug_bounds("image-menu-logo").is_none());
    click(&mut cx, "media-menu-delete");
    let asks = |o: &Operator| o.dialog == Some(Dialog::DeleteMedia) && o.media_files.can_delete();
    settle(&mut cx, &operator, "the question", asks);
    operator.read_with(&cx, |o, _| {
        let notes = o.delete_media_notes();
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert_eq!(notes[1], format!("“{MOTION}” will show black instead."));
        assert_eq!(notes[2], "The open schedule uses it too.");
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(operator.read_with(&cx, |o, _| o.dialog.is_none()));

    // On screen: not even asked.
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    double_click(&mut cx, "video-0");
    settle(&mut cx, &operator, "live", |o| o.live_video().is_some());
    right_click(&mut cx, "video-0");
    cx.run_until_parked();
    click(&mut cx, "media-menu-delete");
    operator.read_with(&cx, |o, _| {
        assert!(o.dialog.is_none());
        let message = o.media_message.as_deref();
        assert_eq!(message, Some("“motion” is live; show something else first"));
    });
    assert!(video.exists());

    click(&mut cx, "media-category-images");
    settle(&mut cx, &operator, "images", |o| o.images.len() == 3);
    cx.run_until_parked();
    click(&mut cx, "image-2");
    click(&mut cx, "use-as-logo");
    settle(&mut cx, &operator, "logo", |o| o.logo.is_some());
    cx.simulate_keystrokes("delete");
    assert!(operator.read_with(&cx, |o, _| o.dialog.is_none()));

    // Its neighbour takes its place.
    click(&mut cx, "image-1");
    settle(&mut cx, &operator, "preview", |o| previewed(o, "dusk"));
    cx.simulate_keystrokes("delete");
    settle(&mut cx, &operator, "the question", asks);
    cx.run_until_parked();
    assert_eq!(
        operator.read_with(&cx, |o, _| o.delete_media_notes().len()),
        1
    );
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "deleted", |o| {
        o.images == ["dawn.png", "logo.png"] && previewed(o, "logo")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.media_message.as_deref(), Some("Deleted “dusk”"));
        assert_eq!(o.selected_image.as_deref(), Some("logo.png"));
        assert!(o.live_video().is_some(), "Live goes on");
    });
    assert!(!images.join("dusk.png").exists());
}
