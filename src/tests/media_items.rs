//! Images and videos as items of their own (M2-06): Preview, Live and the
//! Schedule straight from the Media tab, without a song in the library.
use super::video_playback::{
    MOTION, hold, library_with_video_song, located, media_state, open_with, preview, ready,
};
use super::*;
use crate::operator::{Category, Dialog, MediaUse};
use sela::background::{Aspect, Plan};
use sela::playback::{Clip, Level, PlayState};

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
            Plan::Video(&video, Aspect::Maintain, false, Default::default())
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
    let row = cx.debug_bounds("schedule-item-0").unwrap();
    drag_to(
        &mut cx,
        "video-0",
        row.top_center() + gpui::point(px(0.), px(3.)),
    );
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
        !o.media_files.busy() && image_names(o) == ["a.png", "b.png"]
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
        assert_eq!(notes[1], format!("“{MOTION}” will be shown without it."));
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
        image_names(o) == ["dawn.png", "logo.png"] && previewed(o, "logo")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.media_message.as_deref(), Some("Deleted “dusk”"));
        assert_eq!(o.selected_image.as_deref(), Some("logo.png"));
        assert!(o.live_video().is_some(), "Live goes on");
    });
    assert!(!images.join("dusk.png").exists());
}

#[gpui::test]
fn tiles_show_their_pictures_and_answer_search_and_arrows(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    // More rows of tiles than the list has room for.
    for n in 0..40 {
        let name = format!("Slide_{n:02}.png");
        std::fs::write(images.join(name), png(4, 3, [n, 0, 0, 255])).unwrap();
    }
    std::fs::write(images.join("Broken.png"), b"not a picture").unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library, Arc::new(|| Ok(located())));
    click(&mut cx, "Media");
    let picture = |o: &Operator, index: usize| {
        let key = sela::videos::ThumbKey::Image(o.images[index].clone());
        let known = o.video.thumb_cache.contains(&key);
        known.then(|| o.video.picture(&key).is_some())
    };
    settle(&mut cx, &operator, "pictures", |o| {
        o.images.len() == 41 && picture(o, 0) == Some(false) && picture(o, 12) == Some(true)
    });
    cx.run_until_parked();

    // Down goes to the tile below, not to the next one.
    let place = |cx: &mut VisualTestContext, index: usize| {
        let selector: &'static str = Box::leak(format!("image-{index}").into_boxed_str());
        cx.debug_bounds(selector).unwrap()
    };
    click(&mut cx, "image-1");
    let selected =
        |o: &Operator, index: usize| o.selected_image.as_ref() == Some(&o.images[index].name);
    cx.simulate_keystrokes("right");
    assert!(operator.read_with(&cx, |o, _| selected(o, 2)));
    cx.simulate_keystrokes("left down");
    let below = (2..13)
        .find(|&index| {
            let (from, to) = (place(&mut cx, 1), place(&mut cx, index));
            to.left() == from.left() && to.top() > from.top()
        })
        .expect("a second row");
    assert!(below > 2);
    assert!(operator.read_with(&cx, |o, _| selected(o, below)));
    let title = format!("Slide_{:02}", below - 1);
    settle(&mut cx, &operator, "preview", move |o| previewed(o, &title));
    // Preview is never black first: it has the picture of the tile at once.
    assert!(operator.read_with(&cx, |o, _| {
        let slide = &o.preview.as_ref().unwrap().slides[0];
        o.thumbnail(slide).is_some()
    }));

    // Past the edge the list follows, and the keys go on from a tile that was
    // scrolled out of view.
    assert!(
        cx.debug_bounds("image-40").is_none(),
        "only what is in view"
    );
    let columns = below - 1;
    let far = 1 + 5 * columns;
    cx.simulate_keystrokes("down down down down");
    cx.run_until_parked();
    let list = cx.debug_bounds("image-list").unwrap();
    let tile = place(&mut cx, far);
    assert!(tile.top() >= list.top() && tile.bottom() <= list.bottom());
    for _ in 0..10 {
        cx.simulate_event(gpui::ScrollWheelEvent {
            position: list.center(),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(400.))),
            ..Default::default()
        });
        cx.run_until_parked();
    }
    place(&mut cx, 0);
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert!(operator.read_with(&cx, |o, _| selected(o, far + 1)));
    place(&mut cx, far + 1);

    // Punctuation makes no difference. The tile found is the first one now.
    let type_search = |cx: &mut VisualTestContext, text: &str| {
        let field = operator.read_with(cx, |o, _| o.media_grid.search.clone());
        field.update(cx, |field, cx| field.set_text(text, cx).unwrap());
        cx.run_until_parked();
    };
    type_search(&mut cx, "slide 07");
    assert!(cx.debug_bounds("image-1").is_none());
    click(&mut cx, "image-0");
    assert!(operator.read_with(&cx, |o, _| selected(o, 8)));
    type_search(&mut cx, "easter");
    assert!(cx.debug_bounds("media-no-results").is_some());
    // The other list is searched for the same words.
    click(&mut cx, "media-category-videos");
    settle(&mut cx, &operator, "videos", |o| o.video.listed.len() == 1);
    cx.run_until_parked();
    assert!(cx.debug_bounds("video-0").is_none());
    click(&mut cx, "media-search-clear");
    cx.run_until_parked();
    assert!(cx.debug_bounds("video-0").is_some());
}

#[gpui::test]
fn images_and_videos_share_a_collection_and_rules_find_them(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    for name in ["Cross.png", "Lamb.png", "Zeal.png"] {
        std::fs::write(images.join(name), png(4, 3, [1, 2, 3, 255])).unwrap();
    }
    // Lists "motion".
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library.clone(), Arc::new(|| Ok(located())));
    videos(&mut cx, &operator);
    let tiles = |cx: &VisualTestContext| -> Vec<String> {
        let shown = operator.read_with(cx, |o, _| o.media_shown());
        shown.iter().map(|file| file.title().to_owned()).collect()
    };
    let idle = |cx: &mut VisualTestContext| {
        settle(cx, &operator, "collections", |o| o.collections_settled());
        cx.run_until_parked();
    };
    let says = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.media_message.clone());

    click(&mut cx, "collection-add");
    click(&mut cx, "collection-new");
    cx.simulate_input("Easter");
    click(&mut cx, "dialog-confirm");
    idle(&mut cx);
    assert!(tiles(&cx).is_empty(), "its row is selected, and it is new");

    // Dragged in from both lists, and shown together by title.
    click(&mut cx, "media-category-videos");
    drag(&mut cx, "video-0", "collection-row-0");
    idle(&mut cx);
    assert_eq!(says(&cx).as_deref(), Some("Added to “Easter”"));
    click(&mut cx, "media-category-images");
    assert_eq!(tiles(&cx), ["Cross", "Lamb", "Zeal"]);
    for image in ["image-0", "image-2"] {
        drag(&mut cx, image, "collection-row-0");
        idle(&mut cx);
    }
    click(&mut cx, "collection-row-0");
    idle(&mut cx);
    assert_eq!(tiles(&cx), ["Cross", "motion", "Zeal"]);
    assert!(
        operator.read_with(&cx, |o, _| o.songs().len()) == 2,
        "Songs shows all songs still"
    );

    // Delete takes the file out, and its neighbour takes its place.
    click(&mut cx, "image-0");
    settle(&mut cx, &operator, "preview", |o| previewed(o, "Cross"));
    cx.simulate_keystrokes("delete");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.dialog.clone()),
        Some(Dialog::TakeSongs)
    );
    click(&mut cx, "dialog-confirm");
    idle(&mut cx);
    assert_eq!(tiles(&cx), ["motion", "Zeal"]);
    settle(&mut cx, &operator, "neighbour", |o| previewed(o, "motion"));
    assert!(images.join("Cross.png").exists(), "still in the profile");

    // A rule: file names with an "m", among images only.
    click(&mut cx, "collection-add");
    click(&mut cx, "collection-new");
    cx.simulate_input("Rules");
    click(&mut cx, "collection-match");
    click(&mut cx, "collection-types");
    click(&mut cx, "collection-types-1");
    click(&mut cx, "collection-rule-field-0");
    click(&mut cx, "collection-rule-field-0-1");
    let rule = operator.read_with(&cx, |o, _| o.collection_rule(0));
    rule.update(&mut cx, |text, cx| text.set_text("m", cx).unwrap());
    click(&mut cx, "dialog-confirm");
    idle(&mut cx);
    assert_eq!(tiles(&cx), ["Lamb"], "not the video");
    // A file that comes in later is found without a question to the library.
    std::fs::write(images.join("Palm.png"), png(4, 3, [9, 9, 9, 255])).unwrap();
    operator.update(&mut cx, |o, _| o.submit_image_job(sela::images::Job::Scan));
    settle(&mut cx, &operator, "found", |o| o.media_shown().len() == 2);
    drag(&mut cx, "image-0", "collection-row-1");
    assert_eq!(says(&cx).as_deref(), Some("“Rules” is filled by its rules"));

    // An import shows the library again. Songs has none of these rows.
    let outside = dir.path().join("New.png");
    std::fs::write(&outside, png(4, 3, [5, 5, 5, 255])).unwrap();
    operator.update(&mut cx, |o, _| o.import_media(vec![outside]));
    settle(&mut cx, &operator, "imported", |o| !o.media_files.busy());
    settle(&mut cx, &operator, "listed", |o| o.media_shown().len() == 5);
    click(&mut cx, "Songs");
    cx.run_until_parked();
    assert!(cx.debug_bounds("collection-row-0").is_some(), "All Songs");
    assert!(cx.debug_bounds("collection-row-1").is_none());
    let repository = Repository::open(&library).unwrap();
    let list = repository.collections().unwrap();
    let easter = list.iter().find(|c| c.name == "Easter").unwrap();
    assert_eq!(repository.collection_media(easter.id).unwrap().len(), 2);
}

#[gpui::test]
fn a_file_goes_by_its_title_and_plays_as_it_is_set(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    for name in ["IMG_1.png", "IMG_2.png"] {
        std::fs::write(images.join(name), png(4, 3, [1, 2, 3, 255])).unwrap();
    }
    let (library, video) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library.clone(), Arc::new(|| Ok(located())));
    videos(&mut cx, &operator);
    let plan = |o: &Operator| {
        let item = o.preview.as_ref().unwrap();
        match sela::background::plan(item.slides[0].background.as_ref()) {
            Plan::Video(shown, aspect, repeat, _) => (shown.clone(), aspect, repeat),
            other => panic!("{other:?}"),
        }
    };
    click(&mut cx, "video-0");
    settle(&mut cx, &operator, "preview", |o| previewed(o, "motion"));
    click(&mut cx, "add-to-schedule");
    settle(&mut cx, &operator, "added", |o| titles(o) == ["motion"]);
    let added = operator.read_with(&cx, |o, _| o.schedule.entries()[0].version);

    // The keys reach the menu, and OK is Enter in the title.
    click(&mut cx, "video-0");
    cx.simulate_keystrokes("shift-f10");
    click(&mut cx, "media-menu-properties");
    click(&mut cx, "media-repeating");
    click(&mut cx, "media-repeating-1");
    click(&mut cx, "media-aspect");
    // Esc closes the list, not the dialog.
    cx.simulate_keystrokes("escape");
    let dialog = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.dialog.clone());
    assert_eq!(dialog(&cx), Some(Dialog::MediaProperties));
    click(&mut cx, "media-aspect");
    click(&mut cx, "media-aspect-3");
    click(&mut cx, "media-aspect");
    cx.simulate_keystrokes("escape shift-tab shift-tab shift-tab shift-tab shift-tab");
    cx.simulate_input(&"x".repeat(201));
    cx.simulate_keystrokes("enter");
    assert!(cx.debug_bounds("media-properties-message").is_some());
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Welcome Loop");
    cx.simulate_keystrokes("enter");
    settle(&mut cx, &operator, "preview", |o| {
        previewed(o, "Welcome Loop")
    });
    assert_eq!(dialog(&cx), None);
    let zoomed = (video.clone(), Aspect::Zoom, true);
    assert_eq!(operator.read_with(&cx, |o, _| plan(o)), zoomed);
    // The schedule keeps what was added; adding it again takes the new one.
    click(&mut cx, "add-to-schedule");
    settle(&mut cx, &operator, "added", |o| {
        titles(o) == ["motion", "Welcome Loop"]
    });
    operator.read_with(&cx, |o, _| {
        let entries = o.schedule.entries();
        assert_eq!(entries[0].version, added);
        assert_ne!(entries[1].version, added);
    });

    // Images are listed by title, and found by title and by file name.
    click(&mut cx, "media-category-images");
    let rename = |cx: &mut VisualTestContext, tile: &'static str, title: &str| {
        click(cx, tile);
        cx.simulate_keystrokes("shift-f10");
        click(cx, "media-menu-properties");
        assert!(cx.debug_bounds("media-repeating").is_none());
        cx.simulate_input(title);
        click(cx, "dialog-confirm");
        let title = title.to_owned();
        settle(cx, &operator, "renamed", move |o| previewed(o, &title));
    };
    rename(&mut cx, "image-0", "Sunset");
    let shown = |cx: &VisualTestContext| -> Vec<String> {
        let shown = operator.read_with(cx, |o, _| o.media_shown());
        shown.iter().map(|file| file.name().to_owned()).collect()
    };
    assert_eq!(shown(&cx), ["IMG_2.png", "IMG_1.png"]);
    for query in ["suns", "img 1"] {
        let field = operator.read_with(&cx, |o, _| o.media_grid.search.clone());
        field.update(&mut cx, |field, cx| field.set_text(query, cx).unwrap());
        cx.run_until_parked();
        assert_eq!(shown(&cx), ["IMG_1.png"], "{query:?}");
        click(&mut cx, "media-search-clear");
    }

    // A deleted file takes its title along: the next one of that name is new.
    click(&mut cx, "image-1");
    settle(&mut cx, &operator, "preview", |o| previewed(o, "Sunset"));
    cx.simulate_keystrokes("delete");
    settle(&mut cx, &operator, "asked", |o| o.media_files.can_delete());
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "deleted", |o| o.images.len() == 1);
    let sunset = sela::storage::MediaFile::Image("IMG_1.png".into());
    settle(&mut cx, &operator, "forgotten", |o| {
        o.media_title(&sunset) == "IMG_1"
    });
    let book = Repository::open(&library).unwrap().media_book().unwrap();
    let kept = book.get(&sela::storage::MediaFile::Video("motion.mp4".into()));
    assert_eq!(kept.title, "Welcome Loop");
    assert_eq!(
        (kept.repeating, kept.aspect),
        (Some(true), Some(Aspect::Zoom))
    );
}

#[gpui::test]
fn a_video_plays_the_part_and_as_loud_as_it_is_set(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(&mut *cx, library.clone(), Arc::new(|| Ok(located())));
    videos(&mut cx, &operator);
    let clip = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| {
            let item = o.preview.as_ref().unwrap();
            match sela::background::plan(item.slides[0].background.as_ref()) {
                Plan::Video(.., clip) => clip,
                other => panic!("{other:?}"),
            }
        })
    };
    let open = |cx: &mut VisualTestContext| {
        click(cx, "video-0");
        settle(cx, &operator, "preview", |o| previewed(o, "motion"));
        cx.simulate_keystrokes("shift-f10");
        click(cx, "media-menu-properties");
    };
    let saved = |cx: &mut VisualTestContext, want: Clip| {
        settle(cx, &operator, "saved", |o| {
            o.dialog.is_none() && previewed(o, "motion")
        });
        for _ in 0..200 {
            if clip(cx) == want {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
            operator.update(cx, |o, cx| o.poll(cx));
            cx.run_until_parked();
        }
        assert_eq!(clip(cx), want);
    };
    let says = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.dialog_message.clone());

    // From the title on: Start, End. The length of this file is unknown.
    open(&mut cx);
    cx.simulate_keystrokes("tab ctrl-a");
    cx.simulate_input("1:0x");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        says(&cx).as_deref(),
        Some("Type a time, such as 01:05 or 00:01:05.50")
    );
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("1:05,5");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("1:06.4");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        says(&cx).as_deref(),
        Some("At least one second of the video must play")
    );
    // The arrows keep them apart: Down stays, Up in the field and a click add.
    cx.simulate_keystrokes("down up");
    click(&mut cx, "media-end-later");
    click(&mut cx, "media-start-earlier");
    // Reset, Repeating, Aspect Ratio, Volume, Mute.
    click(&mut cx, "media-end-later");
    cx.simulate_keystrokes("tab tab tab tab left left tab space");
    click(&mut cx, "dialog-confirm");
    let part = Clip {
        start: 64_500,
        end: Some(69_500),
        level: Level {
            percent: 90,
            muted: true,
        },
    };
    saved(&mut cx, part);

    // They are there again. Moving the volume asks to hear it.
    open(&mut cx);
    let at = hold(&mut cx, "media-volume", 1., 0.4);
    cx.simulate_mouse_up(at, gpui::MouseButton::Left, Default::default());
    click(&mut cx, "media-reset");
    click(&mut cx, "dialog-confirm");
    let loud = Clip {
        level: Level {
            percent: 40,
            muted: false,
        },
        ..Clip::default()
    };
    saved(&mut cx, loud);
    let book = Repository::open(&library).unwrap().media_book().unwrap();
    let file = sela::storage::MediaFile::Video("motion.mp4".into());
    assert_eq!(book.get(&file).clip, loud);
}
