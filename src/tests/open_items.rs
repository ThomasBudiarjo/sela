//! Items of the Schedule that show their slides (M1-09c, EW8-OBS-110).
use super::item_look::{
    Open, behind, done, navy, open, open_with, rest, show, tab, two_orders, versions,
};
use super::*;

/// The labels of the slides listed under the items that are drawn.
fn listed(cx: &mut VisualTestContext, row: usize) -> usize {
    (0..12)
        .take_while(|at| {
            let slide = format!("schedule-slide-{row}-{at}");
            cx.debug_bounds(Box::leak(slide.into_boxed_str())).is_some()
        })
        .count()
}

fn arrow(cx: &mut VisualTestContext, operator: &Entity<Operator>, row: usize) {
    let arrows = ["schedule-arrow-0", "schedule-arrow-1", "schedule-arrow-2"];
    click(cx, arrows[row]);
    settle(cx, operator, "read", done);
    cx.run_until_parked();
}

fn left_and_right(cx: &mut VisualTestContext, key: &str, operator: &Entity<Operator>) {
    cx.simulate_keystrokes(key);
    settle(cx, operator, "read", done);
    cx.run_until_parked();
}

#[gpui::test]
fn an_item_opens_into_its_slides_and_one_goes_live_from_there(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show(&mut cx, &operator, "schedule-item-2");
    let below = |cx: &mut VisualTestContext| cx.debug_bounds("schedule-item-1").unwrap().top();
    let closed = below(&mut cx);
    arrow(&mut cx, &operator, 0);
    assert_eq!((listed(&mut cx, 0), listed(&mut cx, 1)), (3, 0));
    assert_eq!(below(&mut cx) - closed, px(3. * 26.));
    operator.read_with(&cx, |o, _| {
        let selected = o.selected_entry;
        assert_eq!(
            selected,
            Some(o.schedule.entries()[2].id),
            "the arrow only opens"
        );
    });

    // Another item is in Preview: the chosen slide waits for this one.
    click(&mut cx, "schedule-slide-0-1");
    settle(&mut cx, &operator, "chosen", |o| {
        let first = o.schedule.entries()[0].id;
        o.preview.as_ref().is_some_and(|p| p.entry == Some(first)) && o.preview_slide == 1
    });
    rest(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 1);
    click(&mut cx, "schedule-item-2");
    double_click(&mut cx, "schedule-slide-0-2");
    settle(&mut cx, &operator, "on screen", |o| {
        o.on_screen().is_some() && o.live_slide == Some(2)
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.live.as_ref().unwrap().entry,
            Some(o.schedule.entries()[0].id)
        );
    });
    assert!(cx.debug_bounds("schedule-slide-live").is_some());

    // The keys of a tree on the row.
    click(&mut cx, "schedule-item-1");
    left_and_right(&mut cx, "right", &operator);
    assert_eq!(listed(&mut cx, 1), 3);
    left_and_right(&mut cx, "left", &operator);
    assert_eq!((listed(&mut cx, 0), listed(&mut cx, 1)), (3, 0));
    assert_eq!(operator.read_with(&cx, |o, _| o.live_slide), Some(2));
    for (item, open) in [("item-menu-expand", [3, 3]), ("item-menu-collapse", [0, 0])] {
        right_click(&mut cx, "schedule-item-0");
        click(&mut cx, item);
        settle(&mut cx, &operator, "read", done);
        cx.run_until_parked();
        assert_eq!([listed(&mut cx, 0), listed(&mut cx, 1)], open);
    }
}

#[gpui::test]
fn files_and_themes_land_on_the_slide_and_rows_between_items(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    arrow(&mut cx, &operator, 0);
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "schedule-slide-0-1");
    rest(&mut cx, &operator);
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "schedule-slide-0-2");
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(behind(o), ["black", "Moon.png", "navy"]);
        assert_eq!(versions(o).len(), 3);
    });
    // The list under the item shows it too, without being opened again.
    operator.read_with(&cx, |o, _| {
        let id = o.schedule.entries()[0].id;
        let shown = o.item_slides.item(id).unwrap();
        let navy = navy().background;
        assert_eq!(shown.slides[2].background, navy);
        assert_eq!(shown.version, o.schedule.entries()[0].version);
    });

    // An item let go over the slides comes after the open one.
    let titles = |o: &Operator| {
        let entries = o.schedule.entries().iter();
        entries.map(|e| e.title.clone()).collect::<Vec<_>>()
    };
    drag(&mut cx, "schedule-item-2", "schedule-slide-0-0");
    assert_eq!(
        operator.read_with(&cx, |o, _| titles(o)),
        ["Signal Hymn", SECOND_SONG, "Signal Hymn"]
    );
    tab(&mut cx, "Songs");
    let row = song_row(&mut cx, &operator, SECOND_SONG);
    drag(&mut cx, row, "schedule-slide-0-2");
    assert_eq!(
        operator.read_with(&cx, |o, _| titles(o)),
        ["Signal Hymn", SECOND_SONG, SECOND_SONG, "Signal Hymn"]
    );
}

#[gpui::test]
fn a_closed_item_opens_under_a_drag_only_when_that_is_on(cx: &mut TestAppContext) {
    use gpui::MouseButton;
    let (mut cx, operator, _dir) = open(cx);
    tab(&mut cx, "Media");
    for on in [false, true] {
        let from = cx.debug_bounds("image-0").unwrap().center();
        let over = cx.debug_bounds("schedule-item-1").unwrap().center();
        cx.simulate_mouse_down(from, MouseButton::Left, Default::default());
        for at in [
            from + gpui::point(px(8.), px(0.)),
            over,
            over + gpui::point(px(1.), px(0.)),
        ] {
            cx.simulate_mouse_move(at, MouseButton::Left, Default::default());
        }
        cx.executor().advance_clock(Duration::from_secs(1));
        settle(&mut cx, &operator, "read", done);
        cx.run_until_parked();
        assert_eq!(listed(&mut cx, 1), if on { 3 } else { 0 });
        // Off the list: nothing is dropped.
        let away = cx.debug_bounds("image-1").unwrap().center();
        cx.simulate_mouse_move(away, MouseButton::Left, Default::default());
        cx.simulate_mouse_up(away, MouseButton::Left, Default::default());
        if !on {
            right_click(&mut cx, "schedule-item-0");
            click(&mut cx, "item-menu-auto-expand");
        }
    }
    operator.read_with(&cx, |o, _| {
        assert!(o.settings.current.expand_on_drag);
        assert_eq!(versions(o).len(), 3);
    });
}

#[gpui::test]
fn rows_have_a_picture_in_the_size_chosen_and_summary_only_titles(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    let id = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    let copy = operator.read_with(&cx, |o, _| o.schedule.entries()[1].id);
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "schedule-item-0");
    // Nobody opened or selected it.
    let picture = |o: &Operator, id| {
        let item = o.item_slides.item(id)?;
        Some((item.version, item.slides[0].background.is_some()))
    };
    settle(&mut cx, &operator, "read", |o| {
        done(o) && picture(o, id) == Some((versions(o)[0], true)) && picture(o, copy).is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(picture(o, copy), Some((versions(o)[1], false)));
        assert!(o.schedule.entries()[2].theme.is_none(), "only listed");
        assert_eq!(o.wanted_thumbnails().len(), 1);
    });
    operator.update(&mut cx, |o, cx| {
        let note = sela::schedule::Remarks::new("", "Band only");
        o.schedule.set_remarks(id, note);
        cx.notify();
    });
    cx.run_until_parked();

    let mut heights = Vec::new();
    for view in [
        "schedule-view-small",
        "schedule-view-medium",
        "schedule-view-large",
        "schedule-view-summary",
    ] {
        click(&mut cx, "schedule-view");
        click(&mut cx, view);
        cx.run_until_parked();
        let row = |cx: &mut VisualTestContext, row| cx.debug_bounds(row).unwrap().size.height;
        heights.push([
            row(&mut cx, "schedule-item-0"),
            row(&mut cx, "schedule-item-1"),
        ]);
        let summary = view == "schedule-view-summary";
        assert_eq!(cx.debug_bounds("schedule-note-0").is_none(), summary);
        right_click(&mut cx, "schedule-item-0");
        let choices = operator.read_with(&cx, |o, _| o.popup_items());
        assert_eq!(choices.contains(&Control::ItemMenuNote), !summary);
        cx.simulate_keystrokes("escape");
    }
    assert!(heights[0][1] < heights[1][1] && heights[1][1] < heights[2][1]);
    assert!(
        heights[0][0] > heights[0][1],
        "a small row grows for its note"
    );
    assert_eq!(heights[3][0], heights[3][1]);

    // A narrow list has room for a small one and its title.
    click(&mut cx, "schedule-view");
    click(&mut cx, "schedule-view-large");
    cx.simulate_resize(size(px(720.), px(600.)));
    cx.run_until_parked();
    let row = cx.debug_bounds("schedule-item-1").unwrap();
    assert_eq!(row.size.height, heights[0][1]);
}

#[gpui::test]
fn the_menu_of_the_schedule_has_no_choices_for_an_item(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    click(&mut cx, "schedule-more");
    let choices = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.popup_items());
    let all = choices(&cx);
    assert!(all.contains(&Control::ItemMenuAdd) && all.contains(&Control::ItemMenuView));
    assert!(!all.contains(&Control::ItemMenuRemove));
    assert!(cx.debug_bounds("item-menu-remove").is_none());

    // Right opens what is under a choice, Left goes back to it.
    cx.simulate_keystrokes("right down");
    assert!(cx.debug_bounds("item-add-blank").is_some());
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(choices(&cx), all);
    cx.update(|window, cx| {
        let add = &operator.read(cx).controls[Control::ItemMenuAdd];
        assert!(add.is_focused(window));
    });
    cx.simulate_keystrokes("escape");
    cx.update(|window, cx| {
        let button = &operator.read(cx).controls[Control::ScheduleMore];
        assert!(button.is_focused(window));
    });

    // The smallest window: the last choice comes into view with the keys.
    cx.simulate_resize(size(px(720.), px(440.)));
    cx.run_until_parked();
    right_click(&mut cx, "schedule-item-0");
    cx.simulate_keystrokes("up right down down down down");
    cx.run_until_parked();
    let last = cx.debug_bounds("schedule-view-summary").unwrap();
    assert!(last.bottom() <= px(440.), "{last:?}");
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let first = cx.debug_bounds("item-menu-add").unwrap();
    assert!(first.top() >= px(0.), "{first:?}");
}

/// A choice of Add Item, from the button of the Schedule.
fn add_item(cx: &mut VisualTestContext, choice: &'static str) {
    click(cx, "schedule-more");
    click(cx, "item-menu-add");
    cx.run_until_parked();
    click(cx, choice);
    cx.run_until_parked();
}

#[gpui::test]
fn what_is_added_comes_after_the_items_that_are_there(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    let titles = |cx: &VisualTestContext| operator.read_with(cx, |o, _| entry_titles(o));
    cx.simulate_keystrokes("ctrl-s");
    let file = dir.path().join("Sunday.selaschedule");
    let typed = file.clone();
    cx.simulate_new_path_selection(move |_| Some(typed));
    settle(&mut cx, &operator, "saved", |o| !o.schedule.is_dirty());

    // The same file again: its items join, and it stays the open one.
    add_item(&mut cx, "item-add-schedule");
    let picked = file.clone();
    cx.simulate_path_prompt_response(move |_| Some(vec![picked]));
    settle(&mut cx, &operator, "added", |o| versions(o).len() == 6);
    operator.read_with(&cx, |o, _| {
        let said = "Added 3 items from “Sunday.selaschedule”";
        assert_eq!(o.schedule_message.as_deref(), Some(said));
        assert!(o.schedule.is_dirty());
        assert_eq!(o.schedule.path(), Some(file.as_path()));
        assert_eq!(o.selected_ids().len(), 3);
        assert_eq!(versions(o)[3..], versions(o)[..3]);
    });

    let outside = dir.path().join("Stage.png");
    std::fs::write(&outside, png(8, 8, [1, 2, 3, 255])).unwrap();
    add_item(&mut cx, "item-add-media");
    cx.simulate_path_prompt_response(move |_| Some(vec![outside]));
    settle(&mut cx, &operator, "the picture", |o| {
        versions(o).len() == 7
    });
    assert_eq!(titles(&cx)[6], "Stage");

    let windows = editor_windows(&cx);
    add_item(&mut cx, "item-add-blank");
    settle(&mut cx, &operator, "blank", |o| versions(o).len() == 8);
    settle(&mut cx, &operator, "edited", |o| {
        o.item_edits.wanted.is_none()
    });
    opened_editor(&mut cx, &windows, |(version, ..)| version.is_some());
    assert_eq!(titles(&cx)[7], "New Presentation");
}

/// The hymn without its first slide becomes the first item.
fn shorten(cx: &mut VisualTestContext, operator: &Entity<Operator>, dir: &std::path::Path) {
    edit(cx, operator, dir, |song| {
        song.sections.remove(0);
    });
}

/// The first item gets other words, as Edit Item… does it.
fn edit(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    dir: &std::path::Path,
    change: impl Fn(&mut sela::storage::Song),
) {
    let (id, old) = operator.read_with(cx, |o, _| {
        let entry = &o.schedule.entries()[0];
        (entry.id, entry.version)
    });
    let mut library = Repository::open(&dir.join("library.sqlite")).unwrap();
    let mut song = library.song(old).unwrap();
    change(&mut song);
    let new = library.import_item(old, &song).unwrap();
    operator.update(cx, |o, _| {
        o.schedule.set_version(id, new, song.title.clone());
        if o.selected_entry == Some(id) {
            o.selected_song = Some(new);
        }
    });
}

/// The slide is gone, or has another number now: only what the list showed
/// goes live.
#[gpui::test]
fn a_slide_of_an_item_that_changed_does_not_go_live(cx: &mut TestAppContext) {
    for changed_first in [true, false] {
        let (mut cx, operator, dir) = open(&mut cx.clone());
        click(&mut cx, "live-output");
        settle(&mut cx, &operator, "output", connected);
        show(&mut cx, &operator, "schedule-item-2");
        arrow(&mut cx, &operator, 0);
        if changed_first {
            shorten(&mut cx, &operator, dir.path());
        }
        double_click(&mut cx, "schedule-slide-0-0");
        if !changed_first {
            shorten(&mut cx, &operator, dir.path());
        }
        rest(&mut cx, &operator);
        operator.read_with(&cx, |o, _| {
            assert_eq!(o.on_screen(), None, "changed first: {changed_first}");
            let said = "This item has other slides now · choose the slide again";
            assert_eq!(o.live_message.as_deref(), Some(said));
        });
        assert_eq!(listed(&mut cx, 0), 2);
        double_click(&mut cx, "schedule-slide-0-1");
        settle(&mut cx, &operator, "chosen again", |o| {
            o.on_screen() == Some("Signal Hymn · Bridge")
        });
    }
    // The chorus moves up while its item is being read again.
    let (mut cx, operator, dir) = open(&mut cx.clone());
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    for row in ["schedule-item-2", "schedule-item-0"] {
        show(&mut cx, &operator, row);
    }
    arrow(&mut cx, &operator, 0);
    click(&mut cx, "schedule-slide-0-2");
    shorten(&mut cx, &operator, dir.path());
    double_click(&mut cx, "schedule-slide-0-1");
    settle(&mut cx, &operator, "the chorus", |o| {
        o.on_screen() == Some("Signal Hymn · Chorus")
    });
    assert_eq!(operator.read_with(&cx, |o, _| o.live_slide), Some(0));
}

/// A theme does not make it another slide, also while it is being stored.
#[gpui::test]
fn a_slide_goes_live_right_after_a_theme_was_dropped_on_it(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show(&mut cx, &operator, "schedule-item-2");
    arrow(&mut cx, &operator, 0);
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "schedule-slide-0-1");
    double_click(&mut cx, "schedule-slide-0-1");
    settle(&mut cx, &operator, "live with it", |o| {
        let live = o.live.as_ref().map(|item| &item.slides[1].background);
        o.on_screen() == Some("Signal Hymn · Chorus") && live == Some(&navy().background)
    });
    assert_eq!(operator.read_with(&cx, |o, _| o.live_slide), Some(1));
}

/// Preview loads the item twice: with the theme, then with its slides in
/// another order.
#[gpui::test]
fn a_chosen_slide_is_found_after_every_change(cx: &mut TestAppContext) {
    for moved in [false, true] {
        let (mut cx, operator, dir) = open(&mut cx.clone());
        click(&mut cx, "live-output");
        settle(&mut cx, &operator, "output", connected);
        show(&mut cx, &operator, "schedule-item-0");
        arrow(&mut cx, &operator, 0);
        tab(&mut cx, "Themes");
        drag(&mut cx, "theme-1", "schedule-slide-0-0");
        if moved {
            // Another slide is chosen in Preview afterwards.
            click(&mut cx, "schedule-slide-0-1");
            click(&mut cx, "preview-slide-0");
        } else {
            double_click(&mut cx, "schedule-slide-0-1");
        }
        operator.read_with(&cx, |o, _| assert_eq!(o.on_screen(), None));
        edit(&mut cx, &operator, dir.path(), |song| {
            song.sections.swap(1, 2);
        });
        rest(&mut cx, &operator);
        if moved {
            assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 0);
        } else {
            settle(&mut cx, &operator, "the chorus", |o| {
                o.on_screen() == Some("Signal Hymn · Chorus")
            });
            assert_eq!(operator.read_with(&cx, |o, _| o.live_slide), Some(2));
        }
    }
}

/// Nothing but its place tells an empty slide from another one: what is
/// behind it may change.
#[gpui::test]
fn an_empty_slide_goes_live_right_after_a_theme_was_dropped_on_it(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    edit(&mut cx, &operator, dir.path(), |song| {
        song.sections[1].lyrics.clear();
    });
    show(&mut cx, &operator, "schedule-item-2");
    arrow(&mut cx, &operator, 0);
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "schedule-slide-0-1");
    double_click(&mut cx, "schedule-slide-0-1");
    settle(&mut cx, &operator, "live with it", |o| {
        let live = o.live.as_ref().map(|item| &item.slides[1].background);
        o.live_slide == Some(1) && live == Some(&navy().background)
    });
}

/// The hymn as `change` made it, open in the list and in Preview, the output on.
fn on_air(cx: &mut TestAppContext, change: impl Fn(&mut sela::storage::Song)) -> Open {
    let (mut cx, operator, dir) = open_with(cx, "apply", change, None);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show(&mut cx, &operator, "schedule-item-0");
    arrow(&mut cx, &operator, 0);
    rest(&mut cx, &operator);
    (cx, operator, dir)
}

#[gpui::test]
fn a_chosen_slide_is_found_in_the_new_arrangement(cx: &mut TestAppContext) {
    for chorus in ["schedule-slide-0-1", "preview-slide-1"] {
        let (mut cx, operator, _dir) = on_air(&mut cx.clone(), two_orders);
        click(&mut cx, "preview-arrangement");
        double_click(&mut cx, chorus);
        settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
        operator.read_with(&cx, |o, _| {
            assert_eq!(o.on_screen(), Some("Signal Hymn · Chorus"), "{chorus}");
            assert_eq!(o.live_slide, Some(2));
        });
    }
}

/// A slide that is only selected ends the Go Live that waited for its item.
#[gpui::test]
fn a_click_in_preview_is_no_go_live(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = on_air(cx, |_| ());
    edit(&mut cx, &operator, dir.path(), |song| {
        song.title = "Other".into();
    });
    double_click(&mut cx, "schedule-slide-0-1");
    assert!(operator.read_with(&cx, |o, _| o.live_entry_on_load.is_some()));
    click(&mut cx, "preview-slide-2");
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!((submitted(o), o.preview_slide), (0, 2));
        let said = "Go Live cancelled; the current scene is unchanged";
        assert_eq!(o.live_message.as_deref(), Some(said));
    });
}

/// The words of the slide were just corrected: it is the same slide.
#[gpui::test]
fn a_slide_with_corrected_words_goes_live_from_preview(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = on_air(cx, |_| ());
    edit(&mut cx, &operator, dir.path(), |song| {
        song.sections[1].lyrics = "Corrected".into();
    });
    double_click(&mut cx, "preview-slide-1");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.live.as_ref().unwrap().slides[1].text, "Corrected");
        assert_eq!(o.live_slide, Some(1));
    });
}

/// Preview still shows another item than the one that is about to go live.
#[gpui::test]
fn a_slide_of_the_item_that_leaves_preview_changes_nothing_of_the_next(cx: &mut TestAppContext) {
    for go_live in [false, true] {
        let (mut cx, operator, _dir) = on_air(&mut cx.clone(), |_| ());
        show(&mut cx, &operator, "schedule-item-2");
        double_click(&mut cx, "schedule-slide-0-2");
        operator.read_with(&cx, |o, _| assert!(o.live_entry_on_load.is_some()));
        if go_live {
            double_click(&mut cx, "preview-slide-0");
        } else {
            click(&mut cx, "preview-slide-0");
        }
        rest(&mut cx, &operator);
        settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
        let first = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
        operator.read_with(&cx, |o, _| {
            let live = o.live.as_ref().and_then(|item| item.entry);
            assert_eq!(live == Some(first), !go_live, "the newest command wins");
            let slide = if go_live { 0 } else { 2 };
            assert_eq!((o.live_slide, submitted(o)), (Some(slide), 1));
            if go_live {
                assert_eq!(o.preview_slide, 2, "it stays chosen for the first item");
            }
        });
    }
}

#[gpui::test]
fn a_chorus_that_comes_back_is_the_one_that_was_clicked(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = on_air(cx, |song| {
        two_orders(song);
        song.variants.truncate(1);
        let mut again = song.variants[0].occurrences[1];
        again.id = sela::arrangement::OccurrenceId(SectionId::allocate().0);
        song.variants[0].occurrences.push(again);
    });
    show(&mut cx, &operator, "schedule-item-2");
    double_click(&mut cx, "schedule-slide-0-3");
    settle(&mut cx, &operator, "live", |o| o.live_slide.is_some());
    assert_eq!(operator.read_with(&cx, |o, _| o.live_slide), Some(3));
}

/// Preview has not loaded the changed item yet: the last choice counts,
/// wherever it was made.
#[gpui::test]
fn a_slide_chosen_in_preview_replaces_the_one_from_the_list(cx: &mut TestAppContext) {
    for go_live in [false, true] {
        let (mut cx, operator, dir) = on_air(&mut cx.clone(), |_| ());
        edit(&mut cx, &operator, dir.path(), |song| {
            song.title = "Other".into();
        });
        click(&mut cx, "schedule-slide-0-1");
        if go_live {
            double_click(&mut cx, "preview-slide-2");
            settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
            assert_eq!(operator.read_with(&cx, |o, _| o.live_slide), Some(2));
        } else {
            click(&mut cx, "preview-slide-2");
            rest(&mut cx, &operator);
            assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 2);
        }
    }
}

/// The slide the list still shows is not in the item any more, or has other
/// words.
#[gpui::test]
fn a_slide_that_is_gone_sends_no_other_one(cx: &mut TestAppContext) {
    let refused = |o: &Operator, _: &gpui::App| {
        let said = "This item has other slides now · choose the slide again";
        assert_eq!(o.live_message.as_deref(), Some(said));
        assert_eq!(submitted(o), 0);
    };
    let (mut cx, operator, dir) = on_air(cx, |_| ());
    let id = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "schedule-item-0");
    rest(&mut cx, &operator);
    edit(&mut cx, &operator, dir.path(), |song| {
        song.sections.remove(1);
    });
    settle(
        &mut cx,
        &operator,
        "Preview has it, the list does not",
        |o| {
            let version = o.schedule.entries()[0].version;
            o.preview.as_ref().is_some_and(|p| p.version == version)
        },
    );
    assert_eq!(listed(&mut cx, 0), 3);
    // It has this theme already: nothing changes, and nothing loads.
    operator.update(&mut cx, |o, _| o.theme_to_item(&navy(), id, None));
    double_click(&mut cx, "schedule-slide-0-1");
    rest(&mut cx, &operator);
    operator.read_with(&cx, refused);

    let (mut cx, operator, dir) = on_air(&mut cx.clone(), |_| ());
    show(&mut cx, &operator, "schedule-item-2");
    edit(&mut cx, &operator, dir.path(), |song| {
        song.sections[1].lyrics = "Other words".into();
    });
    double_click(&mut cx, "schedule-slide-0-1");
    rest(&mut cx, &operator);
    operator.read_with(&cx, refused);
}

#[gpui::test]
fn an_item_that_cannot_be_read_again_lists_no_old_slides(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-2");
    arrow(&mut cx, &operator, 0);
    operator.update(&mut cx, |o, _| {
        let id = o.schedule.entries()[0].id;
        let mut gone = o.schedule.entries()[0].version;
        gone.revision += 100;
        o.schedule.set_version(id, gone, "Signal Hymn".into());
    });
    settle(&mut cx, &operator, "refused", |o| {
        o.schedule_message.is_some()
    });
    cx.run_until_parked();
    assert_eq!(listed(&mut cx, 0), 0);
}

#[gpui::test]
fn an_added_schedule_keeps_the_offer_to_review_files(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    let save = |name: &str, cx: &mut VisualTestContext| {
        let file = dir.path().join(name);
        let typed = file.clone();
        operator.update(cx, |o, _| o.begin_save(typed, None));
        settle(cx, &operator, "saved", |o| !o.schedule.is_dirty());
        file
    };
    let clean = save("Clean.selaschedule", &mut cx);
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "schedule-item-0");
    settle(&mut cx, &operator, "stored", |o| {
        done(o) && o.schedule.is_dirty()
    });
    let broken = save("Broken.selaschedule", &mut cx);
    std::fs::remove_file(sela::images::images_dir(dir.path()).join("Moon.png")).unwrap();
    operator.update(&mut cx, |o, _| {
        o.settings.current.no_schedule_check = true;
        o.open_recent(broken);
    });
    settle(&mut cx, &operator, "report", |o| o.assets.needs_review());
    cx.run_until_parked();
    click(&mut cx, "dialog-cancel");
    add_item(&mut cx, "item-add-schedule");
    cx.simulate_path_prompt_response(move |_| Some(vec![clean]));
    settle(&mut cx, &operator, "added", |o| {
        versions(o).len() == 6 && !o.assets.checking
    });
    assert!(operator.read_with(&cx, |o, _| o.assets.needs_review()));

    // The next schedule does not take over what was wrong with this one.
    cx.run_until_parked();
    click(&mut cx, "dialog-cancel");
    operator.update(&mut cx, |o, cx| o.clear_schedule(cx));
    cx.run_until_parked();
    add_item(&mut cx, "item-add-schedule");
    let clean = dir.path().join("Clean.selaschedule");
    cx.simulate_path_prompt_response(move |_| Some(vec![clean]));
    settle(&mut cx, &operator, "added to a new one", |o| {
        versions(o).len() == 3 && !o.assets.checking
    });
    assert!(!operator.read_with(&cx, |o, _| o.assets.needs_review()));
}

#[gpui::test]
fn refresh_thumbnails_looks_again_for_a_file_that_was_gone(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    let moon = sela::images::images_dir(dir.path()).join("Moon.png");
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "schedule-item-0");
    let made = |o: &Operator| {
        let mut made = o.tile_images.iter();
        made.find(|(of, _)| of.0.name == "Moon.png")
            .map(|(_, image)| image.is_some())
    };
    let wait = |cx: &mut VisualTestContext, wanted: bool| {
        settle(cx, &operator, "the picture", |o| made(o) == Some(wanted));
        cx.run_until_parked();
    };
    wait(&mut cx, true);
    let kept = std::fs::read(&moon).unwrap();
    std::fs::remove_file(&moon).unwrap();
    operator.update(&mut cx, |o, cx| {
        o.tile_images.clear();
        cx.notify();
    });
    wait(&mut cx, false);
    std::fs::write(&moon, kept).unwrap();
    right_click(&mut cx, "schedule-item-0");
    click(&mut cx, "item-menu-refresh");
    wait(&mut cx, true);
}
