//! M1-08 themes: the Themes tab, applying themes to songs and schedule
//! items, the theme editor, snapshots in schedule files, and Live staying
//! unchanged until a theme reaches it through Go Live.
use super::*;
use sela::{
    background::Background,
    format::{Align, Margins, SlideFormat},
    i18n::{Language, Msg},
    t,
    theme::{Kind, Theme, ThemeId},
};

fn navy() -> Theme {
    Theme {
        format: SlideFormat {
            bold: Some(true),
            color: Some([255, 214, 90]),
            align: Some(Align::Left),
            margins: Some(Margins {
                left: 160,
                right: 160,
                top: 90,
                bottom: 90,
            }),
            ..Default::default()
        },
        background: Some(Background::color([20, 30, 90])),
        show_copyright: false,
        id: ThemeId([0x11; 16]),
        ..Theme::new("Evening Navy")
    }
}

fn pale() -> Theme {
    Theme {
        format: SlideFormat {
            color: Some([255, 255, 255]),
            ..Default::default()
        },
        background: Some(Background::color([240, 240, 236])),
        id: ThemeId([0x22; 16]),
        ..Theme::new("Low Contrast")
    }
}

fn missing_face() -> Theme {
    Theme {
        format: SlideFormat {
            font: Some("Sela Missing Face".into()),
            ..Default::default()
        },
        id: ThemeId([0x33; 16]),
        ..Theme::new("Missing Face")
    }
}

/// The two-song library plus three themes.
fn library_with_themes(dir: &tempfile::TempDir) -> std::path::PathBuf {
    let path = library_with_songs(dir);
    let mut repository = Repository::open(&path).unwrap();
    for theme in [navy(), pale(), missing_face()] {
        repository.save_theme(&theme).unwrap();
    }
    path
}

/// Row selector of a theme by name (row 0 is the built-in theme).
fn theme_row(o: &Operator, name: &str) -> &'static str {
    let index = o
        .themes
        .rows()
        .iter()
        .position(|t| t.name == name)
        .unwrap_or_else(|| panic!("{name} is listed"));
    [
        "theme-0", "theme-1", "theme-2", "theme-3", "theme-4", "theme-5",
    ][index]
}

fn open_themes(cx: &mut VisualTestContext, operator: &Entity<Operator>, count: usize) {
    click(cx, "Themes");
    settle(cx, operator, "themes listed", |o| {
        o.tab == 4 && o.themes.loaded && o.themes.set.themes.len() == count
    });
}

fn select_theme(cx: &mut VisualTestContext, operator: &Entity<Operator>, name: &str) {
    let row = operator.read_with(cx, |o, _| theme_row(o, name));
    click(cx, row);
    assert_eq!(
        operator.read_with(cx, |o, _| o.themes.selected_theme().map(|t| t.name)),
        Some(name.to_owned())
    );
}

fn preview_key(o: &Operator) -> Option<u64> {
    o.preview.as_ref().map(|p| p.theme_key)
}

fn live_key(o: &Operator) -> Option<u64> {
    o.live.as_ref().map(|p| p.theme_key)
}

#[gpui::test]
fn themes_tab_lists_themes_with_thumbnails_badges_and_warnings(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_themes(&dir)), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    open_themes(&mut cx, &operator, 3);
    // Thumbnails render one at a time off the UI thread.
    settle(&mut cx, &operator, "every thumbnail", |o| {
        o.themes.thumbs.len() == 4 && o.themes.thumbs.values().all(|t| t.image.is_some())
    });
    operator.read_with(&cx, |o, _| {
        let names: Vec<_> = o.themes.rows().iter().map(|t| t.name.clone()).collect();
        assert_eq!(
            names,
            ["Default", "Evening Navy", "Low Contrast", "Missing Face"],
            "built-in first, then by name"
        );
        let warnings = |name: &str| {
            let theme = o
                .themes
                .rows()
                .into_iter()
                .find(|t| t.name == name)
                .unwrap();
            o.themes
                .thumbs
                .iter()
                .find(|((stamp, _, _), _)| *stamp == theme.stamp())
                .map(|(_, thumb)| thumb.warnings.clone())
                .unwrap()
        };
        assert!(warnings("Default").is_empty());
        assert!(
            warnings("Evening Navy").is_empty(),
            "gold on navy is legible"
        );
        let pale = warnings("Low Contrast");
        assert!(
            pale.iter().any(|w| w.starts_with("Low contrast 1.")),
            "{pale:?}"
        );
        let face = warnings("Missing Face");
        assert_eq!(
            face,
            ["Font “Sela Missing Face” is not installed · showing DejaVu Sans"]
        );
    });
    // Another language: the warnings follow, also those made on another thread.
    sela::i18n::set_language(Language::Indonesian);
    operator.update(&mut cx, |_, cx| cx.notify());
    let missing = missing_face();
    settle(&mut cx, &operator, "warnings in Indonesian", |o| {
        let mut thumbs = o.themes.thumbs.iter();
        let thumb = thumbs.find(|((stamp, ..), _)| *stamp == missing.stamp());
        let expected = t!(Msg::ThemeWarnFont, name = "Sela Missing Face");
        thumb.is_some_and(|(_, thumb)| thumb.warnings == [expected])
    });
    sela::i18n::set_language(Language::English);
    let elsewhere = std::thread::spawn(move || {
        let extent = Extent {
            width: 1920,
            height: 1080,
        };
        crate::song_library::theme_preview(&missing, None, extent, Language::Indonesian).1
    });
    assert_eq!(
        elsewhere.join().unwrap(),
        [Msg::ThemeWarnFont
            .indonesian()
            .replace("{name}", "Sela Missing Face")]
    );
    // The built-in theme is the default until another is chosen.
    assert_eq!(
        operator.read_with(&cx, |o, _| o.themes.set.defaults),
        [None; 3]
    );
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-set-default");
    settle(&mut cx, &operator, "default saved", |o| {
        o.themes.set.defaults == [Some(navy().id), None, None]
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.themes.set.default_theme(Kind::Song).name, "Evening Navy");
        assert_eq!(
            o.themes.message.as_ref().map(|m| m.0.as_str()),
            Some("“Evening Navy” is now the default song theme.")
        );
    });
    // The built-in theme cannot be edited or deleted.
    select_theme(&mut cx, &operator, "Default");
    click(&mut cx, "theme-delete");
    operator.read_with(&cx, |o, _| {
        assert!(o.themes.message.as_ref().unwrap().1, "refused");
        assert_eq!(o.themes.set.themes.len(), 3);
    });
}

#[gpui::test]
fn applying_a_theme_to_a_song_restyles_preview_but_live_waits_for_go_live(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    settle(&mut cx, &operator, "built-in preview", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    assert_eq!(operator.read_with(&cx, |o, _| preview_key(o)), Some(0));
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "verse on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Verse 1")
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));

    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-apply-song");
    settle(&mut cx, &operator, "preview restyled", |o| {
        preview_key(o) == Some(navy().key()) && o.preview.as_ref().unwrap().resolved.is_some()
    });
    operator.read_with(&cx, |o, _| {
        let preview = o.preview.as_ref().unwrap();
        // Every slide takes the theme: format, background, no copyright.
        for slide in preview.slides.iter() {
            assert_eq!(slide.format, navy().format);
            assert_eq!(slide.background, navy().background);
        }
        assert_eq!(preview.copyright, None);
        assert_eq!(o.theme_label().as_deref(), Some("Theme: Evening Navy"));
        // Live keeps its scene: no cue was sent and the item is unchanged.
        assert_eq!(live_key(o), Some(0));
        assert_eq!(submitted(o), sent, "applying a theme sends nothing");
        assert_eq!(o.on_screen(), Some("Signal Hymn · Verse 1"));
        assert!(
            o.live
                .as_ref()
                .unwrap()
                .slides
                .iter()
                .all(|s| s.format == SlideFormat::default() && s.background.is_none())
        );
    });
    assert_eq!(
        Repository::open(&path)
            .unwrap()
            .song_theme(
                operator
                    .read_with(&cx, |o, _| version_of(o, "Signal Hymn"))
                    .id
            )
            .unwrap(),
        Some(navy().id)
    );
    // Go Live is what puts the theme on the audience, acknowledged.
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "themed verse acknowledged", |o| {
        live_key(o) == Some(navy().key())
            && submitted(o) > sent
            && o.on_screen() == Some("Signal Hymn · Verse 1")
    });
}

#[gpui::test]
fn a_theme_edit_while_live_reaches_live_only_when_recued(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    {
        let mut repository = Repository::open(&path).unwrap();
        let song = repository
            .catalog(None)
            .unwrap()
            .into_iter()
            .find(|(_, t)| t == "Signal Hymn")
            .unwrap()
            .0;
        repository.set_song_theme(song.id, Some(navy().id)).unwrap();
    }
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    settle(&mut cx, &operator, "navy preview", |o| {
        preview_key(o) == Some(navy().key()) && o.preview.as_ref().unwrap().resolved.is_some()
    });
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "navy live", |o| {
        live_key(o) == Some(navy().key()) && o.on_screen().is_some()
    });
    let sent = operator.read_with(&cx, |o, _| submitted(o));

    // Edit the theme in the theme editor: Reset Look, then OK.
    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    let before = editor_windows(&cx);
    click(&mut cx, "theme-edit");
    let (mut editor_cx, editor) = opened_editor(&mut cx, &before, |(_, _, busy)| !busy);
    assert_eq!(
        editor_cx.window_title().as_deref(),
        Some("Theme Editor - Evening Navy")
    );
    assert_eq!(
        editor.read_with(&editor_cx, |e, cx| e.probe_theme(cx)),
        Some(navy())
    );
    editor_cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.probe_action(crate::song_library::THEME_RESET, window, cx)
        })
    });
    let reset = editor
        .read_with(&editor_cx, |e, cx| e.probe_theme(cx))
        .unwrap();
    assert!(reset.is_neutral(), "{reset:?}");
    assert_eq!(reset.name, "Evening Navy");
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(15, window, cx)));
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    settle(&mut cx, &operator, "library theme reloaded", |o| {
        o.themes.set.get(navy().id).is_some_and(|t| t.is_neutral())
    });
    // The library preview follows; Live does not, and nothing was sent.
    settle(&mut cx, &operator, "preview follows the edit", |o| {
        preview_key(o) == Some(0)
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(live_key(o), Some(navy().key()), "Live keeps the old look");
        assert_eq!(submitted(o), sent);
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "re-cued with the edited theme", |o| {
        live_key(o) == Some(0) && submitted(o) > sent
    });
}

#[gpui::test]
fn schedule_items_snapshot_their_theme_and_files_keep_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, "Signal Hymn");
    add_song(&mut cx, &operator, SECOND_SONG);
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "entry preview", |o| {
        o.preview.as_ref().is_some_and(|p| p.entry.is_some())
    });
    // First shown: the entry captured the library theme (built-in).
    operator.read_with(&cx, |o, _| {
        let entry = &o.schedule.entries()[0];
        let snapshot = entry.theme.as_ref().unwrap();
        assert!(snapshot.theme.is_built_in() && !snapshot.explicit);
    });

    // Apply Evening Navy to the item: an explicit snapshot, a schedule edit.
    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-apply-item");
    settle(&mut cx, &operator, "item restyled", |o| {
        preview_key(o) == Some(navy().key())
    });
    operator.read_with(&cx, |o, _| {
        let snapshot = o.schedule.entries()[0].theme.clone().unwrap();
        assert!(snapshot.explicit);
        assert_eq!(snapshot.theme, navy());
        assert!(o.schedule.entries()[1].theme.is_none(), "never shown yet");
    });

    // A later library edit never reaches the snapshot.
    let edited = Theme {
        background: Some(Background::color([90, 0, 0])),
        ..navy()
    };
    Repository::open(&path)
        .unwrap()
        .save_theme(&edited)
        .unwrap();
    operator.update(&mut cx, |o, _| o.themes.stale = true);
    settle(&mut cx, &operator, "library reloaded", |o| {
        o.themes.set.get(navy().id) == Some(&edited)
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            preview_key(o),
            Some(navy().key()),
            "the entry keeps its snapshot"
        );
        assert_eq!(
            o.schedule.entries()[0].theme.as_ref().unwrap().theme,
            navy()
        );
    });

    // Save: every item carries a snapshot, the unshown one too.
    cx.simulate_keystrokes("ctrl-s");
    let file = dir.path().join("Themed.selaschedule");
    let typed = file.clone();
    cx.simulate_new_path_selection(move |_| Some(typed));
    settle(&mut cx, &operator, "saved", |o| {
        o.schedule.path().is_some() && !o.schedule.is_dirty()
    });
    let stored = sela::schedule_file::read(&file).unwrap();
    let snapshots: Vec<_> = stored
        .items
        .iter()
        .map(|i| i.theme.clone().map(|t| (t.theme.name, t.explicit)))
        .collect();
    assert_eq!(
        snapshots,
        [
            Some(("Evening Navy".to_owned(), true)),
            Some(("Default".to_owned(), false)),
        ]
    );
    assert_eq!(stored.items[0].theme.as_ref().unwrap().theme, navy());

    // Clear the item's theme, then reopen the file: the snapshot is back
    // and the schedule is clean.
    click(&mut cx, "theme-item-song-theme");
    assert!(operator.read_with(&cx, |o, _| o.schedule.is_dirty()));
    click(&mut cx, "save-schedule");
    settle(&mut cx, &operator, "saved again", |o| {
        !o.schedule.is_dirty()
    });
    open_file(&mut cx, &operator, &file);
    settle(&mut cx, &operator, "reopened", |o| {
        o.schedule_message.as_deref() == Some("Opened “Themed.selaschedule”")
    });
    operator.read_with(&cx, |o, _| {
        assert!(!o.schedule.is_dirty());
        // Cleared and saved again, the item captured the library theme
        // (now the edited Evening Navy is not the song's theme: built-in).
        let first = o.schedule.entries()[0].theme.clone().unwrap();
        assert!(first.theme.is_built_in() && !first.explicit);
    });
}

#[gpui::test]
fn the_theme_editor_previews_undoes_resets_and_cancel_discards(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    open_themes(&mut cx, &operator, 3);

    // New Theme opens an unsaved theme editor with the built-in look.
    let before = editor_windows(&cx);
    click(&mut cx, "theme-new");
    let (mut editor_cx, editor) = opened_editor(&mut cx, &before, |(_, _, busy)| !busy);
    assert_eq!(
        editor_cx.window_title().as_deref(),
        Some("Theme Editor - New Theme")
    );
    let theme = |cx: &VisualTestContext| editor.read_with(cx, |e, cx| e.probe_theme(cx)).unwrap();
    let fresh = theme(&editor_cx);
    assert!(fresh.is_neutral() && fresh.name == "New Theme");
    assert!(editor_cx.debug_bounds("theme-margin-left").is_some());
    // The draft's warnings come from the same off-thread check as the tab.
    let end = Instant::now() + Duration::from_secs(10);
    while editor
        .read_with(&editor_cx, |e, _| e.probe_theme_warnings())
        .is_none()
    {
        editor_cx.run_until_parked();
        assert!(Instant::now() < end, "bounded wait for the theme check");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        editor.read_with(&editor_cx, |e, _| e.probe_theme_warnings()),
        Some(Vec::new())
    );
    assert!(editor_cx.debug_bounds("format-EditLayouts").is_none());

    // Bold through the shared Format pane, margins, copyright: undoable.
    let bounds = editor_cx.debug_bounds("format-Bold").unwrap();
    editor_cx.simulate_click(bounds.center(), Default::default());
    assert_eq!(theme(&editor_cx).format.bold, Some(true));
    editor_cx.update(|_, cx| editor.update(cx, |e, cx| e.probe_margin(0, "200", cx)));
    assert_eq!(theme(&editor_cx).format.margins.map(|m| m.left), Some(200));
    editor_cx.update(|_, cx| editor.update(cx, |e, cx| e.probe_margin(1, "401", cx)));
    assert_eq!(
        theme(&editor_cx).format.margins.map(|m| m.right),
        Some(32),
        "out of range is refused"
    );
    assert!(
        editor
            .read_with(&editor_cx, |e, _| e.probe_status())
            .starts_with("Margins are whole numbers")
    );
    editor_cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.probe_action(crate::song_library::THEME_COPYRIGHT, window, cx)
        })
    });
    assert!(!theme(&editor_cx).show_copyright);
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(5, window, cx)));
    assert!(
        theme(&editor_cx).show_copyright,
        "undo restores the element"
    );
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(5, window, cx)));
    assert_eq!(theme(&editor_cx).format.margins, None, "undo the margin");
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(6, window, cx)));
    assert_eq!(theme(&editor_cx).format.margins.map(|m| m.left), Some(200));
    // Reset is one undo step back to the built-in look.
    editor_cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.probe_action(crate::song_library::THEME_RESET, window, cx)
        })
    });
    assert!(theme(&editor_cx).is_neutral());
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(5, window, cx)));
    assert_eq!(theme(&editor_cx).format.bold, Some(true));

    // Cancel with changes asks; No discards and nothing is stored.
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(16, window, cx)));
    assert!(editor.read_with(&editor_cx, |e, _| e.probe_close_prompt()));
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(10, window, cx)));
    cx.run_until_parked();
    assert!(editor_windows(&cx).len() == before.len(), "closed");
    assert_eq!(
        Repository::open(&path)
            .unwrap()
            .themes()
            .unwrap()
            .themes
            .len(),
        3
    );
    // The live scene and output were never touched.
    operator.read_with(&cx, |o, _| assert!(o.output.is_none() && o.live.is_none()));

    // A named new theme saves with OK and is listed.
    let before = editor_windows(&cx);
    click(&mut cx, "theme-new");
    let (mut editor_cx, editor) = opened_editor(&mut cx, &before, |(_, _, busy)| !busy);
    let bounds = editor_cx.debug_bounds("format-Italic").unwrap();
    editor_cx.simulate_click(bounds.center(), Default::default());
    let title = editor.read_with(&editor_cx, |e, _| e.probe_title_field());
    editor_cx.update(|window, cx| {
        use gpui::EntityInputHandler;
        title.update(cx, |field, cx| {
            let end = field.text().encode_utf16().count();
            field.replace_text_in_range(Some(0..end), "Italic Morning", window, cx);
        });
        editor.update(cx, |e, cx| e.probe_action(15, window, cx));
    });
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    settle(&mut cx, &operator, "new theme listed", |o| {
        o.themes
            .set
            .themes
            .iter()
            .any(|t| t.name == "Italic Morning")
    });
    let stored = Repository::open(&path).unwrap().themes().unwrap();
    let saved = stored
        .themes
        .iter()
        .find(|t| t.name == "Italic Morning")
        .unwrap();
    assert_eq!(saved.format.italic, Some(true));
    assert!(saved.id != ThemeId::BUILT_IN);
}

/// M4-01a: a font and a picture among the elements of a theme.
#[test]
fn a_theme_says_what_its_elements_lack() {
    use sela::element::{Element, Frame};
    let dir = tempfile::tempdir().unwrap();
    let frame = Frame {
        left: 0,
        top: 0,
        width: 400,
        height: 90,
    };
    let mut words = Element::text(frame);
    words.words = "Church".into();
    words.format.font = Some("Sela Missing Face".into());
    let image = sela::background::ImageRef {
        name: "Lost.png".into(),
        sha256: [1; 32],
    };
    let mut theme = navy();
    theme.elements.list = vec![words, Element::picture(image, frame)];
    let hd = sela::scene::Extent {
        width: 1920,
        height: 1080,
    };
    let profile = Some(dir.path());
    let preview = crate::song_library::theme_preview;
    let (_, warnings) = preview(&theme, profile, hd, Language::English);
    let said = |name: &str| warnings.iter().any(|w: &String| w.contains(name));
    assert!(
        said("Sela Missing Face") && said("Lost.png"),
        "{warnings:?}"
    );
}

/// M4-01a: what stands on a theme, from its editor to the slides of a song.
#[gpui::test]
fn a_text_box_on_a_theme_is_on_every_slide_of_its_songs(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    open_themes(&mut cx, &operator, 3);
    let before = editor_windows(&cx);
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-edit");
    let (mut editor_cx, editor) = opened_editor(&mut cx, &before, |(_, _, busy)| !busy);
    editor_cx.update(|w, _| w.activate_window());
    let boxes = |cx: &VisualTestContext| {
        let theme = editor.read_with(cx, |e, cx| e.probe_theme(cx)).unwrap();
        let list = theme.elements.list.into_iter();
        list.map(|e| e.words).collect::<Vec<_>>()
    };
    let act = |cx: &mut VisualTestContext, index| {
        cx.update(|w, cx| editor.update(cx, |e, cx| e.probe_action(index, w, cx)));
        cx.run_until_parked();
    };
    act(&mut editor_cx, 33);
    editor_cx.simulate_input("Church");
    editor_cx.simulate_keystrokes("escape");
    editor_cx.run_until_parked();
    assert_eq!(boxes(&editor_cx), ["Church"]);
    act(&mut editor_cx, crate::song_library::THEME_RESET);
    assert!(boxes(&editor_cx).is_empty(), "the built-in look has none");
    act(&mut editor_cx, 5);
    assert_eq!(boxes(&editor_cx), ["Church"]);
    act(&mut editor_cx, 15);
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    settle(&mut cx, &operator, "stored and listed", |o| {
        let mut themes = o.themes.set.themes.iter();
        themes.any(|t| t.name == "Evening Navy" && t.elements.list.len() == 1)
    });
    let stored = Repository::open(&path).unwrap().themes().unwrap().themes;
    let stored = stored.into_iter().find(|t| t.id == navy().id).unwrap();
    assert_eq!(stored.elements.list[0].words, "Church");
    assert_eq!(stored.format, navy().format);

    click(&mut cx, "Songs");
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "Themes");
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-apply-song");
    settle(&mut cx, &operator, "on every slide", |o| {
        let slides = o.preview.as_ref().map(|p| &p.slides);
        slides.is_some_and(|slides| {
            let on = |s: &sela::slides::Slide| s.elements == stored.elements;
            slides.len() > 1 && slides.iter().all(on)
        })
    });
}

#[gpui::test]
fn missing_fonts_and_themes_are_reported_in_preview_not_hidden(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let gone = Theme::new("Gone");
    {
        let mut repository = Repository::open(&path).unwrap();
        let catalog = repository.catalog(None).unwrap();
        let id = |title: &str| catalog.iter().find(|(_, t)| t == title).unwrap().0.id;
        repository
            .set_song_theme(id("Signal Hymn"), Some(missing_face().id))
            .unwrap();
        repository.save_theme(&gone).unwrap();
        repository
            .set_song_theme(id(SECOND_SONG), Some(gone.id))
            .unwrap();
        repository.delete_theme(gone.id).unwrap();
    }
    let (mut cx, operator, _) = with_library(cx, Some(path), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    settle(&mut cx, &operator, "font fallback reported", |o| {
        o.theme_notes() == ["Font “Sela Missing Face” is not installed · showing DejaVu Sans"]
    });
    let row = song_row(&mut cx, &operator, SECOND_SONG);
    click(&mut cx, row);
    settle(&mut cx, &operator, "missing theme reported", |o| {
        o.preview.as_ref().is_some_and(|p| p.title == SECOND_SONG)
            && o.theme_notes() == ["This song's theme is missing · showing the default theme"]
    });
    assert_eq!(operator.read_with(&cx, |o, _| preview_key(o)), Some(0));
}

/// Saves the schedule with Ctrl+S to `file` and reads it back.
fn save_schedule_as(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    file: &std::path::Path,
) -> sela::schedule_file::ScheduleFile {
    cx.simulate_keystrokes("ctrl-s");
    let typed = file.to_owned();
    cx.simulate_new_path_selection(move |_| Some(typed));
    settle(cx, operator, "saved", |o| {
        o.schedule.path().is_some() && !o.schedule.is_dirty()
    });
    sela::schedule_file::read(file).unwrap()
}

#[gpui::test]
fn a_schedule_item_whose_song_theme_is_missing_is_noted_and_never_frozen(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let gone = Theme::new("Gone");
    let song = {
        let mut repository = Repository::open(&path).unwrap();
        let song = repository
            .catalog(None)
            .unwrap()
            .into_iter()
            .find(|(_, t)| t == "Signal Hymn")
            .unwrap()
            .0;
        repository.save_theme(&gone).unwrap();
        repository.set_song_theme(song.id, Some(gone.id)).unwrap();
        repository.delete_theme(gone.id).unwrap();
        song
    };
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "missing theme noted on the item", |o| {
        o.preview.as_ref().is_some_and(|p| p.entry.is_some())
            && o.theme_notes() == ["This song's theme is missing · showing the default theme"]
    });
    operator.read_with(&cx, |o, _| {
        assert!(
            o.schedule.entries()[0].theme.is_none(),
            "the substituted default is not frozen into the item"
        );
    });
    // Saved without a snapshot: the file never records the substitute.
    let stored = save_schedule_as(&mut cx, &operator, &dir.path().join("Gone.selaschedule"));
    assert!(stored.items[0].theme.is_none());
    // Once the song names a theme the library has, the item captures it.
    Repository::open(&path)
        .unwrap()
        .set_song_theme(song.id, Some(navy().id))
        .unwrap();
    operator.update(&mut cx, |o, _| {
        if let Some(item) = o.preview.as_mut() {
            item.wish.theme = Some(navy().id);
        }
    });
    settle(
        &mut cx,
        &operator,
        "item captured the resolved theme",
        |o| preview_key(o) == Some(navy().key()) && o.theme_notes().is_empty(),
    );
    operator.read_with(&cx, |o, _| {
        let snapshot = o.schedule.entries()[0].theme.clone().unwrap();
        assert_eq!(snapshot.theme, navy());
        assert!(!snapshot.explicit);
    });
}

#[gpui::test]
fn apply_to_song_reaches_a_previewed_schedule_item_without_a_snapshot(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let gone = Theme::new("Gone");
    {
        let mut repository = Repository::open(&path).unwrap();
        let song = repository
            .catalog(None)
            .unwrap()
            .into_iter()
            .find(|(_, t)| t == "Signal Hymn")
            .unwrap()
            .0;
        repository.save_theme(&gone).unwrap();
        repository.set_song_theme(song.id, Some(gone.id)).unwrap();
        repository.delete_theme(gone.id).unwrap();
    }
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, "Signal Hymn");
    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    // Apply to Song on the library song, then the schedule item is
    // selected before the write runs: the item's preview loads first (its
    // song still names the deleted theme) and the write lands after it.
    let entry = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    cx.update(|window, cx| {
        operator.update(cx, |o, cx| {
            o.probe_apply_to_song(window, cx);
            o.select_entry(entry);
        })
    });
    settle(&mut cx, &operator, "applied", |o| {
        o.themes
            .message
            .as_ref()
            .is_some_and(|m| m.0.starts_with("Applied “Evening Navy” to 1 song") && !m.1)
            && o.preview.as_ref().is_some_and(|p| p.entry == Some(entry))
    });
    // The item has no snapshot, so it follows its song's new theme: the
    // missing note goes and the item captures Evening Navy.
    settle(&mut cx, &operator, "item restyled, note gone", |o| {
        preview_key(o) == Some(navy().key()) && o.theme_notes().is_empty()
    });
    operator.read_with(&cx, |o, _| {
        let snapshot = o.schedule.entries()[0].theme.clone().unwrap();
        assert_eq!(snapshot.theme, navy());
        assert!(!snapshot.explicit);
    });
}

#[gpui::test]
fn a_failed_theme_load_is_noted_and_captures_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    // One undecodable theme row makes the whole theme set unreadable.
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE themes SET payload=X'00' WHERE id=?",
            [&navy().id.0[..]],
        )
        .unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(path), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog and failed theme load", |o| {
        o.catalog.len() == 2 && o.themes.failed
    });
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "unloaded themes noted", |o| {
        o.preview.as_ref().is_some_and(|p| p.entry.is_some())
            && o.theme_notes()
                == [
                    "Themes are not loaded · showing the default look; nothing is captured until they load",
                ]
    });
    operator.read_with(&cx, |o, _| {
        assert!(o.schedule.entries()[0].theme.is_none());
        assert!(o.themes.message.as_ref().is_some_and(|m| m.1), "reported");
    });
    let stored = save_schedule_as(&mut cx, &operator, &dir.path().join("Failed.selaschedule"));
    assert!(
        stored.items[0].theme.is_none(),
        "the built-in look is not persisted as the item's theme"
    );
}

#[gpui::test]
fn apply_to_song_reports_a_song_deleted_meanwhile_and_changes_nothing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    let version = operator.read_with(&cx, |o, _| version_of(o, "Signal Hymn"));
    // Deleted from another window before Apply to Song runs.
    Repository::open(&path)
        .unwrap()
        .delete_song(version)
        .unwrap();
    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-apply-song");
    settle(&mut cx, &operator, "refusal reported", |o| {
        o.themes.message.as_ref().map(|m| (m.0.as_str(), m.1))
            == Some((
                "A selected song no longer exists · no song was restyled",
                true,
            ))
    });
    let repository = Repository::open(&path).unwrap();
    assert_eq!(repository.song_theme(version.id).unwrap(), None);
}

#[gpui::test]
fn apply_to_song_reports_a_theme_deleted_meanwhile_and_drops_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    let version = operator.read_with(&cx, |o, _| version_of(o, "Signal Hymn"));
    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    // Deleted through another connection before Apply to Song runs.
    Repository::open(&path)
        .unwrap()
        .delete_theme(navy().id)
        .unwrap();
    click(&mut cx, "theme-apply-song");
    settle(
        &mut cx,
        &operator,
        "the theme, not a song, is reported",
        |o| {
            o.themes.message.as_ref().map(|m| (m.0.as_str(), m.1))
                == Some((
                    "“Evening Navy” no longer exists · no song was restyled",
                    true,
                ))
        },
    );
    operator.read_with(&cx, |o, _| {
        assert!(
            o.themes.set.get(navy().id).is_none(),
            "dropped from the list"
        );
        assert_eq!(o.themes.set.themes.len(), 2);
        assert_eq!(o.themes.selected, ThemeId::BUILT_IN);
    });
    let repository = Repository::open(&path).unwrap();
    assert_eq!(repository.song_theme(version.id).unwrap(), None);
}

#[gpui::test]
fn a_theme_load_blocked_by_another_connection_is_retried(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog and themes", |o| {
        o.catalog.len() == 2 && o.themes.loaded && !o.themes.failed
    });
    // Another connection (an editor window, another instance) holds the
    // library longer than the busy timeout while the themes reload.
    let blocker = rusqlite::Connection::open(&path).unwrap();
    blocker.execute_batch("BEGIN EXCLUSIVE").unwrap();
    operator.update(&mut cx, |o, _| o.themes.stale = true);
    settle(&mut cx, &operator, "load failed, retry pending", |o| {
        o.themes.failed && o.themes.retry_at.is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.themes.message.as_ref().map(|m| (m.0.as_str(), m.1)),
            Some(("Themes could not be loaded (Locked) · retrying", true))
        );
    });
    // The lock passes: the themes load again without a library change.
    blocker.execute_batch("COMMIT").unwrap();
    drop(blocker);
    settle(&mut cx, &operator, "reloaded by the retry", |o| {
        o.themes.loaded && !o.themes.failed && o.themes.retry_at.is_none()
    });
    operator.read_with(&cx, |o, _| {
        assert!(o.themes.trusted());
        assert_eq!(o.themes.set.themes.len(), 3);
    });
}

#[gpui::test]
fn another_theme_of_the_same_look_relabels_the_preview(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_themes(&dir)), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "schedule-item-0");
    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-apply-item");
    settle(&mut cx, &operator, "navy item", |o| {
        o.theme_label().as_deref() == Some("Theme: Evening Navy")
    });
    click(&mut cx, "theme-duplicate");
    settle(&mut cx, &operator, "duplicate listed", |o| {
        o.themes.set.themes.len() == 4
    });
    let copy = operator.read_with(&cx, |o, _| o.themes.selected_theme().unwrap());
    assert_eq!(copy.key(), navy().key(), "the same look");
    assert_ne!(copy.name, "Evening Navy");
    click(&mut cx, "theme-apply-item");
    let label = format!("Theme: {}", copy.name);
    settle(&mut cx, &operator, "label, name and badge follow", |o| {
        o.theme_label().as_deref() == Some(label.as_str())
            && o.preview.as_ref().unwrap().theme_stamp == copy.stamp()
    });
}

#[gpui::test]
fn theme_thumbnails_keep_one_per_row_at_the_current_output_size(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_themes(&dir)), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    open_themes(&mut cx, &operator, 3);
    let rendered = |o: &Operator| {
        let stamps: Vec<u64> = o.themes.rows().iter().map(Theme::stamp).collect();
        o.themes.thumbs.len() == stamps.len()
            && o.themes
                .thumbs
                .iter()
                .all(|((stamp, _, _), t)| stamps.contains(stamp) && t.image.is_some())
    };
    settle(&mut cx, &operator, "every thumbnail", rendered);
    // The operator window paints each thumbnail into its sprite atlas.
    let images = |cx: &mut VisualTestContext| -> Vec<(String, Arc<gpui::RenderImage>)> {
        operator.read_with(cx, |o, _| {
            o.themes
                .rows()
                .iter()
                .map(|theme| {
                    let thumb = o
                        .themes
                        .thumbs
                        .iter()
                        .find(|((stamp, _, _), _)| *stamp == theme.stamp())
                        .and_then(|(_, t)| t.image.clone())
                        .expect("thumbnail");
                    (theme.name.clone(), thumb)
                })
                .collect()
        })
    };
    let in_atlas = |cx: &mut VisualTestContext, image: &gpui::RenderImage| {
        cx.update(|window, _| window.has_image_atlas_entry(image))
    };
    let first = images(&mut cx);
    cx.run_until_parked();
    for (name, image) in &first {
        assert!(in_atlas(&mut cx, image), "{name} thumbnail painted");
    }
    // Another output size: the old size's thumbnails are released, from
    // the HashMap and from the operator window's atlas.
    operator.update(&mut cx, |o, cx| {
        o.probe_output_extent(sela::scene::Extent {
            width: 1280,
            height: 1024,
        });
        cx.notify();
    });
    settle(&mut cx, &operator, "re-rendered at the new size", |o| {
        rendered(o)
            && o.themes
                .thumbs
                .keys()
                .all(|(_, w, h)| (*w, *h) == (1280, 1024))
    });
    for (name, image) in &first {
        assert!(
            !in_atlas(&mut cx, image),
            "{name} thumbnail at the old size released from the atlas"
        );
    }
    let second = images(&mut cx);
    cx.run_until_parked();
    let navy_thumb = second
        .iter()
        .find(|(name, _)| name == "Evening Navy")
        .map(|(_, image)| image.clone())
        .unwrap();
    assert!(in_atlas(&mut cx, &navy_thumb));
    // A deleted theme's thumbnail goes too.
    select_theme(&mut cx, &operator, "Evening Navy");
    click(&mut cx, "theme-delete");
    click(&mut cx, "theme-delete");
    settle(&mut cx, &operator, "deleted", |o| {
        o.themes.set.themes.len() == 2
    });
    settle(&mut cx, &operator, "pruned to the rows", rendered);
    cx.run_until_parked();
    assert!(
        !in_atlas(&mut cx, &navy_thumb),
        "the deleted theme's thumbnail is released from the atlas"
    );
}

#[gpui::test]
fn a_theme_editor_save_never_resurrects_a_deleted_theme(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = library_with_themes(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(path.clone()), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    open_themes(&mut cx, &operator, 3);
    select_theme(&mut cx, &operator, "Evening Navy");
    let before = editor_windows(&cx);
    click(&mut cx, "theme-edit");
    let (mut editor_cx, editor) = opened_editor(&mut cx, &before, |(_, _, busy)| !busy);
    // Deleted in the operator while the editor is open.
    click(&mut cx, "theme-delete");
    click(&mut cx, "theme-delete");
    settle(&mut cx, &operator, "deleted", |o| {
        o.themes.set.themes.len() == 2
    });
    editor_cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.probe_action(crate::song_library::THEME_RESET, window, cx)
        })
    });
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(15, window, cx)));
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    assert_eq!(
        editor.read_with(&editor_cx, |e, _| e.probe_status()),
        "This theme was deleted in the Themes tab · it was not saved · OK saves it as a new theme"
    );
    assert!(
        editor.read_with(&editor_cx, |e, _| e.probe_status_is_rejection()),
        "shown as a failure, not a neutral status"
    );
    let stored = Repository::open(&path).unwrap().themes().unwrap();
    assert!(stored.get(navy().id).is_none(), "not re-inserted");
    assert_eq!(stored.themes.len(), 2);
    // The edits are kept: the next OK saves them as a new theme under a
    // fresh id (songs that named the deleted theme stay unstyled by it).
    editor_cx.update(|window, cx| editor.update(cx, |e, cx| e.probe_action(15, window, cx)));
    settle_editor(&mut editor_cx, &editor, |(_, _, busy)| !busy);
    let stored = Repository::open(&path).unwrap().themes().unwrap();
    assert_eq!(stored.themes.len(), 3, "saved as a new theme");
    assert!(stored.get(navy().id).is_none(), "under a fresh id");
    let saved = stored
        .themes
        .iter()
        .find(|t| t.name == "Evening Navy")
        .expect("the edited theme, under its name");
    assert_eq!(saved.key(), Theme::built_in().key(), "with the reset look");
    settle(&mut cx, &operator, "listed in the Themes tab", |o| {
        o.themes.set.themes.len() == 3
    });
}

#[gpui::test]
fn theme_margin_fields_are_named_and_use_default_works_from_the_keyboard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library_with_themes(&dir)), "apply");
    cx.simulate_resize(size(px(1400.), px(900.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    open_themes(&mut cx, &operator, 3);
    let before = editor_windows(&cx);
    click(&mut cx, "theme-new");
    let (mut editor_cx, editor) = opened_editor(&mut cx, &before, |(_, _, busy)| !busy);
    assert_eq!(
        editor.read_with(&editor_cx, |e, cx| e.probe_margin_fields(cx)),
        [
            Some(("theme-margin-left-field", "Left margin")),
            Some(("theme-margin-right-field", "Right margin")),
            Some(("theme-margin-top-field", "Top margin")),
            Some(("theme-margin-bottom-field", "Bottom margin")),
        ]
    );
    editor_cx.update(|_, cx| editor.update(cx, |e, cx| e.probe_margin(0, "200", cx)));
    editor_cx.run_until_parked();
    let margins = |cx: &VisualTestContext| {
        editor
            .read_with(cx, |e, cx| e.probe_theme(cx))
            .unwrap()
            .format
            .margins
    };
    assert_eq!(margins(&editor_cx).map(|m| m.left), Some(200));
    assert!(editor_cx.debug_bounds("theme-margins-default").is_some());
    editor_cx.update(|window, cx| {
        editor.update(cx, |e, cx| {
            e.probe_focus_button(crate::song_library::THEME_MARGINS_DEFAULT, window, cx)
        })
    });
    editor_cx.simulate_keystrokes("space");
    editor_cx.run_until_parked();
    assert_eq!(margins(&editor_cx), None, "Use default from the keyboard");
}
