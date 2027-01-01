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

/// New…, words, OK; then Edit… from the menu of its row; then on the Schedule.
#[gpui::test]
fn a_presentation_is_made_edited_and_shown(cx: &mut TestAppContext) {
    use super::item_edit::{OK, editor_closes, press, retitle};
    use sela::element::{Role as Holds, SlideKind};
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = open(cx, &dir);
    click(&mut cx, "presentation-new");
    let (mut editor_cx, view) = opened_editor(&mut cx, &[], |(_, _, busy)| !busy);
    editor_cx.update(|w, _| w.activate_window());
    editor_cx.run_until_parked();
    editor_cx.simulate_input("Welcome");
    editor_cx.simulate_keystrokes("ctrl-enter");
    editor_cx.run_until_parked();
    editor_cx.simulate_input("News");
    retitle(&mut editor_cx, &view, "Notices");
    editor_cx.run_until_parked();
    assert_eq!(
        editor_cx.window_title().as_deref(),
        Some("Presentation Editor - Notices")
    );
    press(&mut editor_cx, &view, OK);
    editor_closes(&mut cx, 0);
    settle(&mut cx, &operator, "listed", |o| {
        o.presentation_titles() == ["Notices"]
    });
    operator.read_with(&cx, |o, _| assert_eq!(o.catalog.len(), 1, "no song"));

    click(&mut cx, "presentation-0");
    click(&mut cx, "add-to-schedule");
    settle(&mut cx, &operator, "on the Schedule", |o| {
        entry_titles(o) == ["Notices"]
    });
    right_click(&mut cx, "presentation-0");
    assert!(cx.debug_bounds("presentation-menu").is_some());
    let first = operator.read_with(&cx, |o, _| o.selected_song.unwrap());
    let before = editor_windows(&cx);
    click(&mut cx, "presentation-menu-edit");
    let (mut editor_cx, view) = opened_editor(&mut cx, &before, |(version, _, busy)| {
        !busy && version.is_some()
    });
    view.read_with(&editor_cx, |v, cx| {
        let song = v.probe(cx).1;
        let elements = &song.sections[0].elements;
        assert_eq!(elements.kind, Some(SlideKind::Title));
        assert_eq!(elements.holding(Holds::Title).unwrap().words, "Welcome");
    });
    retitle(&mut editor_cx, &view, "Sunday notices");
    press(&mut editor_cx, &view, OK);
    editor_closes(&mut cx, 0);
    settle(&mut cx, &operator, "renamed", |o| {
        o.presentation_titles() == ["Sunday notices"]
    });
    // What is selected is the new one, and Preview has it.
    settle(&mut cx, &operator, "preview", |o| {
        let new = |v: sela::storage::Version| v.id == first.id && v.revision == 2;
        o.preview
            .as_ref()
            .is_some_and(|p| p.resolved.is_some() && new(p.version))
    });
    // Asked while the list is still to be read, it answers for the new list.
    operator.update(&mut cx, |o, _| {
        o.presentations.mark_stale();
        o.begin_update_scan();
        assert!(o.view.scan_wanted);
        o.view.scan_wanted = false;
    });
    // The Schedule has the old one until it is told.
    right_click(&mut cx, "presentation-0");
    click(&mut cx, "presentation-menu-update");
    settle(&mut cx, &operator, "review", |o| {
        o.dialog == Some(Dialog::UpdateItems)
    });
    operator.read_with(&cx, |o, _| assert_eq!(entry_titles(o), ["Notices"]));
    cx.run_until_parked();
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "updated", |o| {
        entry_titles(o) == ["Sunday notices"]
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "connected", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    // The performers read its words, which are in a text box.
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.stage_panel().current, "Welcome");
    });
    // It keeps its place while a song is live, as one of pictures does.
    cx.simulate_keystrokes("right");
    let news = |o: &Operator| o.on_screen() == Some("Sunday notices · Slide 2");
    settle(&mut cx, &operator, "the second", news);
    click(&mut cx, "Songs");
    double_click(&mut cx, "song-0");
    settle(&mut cx, &operator, "the song", |o| {
        o.on_screen()
            .is_some_and(|shown| shown.starts_with("Signal"))
    });
    cx.run_until_parked();
    click(&mut cx, "live-go-back");
    settle(&mut cx, &operator, "back", news);
}

/// The words of a written slide are in its text boxes. Every place that shows or
/// says the words of a slide has them, and the keys work as soon as an editor
/// is open.
#[gpui::test]
fn written_slides_are_read_and_edited_like_any_other(cx: &mut TestAppContext) {
    use super::item_edit::editor_closes;
    use sela::element::{Elements, Role as Holds, SlideKind};
    let dir = tempfile::tempdir().unwrap();
    let library = library_with_song(&dir);
    let kinds = [
        Some(SlideKind::Title),
        Some(SlideKind::Content),
        Some(SlideKind::Blank),
        None,
    ];
    let mut repo = sela::storage::Repository::open(&library).unwrap();
    for (at, kind) in kinds.into_iter().enumerate() {
        let mut song = crate::song_library::blank_presentation();
        song.title = format!("{at}");
        song.sections[0].elements = kind.map(Elements::of_kind).unwrap_or_default();
        song.sections[0].background = Some(sela::background::Background::image(
            sela::background::ImageRef {
                name: "a.png".into(),
                sha256: [1; 32],
            },
        ));
        if let Some(content) = song.sections[0].elements.holding_mut(Holds::Content) {
            content.words = "Lunch\nat noon".into();
        }
        repo.save_presentation(song).unwrap();
    }
    drop(repo);
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(&mut cx, &operator, "the list", |o| {
        o.presentation_titles() == ["0", "1", "2", "3"]
    });
    click(&mut cx, "Presentations");
    let rows = [
        "presentation-0",
        "presentation-1",
        "presentation-2",
        "presentation-3",
    ];
    let items = [
        "schedule-item-0",
        "schedule-item-1",
        "schedule-item-2",
        "schedule-item-3",
    ];
    for (at, kind) in kinds.into_iter().enumerate() {
        click(&mut cx, rows[at]);
        settle(&mut cx, &operator, "preview", |o| {
            o.preview
                .as_ref()
                .is_some_and(|p| p.title == format!("{at}"))
        });
        // Only one of pictures has its list of slides for an editor.
        operator.read_with(&cx, |o, _| {
            let item = o.preview.as_ref().unwrap();
            assert_eq!(item.is_deck(), kind.is_none(), "{kind:?}");
            assert!(item.is_presentation());
        });
        for of_schedule in [false, true] {
            let before = editor_windows(&cx);
            if of_schedule {
                click(&mut cx, "add-to-schedule");
                settle(&mut cx, &operator, "added", |o| {
                    o.schedule.entries().len() == at + 1
                });
                cx.run_until_parked();
                if kind.is_none() {
                    continue;
                }
                right_click(&mut cx, items[at]);
                click(&mut cx, "item-menu-edit");
                settle(&mut cx, &operator, "opened", |o| {
                    o.item_edits.wanted.is_none()
                });
            } else {
                click(&mut cx, "presentation-edit");
            }
            let (mut editor_cx, view) = opened_editor(&mut cx, &before, |(version, _, busy)| {
                !busy && version.is_some()
            });
            editor_cx.update(|w, _| w.activate_window());
            editor_cx.run_until_parked();
            editor_cx.simulate_keystrokes("ctrl-enter");
            editor_cx.run_until_parked();
            view.read_with(&editor_cx, |v, cx| {
                let slides = v.probe(cx).1.sections.len();
                assert_eq!(slides, 2, "{kind:?}, in the Schedule: {of_schedule}");
            });
            editor_cx.simulate_keystrokes("ctrl-z");
            editor_cx.update(|w, _| w.remove_window());
            editor_closes(&mut cx, 0);
        }
    }

    click(&mut cx, rows[1]);
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    assert!(cx.debug_bounds("presentation-menu").is_some());
    cx.simulate_keystrokes("escape");
    click(&mut cx, items[1]);
    settle(&mut cx, &operator, "the item", |o| {
        o.preview
            .as_ref()
            .is_some_and(|p| p.entry.is_some() && p.title == "1")
    });
    click(&mut cx, "preview-view-text");
    cx.run_until_parked();
    let row = cx.debug_bounds("text-row-0").unwrap();
    assert!(row.size.height > px(60.), "two lines: {row:?}");
}

/// M4-01b: the theme in a presentation shows whatever the library's default is,
/// until the operator gives the presentation or its item another.
#[gpui::test]
fn another_theme_takes_the_place_of_the_one_in_a_presentation(cx: &mut TestAppContext) {
    use sela::theme::{Kind, Theme};
    let dir = tempfile::tempdir().unwrap();
    let library = library_with_song(&dir);
    let colored = |name: &str, color| Theme {
        kind: Kind::Presentation,
        background: Some(sela::background::Background::color(color)),
        ..Theme::new(name)
    };
    let [advent, church] = [
        colored("Advent", [0, 0, 200]),
        colored("Church", [200, 0, 0]),
    ];
    let mut repo = sela::storage::Repository::open(&library).unwrap();
    let mut song = crate::song_library::blank_presentation();
    song.title = "Notices".into();
    let song = sela::look::with_own_theme(&song, &church);
    let stored = repo.save_presentation(song).unwrap();
    repo.save_theme(&advent).unwrap();
    repo.save_theme(&church).unwrap();
    repo.set_default_theme(Kind::Presentation, Some(advent.id))
        .unwrap();
    drop(repo);
    let (mut cx, operator, _) = with_library(cx, Some(library.clone()), "apply");
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(&mut cx, &operator, "the list", |o| {
        o.presentation_titles() == ["Notices"] && o.themes.loaded
    });
    let background = |o: &Operator| o.preview.as_ref()?.slides[0].background.clone();
    let shows = |theme: &Theme| {
        let wanted = theme.background.clone();
        move |o: &Operator| background(o) == wanted
    };
    click(&mut cx, "Presentations");
    click(&mut cx, "presentation-0");
    settle(&mut cx, &operator, "its own", shows(&church));
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.theme_label().as_deref(), Some("Theme: Church"));
        assert!(o.theme_notes().is_empty());
    });

    // On an item, which leaves the library's as it is.
    operator.update(&mut cx, |o, cx| {
        o.add_entry(usize::MAX, stored, "Notices".into());
        cx.notify();
    });
    cx.run_until_parked();
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "the item", |o| {
        shows(&church)(o) && o.preview.as_ref().unwrap().entry.is_some()
    });
    click(&mut cx, "Themes");
    click(&mut cx, "theme-kind-presentations");
    click(&mut cx, "theme-1");
    click(&mut cx, "theme-apply-item");
    settle(&mut cx, &operator, "on the item", shows(&advent));
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.theme_label().as_deref(), Some("Theme: Advent"));
        assert!(!o.playlists_waiting());
    });

    // On the presentation itself.
    click(&mut cx, "Presentations");
    click(&mut cx, "presentation-0");
    settle(&mut cx, &operator, "still its own", |o| {
        shows(&church)(o) && o.preview.as_ref().unwrap().entry.is_none()
    });
    click(&mut cx, "Themes");
    click(&mut cx, "theme-1");
    operator.update_in(&mut cx, |o, w, cx| o.probe_apply_to_song(w, cx));
    settle(&mut cx, &operator, "in its place", |o| {
        let shown = o.preview.as_ref().unwrap();
        shows(&advent)(o) && shown.version.revision == 2 && !shown.tried
    });
}

#[gpui::test]
fn a_blank_presentation_in_the_schedule_keeps_the_theme_it_began_with(cx: &mut TestAppContext) {
    use sela::theme::{Kind, Theme};
    let dir = tempfile::tempdir().unwrap();
    let library = library_with_song(&dir);
    let advent = Theme {
        kind: Kind::Presentation,
        background: Some(sela::background::Background::color([0, 0, 200])),
        ..Theme::new("Advent")
    };
    let mut repo = sela::storage::Repository::open(&library).unwrap();
    repo.save_theme(&advent).unwrap();
    repo.set_default_theme(Kind::Presentation, Some(advent.id))
        .unwrap();
    drop(repo);
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    settle(&mut cx, &operator, "themes", |o| o.themes.loaded);
    operator.update(&mut cx, |o, _| o.add_blank());
    settle(&mut cx, &operator, "the item", |o| {
        let shown = o.preview.as_ref().filter(|p| p.entry.is_some());
        shown.is_some_and(|p| p.own_theme.as_ref().is_some_and(|t| t.id == advent.id))
    });
}

/// Its editor could not store them any more, and an item would be said to have a
/// theme that it does not show.
#[gpui::test]
fn words_nobody_stored_hold_back_another_theme_for_a_presentation(cx: &mut TestAppContext) {
    use crate::tests::item_edit::{OK, edit, editor_closes, press, retitle};
    use sela::theme::{Kind, Theme};
    let dir = tempfile::tempdir().unwrap();
    let library = library_with_song(&dir);
    let [advent, church] = ["Advent", "Church"].map(|name| Theme {
        kind: Kind::Presentation,
        background: Some(sela::background::Background::color([0, 0, 200])),
        ..Theme::new(name)
    });
    let mut repo = sela::storage::Repository::open(&library).unwrap();
    let mut song = crate::song_library::blank_presentation();
    song.title = "Notices".into();
    let stored = repo
        .save_presentation(sela::look::with_own_theme(&song, &church))
        .unwrap();
    repo.save_theme(&advent).unwrap();
    drop(repo);
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1600.), px(1000.)));
    settle(&mut cx, &operator, "the list", |o| {
        o.presentation_titles() == ["Notices"] && o.themes.loaded
    });
    operator.update(&mut cx, |o, cx| {
        o.add_entry(usize::MAX, stored, "Notices".into());
        cx.notify();
    });
    cx.run_until_parked();
    let label = |o: &Operator| o.theme_label().unwrap_or_default();
    let said = |o: &Operator| o.themes.message.clone().unwrap().0;

    // The item.
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "the item", |o| {
        o.preview.as_ref().is_some_and(|p| p.entry.is_some()) && o.request.is_none()
    });
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    retitle(&mut editor_cx, &editor, "Typed");
    click(&mut cx, "Themes");
    operator.update(&mut cx, |o, _| o.themes.selected = advent.id);
    click(&mut cx, "theme-apply-item");
    operator.read_with(&cx, |o, _| {
        assert_eq!(said(o), "Save or discard in the Schedule Editor first");
        assert!(!o.playlists_waiting());
        assert_eq!(label(o), "Theme: Church");
    });
    press(&mut editor_cx, &editor, OK);
    editor_closes(&mut cx, 0);
    click(&mut cx, "theme-apply-item");
    settle(&mut cx, &operator, "its theme", |o| {
        label(o) == "Theme: Advent"
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.schedule.entries()[0].name(), "Typed");
    });

    // The presentation of the library.
    click(&mut cx, "Presentations");
    click(&mut cx, "presentation-0");
    settle(&mut cx, &operator, "the presentation", |o| {
        o.preview.as_ref().is_some_and(|p| p.entry.is_none()) && o.request.is_none()
    });
    let before = editor_windows(&cx);
    operator.update(&mut cx, |o, cx| o.edit_presentation(cx));
    let (mut editor_cx, editor) = opened_editor(&mut cx, &before, |(version, _, busy)| {
        version.is_some() && !busy
    });
    retitle(&mut editor_cx, &editor, "Typed too");
    operator.update_in(&mut cx, |o, window, cx| o.probe_apply_to_song(window, cx));
    operator.read_with(&cx, |o, _| {
        assert_eq!(said(o), "Save or discard in the Presentation Editor first");
    });
    press(&mut editor_cx, &editor, 1);
    settle_editor(&mut editor_cx, &editor, |(version, _, busy)| {
        !busy && version.is_some_and(|v| v.revision == 2)
    });
    settle(&mut cx, &operator, "the new title", |o| {
        o.presentation_titles() == ["Typed too"] && o.request.is_none()
    });
    // Nothing is left to store in it, so it makes way; so does one that still
    // reads the revision before.
    operator.update(&mut cx, |o, cx| o.edit_presentation(cx));
    assert_eq!(editor_windows(&cx).len(), 2);
    operator.update_in(&mut cx, |o, window, cx| o.probe_apply_to_song(window, cx));
    assert_eq!(editor_windows(&cx).len(), 0);
    // While that is being stored nothing else is, and no editor closes for it.
    operator.update(&mut cx, |o, cx| o.edit_presentation(cx));
    operator.update_in(&mut cx, |o, window, cx| o.probe_apply_to_song(window, cx));
    assert_eq!(editor_windows(&cx).len(), 1);
    operator.read_with(&cx, |o, _| {
        assert!(said(o).starts_with("A theme change is still running"));
    });
    settle(&mut cx, &operator, "the theme", |o| {
        label(o) == "Theme: Advent"
    });
}
