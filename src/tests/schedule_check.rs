//! Check Schedule for changes… and Compare (M1-09c, EW8-OBS-110).
use super::item_edit::{CANCEL, OK, edit, press, retitle};
use super::item_look::{navy, open, versions};
use super::*;
use crate::operator::{Action, Dialog};
use Action::{Add, Nothing, Replace, Update};
use sela::{
    schedule_file::{self, Item, ScheduleFile},
    storage::{Song, Version},
};

const NEW_SONG: &str = "From the other church";

struct Fixture {
    cx: VisualTestContext,
    operator: Entity<Operator>,
    file: std::path::PathBuf,
    library: std::path::PathBuf,
    /// The hymn in the library, its earlier revision, and the edited copy.
    hymn: Version,
    before: Version,
    edited: Song,
    _dir: tempfile::TempDir,
}

/// A schedule file with an earlier revision of the hymn, the hymn with another
/// second slide, a song the library does not have, and one it has.
fn start(cx: &mut TestAppContext) -> Fixture {
    let (cx, operator, dir) = open(cx);
    let library = dir.path().join("library.sqlite");
    let mut repository = Repository::open(&library).unwrap();
    let [before, canticle] = ["Signal Hymn", SECOND_SONG]
        .map(|title| operator.read_with(&cx, |o, _| version_of(o, title)));
    let old = repository.song(before).unwrap();
    let mut new = old.clone();
    new.sections[2].lyrics = "Newer last words".into();
    let hymn = repository.save_song(Some(before), new).unwrap();
    let mut edited = old.clone();
    edited.sections[1].lyrics = "Edited for one Sunday".into();
    let mut unknown = repository.song(canticle).unwrap();
    unknown.title = NEW_SONG.into();
    for section in &mut unknown.sections {
        section.id = SectionId::allocate();
    }
    let elsewhere = Version {
        id: sela::storage::Id([7; 16]),
        revision: 1,
    };
    let canticle_song = repository.song(canticle).unwrap();
    let items = [
        (before, old),
        (elsewhere, edited.clone()),
        (elsewhere, unknown),
        (canticle, canticle_song),
    ];
    let items = items.map(|(source, song)| Item {
        source,
        song,
        arrangement: None,
        theme: None,
        remarks: None,
    });
    let file = dir.path().join("Sunday.selaschedule");
    let bytes = schedule_file::encode(&ScheduleFile {
        title: "Sunday".into(),
        items: items.into(),
        scripture: Vec::new(),
    });
    std::fs::write(&file, bytes.unwrap()).unwrap();
    cx.run_until_parked();
    Fixture {
        cx,
        operator,
        file,
        library,
        hymn,
        before,
        edited,
        _dir: dir,
    }
}

impl Fixture {
    fn read(&mut self) {
        let file = self.file.clone();
        self.operator
            .update(&mut self.cx, |o, _| o.open_recent(file));
        settle(&mut self.cx, &self.operator, "opened", |o| {
            o.schedule.entries().len() == 4 && o.request.is_none() && !o.schedule.is_dirty()
        });
        self.settle();
    }

    fn settle(&mut self) {
        // The check of the files, then this one.
        for _ in 0..8 {
            settle(&mut self.cx, &self.operator, "idle", |o| {
                o.request.is_none()
            });
            std::thread::sleep(Duration::from_millis(5));
        }
        self.cx.run_until_parked();
    }

    fn rows(&self) -> Vec<Action> {
        self.operator.read_with(&self.cx, |o, _| {
            let rows = o.schedule_check.probe();
            rows.into_iter().map(|(_, action)| action).collect()
        })
    }

    fn shown(&self) -> bool {
        let dialog = self.operator.read_with(&self.cx, |o, _| o.dialog.clone());
        dialog == Some(Dialog::ScheduleCheck)
    }

    fn message(&self) -> String {
        let message = |o: &Operator, _: &gpui::App| o.schedule_message.clone();
        self.operator.read_with(&self.cx, message).unwrap()
    }

    fn click(&mut self, selector: &'static str) {
        click(&mut self.cx, selector);
        self.cx.run_until_parked();
    }

    fn import(&mut self) {
        self.click("dialog-confirm");
        self.settle();
    }

    fn check(&mut self) {
        right_click(&mut self.cx, "schedule-item-0");
        self.click("item-menu-check");
        self.settle();
    }

    fn library(&self) -> Vec<(String, Song)> {
        let repository = Repository::open(&self.library).unwrap();
        let heads = repository.heads(false, None).unwrap();
        let songs = heads.into_iter().map(|v| repository.song(v).unwrap());
        let mut songs: Vec<_> = songs.map(|song| (song.title.clone(), song)).collect();
        songs.sort_by(|a, b| a.0.cmp(&b.0));
        songs
    }
}

#[gpui::test]
fn an_opened_schedule_brings_its_songs_to_the_library(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    assert!(f.shown());
    assert_eq!(f.rows(), [Update, Replace, Add]);
    let before = f.operator.read_with(&f.cx, |o, _| versions(o));
    assert_eq!((before[0], f.library().len()), (f.before, 2));

    f.import();
    assert!(!f.shown());
    assert_eq!(
        f.message(),
        "Library: 1 added, 1 replaced · Schedule: 1 updated"
    );
    let songs = f.library();
    assert_eq!(songs.len(), 3);
    let hymn = &songs
        .iter()
        .find(|(title, _)| title == "Signal Hymn")
        .unwrap();
    assert_eq!(hymn.1, f.edited);
    assert!(songs.iter().any(|(title, _)| title == NEW_SONG));
    f.operator.read_with(&f.cx, |o, _| {
        let after = versions(o);
        assert_eq!(after[0], f.hymn, "what the library had when it was asked");
        assert_eq!(after[1..], before[1..]);
        assert!(o.schedule.is_dirty());
        assert!(o.catalog.iter().any(|(_, title)| title == NEW_SONG));
    });

    // Only the first item still differs: the second one replaced its song.
    f.check();
    assert_eq!(f.rows(), [Update]);
    f.import();
    f.check();
    assert!(!f.shown());
    assert_eq!(f.message(), "Schedule items are up to date");
}

#[gpui::test]
fn the_window_can_stay_away_when_a_schedule_opens(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.click("check-on-open");
    f.click("dialog-cancel");
    assert!(!f.shown());
    assert_eq!(f.library().len(), 2);
    f.read();
    assert!(!f.shown());
    f.check();
    assert!(f.shown(), "the menu still opens it");
    f.click("check-on-open");
    f.click("dialog-cancel");
    f.read();
    assert!(f.shown());
}

#[gpui::test]
fn each_item_gets_its_own_choice_by_mouse_and_keyboard(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.click("check-box-1");
    assert_eq!(f.rows(), [Update, Nothing, Add]);
    f.click("check-action-1");
    f.click("check-choice-1-1");
    assert_eq!(f.rows(), [Update, Add, Add]);
    // An item the library does not have cannot replace or follow anything.
    f.click("check-action-2");
    assert!(f.cx.debug_bounds("check-choice-2-1").is_some());
    assert!(f.cx.debug_bounds("check-choice-2-2").is_none());
    f.cx.simulate_keystrokes("escape");
    assert!(f.shown(), "Esc closes the list first");

    // Both replace the same song: the last choice counts.
    f.click("check-all-library");
    assert_eq!(f.rows(), [Replace, Nothing, Add]);
    f.click("check-row-1");
    f.cx.simulate_keystrokes("space");
    assert_eq!(f.rows(), [Nothing, Replace, Add]);
    f.cx.simulate_keystrokes("up space");
    assert_eq!(f.rows(), [Update, Replace, Add]);
    f.cx.simulate_keystrokes("tab up");
    assert_eq!(f.rows(), [Add, Replace, Add]);
    f.click("check-all-schedule");
    assert_eq!(f.rows(), [Update, Update, Nothing]);
    f.click("check-all-schedule");
    assert_eq!(f.rows(), [Nothing; 3]);
    f.import();
    assert_eq!(f.message(), "Nothing was changed");
    assert_eq!(f.library().len(), 2);
    assert!(!f.operator.read_with(&f.cx, |o, _| o.schedule.is_dirty()));
}

/// The same song twice in a schedule from elsewhere, each time a song of its own
/// there.
#[gpui::test]
fn two_items_that_are_the_same_are_added_once(cx: &mut TestAppContext) {
    let mut f = start(cx);
    let bytes = std::fs::read(&f.file).unwrap();
    let mut file = schedule_file::decode(&bytes).unwrap();
    file.items[1] = file.items[2].clone();
    file.items[1].source.id = sela::storage::Id([8; 16]);
    std::fs::write(&f.file, schedule_file::encode(&file).unwrap()).unwrap();
    f.read();
    assert_eq!(f.rows(), [Update, Add, Nothing]);
    f.click("check-row-2");
    f.cx.simulate_keystrokes("space");
    assert_eq!(f.rows(), [Update, Nothing, Add], "this one instead");
    f.import();
    let library = f.library();
    let new = library.iter().filter(|(title, _)| title == NEW_SONG);
    assert_eq!(new.count(), 1);
}

#[gpui::test]
fn compare_starts_at_the_difference_and_goes_from_item_to_item(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.click("check-row-2");
    f.click("check-compare");
    let slides = |f: &Fixture| {
        f.operator
            .read_with(&f.cx, |o, _| o.schedule_check.probe_compare())
    };
    assert_eq!(slides(&f), None, "there is nothing to compare it with");
    double_click(&mut f.cx, "check-row-0");
    f.cx.run_until_parked();
    assert_eq!(slides(&f), Some([2, 2]));
    assert!(f.cx.debug_bounds("compare-schedule-changed-2").is_some());
    assert!(f.cx.debug_bounds("compare-schedule-changed-1").is_none());
    f.click("compare-skip");
    // The second item differs in its second slide and in the last.
    assert_eq!(slides(&f), Some([1, 1]));
    f.cx.simulate_keystrokes("up");
    f.click("compare-library-next");
    assert_eq!(slides(&f), Some([0, 2]));
    f.click("compare-library-next");
    assert_eq!(slides(&f), Some([0, 2]), "it is the last one");
    f.click("dialog-cancel");
    assert!(f.shown());
    assert_eq!((slides(&f), f.rows()), (None, vec![Nothing, Replace, Add]));
    f.click("check-compare");
    f.click("compare-use-library");
    assert_eq!(slides(&f), None);
    assert_eq!(f.rows(), [Nothing, Update, Add]);
    f.import();
    f.operator.read_with(&f.cx, |o, _| {
        assert_eq!(versions(o)[..2], [f.before, f.hymn]);
    });
}

/// Two songs that differ only in their capitals would look the same.
#[gpui::test]
fn compare_shows_the_words_as_written(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.operator.update(&mut f.cx, |o, _| {
        o.settings.current.fonts.default.capitals = Some(sela::capitals::Capitals::Words);
    });
    f.cx.run_until_parked();
    double_click(&mut f.cx, "check-row-1");
    f.cx.run_until_parked();
    let sides = f.operator.read_with(&f.cx, |o, _| {
        o.schedule_check.probe_compared().expect("Compare is open")
    });
    assert_eq!(sides[0][1], "Edited for one Sunday");
    assert_eq!(sides[1][2], "Newer last words");
}

#[gpui::test]
fn compare_shows_the_words_of_boxes_as_written(cx: &mut TestAppContext) {
    use sela::element::{Elements, Role, SlideKind};
    let mut f = start(cx);
    let titled = |mut song: Song, words: &str| {
        let mut elements = Elements::of_kind(SlideKind::Title);
        elements.holding_mut(Role::Title).unwrap().words = words.into();
        song.sections[0].elements = elements;
        song.sections[0].lyrics.clear();
        song
    };
    let mut repository = Repository::open(&f.library).unwrap();
    let song = repository.song(f.hymn).unwrap();
    let source = repository
        .save_song(Some(f.hymn), titled(song.clone(), "welcome home"))
        .unwrap();
    let item = Item {
        source: f.hymn,
        song: titled(song, "Welcome Home"),
        arrangement: None,
        theme: None,
        remarks: None,
    };
    assert_ne!(source, f.hymn);
    let file = ScheduleFile {
        title: "Sunday".into(),
        items: vec![item; 4],
        scripture: Vec::new(),
    };
    std::fs::write(&f.file, schedule_file::encode(&file).unwrap()).unwrap();
    f.operator.update(&mut f.cx, |o, _| {
        o.settings.current.fonts.title.capitals = Some(sela::capitals::Capitals::Words);
    });
    f.read();
    f.cx.run_until_parked();
    double_click(&mut f.cx, "check-row-0");
    f.cx.run_until_parked();
    let sides = f.operator.read_with(&f.cx, |o, _| {
        o.schedule_check.probe_compared().expect("Compare is open")
    });
    assert_eq!(
        [&sides[0][0], &sides[1][0]],
        ["Welcome Home", "welcome home"]
    );
}

#[gpui::test]
fn a_song_changed_meanwhile_is_not_overwritten(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    let mut repository = Repository::open(&f.library).unwrap();
    let mut song = repository.song(f.hymn).unwrap();
    song.sections[0].lyrics = "Written while the window was open".into();
    let newest = repository.save_song(Some(f.hymn), song.clone()).unwrap();
    f.import();
    assert!(f.shown());
    assert!(f.cx.debug_bounds("check-message").is_some());
    assert_eq!(f.library().len(), 2, "nothing of it was stored");
    let hymn = |f: &Fixture| {
        let mut songs = f.library().into_iter();
        songs.find(|(title, _)| title == "Signal Hymn").unwrap().1
    };
    assert_eq!(hymn(&f), song);
    // It looked again: what belongs to that song has to be chosen again.
    assert_eq!(f.rows(), [Nothing, Nothing, Add]);
    f.click("check-all-schedule");
    assert_eq!(f.rows(), [Update, Update, Nothing]);
    f.click("check-box-1");
    f.click("check-box-1");
    f.import();
    assert!(!f.shown());
    assert_eq!(hymn(&f), f.edited);
    assert_eq!(f.operator.read_with(&f.cx, |o, _| versions(o)[0]), newest);
}

/// The library song of the first two items gets other words now.
fn change_hymn(f: &Fixture) {
    let mut repository = Repository::open(&f.library).unwrap();
    let mut song = repository.song(f.hymn).unwrap();
    song.sections[0].lyrics = "Newest".into();
    song.authors = "Newton".into();
    repository.save_song(Some(f.hymn), song).unwrap();
}

/// An operator key reaches the window again.
fn keys_work(f: &mut Fixture) {
    f.cx.simulate_keystrokes("b");
    assert!(f.operator.read_with(&f.cx, |o, _| o.masks.any()));
}

/// Import again while it looks again, and once more when the list is back.
#[gpui::test]
fn an_impatient_import_after_a_conflict_adds_nothing_twice(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    change_hymn(&f);
    f.click("dialog-confirm");
    let end = Instant::now() + Duration::from_secs(10);
    while f.shown() && Instant::now() < end {
        f.operator.update(&mut f.cx, |o, cx| {
            o.poll(cx);
            cx.notify();
        });
        f.cx.run_until_parked();
        if f.shown() {
            f.click("dialog-confirm");
        }
    }
    f.settle();
    let library = f.library();
    let new = library.iter().filter(|(title, _)| title == NEW_SONG);
    assert_eq!(new.count(), 1);
}

/// Every week has a "New Presentation", and each starts with the same welcome.
#[gpui::test]
fn a_song_of_the_same_title_is_not_replaced_unasked(cx: &mut TestAppContext) {
    let mut f = start(cx);
    let week = |words: [&str; 3]| {
        let mut song = f.edited.clone();
        song.title = "New Presentation".into();
        song.variants.clear();
        for (section, words) in song.sections.iter_mut().zip(words) {
            section.id = SectionId::allocate();
            section.lyrics = words.into();
        }
        song
    };
    let last = week(["Welcome", "Sermon on Ruth", "Picnic on Friday"]);
    let this = week(["Welcome", "Sermon on Job", "Picnic on Friday"]);
    let mut repository = Repository::open(&f.library).unwrap();
    repository.save_song(None, last.clone()).unwrap();
    let mut file = schedule_file::decode(&std::fs::read(&f.file).unwrap()).unwrap();
    file.items[1].song = this.clone();
    std::fs::write(&f.file, schedule_file::encode(&file).unwrap()).unwrap();
    f.read();
    assert_eq!(f.rows(), [Update, Add, Add]);
    f.import();
    let words = |song: &Song| song.sections[1].lyrics.clone();
    let library = f.library();
    let weeks = library
        .iter()
        .filter(|(title, _)| title == "New Presentation");
    let mut weeks: Vec<_> = weeks.map(|(_, song)| words(song)).collect();
    weeks.sort();
    assert_eq!(weeks, [words(&this), words(&last)]);
}

#[gpui::test]
fn choices_outlive_a_conflict(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.click("check-box-0");
    f.click("check-box-2");
    f.click("check-only-lyrics");
    assert_eq!(f.rows(), [Nothing, Replace, Nothing]);
    change_hymn(&f);
    f.import();
    assert_eq!(f.rows(), [Nothing; 3], "the refused song stays refused");
    f.click("check-box-1");
    assert_eq!(f.rows(), [Nothing, Replace, Nothing]);
    f.import();
    let songs = f.library();
    assert_eq!(songs.len(), 2);
    let hymn = songs.into_iter().find(|(title, _)| title == "Signal Hymn");
    let hymn = hymn.unwrap().1;
    assert_eq!(hymn.sections[1].lyrics, f.edited.sections[1].lyrics);
    assert_eq!(hymn.authors, "Newton", "only its lyrics");
}

#[gpui::test]
fn a_closed_window_does_not_come_back(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    change_hymn(&f);
    click(&mut f.cx, "dialog-confirm");
    settle(&mut f.cx, &f.operator, "the conflict", |o| {
        o.dialog_message.is_some()
    });
    f.click("dialog-cancel");
    f.settle();
    assert!(!f.shown());
}

/// The answer of the library closes the window, wherever the focus is by then.
#[gpui::test]
fn the_keys_work_after_import(cx: &mut TestAppContext) {
    for conflict in [false, true] {
        let mut f = start(&mut cx.clone());
        f.read();
        if conflict {
            change_hymn(&f);
        }
        click(&mut f.cx, "dialog-confirm");
        f.cx.simulate_keystrokes("tab tab tab escape");
        assert!(f.shown(), "Esc waits for the library");
        f.settle();
        assert_eq!(f.shown(), conflict);
        if conflict {
            f.click("dialog-cancel");
            f.settle();
        }
        keys_work(&mut f);
    }
}

#[gpui::test]
fn the_question_before_closing_stays(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    let last = f
        .operator
        .read_with(&f.cx, |o, _| o.schedule.entries()[3].id);
    f.operator
        .update(&mut f.cx, |o, _| drop(o.schedule.remove(last)));
    click(&mut f.cx, "dialog-confirm");
    let operator = f.operator.clone();
    let may =
        |window: &mut Window, cx: &mut App| operator.update(cx, |o, cx| o.may_close(window, cx));
    assert!(!f.cx.update(may));
    f.settle();
    let asked = f.operator.read_with(&f.cx, |o, _| o.dialog.clone());
    assert!(matches!(asked, Some(Dialog::Unsaved(_))));
}

/// It would take the keys from Live in the middle of a service.
#[gpui::test]
fn while_something_is_live_the_window_waits_to_be_asked(cx: &mut TestAppContext) {
    let mut f = start(cx);
    click(&mut f.cx, "live-output");
    settle(&mut f.cx, &f.operator, "output", connected);
    double_click(&mut f.cx, "schedule-item-0");
    settle(&mut f.cx, &f.operator, "live", |o| o.on_screen().is_some());
    f.read();
    assert!(!f.shown());
    let message = f.message();
    assert!(message.starts_with("3 items differ"), "{message}");
    keys_work(&mut f);
    f.check();
    assert!(f.shown());
    assert_eq!(f.rows(), [Update, Replace, Add]);
    // With the output off nobody is watching, although Live keeps its item.
    f.click("dialog-cancel");
    click(&mut f.cx, "live-output");
    f.settle();
    f.read();
    assert!(f.shown());
}

/// The library would get the words from before the edit.
#[gpui::test]
fn words_typed_for_an_item_reach_the_library(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.click("dialog-cancel");
    let (mut editor_cx, editor) = edit(&mut f.cx, &f.operator, 1);
    retitle(&mut editor_cx, &editor, "Typed");
    f.check();
    assert_eq!(f.rows()[1], Replace);
    let before = f.library();
    f.import();
    assert!(f.shown());
    assert_eq!(f.library(), before, "it waits for the editor");
    press(&mut editor_cx, &editor, CANCEL);
    // Stored while the window is open: the list is about the item before.
    press(&mut editor_cx, &editor, OK);
    let title = |o: &Operator, _: &App| o.schedule.entries()[1].title.clone();
    for _ in 0..400 {
        editor.update(&mut editor_cx, |e, cx| e.probe_poll(cx));
        f.settle();
        if f.operator.read_with(&f.cx, title) == "Typed" {
            break;
        }
    }
    assert_eq!(f.operator.read_with(&f.cx, title), "Typed");
    f.import();
    assert!(f.shown());
    assert_eq!(f.library(), before, "nor are the old words stored");
    assert_eq!(f.rows()[1], Nothing, "to be looked at again");
    f.click("check-box-1");
    f.import();
    assert!(f.library().iter().any(|(title, _)| title == "Typed"));
}

/// The answer comes while the question before closing stands in its place.
#[gpui::test]
fn a_refused_import_says_so_beside_another_dialog(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    change_hymn(&f);
    f.click("dialog-confirm");
    f.operator.update(&mut f.cx, |o, _| {
        o.dialog = Some(Dialog::Unsaved(crate::operator::Then::New));
    });
    f.settle();
    f.operator.read_with(&f.cx, |o, _| {
        assert!(matches!(o.dialog, Some(Dialog::Unsaved(_))));
        assert_eq!(o.dialog_message, None);
        let said = o.schedule_message.as_deref().unwrap_or_default();
        assert!(said.contains("use Check Schedule for changes"), "{said}");
    });
}

#[gpui::test]
fn words_typed_for_an_item_are_not_updated_away(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.click("dialog-cancel");
    let (mut editor_cx, editor) = edit(&mut f.cx, &f.operator, 0);
    retitle(&mut editor_cx, &editor, "Typed");
    f.check();
    f.import();
    assert!(f.shown());
    assert!(f.cx.debug_bounds("check-message").is_some());
    assert_eq!(f.library().len(), 2, "nor the library changed");
    assert_eq!(f.operator.read_with(&f.cx, |o, _| versions(o)[0]), f.before);
    // Without that item it goes on, and the words can still be stored.
    press(&mut editor_cx, &editor, CANCEL);
    f.click("check-box-0");
    f.import();
    assert!(!f.shown());
    press(&mut editor_cx, &editor, OK);
    for _ in 0..40 {
        editor.update(&mut editor_cx, |e, cx| e.probe_poll(cx));
        f.settle();
        let title = |o: &Operator, _: &App| o.schedule.entries()[0].title.clone();
        if f.operator.read_with(&f.cx, title) == "Typed" {
            return;
        }
    }
    panic!("the words are not stored");
}

#[gpui::test]
fn the_window_goes_with_its_schedule(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    // As the assistant does it.
    f.operator.update(&mut f.cx, |o, cx| o.clear_schedule(cx));
    f.settle();
    assert!(!f.shown());
    assert_eq!(f.library().len(), 2);
    keys_work(&mut f);
}

#[gpui::test]
fn compare_does_not_count_the_theme_of_an_item(cx: &mut TestAppContext) {
    let mut f = start(cx);
    f.read();
    f.click("dialog-cancel");
    f.operator.update(&mut f.cx, |o, _| {
        let ids: Vec<_> = o.schedule.entries().iter().map(|e| e.id).collect();
        o.schedule.set_theme(&ids, Some(&navy()));
    });
    f.check();
    double_click(&mut f.cx, "check-row-0");
    f.cx.run_until_parked();
    let slides = f
        .operator
        .read_with(&f.cx, |o, _| o.schedule_check.probe_compare());
    assert_eq!(slides, Some([2, 2]));
    assert!(f.cx.debug_bounds("compare-schedule-changed-0").is_none());
}
