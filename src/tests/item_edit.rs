//! Changes to items of the Schedule that the library never sees (M1-09a).
use super::*;
use crate::operator::Dialog;
use crate::song_library::Library;
use gpui::EntityInputHandler as _;

type Open = (VisualTestContext, Entity<Operator>, tempfile::TempDir);

/// Hymn, hymn again and another song.
fn three_songs(cx: &mut TestAppContext) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_songs(&dir)), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "add-to-schedule");
    add_song(&mut cx, &operator, SECOND_SONG);
    (cx, operator, dir)
}

fn names(o: &Operator) -> Vec<String> {
    let entries = o.schedule.entries().iter();
    entries.map(|entry| entry.name().to_owned()).collect()
}

fn preview_of(cx: &mut VisualTestContext, operator: &Entity<Operator>, index: usize) {
    settle(cx, operator, "the item in Preview", |o| {
        let entry = &o.schedule.entries()[index];
        o.preview.as_ref().is_some_and(|p| {
            p.entry == Some(entry.id) && p.version == entry.version && p.resolved.is_some()
        })
    });
}

/// Opens Edit Item… on a row, also before Preview shows it, and waits for its
/// song.
pub(super) fn edit(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    index: usize,
) -> (VisualTestContext, Entity<Library>) {
    let row = ["schedule-item-0", "schedule-item-1", "schedule-item-2"][index];
    right_click(cx, row);
    let before = editor_windows(cx);
    click(cx, "item-menu-edit");
    settle(cx, operator, "opened", |o| o.item_edits.wanted.is_none());
    opened_editor(cx, &before, |(version, _, busy)| version.is_some() && !busy)
}

pub(super) fn retitle(cx: &mut VisualTestContext, editor: &Entity<Library>, text: &str) {
    let title = editor.read_with(cx, |e, _| e.probe_title_field());
    cx.update(|window, cx| {
        title.update(cx, |field, cx| {
            let end = field.text().encode_utf16().count();
            field.replace_text_in_range(Some(0..end), text, window, cx);
        });
    });
}

/// OK closes it once its song is stored; `left` editors stay.
pub(super) fn editor_closes(cx: &mut VisualTestContext, left: usize) {
    let end = Instant::now() + Duration::from_secs(10);
    while editor_windows(cx).len() > left {
        assert!(Instant::now() < end, "the editor closes");
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
}

const APPLY: usize = 1;
const ANIMATE: usize = 40;
pub(super) const OK: usize = 15;
/// Of the question before an editor closes.
pub(super) const DISCARD: usize = 10;
pub(super) const CANCEL: usize = 11;

pub(super) fn press(cx: &mut VisualTestContext, editor: &Entity<Library>, button: usize) {
    cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(button, window, cx)));
}

#[gpui::test]
fn edit_item_changes_that_item_and_neither_its_copy_nor_the_library(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_songs(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    click(&mut cx, "schedule-item-0");
    preview_of(&mut cx, &operator, 0);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Verse 1")
    });
    let library = operator.read_with(&cx, |o, _| o.schedule.entries()[0].version);

    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    assert_eq!(
        editor_cx.window_title().as_deref(),
        Some("Schedule Editor - Signal Hymn")
    );
    retitle(&mut editor_cx, &editor, "Signal Hymn (short)");
    press(&mut editor_cx, &editor, APPLY);
    settle_editor(&mut editor_cx, &editor, |(version, _, busy)| {
        !busy && *version != Some(library)
    });
    preview_of(&mut cx, &operator, 0);
    let edited = operator.read_with(&cx, |o, _| {
        assert_eq!(
            names(o),
            ["Signal Hymn (short)", "Signal Hymn", SECOND_SONG]
        );
        assert_eq!(o.schedule.entries()[1].version, library);
        assert_eq!(o.preview.as_ref().unwrap().title, "Signal Hymn (short)");
        assert_eq!(
            o.on_screen(),
            Some("Signal Hymn · Verse 1"),
            "Live keeps its slide"
        );
        o.schedule.entries()[0].version
    });

    // Applied again it is the same item; the editor follows it.
    retitle(&mut editor_cx, &editor, "Signal Hymn (shorter)");
    press(&mut editor_cx, &editor, OK);
    editor_closes(&mut cx, 0);
    assert_eq!(
        operator.read_with(&cx, |o, _| names(o))[0],
        "Signal Hymn (shorter)"
    );
    let twice = operator.read_with(&cx, |o, _| o.schedule.entries()[0].version);
    assert_ne!(twice, edited);
    let repository = Repository::open(&dir.path().join("library.sqlite")).unwrap();
    let listed = repository.heads(false, None).unwrap();
    assert_eq!(listed.len(), 2, "Songs does not list it");
    assert!(listed.contains(&library));
}

#[gpui::test]
fn ok_without_a_change_keeps_the_item_on_its_library_song(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    let before = operator.read_with(&cx, |o, _| o.schedule.entries()[2].version);
    let windows = editor_windows(&cx).len();
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 2);
    press(&mut editor_cx, &editor, OK);
    editor_closes(&mut cx, windows);
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.schedule.entries()[2].version,
            before,
            "Update Items in Schedule still finds its song"
        );
    });
}

/// Updated from the library, or removed, while its editor was open.
#[gpui::test]
fn an_item_that_changed_meanwhile_leaves_the_edits_in_the_editor(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    retitle(&mut editor_cx, &editor, "Lost?");
    let refused = |cx: &mut VisualTestContext| {
        press(cx, &editor, OK);
        settle_editor(cx, &editor, |(_, _, busy)| !busy);
        editor.read_with(cx, |e, cx| {
            assert!(e.probe_status_is_rejection(), "{}", e.probe_status());
            assert_eq!(e.probe(cx).1.title, "Lost?");
        });
    };
    let id = operator.update(&mut cx, |o, _| {
        let (id, other) = (o.schedule.entries()[0].id, o.schedule.entries()[2].clone());
        o.schedule.set_version(id, other.version, other.title);
        id
    });
    refused(&mut editor_cx);
    let left = operator.read_with(&cx, |o, _| names(o));
    assert_eq!(left, [SECOND_SONG, "Signal Hymn", SECOND_SONG]);
    operator.update(&mut cx, |o, _| o.remove_entry(id));
    refused(&mut editor_cx);
    let left = operator.read_with(&cx, |o, _| names(o));
    assert_eq!(left, ["Signal Hymn", SECOND_SONG]);
}

/// Preview reads the new words a moment after the Schedule has them.
#[gpui::test]
fn go_live_right_after_ok_never_shows_the_words_before_it(cx: &mut TestAppContext) {
    for from_preview in [false, true] {
        let (mut cx, operator, _dir) = three_songs(cx);
        click(&mut cx, "live-output");
        settle(&mut cx, &operator, "output", connected);
        let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
        operator.update(&mut cx, |o, cx| o.select_slide(1, false, cx));
        retitle(&mut editor_cx, &editor, "EDITED");
        press(&mut editor_cx, &editor, APPLY);
        let end = Instant::now() + Duration::from_secs(10);
        while operator.read_with(&cx, |o, _| names(o)[0] != "EDITED") {
            assert!(Instant::now() < end, "stored");
            // The operator itself does not poll: Preview stays behind.
            editor.update(&mut editor_cx, |e, cx| e.probe_poll(cx));
            std::thread::sleep(Duration::from_millis(2));
        }
        operator.update(&mut cx, |o, cx| {
            assert_eq!(o.preview.as_ref().unwrap().title, "Signal Hymn");
            match from_preview {
                true => o.select_slide(1, true, cx),
                false => o.go_live_requested(),
            }
            assert!(o.live.is_none(), "waits for Preview");
        });
        settle(&mut cx, &operator, "on screen", |o| {
            o.on_screen() == Some("EDITED · Chorus")
        });
    }
}

/// With other slides the chosen place means another one, which nobody chose.
#[gpui::test]
fn a_chosen_slide_never_goes_live_as_another_one(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_songs(&dir);
    let shorter = {
        let mut library = Repository::open(&path).unwrap();
        let listed = library.heads(false, None).unwrap().into_iter();
        let mut songs = listed.map(|v| (v, library.song(v).unwrap()));
        let (version, mut song) = songs.find(|(_, s)| s.title == "Signal Hymn").unwrap();
        drop(songs);
        song.variants.clear();
        song.sections.remove(0);
        library.import_hidden(version, &song).unwrap()
    };
    let (mut cx, operator, _) = with_library(cx, Some(path), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    click(&mut cx, "schedule-item-0");
    preview_of(&mut cx, &operator, 0);
    operator.update(&mut cx, |o, cx| {
        // How Edit Item… and Update Items in Schedule end.
        let id = o.schedule.entries()[0].id;
        o.schedule.set_version(id, shorter, "Signal Hymn".into());
        o.selected_song = Some(shorter);
        o.select_slide(1, true, cx);
        assert!(o.waits_to_go_live());
    });
    preview_of(&mut cx, &operator, 0);
    operator.read_with(&cx, |o, _| {
        assert!(o.live.is_none() && !o.waits_to_go_live());
        assert_eq!(
            o.live_message.as_deref(),
            Some("This item has other slides now · choose the slide again")
        );
    });
    // Chosen again, it goes live.
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "on screen", |o| o.on_screen().is_some());
}

/// A double-click on a row, then Edit Item… before its song has loaded.
#[gpui::test]
fn edit_item_leaves_a_waiting_go_live_alone(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    operator.update(&mut cx, |o, _| {
        let id = o.schedule.entries()[0].id;
        o.select_entry(id);
        o.entry_to_live(id);
        assert!(o.waits_to_go_live());
    });
    cx.run_until_parked();
    right_click(&mut cx, "schedule-item-0");
    click(&mut cx, "item-menu-edit");
    settle(&mut cx, &operator, "on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Verse 1")
    });
    assert_eq!(editor_windows(&cx).len(), 1, "and the editor opens");
}

/// Closing Sela, New and the like would leave the words in an item's editor
/// with no item to go to.
#[gpui::test]
fn words_in_an_items_editor_hold_back_what_ends_the_schedule(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_songs(cx);
    cx.simulate_keystrokes("ctrl-s");
    let file = dir.path().join("Sunday.selaschedule");
    cx.simulate_new_path_selection(move |_| Some(file));
    settle(&mut cx, &operator, "saved", |o| !o.schedule.is_dirty());
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    let asks = |cx: &mut VisualTestContext| cx.read(crate::song_library::editor_prompt_open);
    let may_close = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| operator.update(cx, |o, cx| o.may_close(window, cx)))
    };
    may_close(&mut cx);
    assert!(!asks(&mut cx), "nothing typed, nothing to ask");

    retitle(&mut editor_cx, &editor, "Typed");
    assert!(!may_close(&mut cx));
    assert!(asks(&mut cx));
    // Cancel in the editor.
    press(&mut editor_cx, &editor, CANCEL);
    assert!(!asks(&mut cx));
    // They come before the question about the schedule, which they become part of.
    operator.update(&mut cx, |o, _| {
        let id = o.schedule.entries()[1].id;
        o.schedule
            .set_remarks(id, sela::schedule::Remarks::new("", "Slow"));
    });
    let new = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            operator.update(cx, |o, cx| {
                o.guard(crate::operator::Then::New, window, cx);
            });
        });
        cx.run_until_parked();
    };
    new(&mut cx);
    assert!(asks(&mut cx));
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
    press(&mut editor_cx, &editor, CANCEL);

    // Typed while that question is open.
    let typed = editor.read_with(&editor_cx, |e, cx| e.probe(cx).1.title);
    retitle(&mut editor_cx, &editor, "Signal Hymn");
    new(&mut cx);
    assert!(operator.read_with(&cx, |o, _| matches!(o.dialog, Some(Dialog::Unsaved(_)))));
    retitle(&mut editor_cx, &editor, &typed);
    click(&mut cx, "dialog-confirm");
    assert!(asks(&mut cx));
    assert_eq!(operator.read_with(&cx, |o, _| names(o).len()), 3);
    press(&mut editor_cx, &editor, CANCEL);

    // Typed while a file is being chosen.
    cx.simulate_keystrokes("ctrl-s");
    settle(&mut cx, &operator, "saved again", |o| {
        !o.schedule.is_dirty()
    });
    retitle(&mut editor_cx, &editor, "Signal Hymn");
    cx.simulate_keystrokes("ctrl-o");
    retitle(&mut editor_cx, &editor, &typed);
    let file = dir.path().join("Sunday.selaschedule");
    cx.simulate_path_prompt_response(move |_| Some(vec![file]));
    let end = Instant::now() + Duration::from_secs(10);
    while !asks(&mut cx) {
        assert!(Instant::now() < end, "asks once the file is read");
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
    press(&mut editor_cx, &editor, CANCEL);
    press(&mut editor_cx, &editor, OK);
    editor_closes(&mut cx, 0);
    // Stored, the words are a change of the schedule like any other.
    assert!(!may_close(&mut cx));
    operator.read_with(&cx, |o, _| {
        assert_eq!(names(o)[0], "Typed");
        assert!(matches!(o.dialog, Some(Dialog::Unsaved(_))));
    });
}

/// A delay that is typed but not entered is a change too, and what is no time
/// is not dropped without a word.
#[gpui::test]
fn a_delay_typed_in_an_items_editor_holds_back_what_ends_the_schedule(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    press(&mut editor_cx, &editor, ANIMATE);
    for button in ["format-Advance", "format-menu-2"] {
        editor_cx.run_until_parked();
        click(&mut editor_cx, button);
    }
    press(&mut editor_cx, &editor, APPLY);
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    let field = editor.read_with(&editor_cx, |e, _| e.probe_delay_field());
    let asks = |cx: &mut VisualTestContext| cx.read(crate::song_library::editor_prompt_open);
    for (typed, asked) in [("soon", false), ("9", true)] {
        editor_cx.run_until_parked();
        editor_cx.update(|_, cx| field.update(cx, |f, cx| f.set_text(typed, cx)).unwrap());
        let waits = cx.update(|_, cx| crate::song_library::ask_item_editor(None, cx));
        assert!(waits, "{typed}");
        assert_eq!(asks(&mut cx), asked, "{typed}");
    }
    press(&mut editor_cx, &editor, CANCEL);
    // The Schedule ends all the same: the editor stays with the time.
    editor_cx.run_until_parked();
    press(&mut editor_cx, &editor, APPLY);
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    editor_cx.run_until_parked();
    editor_cx.update(|_, cx| field.update(cx, |f, cx| f.set_text("7", cx)).unwrap());
    cx.update(|_, cx| crate::song_library::close_item_editors(None, cx));
    cx.run_until_parked();
    assert_eq!(editor_windows(&cx).len(), 1);
}

/// Don't Save covers the schedule, not what is typed while Sela waits to close.
#[gpui::test]
fn words_typed_while_sela_waits_to_close_hold_it_open(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(crate::operator::AutosaveSetup(
            sela::autosave::Config::system(),
        ));
    });
    let (mut cx, operator, _dir) = three_songs(cx);
    settle(&mut cx, &operator, "autosave", |o| o.autosave_ready());
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    let quit = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            operator.update(cx, |o, cx| assert!(!o.may_close(window, cx)));
        });
        cx.run_until_parked();
        click(cx, "dialog-confirm");
    };
    let windows = |cx: &mut VisualTestContext| cx.read(|cx| cx.windows().len());
    let asks = |cx: &mut VisualTestContext| cx.read(crate::song_library::editor_prompt_open);
    let wait = |cx: &mut VisualTestContext, done: &dyn Fn(&mut VisualTestContext) -> bool| {
        let end = Instant::now() + Duration::from_secs(10);
        while !done(cx) {
            assert!(Instant::now() < end, "closes or asks");
            close_step(cx, &operator, Duration::from_millis(100));
        }
    };
    // It waits for the settings first, then for the last autosave.
    let waits: [fn(&Operator) -> bool; 2] = [Operator::close_pending, Operator::autosave_closing];
    for waiting in waits {
        quit(&mut cx);
        wait(&mut cx, &|cx| {
            windows(cx) < 2 || operator.read_with(cx, |o, _| waiting(o))
        });
        assert_eq!(windows(&mut cx), 2, "still waiting");
        retitle(&mut editor_cx, &editor, "Typed");
        wait(&mut cx, &|cx| asks(cx) || windows(cx) < 2);
        assert!(asks(&mut cx));
        press(&mut editor_cx, &editor, CANCEL);
        retitle(&mut editor_cx, &editor, "Signal Hymn");
    }
    // Without words of its own, an editor closes with its Schedule.
    quit(&mut cx);
    wait(&mut cx, &|cx| windows(cx) == 0);
}

/// Such a song can come from a file or an older version of Sela.
#[gpui::test]
fn an_item_whose_song_did_not_load_never_becomes_a_library_song(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_songs(&dir);
    let version = {
        let mut library = Repository::open(&path).unwrap();
        let listed = library.heads(false, None).unwrap()[0];
        let mut song = library.song(listed).unwrap();
        song.title = "Two\nlines".into();
        library.import_hidden(listed, &song).unwrap()
    };
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    operator.update(&mut cx, |o, cx| {
        o.add_entry(0, version, "Two lines".into());
        cx.notify();
    });
    cx.run_until_parked();
    right_click(&mut cx, "schedule-item-0");
    click(&mut cx, "item-menu-edit");
    settle(&mut cx, &operator, "opened", |o| {
        o.item_edits.wanted.is_none()
    });
    let (mut editor_cx, editor) = opened_editor(&mut cx, &[], |(_, _, busy)| !busy);
    retitle(&mut editor_cx, &editor, "Typed for the item");
    press(&mut editor_cx, &editor, OK);
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    assert!(editor.read_with(&editor_cx, |e, _| e.probe_status_is_rejection()));
    assert_eq!(
        operator.read_with(&cx, |o, _| o.schedule.entries()[0].version),
        version
    );
    let library = Repository::open(&path).unwrap();
    assert_eq!(library.heads(false, None).unwrap().len(), 2);
}

/// The picture of its theme makes Preview look like one of images.
#[gpui::test]
fn a_song_without_words_under_a_picture_opens_the_song_editor(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_songs(&dir);
    {
        let mut library = Repository::open(&path).unwrap();
        for version in library.heads(false, None).unwrap() {
            let mut song = library.song(version).unwrap();
            if song.title == SECOND_SONG {
                song.sections.truncate(1);
                song.sections[0].lyrics.clear();
                song.variants.clear();
                library.save_song(Some(version), song).unwrap();
            }
        }
    }
    let (mut cx, operator, _) = with_library(cx, Some(path), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, SECOND_SONG);
    let image = sela::background::ImageRef {
        name: "a.png".into(),
        sha256: [1; 32],
    };
    let theme = sela::theme::Theme {
        id: sela::theme::ThemeId::allocate(),
        kind: Default::default(),
        name: "Picture".into(),
        format: Default::default(),
        background: Some(sela::background::Background::image(image)),
        show_copyright: false,
        elements: Default::default(),
        masters: None,
    };
    operator.update(&mut cx, |o, _| {
        let id = o.schedule.entries()[0].id;
        o.schedule.set_theme(&[id], Some(&theme));
    });
    right_click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "the theme in Preview", |o| {
        o.preview.as_ref().is_some_and(|p| p.is_deck())
    });
    click(&mut cx, "item-menu-edit");
    let end = Instant::now() + Duration::from_secs(10);
    while editor_windows(&cx).is_empty() {
        assert!(Instant::now() < end, "the Song Editor opens");
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The row that had the keys is gone; without a new one no operator key works.
#[gpui::test]
fn the_keys_work_after_the_last_row_was_removed(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    let black = |cx: &mut VisualTestContext, on: Layer| {
        cx.simulate_keystrokes("ctrl-b");
        settle(cx, &operator, "Black", |o| confirmed_mask(o) == Some(on));
    };
    click(&mut cx, "schedule-item-2");
    cx.simulate_keystrokes("ctrl-x");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-v");
    assert_eq!(operator.read_with(&cx, |o, _| names(o).len()), 3);
    black(&mut cx, Layer::Black);

    click(&mut cx, "schedule-item-2");
    cx.simulate_keystrokes("ctrl-delete");
    cx.run_until_parked();
    black(&mut cx, Layer::None);

    // All of them, through the menu and its question.
    cx.simulate_keystrokes("ctrl-a");
    right_click(&mut cx, "schedule-item-1");
    click(&mut cx, "item-menu-remove");
    click(&mut cx, "dialog-confirm");
    cx.run_until_parked();
    assert!(operator.read_with(&cx, |o, _| o.schedule.entries().is_empty()));
    black(&mut cx, Layer::Black);
}

/// Only what somebody typed is a title of the item's own.
#[gpui::test]
fn a_new_song_title_shows_after_ok_on_an_untouched_title(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    right_click(&mut cx, "schedule-item-0");
    click(&mut cx, "item-menu-note");
    cx.run_until_parked();
    retitle(&mut editor_cx, &editor, "New title");
    press(&mut editor_cx, &editor, OK);
    editor_closes(&mut cx, 0);
    cx.simulate_input("Slow");
    cx.simulate_keystrokes("enter");
    operator.read_with(&cx, |o, _| {
        assert_eq!(names(o)[0], "New title");
        assert_eq!(o.schedule.entries()[0].note(), "Slow");
    });
}

#[gpui::test]
fn a_note_and_a_title_belong_to_one_item_and_survive_its_file(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_songs(cx);
    right_click(&mut cx, "schedule-item-1");
    preview_of(&mut cx, &operator, 1);
    click(&mut cx, "item-menu-note");
    cx.run_until_parked();
    cx.simulate_input("Band only");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        let notes: Vec<_> = o.schedule.entries().iter().map(|e| e.note()).collect();
        assert_eq!(notes, ["", "Band only", ""]);
        assert_eq!(names(o)[1], "Signal Hymn", "the song's own title");
        assert!(o.schedule.entries()[1].remarks.as_ref().unwrap().title() == "");
    });
    cx.update(|w, cx| assert!(operator.read(cx).schedule_rows[1].is_focused(w)));

    // By keyboard: the title is selected, so typing replaces it.
    cx.simulate_keystrokes("shift-f10");
    click(&mut cx, "item-menu-title");
    cx.run_until_parked();
    cx.simulate_input("Opening");
    click(&mut cx, "dialog-confirm");
    operator.read_with(&cx, |o, _| {
        assert_eq!(names(o), ["Signal Hymn", "Opening", SECOND_SONG]);
        assert_eq!(o.schedule.entries()[1].note(), "Band only");
        assert_eq!(o.preview.as_ref().unwrap().title, "Opening");
    });

    cx.simulate_keystrokes("ctrl-s");
    let file = dir.path().join("Sunday.selaschedule");
    let typed = file.clone();
    cx.simulate_new_path_selection(move |_| Some(typed));
    settle(&mut cx, &operator, "saved", |o| !o.schedule.is_dirty());

    // Cancel, and OK on what was there, change nothing.
    for (typed, button) in [("Closing", "dialog-cancel"), ("", "dialog-confirm")] {
        right_click(&mut cx, "schedule-item-1");
        click(&mut cx, "item-menu-title");
        cx.run_until_parked();
        cx.simulate_input(typed);
        click(&mut cx, button);
        assert!(!operator.read_with(&cx, |o, _| o.schedule.is_dirty()));
    }
    // An empty title is the song's again.
    right_click(&mut cx, "schedule-item-1");
    click(&mut cx, "item-menu-title");
    cx.run_until_parked();
    cx.simulate_keystrokes("backspace enter");
    operator.read_with(&cx, |o, _| {
        assert_eq!(names(o)[1], "Signal Hymn");
        assert!(o.schedule.is_dirty(), "a change like any other");
    });

    click(&mut cx, "open-schedule");
    click(&mut cx, "dialog-confirm");
    let again = file.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![again]));
    settle(&mut cx, &operator, "reopened", |o| {
        o.schedule_message.as_deref() == Some("Opened “Sunday.selaschedule”")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(names(o), ["Signal Hymn", "Opening", SECOND_SONG]);
        assert_eq!(o.schedule.entries()[1].note(), "Band only");
        assert!(!o.schedule.is_dirty());
    });
}

/// A row with a note is taller than the others: a drop below it must not be
/// off by one.
#[gpui::test]
fn drops_land_between_rows_of_different_heights(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    let ids = operator.update(&mut cx, |o, cx| {
        o.settings.current.schedule_view = sela::settings::ItemsView::Small;
        let ids: Vec<_> = o.schedule.entries().iter().map(|e| e.id).collect();
        for id in &ids[..2] {
            let note = sela::schedule::Remarks::new("", "Two lines");
            o.schedule.set_remarks(*id, note);
        }
        cx.notify();
        ids
    });
    cx.run_until_parked();
    let rows = ["schedule-item-0", "schedule-item-1", "schedule-item-2"]
        .map(|row| cx.debug_bounds(row).unwrap());
    assert!(rows[0].size.height > rows[2].size.height);
    // The upper part of the last row, which in equal rows would be past it.
    let above_last = point(rows[2].center().x, rows[2].top() + px(4.));
    drag_to(&mut cx, "schedule-item-0", above_last);
    let order: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    assert_eq!(order, [ids[1], ids[0], ids[2]]);
}

#[gpui::test]
fn items_move_from_the_menu_and_stop_at_the_edges(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    right_click(&mut cx, "schedule-item-2");
    cx.run_until_parked();
    let menu = operator.read_with(&cx, |o, _| o.popup_items());
    assert!(!menu.contains(&Control::ItemMenuDown), "it is the last");
    click(&mut cx, "item-menu-down");
    assert!(operator.read_with(&cx, |o, _| o.item_menu.is_some()));
    click(&mut cx, "item-menu-up");
    assert_eq!(
        operator.read_with(&cx, |o, _| names(o)),
        ["Signal Hymn", SECOND_SONG, "Signal Hymn"]
    );
    cx.update(|w, cx| assert!(operator.read(cx).schedule_rows[1].is_focused(w)));

    // The whole Schedule selected has nowhere to go.
    cx.simulate_keystrokes("ctrl-a");
    right_click(&mut cx, "schedule-item-1");
    cx.run_until_parked();
    let menu = operator.read_with(&cx, |o, _| o.popup_items());
    assert!(!menu.contains(&Control::ItemMenuUp) && !menu.contains(&Control::ItemMenuDown));
    // Remove takes what is selected, and says how many.
    click(&mut cx, "item-menu-remove");
    assert!(operator.read_with(&cx, |o, _| matches!(o.dialog, Some(Dialog::Remove(_)))));
    click(&mut cx, "dialog-confirm");
    assert!(operator.read_with(&cx, |o, _| o.schedule.entries().is_empty()));
}

#[gpui::test]
fn cut_copy_paste_and_select_all_work_on_the_schedule(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    let enabled = |cx: &mut VisualTestContext| -> Vec<&'static str> {
        operator.read_with(cx, |o, _| {
            crate::operator::commands(o)
                .into_iter()
                .filter(|c| c.enabled && c.id.starts_with("bar-edit"))
                .map(|c| c.id)
                .collect()
        })
    };
    assert_eq!(
        enabled(&mut cx),
        ["bar-edit-select-all", "bar-edit-options"]
    );
    click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("alt-e");
    click(&mut cx, "bar-edit-copy");
    assert_eq!(
        cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text())),
        Some("Signal Hymn".into()),
        "another program gets the title"
    );
    // After the selected item; what was pasted is selected.
    click(&mut cx, "schedule-item-2");
    cx.simulate_keystrokes("ctrl-v");
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            names(o),
            ["Signal Hymn", "Signal Hymn", SECOND_SONG, "Signal Hymn"]
        );
        assert_eq!(o.selected_ids(), [o.schedule.entries()[3].id]);
    });

    click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("shift-down ctrl-x");
    assert_eq!(
        operator.read_with(&cx, |o, _| names(o)),
        [SECOND_SONG, "Signal Hymn"]
    );
    cx.simulate_keystrokes("alt-e");
    click(&mut cx, "bar-edit-paste");
    assert_eq!(operator.read_with(&cx, |o, _| names(o)).len(), 4, "back");

    // Once something else is on the clipboard, Paste is not about the items.
    cx.update(|_, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("elsewhere".into()));
    });
    click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("ctrl-v");
    assert_eq!(operator.read_with(&cx, |o, _| names(o)).len(), 4);

    // Delete takes the selection and asks nothing.
    cx.simulate_keystrokes("ctrl-a alt-e");
    click(&mut cx, "bar-edit-delete");
    assert!(operator.read_with(&cx, |o, _| o.schedule.entries().is_empty()));
}

/// Ctrl+C is Clear in EasyWorship and in its Edit menu Copy; on a row it must
/// still reach the screen.
#[gpui::test]
fn ctrl_c_on_a_row_clears_the_screen(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("ctrl-c");
    settle(&mut cx, &operator, "Clear", |o| {
        confirmed_mask(o) == Some(Layer::Clear)
    });
    assert!(!operator.read_with(&cx, |o, _| o.can_paste_items()));
}

#[gpui::test]
fn the_edit_menu_is_for_the_text_field_that_had_the_focus(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    cx.update(|_, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("Quiet".into()));
    });
    let search = operator.read_with(&cx, |o, _| o.search_input.clone());
    cx.update(|window, cx| search.read(cx).focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    for (item, text) in [
        ("bar-edit-paste", "Quiet"),
        ("bar-edit-select-all", "Quiet"),
        ("bar-edit-copy", "Quiet"),
        ("bar-edit-cut", ""),
        ("bar-edit-paste", "Quiet"),
        ("bar-edit-select-all", "Quiet"),
        ("bar-edit-delete", ""),
    ] {
        cx.simulate_keystrokes("alt-e");
        click(&mut cx, item);
        cx.run_until_parked();
        assert_eq!(search.read_with(&cx, |s, _| s.text().to_owned()), text);
    }
    assert_eq!(
        operator.read_with(&cx, |o, _| names(o)).len(),
        3,
        "the Schedule was not meant"
    );
}

/// The item left the Schedule while its words were typed: nobody would ever
/// see what is stored for it.
#[gpui::test]
fn words_for_an_item_that_is_gone_are_not_stored(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = three_songs(cx);
    let songs = || {
        let db = rusqlite::Connection::open(dir.path().join("library.sqlite")).unwrap();
        db.query_row("SELECT count(*) FROM songs", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    retitle(&mut editor_cx, &editor, "Typed");
    let before = songs();
    operator.update(&mut cx, |o, _| {
        let id = o.schedule.entries()[0].id;
        o.remove_entry(id);
    });
    press(&mut editor_cx, &editor, OK);
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    editor.read_with(&editor_cx, |e, cx| {
        assert!(e.probe_status_is_rejection());
        assert_eq!(e.probe(cx).1.title, "Typed", "the words stay");
    });
    assert_eq!(songs(), before);
}

/// The wait for items that are being stored ran out once. Whatever holds that
/// close back, the next one waits again.
#[gpui::test]
fn a_close_that_was_held_back_waits_again(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = three_songs(cx);
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    settle(&mut cx, &operator, "idle", |o| {
        o.request.is_none() && o.settings_idle()
    });
    // A library that does not answer.
    operator.update(&mut cx, |o, _| {
        o.request = Some(crate::operator::Request::BlankItem);
    });
    let asks = |cx: &mut VisualTestContext| cx.read(crate::song_library::editor_prompt_open);
    let dialog = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.dialog.clone());
    let quit = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            operator.update(cx, |o, cx| assert!(!o.may_close(window, cx)));
        });
        cx.run_until_parked();
        assert_eq!(dialog(cx), None, "it waits first");
    };
    let time_out = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_secs(6));
        cx.run_until_parked();
    };
    let unsaved = Some(Dialog::Unsaved(crate::operator::Then::Quit));

    // Words typed during the wait.
    quit(&mut cx);
    retitle(&mut editor_cx, &editor, "Typed");
    time_out(&mut cx);
    assert!(asks(&mut cx) && dialog(&cx).is_none());
    press(&mut editor_cx, &editor, CANCEL);
    retitle(&mut editor_cx, &editor, "Signal Hymn");
    // Words typed before Don't Save.
    quit(&mut cx);
    time_out(&mut cx);
    assert_eq!(dialog(&cx), unsaved);
    retitle(&mut editor_cx, &editor, "Typed");
    click(&mut cx, "dialog-confirm");
    assert!(asks(&mut cx));
    press(&mut editor_cx, &editor, CANCEL);
    retitle(&mut editor_cx, &editor, "Signal Hymn");
    // Save, and then no file is chosen.
    quit(&mut cx);
    time_out(&mut cx);
    assert_eq!(dialog(&cx), unsaved);
    click(&mut cx, "dialog-save");
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    quit(&mut cx);
}
