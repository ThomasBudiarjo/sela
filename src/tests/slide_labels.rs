//! Options › Slide Labels: names, colors and keys (M1-16a, EW8-OBS-056,
//! EW8-OBS-120).
use super::item_look::{open, rest, show, tab};
use super::navigation::live_hymn;
use super::*;
use crate::{
    operator::Dialog,
    song_library::{kind, slide_kind},
    ui::theme,
};
use sela::labels::{Label, Labels, OTHER, SCRIPTURE};

/// Opens Options on the table. The default one has BRIDGE and CHORUS first.
fn options(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    settle(cx, operator, "settings", |o| o.settings_loaded());
    cx.update(|window, cx| operator.update(cx, |o, cx| o.open_options(window, cx)));
    cx.run_until_parked();
    click(cx, "options-section-slide-labels");
    cx.run_until_parked();
}

/// Opens a list by its button and takes one of its choices.
fn pick(cx: &mut VisualTestContext, field: &'static str, choice: &'static str) {
    click(cx, field);
    cx.run_until_parked();
    click(cx, choice);
    cx.run_until_parked();
}

fn ok(cx: &mut VisualTestContext) {
    click(cx, "dialog-confirm");
    cx.run_until_parked();
}

fn labels(cx: &VisualTestContext, operator: &Entity<Operator>) -> Labels {
    operator.read_with(cx, |o, _| o.settings.current.labels.clone())
}

#[gpui::test]
fn a_label_has_the_colors_and_the_key_of_the_table(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    let (chorus, unknown) = (kind("Chorus"), kind("Reff 2"));
    assert_ne!(chorus, unknown);
    options(&mut cx, &operator);
    // Dark, so the text on it becomes white; the third row has its text alone.
    pick(&mut cx, "label-fill-row-1", "label-fill-61");
    pick(&mut cx, "label-ink-row-2", "label-ink-12");
    pick(&mut cx, "label-key-row-1", "label-key-17");
    click(&mut cx, "label-add");
    cx.run_until_parked();
    cx.simulate_input(" Reff ");
    // By the keys: the colors, then the key, where Down is the next letter.
    cx.simulate_keystrokes("tab down tab tab down down");
    assert_eq!(kind("Chorus"), chorus, "not before OK");
    ok(&mut cx);
    let edited = labels(&cx, &operator);
    let row = |name: &str| edited.row(name).clone();
    assert_eq!(row("Chorus").key, Some('q'));
    assert_eq!(row("Reff 2").name, "Reff");
    assert_eq!(row("Reff 2").colors, [Some([255; 3]), None]);
    assert_eq!(row("Reff 2").key, Some('b'));
    let [r, g, b] = row("Chorus").colors[0].unwrap().map(u32::from);
    let fill = r << 16 | g << 8 | b;
    let now = kind("Chorus");
    assert_eq!(now.bar, theme::color(fill, fill));
    assert_eq!(now.border, now.bar);
    assert_eq!(now.ink, theme::color(0xffffff, 0xffffff));
    assert_eq!(kind("Reff 2").ink, theme::color(0, 0), "black on white");
    assert_eq!(kind("End").ink, theme::color(0, 0));
    assert_eq!(kind("End").bar, kind("Ending").bar, "its own color stays");
    settle(&mut cx, &operator, "stored", |o| o.settings_idle());
    let text = std::fs::read_to_string(dir.path().join("settings.txt")).unwrap();
    assert_eq!(sela::settings::parse(&text).unwrap().labels, edited);

    // Cancel forgets what was removed; OK keeps it, and its labels are like
    // others that the table does not have.
    for (button, left) in [("dialog-cancel", true), ("dialog-confirm", false)] {
        options(&mut cx, &operator);
        click(&mut cx, "label-remove-1");
        cx.run_until_parked();
        click(&mut cx, button);
        cx.run_until_parked();
        let found = labels(&cx, &operator).parse("Chorus").is_some();
        assert_eq!(found, left, "{button}");
    }
    assert_eq!(kind("Chorus"), unknown);
    options(&mut cx, &operator);
    click(&mut cx, "label-reset");
    ok(&mut cx);
    assert_eq!(labels(&cx, &operator), Labels::default());
    assert_eq!(kind("Chorus"), chorus);
    settle(&mut cx, &operator, "stored", |o| o.settings_idle());
    let text = std::fs::read_to_string(dir.path().join("settings.txt")).unwrap();
    assert!(!text.contains("label="), "{text}");
}

#[gpui::test]
fn a_name_that_cannot_be_used_is_said_before_ok(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    options(&mut cx, &operator);
    // A row without a name is none.
    click(&mut cx, "label-add");
    click(&mut cx, "label-add");
    cx.run_until_parked();
    for (name, why) in [
        ("Pre chorus", "This label is in the table twice"),
        (
            "<OTHER>",
            "A label needs a letter or a number, and cannot begin with <",
        ),
    ] {
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input(name);
        click(&mut cx, "options-section-main-output");
        cx.run_until_parked();
        ok(&mut cx);
        // Back on the page, with the cursor in the name.
        assert!(cx.debug_bounds("labels-message").is_some(), "{name}");
        operator.read_with(&cx, |o, _| {
            assert_eq!(o.dialog, Some(Dialog::Options));
            assert_eq!(o.dialog_message.as_deref(), Some(why));
        });
    }
    click(&mut cx, "options-section-service-intervals");
    cx.run_until_parked();
    assert!(cx.debug_bounds("services-message").is_none());
    click(&mut cx, "options-section-slide-labels");
    cx.run_until_parked();
    click(&mut cx, "label-add");
    click(&mut cx, "options-section-main-output");
    cx.run_until_parked();
    ok(&mut cx);
    cx.simulate_keystrokes("ctrl-a backspace");
    ok(&mut cx);
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
    assert_eq!(labels(&cx, &operator), Labels::default());
}

#[gpui::test]
fn the_keys_of_the_table_jump_on_live(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    options(&mut cx, &operator);
    pick(&mut cx, "label-key-row-0", "label-key-14");
    pick(&mut cx, "label-key-row-1", "label-key-6");
    ok(&mut cx);
    cx.simulate_keystrokes("pagedown");
    let on_screen = |cx: &mut VisualTestContext, slide: &str| {
        settle(cx, &operator, slide, |o| {
            o.on_screen() == Some(&format!("Signal Hymn · {slide}"))
        });
    };
    on_screen(&mut cx, "Verse 1");
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    cx.simulate_keystrokes("c enter shift-b enter");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| submitted(o)), sent);
    cx.simulate_keystrokes("shift-n enter");
    on_screen(&mut cx, "Bridge");
    cx.simulate_keystrokes("f 1 enter");
    on_screen(&mut cx, "Chorus");
    // By itself it is still the next slide.
    click(&mut cx, "live-slide-1");
    cx.simulate_keystrokes("n");
    on_screen(&mut cx, "Bridge");
}

#[gpui::test]
fn the_stored_table_is_used_from_the_start(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let text = "sela-settings 1\nlabel=q,102030,-,CHORUS\n";
    std::fs::write(dir.path().join("settings.txt"), text).unwrap();
    let (mut cx, operator) = live_hymn(cx, &dir);
    settle(&mut cx, &operator, "settings", |o| o.settings_loaded());
    assert_eq!(kind("Chorus").bar, theme::color(0x102030, 0x102030));
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse", |o| o.on_screen().is_some());
    cx.simulate_keystrokes("q enter");
    settle(&mut cx, &operator, "chorus", |o| {
        o.on_screen() == Some("Signal Hymn · Chorus")
    });
}

#[gpui::test]
fn the_key_of_bible_verses_goes_to_a_verse(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    operator.update(&mut cx, |o, _| {
        o.scripture.bundles = super::scripture::bundles()
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    tab(&mut cx, "Scriptures");
    settle(&mut cx, &operator, "translations", |o| {
        !o.scripture.translations.is_empty()
    });
    super::scripture::type_box(&mut cx, &operator, "Psalm 119:3-120:14");
    settle(&mut cx, &operator, "the psalm", |o| {
        let shown = o.preview.as_ref();
        shown.is_some_and(|item| item.verses.len() > 1 && item.resolved.is_some())
    });
    rest(&mut cx, &operator);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    click(&mut cx, "live-slide-0");
    cx.run_until_parked();
    // The slide whose own words have the verse, whatever shares it.
    let has = |o: &Operator, verse: &str| {
        let slide = &o.live.as_ref().unwrap().slides[o.requested_slide().unwrap()];
        slide
            .text
            .replace('\n', " ")
            .contains(&format!("line {verse} "))
    };
    for (keys, verse) in [
        ("s 1 7 enter", "17"),
        ("s enter", "3"),
        ("s 9 enter", "9"),
        ("s 1 1 2 enter", "112"),
    ] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        assert!(operator.read_with(&cx, |o, _| has(o, verse)), "{keys}");
    }
    let at = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.requested_slide());
    let before = at(&cx);
    assert!(before > Some(1), "not where a wrong jump would end");
    // Not there, and not slide 2 either. A verse is no "Verse 1".
    for keys in ["s 2 enter", "s 1 1 9 enter", "v 1 enter", "v enter"] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        assert_eq!(at(&cx), before, "{keys}");
    }
    // Of two verses with that number, the one in the chapter on the screen.
    for (keys, chapter) in [("s 9 enter", "119"), ("end s 9 enter", "120")] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        operator.read_with(&cx, |o, _| {
            let label = &o.live.as_ref().unwrap().slides[o.requested_slide().unwrap()].label;
            assert!(label.starts_with(&format!("Psalms {chapter}:")), "{label}");
            assert!(has(o, "9"), "{label}");
        });
    }
    // A letter that was bound for a label has three digits too from now on.
    let mut verses = Label::named(SCRIPTURE);
    verses.key = Some('v');
    let table = Labels::new([verses]);
    cx.update(|_, cx| crate::bind_label_keys(&table, cx));
    operator.update(&mut cx, |o, _| o.settings.current.labels = table);
    // S is no key any more.
    for (keys, verse) in [
        ("v 1 1 2 enter", "112"),
        ("s 9 enter", "112"),
        ("v 1 9 enter", "19"),
    ] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        assert!(operator.read_with(&cx, |o, _| has(o, verse)), "{keys}");
    }
    operator.read_with(&cx, |o, _| {
        let slide = &o.live.as_ref().unwrap().slides[0];
        let row = |name| crate::song_library::row_kind(Labels::default().special(name));
        assert_eq!(slide_kind(slide), row(SCRIPTURE));
        assert_ne!(slide_kind(slide), row(OTHER));
    });
}

#[gpui::test]
fn a_tint_does_not_depend_on_the_spelling(_: &mut TestAppContext) {
    let tint = |name| crate::song_library::row_kind(&sela::labels::Label::named(name));
    for name in ["Pre Chorus", "prechorus"] {
        assert_eq!(tint(name), tint("PRE-CHORUS"), "{name}");
    }
}

#[gpui::test]
fn tab_shows_the_row_it_goes_to(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    options(&mut cx, &operator);
    // Backwards from the buttons: the last rows, then the first.
    click(&mut cx, "label-reset");
    let seen = |cx: &mut VisualTestContext, row: &'static str| {
        cx.run_until_parked();
        let page = cx.debug_bounds("options-labels-page").unwrap();
        let row = cx.debug_bounds(row).unwrap();
        row.top() > page.top() && row.bottom() < cx.debug_bounds("label-add").unwrap().top()
    };
    assert!(!seen(&mut cx, "label-row-15"));
    cx.simulate_keystrokes("shift-tab");
    assert!(seen(&mut cx, "label-row-15"));
    for _ in 0..70 {
        cx.simulate_keystrokes("shift-tab");
    }
    assert!(seen(&mut cx, "label-row-0"));
}

#[gpui::test]
fn the_keys_stay_in_options_when_the_table_arrives(cx: &mut TestAppContext) {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    let dir = tempfile::tempdir().unwrap();
    let stored = "sela-settings 1\nlabel=f,000080,-,Reff\n";
    std::fs::write(sela::settings::path_in(dir.path()), stored).unwrap();
    let gate = Arc::new(AtomicBool::new(false));
    let writer = sela::settings::default_writer();
    let (mut cx, operator, _) = super::settings_ui::start_loading(cx, &dir, writer, gate.clone());
    cx.update(|window, cx| operator.update(cx, |o, cx| o.open_options(window, cx)));
    cx.run_until_parked();
    click(&mut cx, "options-section-slide-labels");
    cx.run_until_parked();
    if let Some(name) = cx.debug_bounds("label-row-1") {
        cx.simulate_click(name.center(), Default::default());
    }
    gate.store(true, SeqCst);
    settle(&mut cx, &operator, "loaded", |o| o.settings_loaded());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("label-row-3").is_some(),
        "Reff and three more"
    );
    assert_eq!(kind("Reff").bar, theme::color(0x80, 0x80));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
}

#[gpui::test]
fn the_page_works_by_the_keys_and_ends_at_64_rows(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    options(&mut cx, &operator);
    let dialog = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.dialog.clone());
    // Escape leaves the open list first.
    click(&mut cx, "label-key-row-2");
    cx.run_until_parked();
    assert!(cx.debug_bounds("label-key-0").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("label-key-0").is_none());
    assert_eq!(dialog(&cx), Some(Dialog::Options));
    // Of BRIDGE, CHORUS, END, ENDING the middle two go, one after another.
    click(&mut cx, "label-remove-1");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    for _ in 0..60 {
        click(&mut cx, "label-add");
        cx.run_until_parked();
    }
    assert!(cx.debug_bounds("label-row-63").is_some());
    assert!(cx.debug_bounds("label-row-64").is_none());
    ok(&mut cx);
    let names = labels(&cx, &operator);
    let names: Vec<_> = names.rows().iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names[..3], ["BRIDGE", "ENDING", "INTERLUDE"]);
    assert_eq!(names.len(), 14);
}
