//! Images and videos as items of their own (M2-06): Preview, Live and the
//! Schedule straight from the Media tab, without a song in the library.
use super::video_playback::{
    library_with_video_song, located, media_state, open_with, preview, ready,
};
use super::*;
use crate::operator::MediaUse;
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
