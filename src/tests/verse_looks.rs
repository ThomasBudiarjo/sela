//! Themes and files on Bible verses, and themes of each kind (M1-08c,
//! EW8-OBS-113).
use super::item_look::{Open, behind, done, navy, open, rest, tab};
use super::scripture::{bundles, type_box, v};
use super::*;
use crate::operator::playlist::{Becomes, SlidePart};
use sela::{
    schedule::EntryId,
    storage::MediaFile,
    theme::{Kind, Theme, ThemeId},
};

/// `navy` for verses: the same look, another theme.
fn night() -> Theme {
    Theme {
        id: ThemeId([0x33; 16]),
        kind: Kind::Scripture,
        name: "Night Verses".into(),
        show_copyright: false,
        elements: sela::element::Elements {
            list: vec![sela::element::Element {
                words: "Church".into(),
                ..sela::element::Element::text(sela::element::Frame {
                    left: 0,
                    top: 0,
                    width: 400,
                    height: 90,
                })
            }],
            ..Default::default()
        },
        ..navy()
    }
}

/// `night` with a picture among its elements.
fn with_picture(name: &str) -> Theme {
    let mut theme = night();
    let picture = &mut theme.elements.list[0];
    let image = sela::background::ImageRef {
        name: name.into(),
        sha256: [1; 32],
    };
    *picture = sela::element::Element::picture(image, picture.frame);
    theme
}

/// `item_look::open` with a theme for verses and a psalm of several slides in
/// Preview.
fn psalm(cx: &mut TestAppContext) -> Open {
    let (mut cx, operator, dir) = open(cx);
    let mut repository = Repository::open(&dir.path().join("library.sqlite")).unwrap();
    repository.save_theme(&night()).unwrap();
    drop(repository);
    operator.update(&mut cx, |o, _| {
        o.scripture.bundles = bundles();
        o.settings.current.scripture.min_size = 120;
        o.themes.stale = true;
    });
    tab(&mut cx, "Scriptures");
    settle(&mut cx, &operator, "translations", |o| {
        !o.scripture.translations.is_empty() && o.themes.set.themes.len() == 3
    });
    type_box(&mut cx, &operator, "Psalm 119:1-24");
    settle(&mut cx, &operator, "the psalm", |o| {
        let shown = o.preview.as_ref().filter(|item| item.resolved.is_some());
        shown.is_some_and(|item| item.verses.len() > 2)
    });
    cx.run_until_parked();
    (cx, operator, dir)
}

/// Puts it in the Schedule and shows that item.
fn add(cx: &mut VisualTestContext, operator: &Entity<Operator>) -> EntryId {
    click(cx, "scripture-add");
    let count = operator.read_with(cx, |o, _| o.schedule.entries().len());
    let id = operator.update(cx, |o, _| {
        let id = o.schedule.entries()[count - 1].id;
        o.select_entry(id);
        id
    });
    rest(cx, operator);
    id
}

fn set_default(cx: &mut VisualTestContext, operator: &Entity<Operator>, row: &'static str) {
    tab(cx, "Themes");
    click(cx, "theme-kind-scriptures");
    cx.run_until_parked();
    click(cx, row);
    click(cx, "theme-set-default");
    settle(cx, operator, "stored", |o| o.request.is_none());
    settle(cx, operator, "dressed", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    cx.run_until_parked();
}

fn all(shown: &[String], look: &str) -> bool {
    shown.len() > 2 && shown.iter().all(|behind| behind == look)
}

fn chosen(o: &Operator, id: EntryId) -> Option<u64> {
    o.schedule.get(id)?.theme.as_ref()?.chosen()
}

fn drop_file(cx: &mut VisualTestContext, operator: &Entity<Operator>, id: EntryId, on: Becomes) {
    operator.update(cx, |o, _| {
        o.media_joins(&MediaFile::Image("Sun.png".into()), id, on);
    });
    settle(cx, operator, "taken", done);
    rest(cx, operator);
}

#[gpui::test]
fn verses_follow_their_own_default_and_a_scheduled_item_keeps_its_look(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = psalm(cx);
    assert!(all(&operator.read_with(&cx, |o, _| behind(o)), "black"));
    let before = add(&mut cx, &operator);
    set_default(&mut cx, &operator, "theme-1");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.themes.set.defaults, [None, Some(night().id), None]);
        let said = o.themes.message.as_ref().map(|m| m.0.as_str());
        let wanted = "“Night Verses” is now the default scripture theme.";
        assert_eq!(said, Some(wanted));
        assert_eq!(o.themes.rows().len(), 2, "only themes for verses");
        assert!(all(&behind(o), "black"), "it was in the Schedule before");
        let kept = o.schedule.get(before).unwrap().theme.as_ref();
        assert!(kept.is_some() && chosen(o, before).is_none());
    });
    // Verses from the Scriptures tab show it at once, and so does Live.
    tab(&mut cx, "Scriptures");
    type_box(&mut cx, &operator, "Psalm 119:1-23");
    settle(&mut cx, &operator, "dressed", |o| all(&behind(o), "navy"));
    let item = operator.read_with(&cx, |o, _| o.preview.clone().unwrap());
    assert_eq!(item.theme_name, "Night Verses");
    let hidden = |slide: &sela::slides::Slide| {
        let verse = slide.verse.as_ref().unwrap();
        !verse.reference.as_ref().unwrap().shown
    };
    assert!(item.slides.iter().all(hidden), "as the theme says");
    let boxed = |slide: &sela::slides::Slide| slide.elements == night().elements;
    assert!(item.slides.iter().all(boxed));
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    cx.simulate_keystrokes("pagedown");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    operator.read_with(&cx, |o, _| {
        let live = o.live.as_ref().unwrap();
        assert!(
            live.slides
                .iter()
                .all(|s| s.background == night().background)
        );
    });
    let after = add(&mut cx, &operator);
    set_default(&mut cx, &operator, "theme-0");
    operator.update(&mut cx, |o, _| o.select_entry(after));
    rest(&mut cx, &operator);
    assert!(all(&operator.read_with(&cx, |o, _| behind(o)), "navy"));
    // Songs have a default of their own.
    operator.update(&mut cx, |o, _| {
        let hymn = o.schedule.entries()[0].id;
        o.select_entry(hymn);
    });
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.preview.as_ref().unwrap().theme_stamp,
            Theme::built_in().stamp()
        );
    });
}

#[gpui::test]
fn a_theme_or_a_picture_changes_one_slide_of_verses_or_all(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = psalm(cx);
    let id = add(&mut cx, &operator);
    let slide = |o: &Operator, at: usize| SlidePart::of(o.preview.as_ref().unwrap(), at);
    operator.update(&mut cx, |o, _| {
        assert_eq!(chosen(o, id), None);
        assert!(o.theme_to_preview(&night(), Some(1)));
        // Shown at once: a Go Live now sends the new look.
        assert_eq!(behind(o)[..3], ["black", "navy", "black"]);
        assert!(chosen(o, id).is_some(), "unsaved now");
    });
    rest(&mut cx, &operator);
    let third = operator.read_with(&cx, |o, _| slide(o, 2));
    drop_file(&mut cx, &operator, id, Becomes::Background(third));
    let shown = operator.read_with(&cx, |o, _| behind(o));
    assert_eq!(shown[..3], ["black", "navy", "Sun.png"]);
    // A file for all of them, also those with a look of their own; the words
    // keep theirs.
    drop_file(&mut cx, &operator, id, Becomes::Background(None));
    operator.read_with(&cx, |o, _| {
        assert!(all(&behind(o), "Sun.png"));
        let bold: Vec<bool> = o.preview.as_ref().unwrap().slides[..3]
            .iter()
            .map(|slide| slide.format.bold == Some(true))
            .collect();
        assert_eq!(bold, [false, true, false]);
    });
    // With Ctrl it would be a slide, which verses do not take.
    operator.update(&mut cx, |o, _| {
        o.media_joins(&MediaFile::Image("Moon.png".into()), id, Becomes::Slide);
        assert!(done(o));
        assert_eq!(
            o.media_message.as_deref(),
            Some("Bible verses take a file as their background, not as a slide")
        );
        // A theme for all replaces every look.
        o.theme_to_item(&night(), id, None);
        assert!(all(&behind(o), "navy"));
        assert!(o.preview.as_ref().unwrap().slides[2].format.bold == Some(true));
    });
}

#[gpui::test]
fn go_live_waits_for_a_file_dropped_on_verses(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = psalm(cx);
    let id = add(&mut cx, &operator);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    operator.update(&mut cx, |o, _| {
        o.media_joins(
            &MediaFile::Image("Sun.png".into()),
            id,
            Becomes::Background(None),
        );
    });
    settle(&mut cx, &operator, "read", |o| {
        o.look_is_changing(id) || done(o)
    });
    operator.update(&mut cx, |o, _| o.go_live_requested());
    settle(&mut cx, &operator, "live", |o| {
        o.live.is_some() && o.on_screen().is_some() && done(o)
    });
    operator.read_with(&cx, |o, _| {
        let live = o.live.as_ref().unwrap();
        assert_eq!(live.entry, Some(id));
        assert_eq!(live.theme_key, o.preview.as_ref().unwrap().theme_key);
    });
}

#[gpui::test]
fn a_theme_tried_on_verses_comes_along_into_the_schedule(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = psalm(cx);
    operator.update(&mut cx, |o, _| {
        assert!(o.theme_to_preview(&night(), None));
        assert!(all(&behind(o), "navy"));
        assert!(o.preview.as_ref().unwrap().tried);
    });
    settle(&mut cx, &operator, "faces", |o| {
        o.preview.as_ref().unwrap().resolved.is_some()
    });
    assert!(all(&operator.read_with(&cx, |o, _| behind(o)), "navy"));
    let id = add(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let look = o.schedule.get(id).unwrap().theme.clone().unwrap();
        assert!(look.explicit && look.theme == night());
    });
    // Other verses do not wear it.
    type_box(&mut cx, &operator, "John 3:16");
    settle(&mut cx, &operator, "others", |o| behind(o) == ["black"]);
}

#[gpui::test]
fn looks_of_verses_are_saved_with_the_schedule(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = psalm(cx);
    let id = add(&mut cx, &operator);
    let lost = with_picture("Lost.png");
    operator.update(&mut cx, |o, _| {
        o.theme_to_item(&lost, id, Some(SlidePart::Verse((v(19, 119, 1), 0))));
    });
    let looks = |o: &Operator| -> Vec<_> {
        let entries = o.schedule.entries().iter();
        entries.map(|entry| entry.theme.clone()).collect()
    };
    let saved = operator.read_with(&cx, |o, _| looks(o).pop());
    let path = dir.path().join("Sunday.selaschedule");
    operator.update(&mut cx, |o, _| o.begin_save(path.clone(), None));
    settle(&mut cx, &operator, "saved", |o| {
        o.schedule.path() == Some(path.as_path()) && !o.schedule.is_dirty()
    });
    let before = operator.update(&mut cx, |o, _| {
        o.open_recent(path.clone());
        o.schedule.document()
    });
    settle(&mut cx, &operator, "opened", |o| {
        o.schedule.document() != before
    });
    assert_eq!(operator.read_with(&cx, |o, _| looks(o).pop()), saved);
    // Opening it says what is not here.
    settle(&mut cx, &operator, "the report", |o| {
        let items = o.assets.report.iter().flat_map(|report| &report.items);
        let mut lost = items.flat_map(|item| &item.images);
        lost.any(|image| image.image.name == "Lost.png")
    });
}

/// Copy to Theme of the Media tab.
/// A verse longer than a slide goes on over several: each is one of its own.
#[gpui::test]
fn a_slide_of_a_long_verse_changes_alone(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = psalm(cx);
    let short = add(&mut cx, &operator);
    let id = operator.update(&mut cx, |o, _| {
        let entry = o.schedule.get(short).unwrap();
        let mut snapshot = (**entry.scripture.as_ref().unwrap()).clone();
        snapshot.verses.truncate(1);
        snapshot.verses[0].1 = "a verse that goes on and on ".repeat(24);
        let id = o
            .schedule
            .insert_scripture(0, snapshot, "Long".into())
            .unwrap();
        o.select_entry(id);
        id
    });
    rest(&mut cx, &operator);
    let behind_all = |cx: &mut VisualTestContext| operator.read_with(cx, |o, _| behind(o));
    assert!(all(&behind_all(&mut cx), "black"));
    operator.update(&mut cx, |o, _| {
        let slide = SlidePart::of(o.preview.as_ref().unwrap(), 1);
        o.theme_to_item(&night(), id, slide);
    });
    rest(&mut cx, &operator);
    let shown = behind_all(&mut cx);
    assert_eq!(shown[..3], ["black", "navy", "black"]);
}

/// The last one dropped wins, also when the first is a file still to be read.
#[gpui::test]
fn a_theme_after_a_picture_replaces_it(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = psalm(cx);
    let id = add(&mut cx, &operator);
    operator.update(&mut cx, |o, _| {
        let sun = MediaFile::Image("Sun.png".into());
        o.media_joins(&sun, id, Becomes::Background(None));
        o.theme_to_item(&night(), id, None);
    });
    settle(&mut cx, &operator, "both", |o| {
        !o.playlists_waiting() && done(o)
    });
    rest(&mut cx, &operator);
    assert!(all(&operator.read_with(&cx, |o, _| behind(o)), "navy"));
    // And the other way round, for one slide: its picture stays.
    drop_file(&mut cx, &operator, id, Becomes::Background(None));
    assert!(all(&operator.read_with(&cx, |o, _| behind(o)), "Sun.png"));
    // The Schedule uses it, though none of its songs does.
    operator.update(&mut cx, |o, _| o.selected_image = Some("Sun.png".into()));
    tab(&mut cx, "Media");
    cx.update(|window, cx| operator.update(cx, |o, cx| o.delete_media(window, cx)));
    let warned = |o: &Operator| {
        let notes = o.delete_media_notes();
        notes.iter().any(|note| note.contains("open schedule"))
    };
    settle(&mut cx, &operator, "the warning", warned);
    // So does one whose theme has it among its elements.
    operator.update(&mut cx, |o, cx| {
        o.dialog = None;
        o.theme_to_item(&with_picture("Moon.png"), id, None);
        o.selected_image = Some("Moon.png".into());
        cx.notify();
    });
    rest(&mut cx, &operator);
    assert!(!operator.read_with(&cx, |o, _| warned(o)));
    cx.update(|window, cx| operator.update(cx, |o, cx| o.delete_media(window, cx)));
    settle(&mut cx, &operator, "the other warning", warned);
}

#[gpui::test]
fn a_picture_becomes_a_theme_of_a_kind(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = psalm(cx);
    tab(&mut cx, "Media");
    right_click(&mut cx, "image-1");
    cx.run_until_parked();
    click(&mut cx, "media-menu-scripture-theme");
    settle(&mut cx, &operator, "a theme", |o| {
        o.themes.set.themes.len() == 4 && o.request.is_none()
    });
    operator.read_with(&cx, |o, _| {
        let made = o.themes.selected_theme().unwrap();
        assert_eq!((made.name.as_str(), made.kind), ("Sun", Kind::Scripture));
        assert_eq!(o.themes.kind, Kind::Scripture, "the tab opens there");
        assert_eq!(
            o.media_message.as_deref(),
            Some("“Sun” is a theme now, in the Themes tab")
        );
    });
    tab(&mut cx, "Themes");
    click(&mut cx, "theme-set-default");
    settle(&mut cx, &operator, "the default", |o| {
        o.themes.set.defaults[1].is_some()
    });
    tab(&mut cx, "Scriptures");
    // What Preview has keeps its look, as a song does.
    type_box(&mut cx, &operator, "Psalm 119:1-23");
    settle(&mut cx, &operator, "behind the verses", |o| {
        all(&behind(o), "Sun.png")
    });
}
