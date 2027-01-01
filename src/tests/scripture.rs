//! Scriptures tab end to end in-process (M4-03/M4-04): the real Operator,
//! the real scripture worker over synthetic bundles in a temporary profile,
//! and the fake audience child for renderer receipts.
use super::*;
use crate::operator::{ScriptureTab, TopMenu, translation_label};
use sela::scripture::{TranslationInfo, VerseId, bundled, bundled::Bundle};

pub(super) fn v(book: u8, chapter: u16, verse: u16) -> VerseId {
    VerseId::new(
        sela::scripture::Book::from_number(book).unwrap(),
        chapter,
        verse,
    )
    .unwrap()
}

fn info(id: &str, language: &str) -> TranslationInfo {
    TranslationInfo {
        id: id.into(),
        name: format!("Synthetic {id}"),
        language: language.into(),
        rights: "Synthetic test text".into(),
        source: "test".into(),
        redistributable: true,
        bundled: true,
    }
}

/// `SYA` has John 3:15-18, 3:36, 4:1-2, 3 John 1:14-15, a long Psalm 119
/// and no Genesis; `SYB` has Genesis 1:1, John 3:16-18 and 3 John 1:14 only
/// (another versification), and no John 4.
pub(super) fn bundles() -> Vec<Bundle> {
    let mut a = Vec::new();
    let long = (1..=24).chain([112]).map(|verse| (119, verse));
    for (chapter, verse) in long.chain((3..=14).map(|verse| (120, verse))) {
        a.push((
            v(19, chapter, verse),
            format!("Psalm line {verse} keeps a steady synthetic cadence for the reader to follow"),
        ));
    }
    a.push((v(43, 3, 15), "Alpha fifteen".into()));
    for verse in 16..=18 {
        a.push((v(43, 3, verse), format!("Alpha verse {verse} light")));
    }
    a.push((v(43, 3, 36), "Alpha end of chapter".into()));
    a.push((v(43, 4, 1), "Alpha next chapter".into()));
    a.push((v(43, 4, 2), "Alpha second".into()));
    for verse in 14..=15 {
        a.push((v(64, 1, verse), format!("Alpha third John {verse}")));
    }
    let mut b = vec![(v(1, 1, 1), "Beta beginning".to_string())];
    for verse in 16..=18 {
        b.push((v(43, 3, verse), format!("Beta verse {verse} lamp")));
    }
    b.push((v(64, 1, 14), "Beta third John 14".into()));
    vec![
        bundled::synthetic("SYA", &info("SYA", "en"), &a),
        bundled::synthetic("SYB", &info("SYB", "en"), &b),
    ]
}

fn tab(o: &Operator) -> &ScriptureTab {
    &o.scripture
}

fn open_tab(
    cx: &mut TestAppContext,
    prepare: impl FnOnce(&std::path::Path),
) -> (VisualTestContext, Entity<Operator>, tempfile::TempDir) {
    open_tab_with(cx, prepare, bundles())
}

fn open_tab_with(
    cx: &mut TestAppContext,
    prepare: impl FnOnce(&std::path::Path),
    bundles: Vec<Bundle>,
) -> (VisualTestContext, Entity<Operator>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let library = library_with_song(&dir);
    prepare(dir.path());
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1600.), px(1000.)));
    operator.update(&mut cx, |o, _| o.scripture.bundles = bundles);
    click(&mut cx, "Scriptures");
    settle(&mut cx, &operator, "scripture catalog", |o| {
        !tab(o).catalog_pending && !tab(o).translations.is_empty()
    });
    (cx, operator, dir)
}

/// Types into the reference box with real keystrokes, replacing its text.
pub(super) fn type_box(cx: &mut VisualTestContext, operator: &Entity<Operator>, text: &str) {
    let input = operator.read_with(cx, |o, _| o.scripture.input.clone());
    cx.update(|window, cx| input.read(cx).focus_handle(cx).focus(window, cx));
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.simulate_input(text);
    cx.run_until_parked();
}

fn selected(o: &Operator) -> Vec<i64> {
    tab(o).selection.iter().map(|id| id.key()).collect()
}

fn note(o: &Operator) -> Option<String> {
    tab(o).note.as_ref().map(|n| n.text.clone())
}

fn preview_title(o: &Operator) -> Option<&str> {
    o.preview.as_ref().map(|p| p.title.as_str())
}

#[gpui::test]
fn typing_a_reference_previews_it_and_go_live_shows_it_with_its_reference(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    operator.read_with(&cx, |o, _| {
        assert_eq!(tab(o).current.as_deref(), Some("SYA"));
        assert!(cx_has_rows(o, 0));
    });
    assert!(cx.debug_bounds("translation-SYA").is_some());
    assert!(cx.debug_bounds("translation-SYB").is_some());
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    operator.read_with(&cx, |o, _| {
        assert_eq!(selected(o), [43_003_016, 43_003_017, 43_003_018]);
        // The whole chapter is listed around the reference.
        assert_eq!(tab(o).rows.len(), 5);
        assert_eq!(note(o), None);
        let item = o.preview.as_ref().expect("preview");
        assert_eq!(item.title, "John 3:16-18 (SYA)");
        assert_eq!(item.slides.len(), 1);
        assert_eq!(
            item.slides[0].text,
            "16 Alpha verse 16\nlight 17 Alpha verse\n17 light 18 Alpha\nverse 18 light"
        );
        assert_eq!(reference(&item.slides[0]), Some("John 3:16-18 (SYA)"));
        assert!(o.live.is_none(), "selection never reaches Live");
    });
    assert!(cx.debug_bounds("verse-1").is_some());

    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "scripture on screen", |o| {
        o.on_screen() == Some("John 3:16-18 (SYA) · John 3:16-18")
    });
    assert!(operator.read_with(&cx, |o, _| submitted(o)) >= 1);
}

/// The reference the audience sees with this slide.
fn reference(slide: &sela::slides::Slide) -> Option<&str> {
    let reference = slide.verse.as_ref()?.reference.as_ref()?;
    reference.shown.then_some(reference.text.as_str())
}

fn cx_has_rows(o: &Operator, count: usize) -> bool {
    tab(o).rows.len() == count
}

/// Alt+L opens Live from the reference box and from the tab (EW8-OBS-083,
/// observed in the Songs search box), and types nothing.
#[gpui::test]
fn alt_l_opens_the_live_menu_from_the_box_and_from_the_tab(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16");
    cx.simulate_keystrokes("alt-l");
    operator.read_with(&cx, |o, cx| {
        assert_eq!(o.bar_menu.map(|m| m.top), Some(TopMenu::Live));
        assert_eq!(o.scripture.input.read(cx).text(), "John 3:16");
    });
    cx.simulate_keystrokes("escape");

    click(&mut cx, "Scriptures");
    cx.simulate_keystrokes("alt-l");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.bar_menu.map(|m| m.top), Some(TopMenu::Live));
    });
    assert!(cx.debug_bounds("bar-live-show").is_some());
}

#[gpui::test]
fn typing_in_the_box_never_triggers_live_shortcuts(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    type_box(&mut cx, &operator, "John 3:16");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 1);
    // B, period and PageDown are Black and Go Live outside text fields.
    cx.simulate_keystrokes("b . pagedown ctrl-b");
    cx.run_until_parked();
    operator.read_with(&cx, |o, cx| {
        assert!(!o.masks.any(), "no mask from typing");
        assert!(o.live.is_none(), "PageDown in the box is not Go Live");
        assert_eq!(o.scripture.input.read(cx).text(), "John 3:16b.");
    });
    // From the verse list, PageDown is Go Live again.
    click(&mut cx, "verse-1");
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "verse live", |o| {
        o.on_screen() == Some("John 3:16 (SYA) · John 3:16")
    });
}

#[gpui::test]
fn malformed_or_missing_references_keep_the_previous_state(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    let before = operator.read_with(&cx, |o, _| (selected(o), tab(o).rows.clone()));
    for (typed, expected) in [
        ("John 3:99", "John 3 has 36 verses in SYA"),
        ("John 3:20-22", "Not in SYA: John 3:20-22"),
        ("John 5:1", "John 5 is not in SYA"),
        ("John 22:1", "John has no chapter 22"),
        ("Hezekiah 1:1", "No book is named “Hezekiah”"),
        ("John 3:18-16", "The range ends before it starts"),
        ("John 3:16,18", "Not a reference. Try “John 3:16-18”"),
        ("Genesis 1:1", "Genesis is not in SYA"),
    ] {
        type_box(&mut cx, &operator, typed);
        settle(&mut cx, &operator, typed, |o| note(o).is_some());
        operator.read_with(&cx, |o, _| {
            assert_eq!(note(o).as_deref(), Some(expected), "{typed}");
            assert!(tab(o).note.as_ref().unwrap().error);
            assert_eq!(
                (selected(o), tab(o).rows.clone()),
                before,
                "{typed} keeps state"
            );
            assert_eq!(preview_title(o), Some("John 3:16-18 (SYA)"));
        });
    }
    assert!(cx.debug_bounds("scripture-note").is_some());
    // Indonesian phrasing of the same errors.
    sela::i18n::set_language(sela::i18n::Language::Indonesian);
    type_box(&mut cx, &operator, "Yoh 3:99");
    let indonesian = operator.read_with(&cx, |o, _| note(o));
    type_box(&mut cx, &operator, "Hizkia 1");
    let unknown = operator.read_with(&cx, |o, _| note(o));
    sela::i18n::set_language(sela::i18n::Language::English);
    assert_eq!(
        indonesian.as_deref(),
        Some("Yohanes 3 memiliki 36 ayat dalam SYA")
    );
    assert_eq!(unknown.as_deref(), Some("Tidak ada kitab bernama “Hizkia”"));
    // A book alone is a hint, not an error, and shows suggestions.
    type_box(&mut cx, &operator, "Jo");
    operator.read_with(&cx, |o, _| {
        assert_eq!(note(o).as_deref(), Some("Type a chapter after Joshua"));
        assert!(!tab(o).note.as_ref().unwrap().error);
        assert_eq!(
            tab(o)
                .suggestions
                .iter()
                .map(|b| b.name(sela::i18n::Language::English))
                .collect::<Vec<_>>(),
            ["Joshua", "Job", "Joel", "Jonah", "John"]
        );
    });
    assert!(cx.debug_bounds("scripture-suggestion-4").is_some());
    click(&mut cx, "scripture-suggestion-4");
    cx.simulate_input("4:1");
    settle(&mut cx, &operator, "suggested book", |o| {
        selected(o) == [43_004_001]
    });
    operator.read_with(&cx, |o, cx| {
        assert_eq!(o.scripture.input.read(cx).text(), "John 4:1");
    });
    // Tab accepts the first suggestion; without one it moves focus on.
    type_box(&mut cx, &operator, "Rev");
    cx.simulate_keystrokes("tab");
    operator.read_with(&cx, |o, cx| {
        assert_eq!(o.scripture.input.read(cx).text(), "Revelation ");
    });
    cx.simulate_input("1:1");
    settle(&mut cx, &operator, "missing book note", |o| {
        note(o).as_deref() == Some("Revelation is not in SYA")
    });
}

#[gpui::test]
fn cross_chapter_ranges_and_nonconsecutive_selection(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:36-4:2");
    settle(&mut cx, &operator, "cross-chapter passage", |o| {
        selected(o).len() == 3
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(selected(o), [43_003_036, 43_004_001, 43_004_002]);
        assert_eq!(tab(o).rows.len(), 7, "both chapters are listed");
        assert_eq!(preview_title(o), Some("John 3:36-4:2 (SYA)"));
        assert_eq!(
            o.preview.as_ref().unwrap().slides[0]
                .text
                .replace('\n', " "),
            "36 Alpha end of chapter 4:1 Alpha next chapter 2 Alpha second"
        );
    });
    // Rows: 0 3:15, 1 3:16, 2 3:17, 3 3:18, 4 3:36, 5 4:1, 6 4:2.
    let ctrl = gpui::Modifiers {
        control: true,
        ..Default::default()
    };
    let bounds = cx.debug_bounds("verse-1").unwrap();
    cx.simulate_click(bounds.center(), ctrl);
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            selected(o),
            [43_003_016, 43_003_036, 43_004_001, 43_004_002]
        );
        assert_eq!(preview_title(o), Some("John 3:16, 36-4:2 (SYA)"));
        // Verses apart from each other have slides of their own.
        let slides = &o.preview.as_ref().unwrap().slides;
        assert_eq!(slides.len(), 2);
        assert_eq!(slides[0].label, "John 3:16");
        assert_eq!(slides[1].label, "John 3:36-4:2");
    });
    // Ctrl-click again removes it; a plain click selects one verse; Shift
    // extends from it (consecutive).
    let bounds = cx.debug_bounds("verse-1").unwrap();
    cx.simulate_click(bounds.center(), ctrl);
    assert_eq!(operator.read_with(&cx, |o, _| selected(o)).len(), 3);
    click(&mut cx, "verse-0");
    let bounds = cx.debug_bounds("verse-2").unwrap();
    cx.simulate_click(
        bounds.center(),
        gpui::Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    operator.read_with(&cx, |o, _| {
        assert_eq!(selected(o), [43_003_015, 43_003_016, 43_003_017]);
        assert_eq!(preview_title(o), Some("John 3:15-17 (SYA)"));
    });
    // Keyboard: the list keeps focus; Down moves, Shift+Down extends.
    cx.simulate_keystrokes("down");
    assert_eq!(operator.read_with(&cx, |o, _| selected(o)), [43_003_018]);
    cx.simulate_keystrokes("shift-down shift-down");
    assert_eq!(
        operator.read_with(&cx, |o, _| selected(o)),
        [43_003_018, 43_003_036, 43_004_001]
    );
    cx.simulate_keystrokes("home");
    assert_eq!(operator.read_with(&cx, |o, _| selected(o)), [43_003_015]);
    cx.simulate_keystrokes("ctrl-a");
    assert_eq!(operator.read_with(&cx, |o, _| selected(o)).len(), 7);
    assert!(cx.debug_bounds("scripture-selection-count").is_some());
    // Double-click sends the selection live.
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    double_click(&mut cx, "verse-4");
    // The first click of the double-click selects that verse alone.
    settle(&mut cx, &operator, "double-click live", |o| {
        o.on_screen() == Some("John 3:36 (SYA) · John 3:36")
    });
}

#[gpui::test]
fn translation_switch_keeps_the_verses_and_reports_mismatched_canon(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "3 John 1:14-15");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 2);
    click(&mut cx, "translation-SYB");
    settle(&mut cx, &operator, "switch", |o| {
        tab(o).current.as_deref() == Some("SYB")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(selected(o), [64_001_014]);
        assert_eq!(note(o).as_deref(), Some("Not in SYB: 3 John 1:15"));
        assert!(!tab(o).note.as_ref().unwrap().error);
        assert_eq!(preview_title(o), Some("3 John 1:14 (SYB)"));
        assert_eq!(
            o.preview.as_ref().unwrap().slides[0].text,
            "14 Beta third John 14"
        );
    });
    // SYB lacks John 4: the reference is refused and SYB's state stays.
    type_box(&mut cx, &operator, "John 4:1");
    settle(&mut cx, &operator, "missing chapter", |o| note(o).is_some());
    operator.read_with(&cx, |o, _| {
        assert_eq!(note(o).as_deref(), Some("John 4 is not in SYB"));
        assert_eq!(selected(o), [64_001_014]);
    });
    type_box(&mut cx, &operator, "Gen 1:1");
    settle(&mut cx, &operator, "genesis", |o| {
        selected(o) == [1_001_001]
    });
    // SYA has no Genesis: switching is refused and SYB stays shown.
    click(&mut cx, "translation-SYA");
    cx.run_until_parked();
    operator.read_with(&cx, |o, _| {
        assert_eq!(tab(o).current.as_deref(), Some("SYB"));
        assert_eq!(note(o).as_deref(), Some("Genesis is not in SYA"));
        assert_eq!(selected(o), [1_001_001]);
        assert_eq!(preview_title(o), Some("Genesis 1:1 (SYB)"));
    });
}

#[gpui::test]
fn keyword_search_starts_at_two_characters_and_handles_empty_results(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    click(&mut cx, "scripture-mode-keyword");
    type_box(&mut cx, &operator, "l");
    operator.read_with(&cx, |o, _| {
        assert_eq!(note(o).as_deref(), Some("Type at least 2 characters"));
        assert!(tab(o).rows.is_empty());
    });
    type_box(&mut cx, &operator, "lig");
    settle(&mut cx, &operator, "hits", |o| tab(o).rows.len() == 3);
    operator.read_with(&cx, |o, _| {
        assert!(tab(o).hits);
        assert!(tab(o).selection.is_empty());
        assert_eq!(
            tab(o)
                .rows
                .iter()
                .map(|(id, _)| id.key())
                .collect::<Vec<_>>(),
            [43_003_016, 43_003_017, 43_003_018]
        );
    });
    click(&mut cx, "verse-2");
    assert_eq!(
        operator.read_with(&cx, |o, _| preview_title(o).map(str::to_owned)),
        Some("John 3:18 (SYA)".into())
    );
    // Switching translation re-runs the search there.
    click(&mut cx, "translation-SYB");
    settle(&mut cx, &operator, "no hits in SYB", |o| {
        tab(o).current.as_deref() == Some("SYB") && tab(o).rows.is_empty()
    });
    assert!(cx.debug_bounds("scripture-empty").is_some());
    type_box(&mut cx, &operator, "lamp");
    settle(&mut cx, &operator, "SYB hits", |o| tab(o).rows.len() == 3);
    type_box(&mut cx, &operator, "zzqq");
    settle(&mut cx, &operator, "no results", |o| tab(o).rows.is_empty());
    assert!(cx.debug_bounds("scripture-empty").is_some());
    // An empty box is no query at all.
    type_box(&mut cx, &operator, "");
    operator.read_with(&cx, |o, _| {
        assert_eq!(note(o), None);
        assert!(tab(o).rows.is_empty());
    });
}

#[gpui::test]
fn long_passages_split_into_readable_slides_in_order(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    operator.update(&mut cx, |o, _| o.settings.current.scripture.min_size = 72);
    type_box(&mut cx, &operator, "Psalm 119:1-24");
    settle(&mut cx, &operator, "long passage", |o| {
        selected(o).len() == 24
    });
    let slides = operator.read_with(&cx, |o, _| o.preview.as_ref().unwrap().slides.clone());
    assert_eq!(slides.len(), 4);
    let joined: Vec<String> = slides.iter().map(|s| s.text.replace('\n', " ")).collect();
    let all = joined.join(" ");
    let mut at = 0;
    for verse in 1..=24 {
        let needle = format!("{verse} Psalm line {verse} ");
        let found = all[at..].find(&needle).expect("verses in order") + at;
        at = found + needle.len();
    }
    assert_eq!(slides[0].label, "Psalms 119:1-6");
    // Live steps through the pages with their own reference footers.
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "first page", |o| {
        o.on_screen() == Some("Psalms 119:1-24 (SYA) · Psalms 119:1-6")
    });
    click(&mut cx, "live-next");
    settle(&mut cx, &operator, "second page", |o| {
        o.on_screen() == Some("Psalms 119:1-24 (SYA) · Psalms 119:7-12")
    });
}

/// Options › Main Output › Scripture reaches Preview and open items of the
/// Schedule at once and Live with the next cue.
#[gpui::test]
fn scripture_options_lay_out_everything_but_the_slide_on_screen(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "Psalm 119:1-24");
    settle(&mut cx, &operator, "long passage", |o| {
        selected(o).len() == 24
    });
    click(&mut cx, "scripture-add");
    let id = operator.update(&mut cx, |o, _| {
        let id = o.schedule.entries().last().unwrap().id;
        o.open_item(id, true);
        id
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    let last = |o: &Operator| o.preview.as_ref().unwrap().slides.len() - 1;
    let (before, verse) = operator.update(&mut cx, |o, _| {
        o.preview_slide = last(o);
        let verse = o.preview.as_ref().unwrap().verses[last(o)];
        (o.live.as_ref().unwrap().slides.clone(), verse)
    });

    cx.simulate_keystrokes("alt-e up enter");
    click(&mut cx, "options-tab-scripture");
    for knob in [
        "options-verse-apart",
        "options-verse-abbreviate",
        "options-verse-numbers",
        "options-verse-place",
        "options-verse-place-0",
        // Off while the option it belongs to is off.
        "options-verse-flow",
        "options-verse-size",
    ] {
        click(&mut cx, knob);
    }
    assert!(cx.debug_bounds("options-verse-size-0").is_none());
    click(&mut cx, "options-verse-flow");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "laid out again", |o| {
        o.preview.as_ref().is_some_and(|p| p.slides.len() == 24)
    });
    operator.read_with(&cx, |o, _| {
        let item = o.preview.as_ref().unwrap();
        assert!(item.slides[2].text.starts_with("Psalm line 3 "));
        assert_eq!(reference(&item.slides[2]), Some("Ps 119:3 (SYA)"));
        let shown = item.slides[2].verse.as_ref().unwrap();
        assert!(shown.reference.as_ref().unwrap().before);
        assert_eq!(item.verses[o.preview_slide], verse, "the same verse");
        assert_eq!(o.item_slides.item(id).unwrap().slides.len(), 24);
        assert!(Arc::ptr_eq(&o.live.as_ref().unwrap().slides, &before));
    });
    settle(&mut cx, &operator, "faces", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the new slides", |o| {
        o.live.as_ref().unwrap().slides.len() == 24 && o.on_screen().is_some()
    });
    let path = sela::settings::path_in(dir.path());
    settle(&mut cx, &operator, "settings written", |_| {
        std::fs::read_to_string(&path).is_ok_and(|text| text.contains("scripture_place=before"))
    });
}

/// "Enable support for displaying scriptures" takes the Scriptures tab away and
/// nothing else: verses of the Schedule are shown as before.
#[gpui::test]
fn scripture_support_off_takes_only_the_tab_away(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    click(&mut cx, "scripture-add");
    let input = operator.read_with(&cx, |o, _| o.scripture.input.clone());
    cx.update(|window, cx| input.read(cx).focus_handle(cx).focus(window, cx));
    let options = |cx: &mut VisualTestContext, last: &'static str| {
        cx.simulate_keystrokes("alt-e up enter");
        click(cx, "options-tab-scripture");
        click(cx, "options-scripture-support");
        click(cx, last);
    };
    options(&mut cx, "dialog-cancel");
    assert!(cx.debug_bounds("Scriptures").is_some(), "canceled");
    // The Scripture list of the Song Editor goes with it.
    let used = |cx: &VisualTestContext| {
        cx.read(|cx| cx.global::<crate::song_library::ScriptureUse>().clone())
    };
    assert_eq!(used(&cx).translation.as_deref(), Some("SYA"));
    assert!(used(&cx).options.is_some());
    options(&mut cx, "dialog-confirm");
    assert!(used(&cx).options.is_none());
    assert!(cx.debug_bounds("Scriptures").is_none());
    assert!(cx.debug_bounds("Media").is_some());
    assert_eq!(operator.read_with(&cx, |o, _| o.tab), 0);
    // The box that had the focus is gone; the keys still work.
    cx.simulate_keystrokes("tab enter");
    assert_eq!(operator.read_with(&cx, |o, _| o.tab), 2, "Media is next");
    click(&mut cx, "Songs");
    operator.update_in(&mut cx, |o, window, cx| {
        o.activate(Control::TabScriptures, window, cx);
        assert_eq!(o.tab, 0);
        let id = o.schedule.entries()[0].id;
        o.select_entry(id);
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    settle(&mut cx, &operator, "faces", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the verses", |o| {
        o.on_screen()
            .is_some_and(|shown| shown.starts_with("John 3:16-18"))
    });
    let path = sela::settings::path_in(dir.path());
    settle(&mut cx, &operator, "settings written", |_| {
        std::fs::read_to_string(&path).is_ok_and(|text| text.contains("scripture_support=0"))
    });
    options(&mut cx, "dialog-confirm");
    click(&mut cx, "Scriptures");
    assert_eq!(operator.read_with(&cx, |o, _| o.tab), 1);
}

/// Options › Scripture: the fonts reach Preview and the Schedule at once, a font
/// that is not installed is named, and a theme's own font stays.
#[gpui::test]
fn scripture_fonts_reach_verses_and_a_theme_keeps_its_own(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    click(&mut cx, "scripture-add");
    let id = operator.update(&mut cx, |o, _| {
        let id = o.schedule.entries()[0].id;
        o.open_item(id, true);
        id
    });
    cx.simulate_keystrokes("alt-e up enter");
    click(&mut cx, "options-tab-scripture");
    for knob in [
        "verse-font-style",
        "verse-font-style-2",
        "verse-number-color",
        "verse-number-color-3",
        "verse-number-size",
        "verse-number-size-7",
        "verse-reference-style",
    ] {
        click(&mut cx, knob);
    }
    // The arrows choose in place, as in every list.
    cx.simulate_keystrokes("escape down down down");
    // A size from the settings file goes to the next one of the list.
    operator.update(&mut cx, |o, _| {
        let draft = o.settings.scripture.draft.as_mut().unwrap();
        draft.reference_font.percent = 35;
    });
    click(&mut cx, "verse-reference-size");
    cx.simulate_keystrokes("escape down");
    operator.read_with(&cx, |o, _| {
        let draft = o.settings.scripture.draft.as_ref().unwrap();
        assert_eq!(draft.reference_font.percent, 40);
    });
    // It has nothing to choose while the slides have no numbers.
    click(&mut cx, "options-verse-numbers");
    click(&mut cx, "verse-number-style");
    assert!(cx.debug_bounds("verse-number-style-1").is_none());
    click(&mut cx, "options-verse-numbers");
    click(&mut cx, "dialog-confirm");
    let ready = |o: &Operator| {
        let shown = o.preview.as_ref().filter(|p| p.resolved.is_some());
        shown.is_some_and(|p| p.slides[0].format.bold == Some(true))
    };
    settle(&mut cx, &operator, "dressed", ready);
    let color = Some(crate::song_library::palette()[0][2]);
    operator.read_with(&cx, |o, _| {
        for item in [o.preview.as_ref(), o.item_slides.item(id)] {
            let slide = &item.unwrap().slides[0];
            let verse = slide.verse.as_ref().unwrap();
            assert_eq!(verse.number_font.color, color);
            assert_eq!(verse.number_font.percent, 100);
            assert_eq!(verse.reference_font.style, Some((false, true)));
        }
        let faces = &o.preview.as_ref().unwrap().resolved.as_ref().unwrap()[0];
        let reference = faces.part(sela::scene::Part::Reference);
        assert_eq!(reference.face().bytes(), sela::fonts::BUNDLED);
        assert_eq!(faces.face().bytes(), sela::fonts::BUNDLED_BOLD);
        assert!(o.theme_notes().is_empty());
    });
    let path = sela::settings::path_in(dir.path());
    settle(&mut cx, &operator, "settings written", |_| {
        std::fs::read_to_string(&path).is_ok_and(|text| {
            text.contains("scripture_reference_font_style=italic")
                && text.contains("scripture_number_font_size=100")
        })
    });

    operator.update(&mut cx, |o, _| {
        let options = &mut o.settings.current.scripture;
        options.words_font.name = Some("Sela Missing Words".into());
        options.reference_font.name = Some("Sela Missing Reference".into());
    });
    let notes = ["Words", "Reference"]
        .map(|part| format!("Font “Sela Missing {part}” is not installed · showing DejaVu Sans"));
    settle(&mut cx, &operator, "both are named", |o| {
        o.theme_notes() == notes
    });
    // Installed after all: they are looked for again.
    operator.update(&mut cx, |o, cx| {
        let words = |o: &Operator| o.preview.as_ref().unwrap().slides[0].format.font.clone();
        assert_eq!(words(o).as_deref(), Some("Sela Missing Words"));
        let preview = o.preview.as_mut().unwrap();
        let mut slides = preview.slides.to_vec();
        slides.iter_mut().for_each(|slide| slide.format.font = None);
        preview.slides = slides.into();
        let before = preview.resolved.clone().unwrap();
        o.fonts_scanned(cx);
        let after = o.preview.as_ref().unwrap().resolved.as_ref();
        assert!(after.is_none_or(|after| !Arc::ptr_eq(after, &before)));
    });
    // A theme with a font of its own.
    operator.update(&mut cx, |o, _| {
        let mut theme = sela::theme::Theme::new("Own");
        theme.format.font = Some("Sela Theme Face".into());
        theme.format.bold = Some(false);
        o.schedule.set_theme(&[id], Some(&theme));
        o.select_entry(id);
    });
    settle(&mut cx, &operator, "the theme's font", |o| {
        let shown = o.preview.as_ref().filter(|p| p.entry == Some(id));
        shown.is_some_and(|p| {
            let format = &p.slides[0].format;
            format.font.as_deref() == Some("Sela Theme Face") && format.bold == Some(false)
        })
    });
}

#[gpui::test]
fn corrupt_translation_files_are_rebuilt_or_listed_unusable(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |profile| {
        let folder = profile.join("Scripture");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("SYA.selabible"),
            b"not a database, damaged on disk",
        )
        .unwrap();
        std::fs::write(folder.join("USER.selabible"), b"also damaged").unwrap();
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            tab(o).message.clone(),
            Some(("Rebuilt SYA from the bundled copy".into(), false))
        );
        assert_eq!(tab(o).translations.len(), 3);
        assert_eq!(tab(o).current.as_deref(), Some("SYA"));
    });
    assert!(cx.debug_bounds("scripture-message").is_some());
    // The damage is said in words on the row, not only by its colour.
    let label = |o: &Operator| {
        let entry = tab(o).translations.iter().find(|e| e.info.id == "USER");
        translation_label(entry.unwrap())
    };
    assert_eq!(operator.read_with(&cx, |o, _| label(o)), "USER (damaged)");
    click(&mut cx, "translation-USER");
    operator.read_with(&cx, |o, _| {
        assert_eq!(tab(o).current.as_deref(), Some("SYA"));
        assert!(
            note(o).is_some_and(
                |n| n.starts_with("USER is damaged: the file fails a check (")
                    || n == "USER is damaged: not a Sela Bible file, or one from a newer Sela"
            ),
            "{:?}",
            note(o)
        );
    });
    // The reason is phrased in the UI language too, not the worker's English.
    sela::i18n::set_language(sela::i18n::Language::Indonesian);
    click(&mut cx, "translation-SYB");
    cx.run_until_parked();
    click(&mut cx, "translation-USER");
    let indonesian = operator.read_with(&cx, |o, _| note(o));
    let indonesian_label = operator.read_with(&cx, |o, _| label(o));
    sela::i18n::set_language(sela::i18n::Language::English);
    assert_eq!(indonesian_label, "USER (rusak)");
    assert!(
        indonesian
            .as_deref()
            .is_some_and(|n| n.starts_with("USER rusak: ")
                && (n.contains("berkas gagal diperiksa")
                    || n.contains("bukan berkas Alkitab Sela"))),
        "{indonesian:?}"
    );
    // The rebuilt bundle works.
    type_box(&mut cx, &operator, "John 3:16");
    settle(&mut cx, &operator, "passage", |o| {
        selected(o) == [43_003_016]
    });
}

#[gpui::test]
fn importing_a_user_file_adds_a_restricted_translation(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    let file = dir.path().join("synthetic-zefania.xml");
    std::fs::write(
        &file,
        r#"<XMLBIBLE biblename="Synthetic Zefania"><INFORMATION><identifier>SZEF</identifier>
        <language>IND</language><rights>Synthetic rights</rights></INFORMATION>
        <BIBLEBOOK bnumber="43"><CHAPTER cnumber="3"><VERS vnumber="16">Teks sintetis enam belas</VERS>
        <VERS vnumber="17">Teks sintetis tujuh belas</VERS></CHAPTER></BIBLEBOOK></XMLBIBLE>"#,
    )
    .unwrap();
    // Import Bible… asks for one file (no folders); cancelling imports nothing.
    click(&mut cx, "scripture-import");
    assert!(cx.did_prompt_for_paths(), "Import Bible… asks for a file");
    // A second click while that dialog is open asks for nothing more.
    click(&mut cx, "scripture-import");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        None
    });
    cx.run_until_parked();
    assert!(
        !cx.did_prompt_for_paths(),
        "one Import Bible… dialog at a time"
    );
    assert_eq!(
        operator.read_with(&cx, |o, _| tab(o).importing.clone()),
        None
    );
    // While an import runs the button is disabled and asks for nothing.
    operator.update(&mut cx, |o, _| o.scripture.importing = Some("busy".into()));
    cx.run_until_parked();
    click(&mut cx, "scripture-import");
    assert!(
        !cx.did_prompt_for_paths(),
        "no second import while one runs"
    );
    operator.update(&mut cx, |o, _| o.scripture.importing = None);
    cx.run_until_parked();
    click(&mut cx, "scripture-import");
    assert!(cx.did_prompt_for_paths());
    let picked = file.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![picked]));
    cx.run_until_parked();
    assert_eq!(
        operator.read_with(&cx, |o, _| tab(o).importing.clone()),
        Some("synthetic-zefania.xml".into()),
        "the picked file is being imported"
    );
    settle(&mut cx, &operator, "import", |o| tab(o).importing.is_none());
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            tab(o).message.clone(),
            Some(("Imported SZEF: 2 verses, 0 notes".into(), false))
        );
    });
    settle(&mut cx, &operator, "catalog refresh", |o| {
        tab(o).translations.len() == 3
    });
    click(&mut cx, "translation-SZEF");
    type_box(&mut cx, &operator, "Yoh 3:16-17");
    settle(&mut cx, &operator, "imported passage", |o| {
        selected(o).len() == 2
    });
    operator.read_with(&cx, |o, _| {
        let entry = tab(o).current_entry().unwrap();
        assert!(!entry.info.redistributable, "imported rights are unknown");
        // Shown and spoken in words, not only in the accessible name.
        assert_eq!(
            translation_label(entry),
            "SZEF · Synthetic Zefania (restricted)"
        );
        assert_eq!(
            translation_label(&tab(o).translations[0]),
            "SYA · Synthetic SYA"
        );
        // An Indonesian text gets Indonesian book names on its slides.
        assert_eq!(preview_title(o), Some("Yohanes 3:16-17 (SZEF)"));
    });
    // A file that is not a Bible is refused with its reason.
    std::fs::write(&file, b"<song/>").unwrap();
    operator.update(&mut cx, |o, _| o.start_scripture_import(file.clone()));
    settle(&mut cx, &operator, "refused import", |o| {
        tab(o).importing.is_none()
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| tab(o).message.clone()),
        Some((
            "Import failed: not an OSIS, USFX or Zefania file".into(),
            true
        ))
    );
}

#[gpui::test]
fn scripture_schedule_items_are_pinned_snapshots_that_survive_save_and_reopen(
    cx: &mut TestAppContext,
) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    // Nothing selected yet: Add to Schedule explains instead of adding.
    click(&mut cx, "scripture-add");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.schedule.entries().len()),
        0
    );
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    click(&mut cx, "scripture-add");
    // Nonconsecutive verses make a second item.
    type_box(&mut cx, &operator, "John 3:36-4:2");
    settle(&mut cx, &operator, "second passage", |o| {
        selected(o) == [43_003_036, 43_004_001, 43_004_002]
    });
    let ctrl = gpui::Modifiers {
        control: true,
        ..Default::default()
    };
    let bounds = cx.debug_bounds("verse-5").unwrap();
    cx.simulate_click(bounds.center(), ctrl);
    click(&mut cx, "scripture-add");
    click(&mut cx, "Songs");
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    add_song(&mut cx, &operator, "Signal Hymn");
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            entry_titles(o),
            ["John 3:16-18 (SYA)", "John 3:36; 4:2 (SYA)", "Signal Hymn"]
        );
        let first = o.schedule.entries()[0].scripture.as_ref().unwrap();
        assert_eq!(first.translation, "SYA");
        assert_eq!(first.verses.len(), 3);
        assert_eq!(
            tab(o).message.clone(),
            Some(("Added John 3:36; 4:2 (SYA) to the schedule".into(), false))
        );
    });
    // Selecting the item previews its own verses at once, with no library read.
    click(&mut cx, "schedule-item-0");
    operator.read_with(&cx, |o, _| {
        let entry = o.schedule.entries()[0].id;
        assert_eq!(previewed(o), Some((Some(entry), "John 3:16-18 (SYA)")));
        assert!(o.selected_song.is_none());
    });
    // Live from the schedule item.
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "scripture item live", |o| {
        o.on_screen() == Some("John 3:16-18 (SYA) · John 3:16-18")
    });

    // Save: with the verses in place between the song items.
    cx.update(|window, cx| operator.read(cx).focus.clone().focus(window, cx));
    cx.simulate_keystrokes("ctrl-s");
    let typed = dir.path().join("Scripture service");
    cx.simulate_new_path_selection(move |_| Some(typed));
    settle(&mut cx, &operator, "saved", |o| {
        o.schedule.path().is_some() && !o.schedule.is_dirty()
    });
    let file = dir.path().join("Scripture service.selaschedule");
    let document: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(document["version"], sela::schedule_file::LOOKS_VERSION);
    let kinds: Vec<&str> = document["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["scripture", "scripture", "song"]);
    assert_eq!(document["items"][0]["verses"][1][1], "Alpha verse 17 light");

    // The translation file vanishing does not matter: the snapshot plays.
    // It can only vanish while Sela does not hold it open (Windows refuses
    // to delete an open file), so the scripture worker closes it first.
    operator.update(&mut cx, |o, _| o.scripture.close_translation_files());
    std::fs::remove_file(dir.path().join("Scripture").join("SYA.selabible")).unwrap();
    let before: Vec<_> = operator.read_with(&cx, |o, _| {
        o.schedule.entries().iter().map(|e| e.id).collect()
    });
    open_file(&mut cx, &operator, &file);
    settle(&mut cx, &operator, "reopened", |o| {
        o.schedule.entries().len() == 3
            && o.schedule.entries().iter().all(|e| !before.contains(&e.id))
            && !o.schedule.is_dirty()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            entry_titles(o),
            ["John 3:16-18 (SYA)", "John 3:36; 4:2 (SYA)", "Signal Hymn"]
        );
        assert!(o.schedule.entries()[2].scripture.is_none());
    });
    click(&mut cx, "schedule-item-1");
    operator.read_with(&cx, |o, _| {
        let item = o.preview.as_ref().unwrap();
        assert_eq!(item.title, "John 3:36; 4:2 (SYA)");
        assert_eq!(
            item.slides[0].text.replace('\n', " "),
            "36 Alpha end of chapter"
        );
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "reopened item live", |o| {
        o.on_screen() == Some("John 3:36; 4:2 (SYA) · John 3:36")
    });
}

/// Reviewer blocker: a catalog refresh after an import (successful or not)
/// re-ran the typed reference and replaced Preview, the schedule selection
/// and the manual verse selection with no operator action.
#[gpui::test]
fn a_catalog_refresh_after_an_import_leaves_preview_and_selection_alone(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    // A manual (Ctrl+click) selection that differs from the typed range.
    let ctrl = gpui::Modifiers {
        control: true,
        ..Default::default()
    };
    let bounds = cx.debug_bounds("verse-2").unwrap();
    cx.simulate_click(bounds.center(), ctrl);
    assert_eq!(
        operator.read_with(&cx, |o, _| selected(o)),
        [43_003_016, 43_003_018]
    );
    // The operator moves on to a song in the schedule.
    click(&mut cx, "Songs");
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "song preview", |o| {
        preview_title(o) == Some("Signal Hymn")
    });
    let entry = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    click(&mut cx, "Scriptures");
    let good = dir.path().join("refresh-zefania.xml");
    std::fs::write(
        &good,
        r#"<XMLBIBLE biblename="Refresh"><INFORMATION><identifier>SREF</identifier></INFORMATION>
        <BIBLEBOOK bnumber="43"><CHAPTER cnumber="3"><VERS vnumber="16">Refresh</VERS></CHAPTER>
        </BIBLEBOOK></XMLBIBLE>"#,
    )
    .unwrap();
    let bad = dir.path().join("not-a-bible.xml");
    std::fs::write(&bad, b"<song/>").unwrap();
    for (file, translations) in [(bad, 2), (good, 3)] {
        operator.update(&mut cx, |o, _| o.start_scripture_import(file));
        settle(&mut cx, &operator, "import and catalog refresh", |o| {
            tab(o).importing.is_none()
                && !tab(o).catalog_pending
                && tab(o).translations.len() == translations
        });
        // Give any passage the refresh might have asked for time to land.
        for _ in 0..20 {
            operator.update(&mut cx, |o, cx| o.poll(cx));
            cx.run_until_parked();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        operator.read_with(&cx, |o, _| {
            assert_eq!(previewed(o), Some((Some(entry), "Signal Hymn")));
            assert_eq!(o.selected_entry, Some(entry), "schedule selection stays");
            assert_eq!(
                selected(o),
                [43_003_016, 43_003_018],
                "manual selection stays"
            );
            assert_eq!(tab(o).current.as_deref(), Some("SYA"));
        });
    }
}

/// Reviewer major: a translation switch with nothing selected, or after a
/// keyword hit outside the shown reference, was refused with a wrong note.
#[gpui::test]
fn translation_switch_with_no_selection_or_after_keyword_hits(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    let ctrl = gpui::Modifiers {
        control: true,
        ..Default::default()
    };
    for row in ["verse-1", "verse-2", "verse-3"] {
        let bounds = cx.debug_bounds(row).unwrap();
        cx.simulate_click(bounds.center(), ctrl);
    }
    assert!(operator.read_with(&cx, |o, _| selected(o)).is_empty());
    // Nothing selected: the referenced verses are selected in SYB.
    click(&mut cx, "translation-SYB");
    settle(&mut cx, &operator, "switch with no selection", |o| {
        tab(o).current.as_deref() == Some("SYB")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(note(o), None);
        assert_eq!(selected(o), [43_003_016, 43_003_017, 43_003_018]);
        assert_eq!(preview_title(o), Some("John 3:16-18 (SYB)"));
    });
    // A keyword hit outside John 3, then back to Reference mode: the switch
    // does not reload John 3 with the hit kept.
    click(&mut cx, "scripture-mode-keyword");
    type_box(&mut cx, &operator, "third");
    settle(&mut cx, &operator, "hits", |o| tab(o).rows.len() == 1);
    click(&mut cx, "verse-0");
    assert_eq!(operator.read_with(&cx, |o, _| selected(o)), [64_001_014]);
    click(&mut cx, "scripture-mode-reference");
    click(&mut cx, "translation-SYA");
    settle(&mut cx, &operator, "switch after hits", |o| {
        tab(o).current.as_deref() == Some("SYA")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(note(o), None, "no false 'Not in SYA' note");
        assert!(tab(o).selection.is_empty());
        // Preview keeps the hit the operator chose.
        assert_eq!(preview_title(o), Some("3 John 1:14 (SYB)"));
    });
}

/// Reviewer minor: a switch while a reply for the old translation was in
/// flight could be reverted by it, or label the old text with the new id.
#[gpui::test]
fn a_switch_while_a_reply_is_in_flight_is_not_reverted_or_mislabelled(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    // Typed, and SYB clicked before the SYA passage is polled.
    type_box(&mut cx, &operator, "John 3:16");
    click(&mut cx, "translation-SYB");
    settle(&mut cx, &operator, "typed reference in SYB", |o| {
        preview_title(o) == Some("John 3:16 (SYB)")
    });
    for _ in 0..20 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert_eq!(tab(o).current.as_deref(), Some("SYB"));
        assert_eq!(selected(o), [43_003_016]);
        assert_eq!(
            o.preview.as_ref().unwrap().slides[0].text,
            "16 Beta verse 16\nlamp"
        );
    });
    // Keyword hits in SYB; switch to SYA and Add before the new search
    // lands: the SYB text is never pinned as SYA.
    click(&mut cx, "scripture-mode-keyword");
    type_box(&mut cx, &operator, "lamp");
    settle(&mut cx, &operator, "SYB hits", |o| tab(o).rows.len() == 3);
    click(&mut cx, "verse-0");
    click(&mut cx, "translation-SYA");
    operator.update(&mut cx, |o, _| o.add_scripture_to_schedule());
    operator.read_with(&cx, |o, _| {
        // The SYB hits are gone with the switch, so nothing is selected.
        assert!(o.schedule.entries().is_empty(), "{:?}", entry_titles(o));
    });
}

/// Reviewer minor (round 2): a typed reference still loading while another
/// one is shown must be looked up in the new translation, not replaced by
/// the shown reference.
#[gpui::test]
fn a_switch_while_a_typed_reference_loads_over_a_shown_one_keeps_the_typed_one(
    cx: &mut TestAppContext,
) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16");
    settle(&mut cx, &operator, "shown passage", |o| {
        preview_title(o) == Some("John 3:16 (SYA)")
    });
    // Typed, and SYB clicked before the SYA passage is polled.
    type_box(&mut cx, &operator, "3 John 1:14");
    assert_eq!(
        operator.read_with(&cx, |o, _| preview_title(o).map(str::to_owned)),
        Some("John 3:16 (SYA)".into()),
        "the typed passage has not landed yet"
    );
    click(&mut cx, "translation-SYB");
    settle(&mut cx, &operator, "typed reference in SYB", |o| {
        preview_title(o) == Some("3 John 1:14 (SYB)")
    });
    for _ in 0..20 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert_eq!(tab(o).current.as_deref(), Some("SYB"));
        assert_eq!(selected(o), [64_001_014]);
        assert_eq!(preview_title(o), Some("3 John 1:14 (SYB)"));
    });
}

/// Reviewer minor (round 2): with no usable translation the typed text
/// went nowhere, and the refresh after an import that made one usable did
/// not look it up. It now fills the list; Preview still stays.
#[gpui::test]
fn text_typed_with_no_usable_translation_applies_once_an_import_adds_one(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab_with(
        cx,
        |profile| {
            let folder = profile.join("Scripture");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("USER.selabible"), b"damaged").unwrap();
        },
        Vec::new(),
    );
    assert_eq!(operator.read_with(&cx, |o, _| tab(o).current.clone()), None);
    click(&mut cx, "Songs");
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "song preview", |o| {
        preview_title(o) == Some("Signal Hymn")
    });
    click(&mut cx, "Scriptures");
    type_box(&mut cx, &operator, "John 3:16");
    operator.read_with(&cx, |o, _| assert!(cx_has_rows(o, 0)));
    let file = dir.path().join("later-zefania.xml");
    std::fs::write(
        &file,
        r#"<XMLBIBLE biblename="Later"><INFORMATION><identifier>SLAT</identifier></INFORMATION>
        <BIBLEBOOK bnumber="43"><CHAPTER cnumber="3"><VERS vnumber="16">Later sixteen</VERS>
        <VERS vnumber="17">Later seventeen</VERS></CHAPTER></BIBLEBOOK></XMLBIBLE>"#,
    )
    .unwrap();
    operator.update(&mut cx, |o, _| o.start_scripture_import(file));
    settle(
        &mut cx,
        &operator,
        "typed text in the imported translation",
        |o| tab(o).current.as_deref() == Some("SLAT") && selected(o) == [43_003_016],
    );
    for _ in 0..20 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    operator.read_with(&cx, |o, _| {
        assert!(cx_has_rows(o, 2));
        assert_eq!(selected(o), [43_003_016]);
        assert_eq!(
            preview_title(o),
            Some("Signal Hymn"),
            "only an operator action changes Preview"
        );
    });
}

/// Short Name… of an imported translation: the tab and its Preview follow,
/// what was scheduled or is live stays what it was (M4-04b).
#[gpui::test]
fn an_imported_translation_gets_another_short_name(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    let file = dir.path().join("bible.xml");
    std::fs::write(
        &file,
        r#"<XMLBIBLE biblename="Synthetic"><INFORMATION><identifier>INDTB</identifier>
        <language>IND</language></INFORMATION><BIBLEBOOK bnumber="43"><CHAPTER cnumber="3">
        <VERS vnumber="16">Teks enam belas</VERS><VERS vnumber="17">Teks tujuh belas</VERS>
        </CHAPTER></BIBLEBOOK></XMLBIBLE>"#,
    )
    .unwrap();
    let other = dir.path().join("other.xml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&other, text.replace("INDTB", "MMM")).unwrap();
    for (file, count) in [(file, 3), (other, 4)] {
        operator.update(&mut cx, |o, _| o.start_scripture_import(file));
        settle(&mut cx, &operator, "import", |o| {
            tab(o).translations.len() == count
        });
    }
    click(&mut cx, "translation-INDTB");
    type_box(&mut cx, &operator, "Yoh 3:16");
    let old = "Yohanes 3:16 (INDTB)";
    settle(&mut cx, &operator, "passage", |o| {
        preview_title(o) == Some(old)
    });
    click(&mut cx, "scripture-add");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    settle(&mut cx, &operator, "faces", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());

    // Those of Sela itself keep their names.
    right_click(&mut cx, "translation-SYA");
    assert!(cx.debug_bounds("translation-menu").is_none());

    // By key, below the row; Escape gives the row its focus back.
    let row = |o: &Operator, id: &str| {
        let at = tab(o).translations.iter().position(|e| e.info.id == id);
        tab(o).translation_focus[at.unwrap()].clone()
    };
    let handle = operator.read_with(&cx, |o, _| row(o, "INDTB"));
    cx.update(|window, cx| handle.focus(window, cx));
    cx.simulate_keystrokes("shift-f10");
    let drawn = cx.debug_bounds("translation-INDTB").unwrap();
    let menu = cx.debug_bounds("translation-menu").unwrap();
    assert_eq!(menu.origin.y, drawn.bottom());
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("translation-menu").is_none());
    assert!(cx.update(|window, _| handle.is_focused(window)));

    // Refused names stay in the box, with the reason.
    right_click(&mut cx, "translation-INDTB");
    click(&mut cx, "translation-menu-name");
    for (name, why) in [
        ("sya", "Another translation is called sya."),
        (
            "T B",
            "Use 1 to 16 letters or digits. - and _ may follow them.",
        ),
    ] {
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input(name);
        cx.simulate_keystrokes("enter");
        operator.read_with(&cx, |o, _| {
            assert_eq!(o.dialog, Some(crate::operator::Dialog::BibleName));
            assert_eq!(o.dialog_message.as_deref(), Some(why));
        });
    }
    // A translation chosen while the name changes is not lost with the old one.
    click(&mut cx, "dialog-cancel");
    click(&mut cx, "translation-SYA");
    settle(&mut cx, &operator, "the other one", |o| {
        preview_title(o) == Some("John 3:16 (SYA)")
    });
    right_click(&mut cx, "translation-INDTB");
    click(&mut cx, "translation-menu-name");
    cx.simulate_input("TB");
    click(&mut cx, "dialog-confirm");
    click(&mut cx, "translation-INDTB");
    let new = "Yohanes 3:16 (TB)";
    settle(&mut cx, &operator, "the new name", |o| {
        preview_title(o) == Some(new)
    });
    let ids = |o: &Operator| -> Vec<String> {
        let entries = &tab(o).translations;
        entries.iter().map(|e| e.info.id.clone()).collect()
    };
    operator.read_with(&cx, |o, _| {
        assert_eq!(ids(o), ["SYA", "SYB", "MMM", "TB"]);
        assert_eq!(tab(o).current.as_deref(), Some("TB"));
        assert_eq!(entry_titles(o), [old]);
        assert_eq!(o.live.as_ref().unwrap().title, old);
        assert_eq!(row(o, "TB"), handle, "the row keeps its focus");
    });

    // The verses in Preview follow without being asked for again, and the
    // row moves to its place by name.
    right_click(&mut cx, "translation-TB");
    click(&mut cx, "translation-menu-name");
    cx.simulate_input("AAA");
    cx.simulate_keystrokes("enter");
    settle(&mut cx, &operator, "renamed again", |o| {
        preview_title(o) == Some("Yohanes 3:16 (AAA)")
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(ids(o), ["SYA", "SYB", "AAA", "MMM"]);
        assert_eq!(row(o, "AAA"), handle, "the focus moves with it");
        assert_eq!(entry_titles(o), [old]);
        let said = Some(("TB is now called AAA".to_owned(), false));
        assert_eq!(tab(o).message, said);
    });
    click(&mut cx, "scripture-add");
    let titles = operator.read_with(&cx, |o, _| entry_titles(o));
    assert_eq!(titles, [old, "Yohanes 3:16 (AAA)"]);
}

/// Edit Item… on Bible verses changes the words of that item only (M1-09d).
/// The copy, the Bible and the slide on the output keep theirs.
#[gpui::test]
fn edit_item_changes_the_words_of_one_item_of_verses(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "John 3:16-18");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 3);
    click(&mut cx, "scripture-add");
    click(&mut cx, "scripture-add");
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "schedule-item-0");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    let words = |o: &Operator, at: usize| -> Vec<String> {
        let verses = &o.schedule.entries()[at].scripture.as_ref().unwrap().verses;
        verses.iter().map(|(_, text)| text.clone()).collect()
    };
    let field = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("ctrl-a backspace");
    };
    let before = operator.read_with(&cx, |o, _| words(o, 0));
    let open = |cx: &mut VisualTestContext| {
        right_click(cx, "schedule-item-0");
        click(cx, "item-menu-edit");
        assert!(cx.debug_bounds("item-verses-dialog").is_some());
    };

    // OK without a change, and Cancel after one, leave it alone.
    open(&mut cx);
    click(&mut cx, "dialog-confirm");
    open(&mut cx);
    cx.simulate_input("Other ");
    click(&mut cx, "dialog-cancel");
    operator.read_with(&cx, |o, _| {
        assert_eq!(words(o, 0), before);
        assert_eq!(entry_titles(o)[0], "John 3:16-18 (SYA)");
    });

    // An empty verse is shown and nothing is stored.
    open(&mut cx);
    click(&mut cx, "item-verse-1");
    field(&mut cx);
    click(&mut cx, "item-verse-2");
    click(&mut cx, "dialog-confirm");
    assert!(cx.debug_bounds("item-verses-message").is_some());
    operator.read_with(&cx, |o, _| assert_eq!(words(o, 0), before));
    // The cursor is in it. Line ends of the field are not part of the words.
    cx.simulate_input("Changed words");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("for this service");
    click(&mut cx, "dialog-confirm");
    let changed = "Changed words for this service";
    let live = operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        let mut wanted = before.clone();
        wanted[1] = changed.into();
        assert_eq!(words(o, 0), wanted);
        assert_eq!(words(o, 1), before, "the copy");
        let (edited, plain) = ("John 3:16-18 (SYA, edited)", "John 3:16-18 (SYA)");
        assert_eq!(entry_titles(o), [edited, plain]);
        let item = o.preview.as_ref().unwrap();
        assert_eq!(item.title, edited);
        assert!(item.slides[0].text.replace('\n', " ").contains(changed));
        assert_eq!(reference(&item.slides[0]), Some(plain));
        let live = o.live.as_ref().unwrap();
        assert!(!live.slides[0].text.replace('\n', " ").contains(changed));
        live.slides.clone()
    });
    settle(&mut cx, &operator, "faces", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the new words", |o| {
        o.on_screen() == Some("John 3:16-18 (SYA, edited) · John 3:16-18")
    });
    operator.read_with(&cx, |o, _| {
        assert_ne!(o.live.as_ref().unwrap().slides[0].text, live[0].text);
    });

    // They are saved with the schedule, and it knows that it changed.
    cx.update(|window, cx| operator.read(cx).focus.clone().focus(window, cx));
    cx.simulate_keystrokes("ctrl-s");
    let typed = dir.path().join("Edited");
    cx.simulate_new_path_selection(move |_| Some(typed));
    settle(&mut cx, &operator, "saved", |o| {
        o.schedule.path().is_some() && !o.schedule.is_dirty()
    });
    open_file(&mut cx, &operator, &dir.path().join("Edited.selaschedule"));
    settle(&mut cx, &operator, "reopened", |o| {
        o.schedule.entries().len() == 2 && words(o, 0)[1] == changed
    });
    let title = operator.read_with(&cx, |o, _| entry_titles(o)[0].to_owned());
    assert_eq!(title, "John 3:16-18 (SYA, edited)");
    // Cancel leaves nothing unsaved behind; another change is unsaved work.
    for (button, dirty) in [("dialog-cancel", false), ("dialog-confirm", true)] {
        open(&mut cx);
        cx.simulate_input("Once more ");
        click(&mut cx, button);
        assert_eq!(operator.read_with(&cx, |o, _| o.schedule.is_dirty()), dirty);
    }
}

/// The verse in Preview stays there when the words before it need more slides.
#[gpui::test]
fn edit_item_keeps_the_verse_in_preview(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    operator.update(&mut cx, |o, _| o.settings.current.scripture.min_size = 72);
    type_box(&mut cx, &operator, "Psalm 119:1-24");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 24);
    click(&mut cx, "scripture-add");
    click(&mut cx, "schedule-item-0");
    let shown = |o: &Operator| {
        let item = o.preview.as_ref().unwrap();
        (item.slides.len(), item.verses[o.preview_slide])
    };
    let id = operator.update(&mut cx, |o, _| {
        o.preview_slide = 2;
        let id = o.schedule.entries()[0].id;
        o.open_item(id, true);
        id
    });
    let (count, verse) = operator.read_with(&cx, |o, _| shown(o));
    right_click(&mut cx, "schedule-item-0");
    click(&mut cx, "item-menu-edit");
    cx.simulate_input(&"more words ".repeat(120));
    click(&mut cx, "dialog-confirm");
    operator.read_with(&cx, |o, _| {
        let (longer, now) = shown(o);
        assert!(longer > count);
        let after = o.preview.as_ref().unwrap().verses[o.preview_slide + 1];
        assert!(now <= verse && verse < after, "{now:?} {verse:?} {after:?}");
        // The rows under the item are its new slides too.
        assert_eq!(o.item_slides.item(id).unwrap().slides.len(), longer);
    });
}

/// New options give the live item other slides at Go Live. While that fails the
/// audience keeps the one it has, which is none of them.
#[gpui::test]
fn a_failed_go_live_marks_no_slide_of_the_new_layout(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    // The first needs two slides, then one, so the next ones move. They are
    // alike: only their verses tell their slides apart. No font has the last
    // one: a slide with it cannot be shown.
    let words = |n| match n {
        1 => "a longer verse ".repeat(20),
        6 => "bad \u{E123}".to_owned(),
        _ => "the same words".to_owned(),
    };
    let list: Vec<_> = (1..=6).map(|n| (v(19, 119, n), words(n))).collect();
    operator.update(&mut cx, |o, _| {
        let snapshot = sela::scripture::Snapshot::new(&info("SYA", "en"), &list);
        o.schedule
            .insert_scripture(0, snapshot, "Item".into())
            .unwrap();
        o.settings.current.scripture.min_size = 96;
        o.settings.current.scripture.numbers = false;
        o.settings.current.scripture.apart = true;
    });
    cx.run_until_parked();
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "schedule-item-0");
    let ready = |o: &Operator| o.preview.as_ref().is_some_and(|p| p.resolved.is_some());
    settle(&mut cx, &operator, "faces", ready);
    operator.update(&mut cx, |o, _| o.preview_slide = 2);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| {
        o.confirmed_index() == Some(2)
    });
    let seen = operator.read_with(&cx, |o, _| o.on_screen().unwrap().to_owned());

    operator.update(&mut cx, |o, _| o.settings.current.scripture.min_size = 48);
    settle(&mut cx, &operator, "laid out again", |o| {
        let count = |item: &Option<crate::operator::Item>| item.as_ref().unwrap().slides.len();
        ready(o) && count(&o.preview) < count(&o.live)
    });
    operator.update(&mut cx, |o, cx| {
        o.preview_slide = o.preview.as_ref().unwrap().slides.len() - 1;
        cx.notify();
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "failed", |o| o.cue_failed);
    assert!(cx.debug_bounds("schedule-live-marker").is_some());
    operator.read_with(&cx, |o, _| {
        let live = o.live.as_ref().unwrap();
        assert_eq!(live.slides[2].text, "the same words");
        assert_eq!(o.on_screen(), Some(seen.as_str()));
        assert_eq!(o.confirmed_index(), None);
        assert_eq!(o.live_slide, None, "no slide of it was presented");
    });
}

/// A passage is divided for the shape of the output it goes to.
#[gpui::test]
fn verses_are_laid_out_for_the_output(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_tab(cx, |_| {});
    type_box(&mut cx, &operator, "Psalm 119:1-24");
    settle(&mut cx, &operator, "passage", |o| selected(o).len() == 24);
    let widest = |o: &Operator| {
        let slides = &o.preview.as_ref().unwrap().slides;
        let lines = slides.iter().flat_map(|s| s.text.lines());
        lines.map(str::len).max().unwrap()
    };
    let wide = operator.read_with(&cx, |o, _| widest(o));
    operator.update(&mut cx, |o, _| {
        o.probe_output_extent(sela::scene::Extent {
            width: 720,
            height: 1280,
        });
    });
    for _ in 0..3 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
    }
    let tall = operator.read_with(&cx, |o, _| widest(o));
    assert!(tall * 2 < wide, "{tall} {wide}");
}
