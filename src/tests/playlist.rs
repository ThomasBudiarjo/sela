//! Presentations made of images and videos (M4-02): items of the Schedule are
//! combined, their slides ordered and timed, and Live goes from one to the
//! next by itself. The fake renderer says when a video ends.
use super::video_playback::{library_with_video_song, located, open_with, ready};
use super::*;
use crate::operator::{
    Dialog, MediaUse,
    playlist::{Becomes, Want},
};
use sela::background::{Fill, Plan};
use sela::playback::MediaAction;
use sela::settings::WindowView;
use sela::storage::MediaFile;
use sela::timing::{Advance, Timing};

const SLIDE: Becomes = Becomes::Slide;

type Open = (VisualTestContext, Entity<Operator>, tempfile::TempDir);

/// Two images and a video, each an item of the Schedule, in this order.
fn three_items(cx: &mut TestAppContext) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    for (name, shade) in [("Sun.png", 200), ("Moon.png", 60)] {
        std::fs::write(images.join(name), png(4, 3, [shade, 9, 9, 255])).unwrap();
    }
    let (library, _) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    let files = [
        MediaFile::Image("Sun.png".into()),
        MediaFile::Video("motion.mp4".into()),
        MediaFile::Image("Moon.png".into()),
    ];
    for (at, file) in files.into_iter().enumerate() {
        operator.update(&mut cx, |o, _| o.want_media(file, MediaUse::Add(at)));
        settle(&mut cx, &operator, "added", |o| titles(o).len() == at + 1);
    }
    cx.run_until_parked();
    (cx, operator, dir)
}

fn titles(o: &Operator) -> Vec<String> {
    let entries = o.schedule.entries().iter();
    entries.map(|entry| entry.title.clone()).collect()
}

/// What each slide of the previewed item shows and its time.
fn slides(o: &Operator) -> Vec<(String, Option<Timing>)> {
    let shown = o.preview.iter().flat_map(|item| item.slides.iter());
    shown
        .map(|slide| {
            let file = match sela::background::plan(slide.background.as_ref()) {
                Plan::Image(image, _) => image.name.clone(),
                Plan::Video(video, ..) => video.name.clone(),
                Plan::Color(_) => "color".into(),
            };
            (file, slide.format.timing)
        })
        .collect()
}

fn files(o: &Operator) -> Vec<String> {
    slides(o).into_iter().map(|(file, _)| file).collect()
}

fn on_slide(index: usize) -> impl Fn(&Operator) -> bool {
    move |o| {
        let shown = super::video_playback::live_version(o);
        o.live
            .as_ref()
            .is_some_and(|item| sela::slides::slide_version(item.version, index) == shown)
            && shown.is_some()
    }
}

/// The whole Schedule becomes one item; its dialog is open.
fn combine(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    click(cx, "schedule-item-0");
    cx.simulate_keystrokes("shift-down shift-down");
    right_click(cx, "schedule-item-1");
    cx.run_until_parked();
    click(cx, "item-menu-combine");
    settle(cx, operator, "the dialog", |o| {
        o.dialog == Some(Dialog::Playlist)
    });
    cx.run_until_parked();
}

const TO_ITS_END: &str = "playlist-advance-1";
const FIVE_SECONDS: &str = "playlist-advance-2";

fn timed(advance: Advance, delay: u32) -> Option<Timing> {
    Timing::new(advance, delay, false)
}

#[gpui::test]
fn selected_items_become_one_whose_slides_are_ordered_and_timed(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    // One item has nothing to be combined with.
    right_click(&mut cx, "schedule-item-1");
    cx.run_until_parked();
    click(&mut cx, "item-menu-combine");
    assert!(operator.read_with(&cx, |o, _| o.item_menu.is_some()));
    cx.simulate_keystrokes("escape");

    combine(&mut cx, &operator);
    assert_eq!(
        operator.read_with(&cx, |o, _| titles(o)),
        ["New Presentation"]
    );
    // The name is ready to be typed over.
    cx.simulate_input("Welcome");
    // The first image stays five seconds, and so does the other one.
    click(&mut cx, "playlist-slide-0");
    cx.simulate_keystrokes("tab tab tab");
    cx.run_until_parked();
    assert!(cx.debug_bounds("playlist-no-delay").is_some());
    click(&mut cx, "playlist-advance");
    cx.run_until_parked();
    click(&mut cx, "playlist-advance-2");
    cx.run_until_parked();
    click(&mut cx, "playlist-longer");
    cx.run_until_parked();
    click(&mut cx, "playlist-all");
    // The video plays to its end and a second and a half more.
    click(&mut cx, "playlist-slide-1");
    cx.run_until_parked();
    click(&mut cx, "playlist-advance");
    cx.run_until_parked();
    click(&mut cx, "playlist-advance-1");
    cx.run_until_parked();
    let delay = cx.debug_bounds("playlist-longer").unwrap();
    let field = delay.center() - gpui::point(px(60.), px(0.));
    cx.simulate_click(field, Default::default());
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("1.5");
    // The last slide goes first.
    click(&mut cx, "playlist-slide-2");
    cx.run_until_parked();
    click(&mut cx, "playlist-up");
    click(&mut cx, "playlist-up");
    click(&mut cx, "playlist-loop");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "saved", |o| {
        o.dialog.is_none() && files(o) == ["Moon.png", "Sun.png", "motion.mp4"]
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(titles(o), ["Welcome"]);
        let item = o.preview.as_ref().unwrap();
        assert!(item.looping);
        let timings: Vec<_> = slides(o).into_iter().map(|(_, timing)| timing).collect();
        assert_eq!(
            timings,
            [
                timed(Advance::Fixed, 6000),
                timed(Advance::Fixed, 6000),
                timed(Advance::Automatic, 1500),
            ]
        );
        // It plays once, so that it has an end.
        assert!(matches!(
            item.slides[2].background.as_ref().map(|b| &b.fill),
            Some(Fill::Video { repeat: false, .. })
        ));
        assert_eq!(o.catalog.len(), 2, "Songs does not list it");
    });

    // Opened again, it is as it was left; Cancel changes nothing.
    right_click(&mut cx, "schedule-item-0");
    cx.run_until_parked();
    click(&mut cx, "item-menu-edit");
    settle(&mut cx, &operator, "the dialog", |o| {
        o.dialog == Some(Dialog::Playlist)
    });
    cx.run_until_parked();
    let before = operator.read_with(&cx, |o, _| o.schedule.entries()[0].version);
    click(&mut cx, "playlist-remove");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert_eq!(o.schedule.entries()[0].version, before);
        assert_eq!(slides(o).len(), 3);
    });
}

#[gpui::test]
fn a_delay_that_is_no_time_is_named_and_nothing_is_saved(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    combine(&mut cx, &operator);
    let before = operator.read_with(&cx, |o, _| o.schedule.entries()[0].version);
    click(&mut cx, "playlist-advance");
    cx.run_until_parked();
    click(&mut cx, "playlist-advance-2");
    cx.run_until_parked();
    let longer = cx.debug_bounds("playlist-longer").unwrap();
    cx.simulate_click(
        longer.center() - gpui::point(px(60.), px(0.)),
        Default::default(),
    );
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("soon");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("playlist-message").is_some());
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Playlist));
        assert_eq!(o.schedule.entries()[0].version, before);
    });
}

#[gpui::test]
fn a_file_on_an_item_joins_it_and_beside_it_stays_its_own(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    click(&mut cx, "Media");
    settle(&mut cx, &operator, "listed", |o| o.images.len() == 2);
    click(&mut cx, "schedule-item-0");
    cx.run_until_parked();
    // Two in a row: the second must find the first already there.
    drag(&mut cx, "image-0", "schedule-item-0");
    drag(&mut cx, "image-1", "schedule-item-0");
    settle(&mut cx, &operator, "both joined", |o| files(o).len() == 3);
    operator.read_with(&cx, |o, _| {
        assert_eq!(files(o), ["Sun.png", "Moon.png", "Sun.png"]);
        assert_eq!(titles(o), ["New Presentation", "motion", "Moon"]);
    });
    cx.run_until_parked();
    drag(&mut cx, "image-0", "Preview");
    settle(&mut cx, &operator, "on Preview", |o| files(o).len() == 4);

    let row = cx.debug_bounds("schedule-item-1").unwrap();
    drag_to(
        &mut cx,
        "image-0",
        row.top_center() + gpui::point(px(0.), px(2.)),
    );
    settle(&mut cx, &operator, "between", |o| titles(o).len() == 4);
    assert_eq!(operator.read_with(&cx, |o, _| titles(o))[1], "Moon");
}

#[gpui::test]
fn words_cannot_be_combined_and_the_schedule_stays(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    add_song(&mut cx, &operator, super::video_playback::STILL);
    click(&mut cx, "schedule-item-2");
    cx.simulate_keystrokes("shift-down");
    right_click(&mut cx, "schedule-item-3");
    cx.run_until_parked();
    click(&mut cx, "item-menu-combine");
    settle(&mut cx, &operator, "refused", |o| {
        o.schedule_message.is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.schedule_message.as_deref(),
            Some("Only images, videos and presentations can be combined")
        );
        assert_eq!(titles(o).len(), 4);
        assert_eq!(o.dialog, None);
    });
}

/// The three items as one that loops: Sun a second, the video by `advance` (to
/// its end, or a fixed five seconds), Moon a second.
fn a_loop(cx: &mut VisualTestContext, operator: &Entity<Operator>, advance: &'static str) {
    combine(cx, operator);
    click(cx, "playlist-advance");
    cx.run_until_parked();
    click(cx, "playlist-advance-2");
    cx.run_until_parked();
    for _ in 0..4 {
        click(cx, "playlist-shorter");
        cx.run_until_parked();
    }
    click(cx, "playlist-all");
    click(cx, "playlist-slide-1");
    cx.run_until_parked();
    click(cx, "playlist-advance");
    cx.run_until_parked();
    click(cx, advance);
    cx.run_until_parked();
    click(cx, "playlist-loop");
    click(cx, "dialog-confirm");
    settle(cx, operator, "saved", |o| {
        o.dialog.is_none() && slides(o).iter().all(|(_, timing)| timing.is_some())
    });
    click(cx, "live-output");
    settle(cx, operator, "output connection", connected);
}

fn end_of_video(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    settle(cx, operator, "it plays", |o| {
        super::video_playback::media_state(o) == Some(sela::playback::PlayState::Playing)
    });
    operator.update(cx, |o, _| {
        let output = o.output.as_mut().unwrap();
        let end = MediaAction::Seek(Duration::from_secs(10));
        output.set_media(end, Instant::now()).unwrap();
    });
}

#[gpui::test]
fn live_goes_from_slide_to_slide_and_round_again(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    a_loop(&mut cx, &operator, TO_ITS_END);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the first", on_slide(0));
    let start = Instant::now();
    settle(&mut cx, &operator, "the video", on_slide(1));
    assert!(start.elapsed() >= Duration::from_millis(900), "too soon");
    // However long it plays.
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1300) {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        assert!(operator.read_with(&cx, |o, _| on_slide(1)(o)));
        std::thread::sleep(Duration::from_millis(5));
    }
    end_of_video(&mut cx, &operator);
    settle(&mut cx, &operator, "the last", on_slide(2));
    settle(&mut cx, &operator, "the first again", on_slide(0));
    // Next at the last slide goes round as well.
    operator.update(&mut cx, |o, _| o.send(2));
    settle(&mut cx, &operator, "the last", on_slide(2));
    click(&mut cx, "live-next");
    settle(&mut cx, &operator, "the first", on_slide(0));
}

#[gpui::test]
fn whatever_the_operator_shows_instead_is_left_alone(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    a_loop(&mut cx, &operator, TO_ITS_END);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the first", on_slide(0));
    // Another item goes live just before the time of this slide is up.
    std::thread::sleep(Duration::from_millis(900));
    let song = song_row(&mut cx, &operator, super::video_playback::STILL);
    double_click(&mut cx, song);
    settle(&mut cx, &operator, "the song", |o| {
        o.on_screen() == Some("Still Hymn · Verse 1")
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        std::thread::sleep(Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert_eq!(submitted(o), sent);
        assert_eq!(o.on_screen(), Some("Still Hymn · Verse 1"));
    });
}

/// Whatever takes the place of a presentation, Go Back returns to its slide.
#[gpui::test]
fn go_back_returns_to_the_slide_a_presentation_was_left_at(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    combine(&mut cx, &operator);
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "one item", |o| {
        o.dialog.is_none() && o.schedule.entries().len() == 1 && files(o).len() == 3
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    let shown = |cx: &mut VisualTestContext| cx.debug_bounds("live-go-back").is_some();
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "the first", on_slide(0));
    cx.simulate_keystrokes("3 enter");
    settle(&mut cx, &operator, "the third", on_slide(2));
    cx.run_until_parked();
    assert!(!shown(&mut cx), "nothing to go back to");

    for way in ["button", "menu"] {
        let song = song_row(&mut cx, &operator, super::video_playback::STILL);
        double_click(&mut cx, song);
        settle(&mut cx, &operator, "the song", |o| {
            o.on_screen() == Some("Still Hymn · Verse 1")
        });
        cx.run_until_parked();
        assert!(shown(&mut cx));
        if way == "button" {
            click(&mut cx, "live-go-back");
        } else {
            click(&mut cx, "bar-live");
            click(&mut cx, "bar-live-go-back");
        }
        settle(&mut cx, &operator, way, on_slide(2));
        cx.run_until_parked();
        assert!(!shown(&mut cx), "it is live again");
        // The keys go on from there.
        cx.simulate_keystrokes("left");
        settle(&mut cx, &operator, "the second", on_slide(1));
        cx.simulate_keystrokes("right");
        settle(&mut cx, &operator, "the third again", on_slide(2));
    }
}

/// The three items are one, live on its last slide.
fn live_deck(cx: &mut TestAppContext) -> Open {
    let (mut cx, operator, dir) = three_items(cx);
    combine(&mut cx, &operator);
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "one item", |o| {
        o.dialog.is_none() && o.schedule.entries().len() == 1 && files(o).len() == 3
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "the first", on_slide(0));
    cx.simulate_keystrokes("3 enter");
    settle(&mut cx, &operator, "the third", on_slide(2));
    cx.run_until_parked();
    (cx, operator, dir)
}

fn interrupt(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    let song = song_row(cx, operator, super::video_playback::STILL);
    double_click(cx, song);
    settle(cx, operator, "the song", |o| {
        o.on_screen() == Some("Still Hymn · Verse 1")
    });
    cx.run_until_parked();
}

fn can_go_back(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("live-go-back").is_some()
}

/// A picture that is still being read does not come after a newer command.
#[gpui::test]
fn a_file_on_its_way_to_live_gives_way_to_a_newer_command(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = live_deck(cx);
    interrupt(&mut cx, &operator);
    for go_back in [true, false] {
        operator.update(&mut cx, |o, _| {
            o.select_media(MediaFile::Image("Sun.png".into()), MediaUse::Live);
            assert!(o.media_items.going_live());
            match go_back {
                true => {
                    o.go_back_requested();
                    assert!(o.assets.is_held(), "its file is checked first");
                }
                false => o.jump_slide(1),
            }
            assert!(!o.media_items.going_live());
        });
        let place = if go_back { 2 } else { 0 };
        settle(&mut cx, &operator, "the deck", on_slide(place));
        for _ in 0..20 {
            operator.update(&mut cx, |o, cx| o.poll(cx));
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(5));
        }
        let live = operator.read_with(&cx, |o, _| o.live.as_ref().unwrap().slides.len());
        assert_eq!(live, 3, "the picture did not take over");
    }
}

/// The item it was left for is the same one, with only that slide now.
#[gpui::test]
fn go_back_is_over_when_its_item_is_live(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = live_deck(cx);
    interrupt(&mut cx, &operator);
    operator.update(&mut cx, |o, _| {
        let (mut item, slide) = o.go_back.clone().unwrap();
        assert_eq!(slide, 2);
        item.slides = item.slides[slide..].into();
        o.go_live_item(item.clone(), 0, false);
        assert!(o.go_back.is_none());
        // Made that short while it was live.
        let mut whole = item.clone();
        whole.slides = [&item.slides[..], &item.slides[..]].concat().into();
        whole.chosen = None;
        (o.live, o.live_slide) = (Some(whole), Some(1));
        item.version.revision += 1;
        o.go_live_item(item, 0, false);
        assert!(o.go_back.is_none());
    });
}

/// What interrupted the presentation is edited and sent again: its place stays.
#[gpui::test]
fn an_edited_item_sent_again_keeps_go_back(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = live_deck(cx);
    interrupt(&mut cx, &operator);
    operator.update(&mut cx, |o, _| {
        let mut song = o.live.clone().unwrap();
        song.entry = Some(
            o.schedule
                .push(song.version, song.title.to_string())
                .unwrap(),
        );
        o.go_live_item(song.clone(), 0, false);
        song.version.revision += 1;
        o.go_live_item(song, 0, false);
        assert_eq!(o.go_back.as_ref().map(|(_, slide)| *slide), Some(2));
    });
}

/// One picture is no presentation, neither as what comes nor as what goes.
#[gpui::test]
fn a_single_picture_leaves_go_back_as_it_is(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = live_deck(cx);
    for _ in 0..2 {
        operator.update(&mut cx, |o, _| {
            o.select_media(MediaFile::Image("Sun.png".into()), MediaUse::Live);
        });
        settle(&mut cx, &operator, "the picture", |o| {
            let alone = o.live.as_ref().is_some_and(|item| item.slides.len() == 1);
            alone && on_slide(0)(o)
        });
        cx.run_until_parked();
        assert!(can_go_back(&mut cx));
        interrupt(&mut cx, &operator);
        assert!(can_go_back(&mut cx));
    }
    click(&mut cx, "live-go-back");
    settle(&mut cx, &operator, "back", on_slide(2));
    // From a single picture there is nothing to go back to.
    operator.update(&mut cx, |o, _| o.go_back = None);
    operator.update(&mut cx, |o, _| {
        let mut picture = o.live.clone().unwrap();
        picture.slides = picture.slides[..1].into();
        o.live = Some(picture);
        o.live_slide = Some(0);
    });
    interrupt(&mut cx, &operator);
    assert!(!can_go_back(&mut cx));
}

/// Go Back shows what the Schedule has now, in every view, and the combined
/// pane shows what goes live. Black stays, and what waits for Live does not.
#[gpui::test]
fn go_back_follows_the_schedule_and_keeps_black(cx: &mut TestAppContext) {
    for view in [WindowView::PreviewLive, WindowView::Combined] {
        for removed in [false, true] {
            let (mut cx, operator, _dir) = live_deck(&mut cx.clone());
            cx.update(|window, cx| {
                operator.update(cx, |o, cx| o.set_view(view, window, cx));
            });
            cx.run_until_parked();
            interrupt(&mut cx, &operator);
            let into = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
            operator.update(&mut cx, |o, _| match removed {
                true => o.remove_entry(into),
                false => {
                    let moon = MediaFile::Image("Moon.png".into());
                    o.want_media(moon, MediaUse::Join(into, SLIDE));
                }
            });
            settle(&mut cx, &operator, "changed", |o| {
                !o.playlists_waiting() && o.request.is_none()
            });
            cx.simulate_keystrokes("ctrl-b");
            settle(&mut cx, &operator, "black", |o| {
                o.indicator(Mask::Black) == Indicator::On
            });
            cx.run_until_parked();
            click(&mut cx, "live-go-back");
            settle(&mut cx, &operator, "back", on_slide(2));
            operator.read_with(&cx, |o, _| {
                let live = o.live.as_ref().unwrap();
                assert_eq!(live.slides.len(), if removed { 3 } else { 4 }, "{view:?}");
                assert_eq!(o.indicator(Mask::Black), Indicator::On, "{view:?}");
                if view == WindowView::Combined {
                    let shown = o.preview.as_ref().unwrap();
                    assert_eq!(shown.version, live.version, "removed: {removed}");
                }
            });
        }
    }
}

#[gpui::test]
fn one_broken_file_does_not_end_the_show(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_items(cx);
    a_loop(&mut cx, &operator, FIVE_SECONDS);
    std::fs::remove_file(sela::videos::videos_dir(dir.path()).join("motion.mp4")).unwrap();
    // The missing file is asked about once, before anything goes live.
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "asked or live", |o| {
        o.dialog.is_some() || on_slide(0)(o)
    });
    if operator.read_with(&cx, |o, _| o.dialog.is_some()) {
        cx.run_until_parked();
        click(&mut cx, "dialog-confirm");
    }
    settle(&mut cx, &operator, "the first", on_slide(0));
    let start = Instant::now();
    settle(&mut cx, &operator, "past the video", on_slide(2));
    // A second each; not the five the video was given, on black.
    assert!(start.elapsed() < Duration::from_secs(5));
    settle(&mut cx, &operator, "the first again", on_slide(0));
}

pub(super) fn ctrl_drag(
    cx: &mut VisualTestContext,
    from: &'static str,
    by: gpui::Point<gpui::Pixels>,
) {
    let (button, ctrl) = (gpui::MouseButton::Left, gpui::Modifiers::control());
    let start = cx.debug_bounds(from).unwrap().center();
    cx.simulate_mouse_down(start, button, ctrl);
    cx.simulate_mouse_move(start + by / 2., button, ctrl);
    cx.simulate_mouse_move(start + by, button, ctrl);
    cx.simulate_mouse_up(start + by, button, ctrl);
}

#[gpui::test]
fn ctrl_combines_two_items_but_a_ctrl_click_that_slips_does_not(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("shift-down");
    let before = operator.read_with(&cx, |o, _| titles(o));
    let slip = gpui::point(px(5.), px(3.));
    // Within the selection, and on a row of its own.
    for row in ["schedule-item-1", "schedule-item-2"] {
        ctrl_drag(&mut cx, row, slip);
        operator.update(&mut cx, |o, cx| o.poll(cx));
        operator.read_with(&cx, |o, _| {
            assert!(!o.playlists_waiting() && o.dialog.is_none());
            assert_eq!(titles(o), before);
        });
    }
    let row = |cx: &mut VisualTestContext, name| cx.debug_bounds(name).unwrap().center();
    let up = row(&mut cx, "schedule-item-0") - row(&mut cx, "schedule-item-2");
    ctrl_drag(&mut cx, "schedule-item-2", up);
    settle(&mut cx, &operator, "the dialog", |o| {
        o.dialog == Some(Dialog::Playlist)
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(titles(o), ["New Presentation", "motion"]);
    });
}

/// A file for the second item is still being read: what combines both waits for
/// it, and so does what came later for the first. A Go Live does not.
#[gpui::test]
fn a_go_live_does_not_wait_behind_a_combine_that_waits(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "previewed", |o| {
        let shown = o.preview.as_ref();
        shown.is_some_and(|p| p.entry == o.selected_entry && p.resolved.is_some())
    });
    operator.update(&mut cx, |o, _| {
        let entries = o.schedule.entries();
        let (ids, moon) = (entries.iter().map(|e| e.id), entries[2].version);
        let ids: Vec<_> = ids.collect();
        let add = |into, name: &str, stored| Want::Add {
            into,
            file: MediaFile::Image(name.into()),
            stored,
            becomes: SLIDE,
        };
        o.want_playlist(add(ids[1], "Slow.png", None));
        o.want_playlist(Want::Combine {
            into: ids[0],
            items: vec![ids[1]],
        });
        o.want_playlist(add(ids[0], "Moon.png", Some((moon, "Moon".into()))));
        o.go_live_requested();
    });
    settle(&mut cx, &operator, "live", |o| o.live.is_some());
    operator.read_with(&cx, |o, _| {
        assert!(!o.waits_to_go_live() && o.playlists_waiting());
        assert_eq!(titles(o).len(), 3, "in the order they came");
    });
}

/// The words come first; the dialog keeps what was changed in it.
#[gpui::test]
fn the_dialog_waits_for_words_typed_for_its_item(cx: &mut TestAppContext) {
    use super::item_edit::{DISCARD, press, retitle};
    let (mut cx, operator, _dir) = three_items(cx);
    combine(&mut cx, &operator);
    let windows = editor_windows(&cx);
    let version = |o: &Operator| o.schedule.entries()[0].version;
    let before = operator.update(&mut cx, |o, cx| {
        o.edit_words(o.schedule.entries()[0].id, cx);
        version(o)
    });
    let (mut editor_cx, editor) =
        opened_editor(&mut cx, &windows, |(v, _, busy)| v.is_some() && !busy);
    retitle(&mut editor_cx, &editor, "Typed");
    click(&mut cx, "playlist-loop");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "refused", |o| {
        o.dialog_message.is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            (o.dialog.clone(), version(o)),
            (Some(Dialog::Playlist), before)
        );
    });
    press(&mut editor_cx, &editor, DISCARD);
    cx.run_until_parked();
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "stored", |o| version(o) != before);
}

#[gpui::test]
fn an_item_that_changed_under_the_dialog_is_not_overwritten(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    combine(&mut cx, &operator);
    let other = operator.update(&mut cx, |o, _| {
        let entry = o.schedule.entries()[0].clone();
        let other = sela::storage::Version {
            revision: entry.version.revision + 1,
            ..entry.version
        };
        assert!(o.schedule.set_version(entry.id, other, entry.title));
        other
    });
    click(&mut cx, "playlist-loop");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "refused", |o| {
        o.dialog_message.is_some()
    });
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Playlist));
        assert_eq!(o.schedule.entries()[0].version, other);
    });
    // Or it left the Schedule, as the assistant can make it.
    operator.update(&mut cx, |o, cx| {
        o.dialog_message = None;
        o.remove_entry(o.schedule.entries()[0].id);
        cx.notify();
    });
    cx.run_until_parked();
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "refused", |o| {
        o.dialog_message.is_some()
    });
    assert!(operator.read_with(&cx, |o, _| o.dialog == Some(Dialog::Playlist)));
}

#[gpui::test]
fn a_file_that_joins_late_waits_for_the_dialog(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    combine(&mut cx, &operator);
    cx.simulate_input("Welcome");
    let into = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    operator.update(&mut cx, |o, _| {
        o.want_media(
            MediaFile::Image("Sun.png".into()),
            MediaUse::Join(into, SLIDE),
        );
    });
    settle(&mut cx, &operator, "read", Operator::playlists_waiting);
    for _ in 0..20 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(operator.read_with(&cx, |o, _| o.dialog == Some(Dialog::Playlist)));
    click(&mut cx, "playlist-loop");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "both", |o| files(o).len() == 4);
    operator.read_with(&cx, |o, _| {
        assert_eq!(titles(o), ["Welcome"]);
        assert_eq!(files(o)[3], "Sun.png");
        assert!(o.preview.as_ref().unwrap().looping);
    });
}

#[gpui::test]
fn a_name_somebody_gave_stays_and_an_item_that_left_takes_nothing(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "previewed", |o| files(o) == ["Sun.png"]);
    right_click(&mut cx, "schedule-item-0");
    cx.run_until_parked();
    click(&mut cx, "item-menu-edit");
    settle(&mut cx, &operator, "the dialog", |o| {
        o.dialog == Some(Dialog::Playlist)
    });
    cx.run_until_parked();
    cx.simulate_input("Announcements");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "named", |o| {
        o.dialog.is_none() && titles(o)[0] == "Announcements"
    });
    let ids: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    let moon = || MediaFile::Image("Moon.png".into());
    operator.update(&mut cx, |o, _| {
        o.want_media(moon(), MediaUse::Join(ids[0], SLIDE))
    });
    settle(&mut cx, &operator, "joined", |o| files(o).len() == 2);
    assert_eq!(
        operator.read_with(&cx, |o, _| titles(o))[0],
        "Announcements"
    );

    operator.update(&mut cx, |o, _| {
        o.want_media(moon(), MediaUse::Join(ids[2], SLIDE));
        o.remove_entry(ids[2]);
    });
    settle(&mut cx, &operator, "read", Operator::playlists_waiting);
    settle(&mut cx, &operator, "given up", |o| !o.playlists_waiting());
    assert_eq!(
        operator.read_with(&cx, |o, _| titles(o)),
        ["Announcements", "motion"]
    );
}

#[gpui::test]
fn a_go_live_that_was_left_does_not_hold_the_show(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_items(cx);
    a_loop(&mut cx, &operator, TO_ITS_END);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the first", on_slide(0));
    // Asked for before the song was saved again: Preview now shows another
    // version, and the old one never comes.
    operator.update(&mut cx, |o, _| {
        let id = sela::storage::Id([9; 16]);
        o.live_on_load = Some(sela::storage::Version { id, revision: 1 });
    });
    settle(&mut cx, &operator, "the video", on_slide(1));
}

/// A picture that joins an item makes none of its slides another one, though a
/// single picture gets another identity then.
#[gpui::test]
fn a_slide_goes_live_while_a_picture_joins_its_item(cx: &mut TestAppContext) {
    for (files_before, slide) in [(1, "schedule-slide-0-0"), (2, "schedule-slide-0-1")] {
        let (mut cx, operator, _dir) = three_items(&mut cx.clone());
        click(&mut cx, "live-output");
        settle(&mut cx, &operator, "output", connected);
        click(&mut cx, "Media");
        settle(&mut cx, &operator, "listed", |o| o.images.len() == 2);
        click(&mut cx, "schedule-item-0");
        settle(&mut cx, &operator, "shown", |o| files(o).len() == 1);
        if files_before == 2 {
            drag(&mut cx, "image-0", "schedule-item-0");
            settle(&mut cx, &operator, "joined", |o| files(o).len() == 2);
        }
        click(&mut cx, "schedule-arrow-0");
        settle(&mut cx, &operator, "read", |o| {
            o.request.is_none() && !o.playlists_waiting()
        });
        cx.run_until_parked();
        let chosen = operator.read_with(&cx, |o, _| files(o)[files_before - 1].clone());
        drag(&mut cx, "image-1", "schedule-item-0");
        settle(&mut cx, &operator, "the file is known", |o| {
            o.look_is_changing(o.schedule.entries()[0].id)
        });
        double_click(&mut cx, slide);
        operator.read_with(&cx, |o, _| assert_eq!(o.live_slide, None, "too early"));
        settle(&mut cx, &operator, "live", |o| o.live_slide.is_some());
        operator.read_with(&cx, |o, _| {
            let live = o.live.as_ref().unwrap();
            assert_eq!(live.slides.len(), files_before + 1);
            let shown = live.slides[o.live_slide.unwrap()].background.as_ref();
            assert!(format!("{shown:?}").contains(&chosen), "not {chosen}");
        });
    }
}

/// As after Ctrl+S: closing asks nothing.
fn saved(cx: &mut VisualTestContext, operator: &Entity<Operator>, dir: &tempfile::TempDir) {
    let file = dir.path().join("Sunday.selaschedule");
    cx.simulate_keystrokes("ctrl-s");
    cx.simulate_new_path_selection(move |_| Some(file));
    // A close waits for the settings too, which would hide what is tested.
    settle(cx, operator, "saved", |o| {
        !o.schedule.is_dirty() && o.settings_idle()
    });
}

fn quit(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    let closes = cx.update(|window, cx| operator.update(cx, |o, cx| o.may_close(window, cx)));
    assert!(!closes, "it waits for what is being stored");
}

/// Closed while its slides are being stored, Sela asks as for any change, and
/// Save keeps them.
#[gpui::test]
fn closing_waits_for_a_presentation_that_is_being_stored(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_items(cx);
    saved(&mut cx, &operator, &dir);
    click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("shift-down shift-down");
    right_click(&mut cx, "schedule-item-1");
    cx.run_until_parked();
    click(&mut cx, "item-menu-combine");
    operator.read_with(&cx, |o, _| {
        assert!(!o.schedule.is_dirty() && titles(o).len() == 3, "not stored");
    });
    quit(&mut cx, &operator);
    let end = Instant::now() + Duration::from_secs(10);
    let asks = |o: &Operator| o.dialog == Some(Dialog::Unsaved(crate::operator::Then::Quit));
    while !operator.read_with(&cx, |o, _| asks(o)) {
        assert!(Instant::now() < end, "asks");
        close_step(&mut cx, &operator, Duration::from_millis(100));
    }
    assert_eq!(operator.read_with(&cx, |o, _| titles(o).len()), 1);
    click(&mut cx, "dialog-save");
    while !cx.read(|cx| cx.windows().is_empty()) {
        assert!(Instant::now() < end, "closes");
        close_step(&mut cx, &operator, Duration::from_millis(100));
    }
    let file = sela::schedule_file::read(&dir.path().join("Sunday.selaschedule")).unwrap();
    assert_eq!(file.items.len(), 1);
    assert_eq!(file.items[0].song.sections.len(), 3);
}

/// So for a new presentation and for a file on its way into the Schedule.
#[gpui::test]
fn closing_waits_for_items_on_their_way_into_the_schedule(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_items(cx);
    let new = dir.path().join("Star.png");
    std::fs::write(&new, png(4, 3, [9, 9, 200, 255])).unwrap();
    let start: [&dyn Fn(&mut Operator); 3] = [
        &|o| o.want_media(MediaFile::Image("Sun.png".into()), MediaUse::Add(0)),
        &Operator::add_blank,
        &|o| o.take_media(vec![new.clone()], true),
    ];
    saved(&mut cx, &operator, &dir);
    // The later ones find a changed Schedule: the question comes after them too.
    for start in start {
        let count = operator.update(&mut cx, |o, _| {
            start(o);
            titles(o).len()
        });
        quit(&mut cx, &operator);
        assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
        let end = Instant::now() + Duration::from_secs(10);
        while !operator.read_with(&cx, |o, _| matches!(o.dialog, Some(Dialog::Unsaved(_)))) {
            assert!(Instant::now() < end, "asks");
            close_step(&mut cx, &operator, Duration::from_millis(100));
        }
        assert_eq!(operator.read_with(&cx, |o, _| titles(o).len()), count + 1);
        click(&mut cx, "dialog-cancel");
    }
}

/// A library that never answers does not keep Sela open.
#[gpui::test]
fn closing_waits_for_items_only_so_long(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_items(cx);
    saved(&mut cx, &operator, &dir);
    settle(&mut cx, &operator, "idle", |o| o.request.is_none());
    operator.update(&mut cx, |o, _| {
        o.request = Some(crate::operator::Request::BlankItem);
    });
    quit(&mut cx, &operator);
    let windows = |cx: &VisualTestContext| cx.read(|cx| cx.windows().len());
    cx.executor().advance_clock(Duration::from_secs(4));
    cx.run_until_parked();
    assert_eq!(windows(&cx), 1);
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    assert_eq!(windows(&cx), 0);
}

/// A song with a slide for each of `parts`, timed so, in Preview; the output is on.
fn words(cx: &mut TestAppContext, parts: &[(&str, Option<Timing>)], looping: bool) -> Open {
    words_over(cx, parts, looping, |_| None)
}

fn words_over(
    cx: &mut TestAppContext,
    parts: &[(&str, Option<Timing>)],
    looping: bool,
    behind: impl FnOnce(&std::path::Path) -> Option<sela::background::Background>,
) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let (library, _) = library_with_video_song(&dir);
    let mut song = super::video_assets::song("Announcements", None, behind(dir.path()));
    let first = song.sections[0].clone();
    song.looping = looping;
    song.sections = parts
        .iter()
        .map(|(words, timing)| {
            let mut section = first.clone();
            section.id = sela::arrangement::SectionId::allocate();
            section.lyrics = (*words).into();
            section.format.timing = *timing;
            section
        })
        .collect();
    let mut repository = sela::storage::Repository::open(&library).unwrap();
    repository.save_song(None, song).unwrap();
    drop(repository);
    let (mut cx, operator) = open_with(cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    super::video_playback::preview(&mut cx, &operator, "Announcements");
    (cx, operator, dir)
}

/// What is on screen stays there for `wait`.
fn stays(cx: &mut VisualTestContext, operator: &Entity<Operator>, index: usize, wait: u64) {
    let sent = operator.read_with(cx, |o, _| o.request_generation);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(wait) {
        operator.update(cx, |o, cx| o.poll(cx));
        assert!(operator.read_with(cx, |o, _| on_slide(index)(o)));
        std::thread::sleep(Duration::from_millis(5));
    }
    let now = operator.read_with(cx, |o, _| o.request_generation);
    assert_eq!(now, sent, "sent again for nothing");
}

#[gpui::test]
fn slides_with_words_go_on_by_themselves_and_round_again(cx: &mut TestAppContext) {
    let parts = [
        ("One", timed(Advance::Fixed, 1000)),
        ("Two", timed(Advance::Automatic, 0)),
    ];
    let (mut cx, operator, _dir) = words(cx, &parts, true);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the first", on_slide(0));
    settle(&mut cx, &operator, "the second", on_slide(1));
    settle(&mut cx, &operator, "the first again", on_slide(0));
}

/// Loop Slide: only this one is shown until the operator goes on, with all the
/// words it has.
#[gpui::test]
fn a_slide_that_loops_comes_again_instead_of_the_next(cx: &mut TestAppContext) {
    let long = vec!["Many lines"; sela::slides::PAGE_LINES + 1].join("\n");
    let parts = [
        (long.as_str(), Timing::new(Advance::Fixed, 1000, true)),
        ("Two", Timing::new(Advance::Fixed, 1000, true)),
        ("Three", Timing::new(Advance::Click, 0, true)),
        ("Four", None),
    ];
    let (mut cx, operator, _dir) = words(cx, &parts, false);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the first page", on_slide(0));
    settle(&mut cx, &operator, "the rest of its words", on_slide(1));
    settle(&mut cx, &operator, "the first page again", on_slide(0));
    for (index, name) in [(2, "the second"), (3, "the third")] {
        operator.update(&mut cx, |o, _| o.send_from_start(index));
        settle(&mut cx, &operator, name, on_slide(index));
        stays(&mut cx, &operator, index, 1300);
    }
    // The operator still goes on.
    click(&mut cx, "live-next");
    settle(&mut cx, &operator, "the last", on_slide(4));
}

/// A video on it begins again, after the delay when it has one.
#[gpui::test]
fn the_video_of_a_slide_that_loops_plays_again(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    let (mut cx, operator, _dir) = three_items(cx);
    combine(&mut cx, &operator);
    click(&mut cx, "playlist-slide-1");
    cx.run_until_parked();
    click(&mut cx, "playlist-advance");
    cx.run_until_parked();
    click(&mut cx, TO_ITS_END);
    cx.run_until_parked();
    click(&mut cx, "playlist-longer");
    cx.run_until_parked();
    click(&mut cx, "playlist-loop-slide");
    cx.run_until_parked();
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "saved", |o| {
        let looped = Timing::new(Advance::Automatic, 1000, true);
        o.dialog.is_none() && slides(o)[1].1 == looped
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "preview-slide-1");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the video", on_slide(1));
    end_of_video(&mut cx, &operator);
    settle(&mut cx, &operator, "it ends", |o| {
        media_state(o) == Some(PlayState::Ended)
    });
    settle(&mut cx, &operator, "it plays again", |o| {
        on_slide(1)(o) && media_state(o) == Some(PlayState::Playing)
    });
}

/// The renderer keeps a video that ended when its slide comes again.
#[gpui::test]
fn the_video_behind_words_that_loop_plays_again(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    let parts = [("One", Timing::new(Advance::Automatic, 1000, true))];
    let (mut cx, operator, _dir) = words_over(cx, &parts, false, |profile| {
        let video = sela::videos::video_ref(profile, "motion.mp4").unwrap();
        Some(sela::background::Background::video(video))
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the slide", on_slide(0));
    end_of_video(&mut cx, &operator);
    for (name, state) in [("over", PlayState::Ended), ("again", PlayState::Playing)] {
        settle(&mut cx, &operator, name, |o| media_state(o) == Some(state));
    }
}

/// A fixed time does not wait for the end: the video begins again with the first
/// page of the slide. One that repeats behind the words plays on.
#[gpui::test]
fn a_loop_of_a_fixed_time_starts_a_video_that_does_not_repeat(cx: &mut TestAppContext) {
    let long = vec!["Many lines"; sela::slides::PAGE_LINES + 1].join("\n");
    let parts = [(long.as_str(), Timing::new(Advance::Fixed, 1000, true))];
    for repeats in [false, true] {
        let (mut cx, operator, _dir) = words_over(cx, &parts, false, |profile| {
            let video = sela::videos::video_ref(profile, "motion.mp4").unwrap();
            let mut behind = sela::background::Background::video(video);
            if let sela::background::Fill::Video { repeat, .. } = &mut behind.fill {
                *repeat = repeats;
            }
            Some(behind)
        });
        click(&mut cx, "go-live");
        settle(&mut cx, &operator, "the first page", on_slide(0));
        let again = std::cell::Cell::new(false);
        for (name, page) in [("the second", 1), ("the first again", 0)] {
            settle(&mut cx, &operator, name, |o| {
                let sent = o.output.as_ref().unwrap().media_pending();
                again.set(again.get() || sent == Some(MediaAction::Restart));
                on_slide(page)(o)
            });
        }
        assert_eq!(again.get(), !repeats, "repeats: {repeats}");
    }
}

/// Two slides over one video, each until it ends; then the pages of one that
/// loops without a time, which nobody could read.
#[gpui::test]
fn each_slide_over_the_same_video_waits_for_its_end(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    let long = vec!["Many lines"; sela::slides::PAGE_LINES + 1].join("\n");
    let end = timed(Advance::Automatic, 0);
    let looped = Timing::new(Advance::Automatic, 0, true);
    let parts = [("One", end), ("Two", end), (long.as_str(), looped)];
    let (mut cx, operator, _dir) = words_over(cx, &parts, false, |profile| {
        let video = sela::videos::video_ref(profile, "motion.mp4").unwrap();
        Some(sela::background::Background::video(video))
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the first", on_slide(0));
    end_of_video(&mut cx, &operator);
    settle(&mut cx, &operator, "the second, from its start", |o| {
        on_slide(1)(o) && media_state(o) == Some(PlayState::Playing)
    });
    end_of_video(&mut cx, &operator);
    settle(&mut cx, &operator, "the one that loops", on_slide(2));
    stays(&mut cx, &operator, 2, 1500);
}

/// Only a slide that shows nothing without its file is passed over.
#[gpui::test]
fn words_over_a_lost_picture_keep_their_time(cx: &mut TestAppContext) {
    let time = timed(Advance::Fixed, 60_000);
    let (mut cx, operator, _dir) =
        words_over(cx, &[("One", time), ("Two", time)], true, |profile| {
            let images = sela::images::images_dir(profile);
            std::fs::create_dir_all(&images).unwrap();
            let file = images.join("Sun.png");
            std::fs::write(&file, png(4, 3, [200, 9, 9, 255])).unwrap();
            let image = sela::images::image_ref(profile, "Sun.png").unwrap();
            std::fs::remove_file(file).unwrap();
            Some(sela::background::Background::image(image))
        });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "asked or live", |o| {
        o.dialog.is_some() || on_slide(0)(o)
    });
    if operator.read_with(&cx, |o, _| o.dialog.is_some()) {
        cx.run_until_parked();
        click(&mut cx, "dialog-confirm");
    }
    settle(&mut cx, &operator, "the first", on_slide(0));
    stays(&mut cx, &operator, 0, 1500);
}

/// The last slide keeps the ended video, or opens one of its own: nothing plays
/// again that nobody waited for, and the one before does not begin meanwhile.
#[gpui::test]
fn only_a_video_that_goes_on_begins_again(cx: &mut TestAppContext) {
    let end = timed(Advance::Automatic, 0);
    let time = timed(Advance::Fixed, 1000);
    for (name, timing) in [
        ("another part", end),
        ("a fixed time", time),
        ("beside", end),
    ] {
        let mut one = cx.clone();
        let (mut cx, operator, dir) = words(&mut one, &[("One", timing), ("Two", None)], false);
        let video = sela::videos::video_ref(dir.path(), "motion.mp4").unwrap();
        operator.update(&mut cx, |o, _| {
            let item = o.preview.as_mut().unwrap();
            let mut slides = item.slides.to_vec();
            for (at, slide) in slides.iter_mut().enumerate() {
                if name == "beside" {
                    let frame = sela::element::Frame {
                        left: 0,
                        top: 0,
                        width: 640,
                        height: 360,
                    };
                    slide.elements.list = vec![sela::element::Element::film(video.clone(), frame)];
                    continue;
                }
                let mut behind = sela::background::Background::video(video.clone());
                if let Fill::Video { repeat, clip, .. } = &mut behind.fill {
                    *repeat = false;
                    clip.start = if name == "another part" && at == 1 {
                        5000
                    } else {
                        0
                    };
                }
                slide.background = Some(behind);
            }
            item.slides = slides.into();
        });
        click(&mut cx, "go-live");
        settle(&mut cx, &operator, "the first", on_slide(0));
        end_of_video(&mut cx, &operator);
        let start = Instant::now();
        while !operator.read_with(&cx, |o, _| on_slide(1)(o))
            || start.elapsed() < Duration::from_millis(1500)
        {
            assert!(start.elapsed() < Duration::from_secs(10), "{name}");
            operator.update(&mut cx, |o, cx| o.poll(cx));
            operator.read_with(&cx, |o, _| {
                let pending = o.output.as_ref().unwrap().media_pending();
                assert_ne!(pending, Some(MediaAction::Restart), "{name}");
            });
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// Its video goes on by itself, so there is nothing to send again.
#[gpui::test]
fn a_loop_over_a_video_that_repeats_is_not_sent_again(cx: &mut TestAppContext) {
    let parts = [("One", Timing::new(Advance::Fixed, 1000, true))];
    let (mut cx, operator, _dir) = words_over(cx, &parts, false, |profile| {
        let video = sela::videos::video_ref(profile, "motion.mp4").unwrap();
        let mut behind = sela::background::Background::video(video);
        if let Fill::Video { repeat, .. } = &mut behind.fill {
            *repeat = true;
        }
        Some(behind)
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the slide", on_slide(0));
    stays(&mut cx, &operator, 0, 2500);
}

/// Next before the delay is over: the slide waits for the end, not for nothing.
#[gpui::test]
fn next_to_a_slide_that_waits_for_the_end_begins_the_video(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    let end = timed(Advance::Automatic, 60_000);
    let parts = [("One", end), ("Two", end)];
    let (mut cx, operator, _dir) = words_over(cx, &parts, false, |profile| {
        let video = sela::videos::video_ref(profile, "motion.mp4").unwrap();
        Some(sela::background::Background::video(video))
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the first", on_slide(0));
    end_of_video(&mut cx, &operator);
    settle(&mut cx, &operator, "over", |o| {
        media_state(o) == Some(PlayState::Ended)
    });
    click(&mut cx, "live-next");
    settle(&mut cx, &operator, "from its start", |o| {
        on_slide(1)(o) && media_state(o) == Some(PlayState::Playing)
    });
}
