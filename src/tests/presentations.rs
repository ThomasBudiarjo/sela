//! M4-06 in the real Operator: the Presentations tab, the import dialog with a
//! stand-in for PowerPoint, Preview, Go Live and the Schedule. The export,
//! copy and storage threads are real.
use super::*;
use crate::operator::Dialog;
use sela::import::powerpoint::{Error, Export, Slide};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

fn png(color: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(32, 18, image::Rgba([color, 40, 90, 255]))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

/// `count` slides; the second one, if any, is hidden and the first animated.
fn deck(count: usize) -> impl Fn(&Path, &Path, &AtomicBool) -> Result<Export, Error> {
    move |_, out, _| {
        let slides = (1..=count)
            .map(|index| {
                let file = out.join(format!("slide-{index:04}.png"));
                std::fs::write(&file, png(index as u8)).unwrap();
                Slide {
                    index,
                    file,
                    hidden: index == 2,
                    effects: u32::from(index == 1),
                    media: 0,
                }
            })
            .collect();
        Ok(Export {
            size: (960, 540),
            slides,
        })
    }
}

fn open(cx: &mut TestAppContext, dir: &tempfile::TempDir) -> (VisualTestContext, Entity<Operator>) {
    let library = library_with_song(dir);
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    click(&mut cx, "Presentations");
    (cx, operator)
}

fn begin(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    export: impl Fn(&Path, &Path, &AtomicBool) -> Result<Export, Error> + Send + Sync + 'static,
) {
    operator.update(cx, |o, _| {
        o.fake_presentation_export(Arc::new(export));
        o.start_presentation("Sunday Notices.pptx".into());
    });
    cx.run_until_parked();
}

/// Leaves the schedule with unsaved changes.
fn add_song_from_songs(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    click(cx, "Songs");
    add_song(cx, operator, "Signal Hymn");
    click(cx, "Presentations");
}

fn status(cx: &VisualTestContext, operator: &Entity<Operator>) -> bool {
    operator.read_with(cx, |o, _| o.presentation_reviewing())
}

/// The review of a three-slide deck with one hidden slide, then Import.
fn import(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    begin(cx, operator, deck(3));
    settle(cx, operator, "review", |o| o.presentation_reviewing());
    cx.run_until_parked();
    click(cx, "dialog-confirm");
    settle(cx, operator, "saved", |o| {
        o.presentation_finished() && o.presentation_titles().len() == 1
    });
    cx.run_until_parked();
    click(cx, "dialog-cancel");
}

#[gpui::test]
fn an_imported_deck_is_listed_previewed_and_goes_live_without_touching_songs(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    assert!(cx.debug_bounds("import-presentation").is_some());
    import(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert_eq!(o.presentation_titles(), ["Sunday Notices"]);
        assert_eq!(o.catalog.len(), 1, "the Songs list keeps its one song");
    });
    settle(&mut cx, &operator, "preview", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.title == "Sunday Notices" && p.slides.len() == 2)
    });
    assert!(cx.debug_bounds("presentation-0").is_some());
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "connected", connected);
    double_click(&mut cx, "presentation-0");
    settle(&mut cx, &operator, "live", |o| {
        o.on_screen() == Some("Sunday Notices · Slide 1")
    });
    cx.simulate_keystrokes("right");
    settle(&mut cx, &operator, "next slide", |o| {
        o.on_screen() == Some("Sunday Notices · Slide 2")
    });
}

#[gpui::test]
fn a_selected_deck_is_added_to_the_schedule_and_deleted_from_the_tab(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    import(&mut cx, &operator);
    click(&mut cx, "presentation-0");
    click(&mut cx, "add-to-schedule");
    operator.read_with(&cx, |o, _| {
        let entries = o.schedule.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Sunday Notices");
    });
    click(&mut cx, "delete-presentation");
    operator.read_with(&cx, |o, _| {
        assert!(matches!(o.dialog, Some(Dialog::DeleteSong(_))));
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "deleted", |o| {
        o.presentation_titles().is_empty()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.schedule.entries().len(), 1, "the schedule keeps its item");
    });
}

#[gpui::test]
fn cancel_at_the_review_saves_nothing_and_copies_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    begin(&mut cx, &operator, deck(3));
    settle(&mut cx, &operator, "review", |o| o.presentation_reviewing());
    assert!(status(&cx, &operator));
    cx.run_until_parked();
    click(&mut cx, "dialog-cancel");
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert!(!o.presentation_importing());
        assert!(o.presentation_titles().is_empty());
    });
    let images = dir.path().join("Resources").join("Images");
    assert!(!images.exists() || std::fs::read_dir(images).unwrap().next().is_none());
}

#[gpui::test]
fn a_failed_export_says_why_and_ok_closes_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    begin(&mut cx, &operator, |_, _, _| Err(Error::PasswordProtected));
    settle(&mut cx, &operator, "failure", |o| {
        o.presentation_failure().is_some()
    });
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.presentation_failure(),
            Some("This presentation is password protected")
        );
    });
    assert!(
        cx.debug_bounds("dialog-confirm").is_none(),
        "only OK is left"
    );
    click(&mut cx, "dialog-cancel");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert!(!o.presentation_importing());
    });
}

#[gpui::test]
fn an_import_finding_another_dialog_open_stops_instead_of_waiting_unseen(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    operator.update(&mut cx, |o, _| {
        o.show_dialog_later(Dialog::FileError);
    });
    begin(&mut cx, &operator, deck(3));
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::FileError));
        assert!(!o.presentation_importing());
    });
}

#[gpui::test]
fn a_cancel_while_the_slides_copy_saves_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    begin(&mut cx, &operator, deck(3));
    settle(&mut cx, &operator, "review", |o| o.presentation_reviewing());
    cx.run_until_parked();
    operator.update(&mut cx, |o, _| {
        o.confirm_presentation();
        o.cancel_presentation();
    });
    for _ in 0..20 {
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert!(o.presentation_titles().is_empty());
        assert!(!o.presentation_importing());
    });
}

#[gpui::test]
fn quit_waits_for_a_running_import_and_keeps_its_dialog(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    add_song_from_songs(&mut cx, &operator);
    begin(&mut cx, &operator, deck(3));
    settle(&mut cx, &operator, "review", |o| o.presentation_reviewing());
    cx.run_until_parked();
    let closed = operator.update_in(&mut cx, |o, window, cx| o.may_close(window, cx));
    assert!(!closed);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Presentation), "no Unsaved over it");
        assert!(o.presentation_importing());
        assert!(o.dialog_message.is_some());
    });
}

#[gpui::test]
fn a_save_reply_after_a_cancel_leaves_the_selection_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    let stray = sela::storage::Version {
        id: sela::storage::Id([9; 16]),
        revision: 1,
    };
    let selected = operator.read_with(&cx, |o, _| o.selected_song);
    operator.update(&mut cx, |o, _| {
        o.presentation_saved(Ok(sela::storage::Reply::Saved(stray)));
    });
    operator.read_with(&cx, |o, _| assert_eq!(o.selected_song, selected));
}

#[gpui::test]
fn no_deck_means_add_and_delete_do_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    click(&mut cx, "add-to-schedule");
    click(&mut cx, "delete-presentation");
    operator.read_with(&cx, |o, _| {
        assert!(o.schedule.entries().is_empty());
        assert_eq!(o.dialog, None);
    });
}

#[gpui::test]
fn show_keys_never_reach_the_audience_while_the_import_dialog_is_open(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    begin(&mut cx, &operator, deck(3));
    settle(&mut cx, &operator, "review", |o| o.presentation_reviewing());
    cx.run_until_parked();
    cx.simulate_keystrokes("b");
    operator.read_with(&cx, |o, _| assert!(!o.masks.is_on(Mask::Black)));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert!(!o.presentation_importing(), "Esc is Cancel");
    });
}

/// Add Item › Browse For PowerPoint File…: listed as ever, and in the Schedule.
#[gpui::test]
fn a_deck_chosen_for_the_schedule_is_its_last_item(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    import(&mut cx, &operator);
    assert!(operator.read_with(&cx, |o, _| o.schedule.entries().is_empty()));
    operator.update(&mut cx, |o, cx| {
        o.fake_presentation_export(Arc::new(deck(3)));
        o.prompt_presentation(true, cx);
    });
    cx.simulate_path_prompt_response(|_| Some(vec!["Sunday Notices.pptx".into()]));
    settle(&mut cx, &operator, "review", |o| o.presentation_reviewing());
    cx.run_until_parked();
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "added", |o| {
        !o.schedule.entries().is_empty()
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| entry_titles(o)),
        ["Sunday Notices"]
    );
}
