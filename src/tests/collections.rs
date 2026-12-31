//! M1-04 song collections through the real Operator and storage worker
//! (EW8-OBS-087..091): the tree and its dialogs, songs dragged in and taken
//! out, rules, search inside a collection, and the keyboard.
use super::*;
use crate::operator::Dialog;
use sela::collections::{Collection, Kind, MAX_RULES, Matching};
use std::path::PathBuf;

/// Title, author and words; the list sorts them in this order.
const SONGS: [(&str, &str, &str); 4] = [
    ("Anchor", "Ada", "Hold in the storm"),
    ("Bethlehem", "Ben", "A star above the town"),
    ("Candle", "Ada", "Light the star tonight"),
    ("Dawn", "Dee", "Morning over the hill"),
];

fn save(library: &std::path::Path, (title, author, words): (&str, &str, &str)) {
    Repository::open(library)
        .unwrap()
        .save_song(
            None,
            Song {
                masters: Default::default(),
                title: title.into(),
                authors: author.into(),
                copyright: String::new(),
                license: String::new(),
                administrator: String::new(),
                song_number: String::new(),
                variants: Vec::new(),
                sections: vec![Section {
                    elements: Default::default(),
                    id: SectionId::allocate(),
                    label: "Verse 1".into(),
                    lyrics: words.into(),
                    format: Default::default(),
                    background: None,
                }],
                master: None,
                looping: false,
            },
        )
        .unwrap();
}

fn library(dir: &tempfile::TempDir) -> PathBuf {
    let path = dir.path().join("library.sqlite");
    for song in SONGS {
        save(&path, song);
    }
    path
}

fn open(cx: &mut TestAppContext, library: PathBuf) -> (VisualTestContext, Entity<Operator>) {
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| {
        o.catalog.len() == 4 && o.collections_settled()
    });
    (cx, operator)
}

fn idle(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    settle(cx, operator, "collections", |o| {
        o.collections_settled() && !o.catalog_refresh_pending()
    });
    cx.run_until_parked();
}

fn shown(cx: &VisualTestContext, operator: &Entity<Operator>) -> Vec<String> {
    operator.read_with(cx, |o, _| {
        o.songs().iter().map(|(_, t)| t.clone()).collect()
    })
}

fn stored(library: &std::path::Path) -> Vec<Collection> {
    let mut list = Repository::open(library).unwrap().collections().unwrap();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

fn selected_name(cx: &VisualTestContext, operator: &Entity<Operator>) -> Option<String> {
    operator.read_with(cx, |o, _| {
        o.collections
            .get(o.collections.selected(o.shelf())?)
            .map(|c| c.name.clone())
    })
}

fn dialog(cx: &VisualTestContext, operator: &Entity<Operator>) -> Option<Dialog> {
    operator.read_with(cx, |o, _| o.dialog.clone())
}

/// + › `item`, a name and OK. The new row is then selected.
fn make(cx: &mut VisualTestContext, operator: &Entity<Operator>, item: &'static str, name: &str) {
    click(cx, "collection-add");
    click(cx, item);
    // The proposed name is selected, so typing replaces it.
    cx.simulate_input(name);
    click(cx, "dialog-confirm");
    idle(cx, operator);
    assert_eq!(dialog(cx, operator), None);
    assert_eq!(selected_name(cx, operator).as_deref(), Some(name));
}

fn message(cx: &VisualTestContext, operator: &Entity<Operator>) -> (String, bool) {
    operator
        .read_with(cx, |o, _| o.song_message.clone())
        .expect("a message under the list")
}

#[gpui::test]
fn songs_are_dragged_into_a_collection_and_taken_out_again(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library(&dir);
    let (mut cx, operator) = open(cx, path.clone());
    make(&mut cx, &operator, "collection-new-folder", "Holiday");
    // Holiday is selected, so the collection goes into it.
    make(&mut cx, &operator, "collection-new", "Christmas");
    let list = stored(&path);
    assert_eq!(list[0].parent, Some(list[1].id), "Christmas in Holiday");
    assert!(shown(&cx, &operator).is_empty());

    // Two selected songs go together; the rows are All Songs, Holiday,
    // Christmas.
    click(&mut cx, "collection-row-0");
    idle(&mut cx, &operator);
    assert_eq!(shown(&cx, &operator).len(), 4);
    click(&mut cx, "song-1");
    let third = cx.debug_bounds("song-2").unwrap().center();
    cx.simulate_click(third, gpui::Modifiers::secondary_key());
    drag(&mut cx, "song-2", "collection-row-2");
    idle(&mut cx, &operator);
    assert_eq!(
        message(&cx, &operator),
        ("2 songs added to “Christmas”".into(), false)
    );
    // The label stays beside the pointer, wherever in the wide row it began.
    let row = cx.debug_bounds("song-3").unwrap();
    let start = point(row.right() - px(20.), row.center().y);
    let end = cx.debug_bounds("collection-row-1").unwrap().center();
    cx.simulate_mouse_down(start, gpui::MouseButton::Left, Default::default());
    for at in [start - point(px(9.), px(0.)), end] {
        cx.simulate_mouse_move(at, gpui::MouseButton::Left, Default::default());
    }
    let label = cx.debug_bounds("drag-label").expect("a label").origin - end;
    let near = px(0.)..px(30.);
    assert!(
        near.contains(&label.x) && near.contains(&label.y),
        "{label:?}"
    );
    cx.simulate_mouse_up(start, gpui::MouseButton::Left, Default::default());
    // An unselected song goes alone, and a folder takes none.
    drag(&mut cx, "song-3", "collection-row-2");
    idle(&mut cx, &operator);
    drag(&mut cx, "song-0", "collection-row-1");
    idle(&mut cx, &operator);
    assert!(message(&cx, &operator).1, "a folder refuses songs");
    for row in ["collection-row-1", "collection-row-2"] {
        click(&mut cx, row);
        idle(&mut cx, &operator);
        assert_eq!(shown(&cx, &operator), ["Bethlehem", "Candle", "Dawn"]);
    }

    // Delete asks about the collection; No keeps the song there.
    click(&mut cx, "song-1");
    cx.simulate_keystrokes("delete");
    assert_eq!(dialog(&cx, &operator), Some(Dialog::TakeSongs));
    click(&mut cx, "dialog-cancel");
    assert_eq!(shown(&cx, &operator).len(), 3);
    cx.simulate_keystrokes("delete");
    click(&mut cx, "dialog-confirm");
    idle(&mut cx, &operator);
    assert_eq!(shown(&cx, &operator), ["Bethlehem", "Dawn"]);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.catalog.len(), 4, "still in the library");
        assert_eq!(o.song_cursor(), Some(1), "its neighbour is selected");
    });

    // With the box checked the song leaves the library too.
    right_click(&mut cx, "song-0");
    click(&mut cx, "song-menu-delete");
    click(&mut cx, "collection-delete-song");
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "the song deleted", |o| {
        o.catalog.len() == 3
    });
    idle(&mut cx, &operator);
    assert_eq!(shown(&cx, &operator), ["Dawn"]);

    // Kept for the next start; deleting the folder keeps the songs.
    let id = stored(&path)[0].id;
    let repository = Repository::open(&path).unwrap();
    assert_eq!(repository.collection_songs(id).unwrap().len(), 1);
    right_click(&mut cx, "collection-row-1");
    click(&mut cx, "collection-delete");
    click(&mut cx, "dialog-confirm");
    idle(&mut cx, &operator);
    assert!(stored(&path).is_empty());
    assert_eq!(selected_name(&cx, &operator), None);
    assert_eq!(shown(&cx, &operator), ["Anchor", "Candle", "Dawn"]);
}

#[gpui::test]
fn rules_fill_a_collection_and_follow_the_library(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library(&dir);
    let (mut cx, operator) = open(cx, path.clone());
    make(&mut cx, &operator, "collection-new", "Stars");
    double_click(&mut cx, "collection-row-1");
    assert_eq!(dialog(&cx, &operator), Some(Dialog::EditCollection));
    click(&mut cx, "collection-match");
    click(&mut cx, "dialog-confirm");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.dialog_message.clone()),
        Some("Type what the rule looks for, or turn Match off".into())
    );
    // The refusal put the focus into the rule's text.
    cx.simulate_input("STAR");
    click(&mut cx, "collection-rule-field-0");
    click(&mut cx, "collection-rule-field-0-4");
    click(&mut cx, "dialog-confirm");
    idle(&mut cx, &operator);
    assert_eq!(shown(&cx, &operator), ["Bethlehem", "Candle"]);

    // A second rule with All narrows, with Any widens.
    double_click(&mut cx, "collection-row-1");
    click(&mut cx, "collection-rule-add-0");
    cx.simulate_input("ada");
    click(&mut cx, "collection-rule-field-1");
    click(&mut cx, "collection-rule-field-1-1");
    cx.simulate_keystrokes("tab");
    // "is", from the keyboard.
    cx.simulate_keystrokes("down");
    click(&mut cx, "dialog-confirm");
    idle(&mut cx, &operator);
    assert_eq!(shown(&cx, &operator), ["Candle"]);
    double_click(&mut cx, "collection-row-1");
    click(&mut cx, "collection-matching");
    click(&mut cx, "collection-matching-1");
    click(&mut cx, "dialog-confirm");
    idle(&mut cx, &operator);
    assert_eq!(shown(&cx, &operator), ["Anchor", "Bethlehem", "Candle"]);
    let Kind::Items {
        matching, rules, ..
    } = &stored(&path)[0].kind
    else {
        panic!("a collection");
    };
    assert_eq!(*matching, Some(Matching::Any));
    assert_eq!(rules[1].test, sela::collections::Test::Is);

    // Songs cannot be put in or taken out by hand.
    click(&mut cx, "song-0");
    drag(&mut cx, "song-0", "collection-row-1");
    assert_eq!(
        message(&cx, &operator),
        ("“Stars” is filled by its rules".into(), true)
    );
    cx.simulate_keystrokes("delete");
    assert!(matches!(
        dialog(&cx, &operator),
        Some(Dialog::DeleteSong(_))
    ));
    click(&mut cx, "dialog-cancel");

    // A search looks inside the collection only.
    let input = operator.read_with(&cx, |o, _| o.search_input.clone());
    cx.update(|window, cx| input.read(cx).focus_handle(cx).focus(window, cx));
    cx.simulate_input("the");
    settle(&mut cx, &operator, "hits", |o| o.search.hits().is_some());
    idle(&mut cx, &operator);
    let mut hits = shown(&cx, &operator);
    hits.sort();
    assert_eq!(hits, ["Anchor", "Bethlehem", "Candle"], "not Dawn");
    click(&mut cx, "collection-row-0");
    settle(&mut cx, &operator, "hits in all songs", |o| {
        o.search.hits().is_some_and(|hits| hits.len() == 4)
    });
    click(&mut cx, "collection-row-1");
    click(&mut cx, "song-search-clear");
    idle(&mut cx, &operator);

    // A song saved elsewhere joins as soon as the list reloads.
    save(&path, ("Epiphany", "Eve", "Follow the star"));
    operator.update(&mut cx, |o, _| o.reload_songs());
    settle(&mut cx, &operator, "the new song", |o| o.songs().len() == 4);
    assert_eq!(shown(&cx, &operator)[3], "Epiphany");
}

#[gpui::test]
fn the_tree_works_from_the_keyboard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library(&dir);
    let (mut cx, operator) = open(cx, path.clone());
    make(&mut cx, &operator, "collection-new-folder", "Year");
    make(&mut cx, &operator, "collection-new", "Advent");
    click(&mut cx, "collection-row-0");
    let name = |cx: &VisualTestContext| selected_name(cx, &operator);
    let walk: [(&str, Option<&str>); 8] = [
        ("down", Some("Year")),
        ("down", Some("Advent")),
        ("down", Some("Advent")),
        ("left", Some("Year")),
        ("left", Some("Year")),
        ("down", Some("Year")),
        ("right", Some("Year")),
        ("down", Some("Advent")),
    ];
    for (step, (key, expected)) in walk.into_iter().enumerate() {
        cx.simulate_keystrokes(key);
        idle(&mut cx, &operator);
        assert_eq!(name(&cx).as_deref(), expected, "step {step}: {key}");
    }
    // Closing the folder around the selected row selects the folder.
    click(&mut cx, "collection-fold-1");
    idle(&mut cx, &operator);
    assert_eq!(name(&cx).as_deref(), Some("Year"));
    assert!(cx.debug_bounds("collection-row-2").is_none());

    // The menu, its Edit…, and Enter in the name.
    click(&mut cx, "collection-row-1");
    cx.simulate_keystrokes("shift-f10 down down enter");
    assert_eq!(dialog(&cx, &operator), Some(Dialog::EditCollection));
    cx.simulate_input("Church Year");
    cx.simulate_keystrokes("enter");
    idle(&mut cx, &operator);
    assert_eq!(name(&cx).as_deref(), Some("Church Year"));

    // Esc leaves the menu, then the delete question, and changes nothing.
    cx.simulate_keystrokes("shift-f10 escape delete");
    assert!(matches!(
        dialog(&cx, &operator),
        Some(Dialog::DeleteCollection(_))
    ));
    cx.simulate_keystrokes("escape");
    assert_eq!(dialog(&cx, &operator), None);
    assert_eq!(stored(&path).len(), 2);
    // The tree has the focus back.
    cx.simulate_keystrokes("up");
    assert_eq!(name(&cx), None);

    // The + button opens its menu once per press.
    click(&mut cx, "collection-add");
    assert!(cx.debug_bounds("collection-new").is_some());
    assert!(cx.debug_bounds("collection-edit").is_none());
    click(&mut cx, "collection-add");
    assert!(cx.debug_bounds("collection-new").is_none());
}

#[gpui::test]
fn rule_rows_keep_their_text_and_order(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library(&dir);
    let (mut cx, operator) = open(cx, path.clone());
    click(&mut cx, "collection-add");
    click(&mut cx, "collection-new");
    click(&mut cx, "collection-match");
    // name, box, All, field, test, text
    cx.simulate_keystrokes("tab tab tab tab");
    cx.simulate_input("one");
    click(&mut cx, "collection-rule-add-0");
    cx.simulate_input("three");
    click(&mut cx, "collection-rule-add-0");
    cx.simulate_input("two");
    // From "two" past − and + of its row and two lists into "three".
    cx.simulate_keystrokes("tab tab tab tab tab");
    cx.simulate_input("!");
    click(&mut cx, "collection-rule-remove-0");
    // An open list takes the first Esc.
    click(&mut cx, "collection-rule-test-1");
    cx.simulate_keystrokes("escape");
    assert_eq!(dialog(&cx, &operator), Some(Dialog::EditCollection));
    click(&mut cx, "dialog-confirm");
    idle(&mut cx, &operator);
    let Kind::Items { rules, .. } = &stored(&path)[0].kind else {
        panic!("a collection");
    };
    let texts: Vec<_> = rules.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["two", "three!"]);

    // No more rows than a collection may hold.
    double_click(&mut cx, "collection-row-1");
    for _ in 0..MAX_RULES {
        click(&mut cx, "collection-rule-add-0");
    }
    assert_eq!(
        operator.read_with(&cx, |o, _| o.dialog_message.clone()),
        Some(format!("A collection has at most {MAX_RULES} rules"))
    );
    click(&mut cx, "dialog-cancel");
    assert_eq!(stored(&path).len(), 1);
}
