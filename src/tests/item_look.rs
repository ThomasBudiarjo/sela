//! Files and themes dropped on an item of the Schedule or on one of its slides
//! (M1-09b, EW8-OBS-109).
use super::*;
use crate::operator::{
    MediaUse, Request,
    playlist::{Becomes, PlaylistJob, SlidePart, Want},
};
use sela::{
    arrangement::{Occurrence, OccurrenceId, SectionId, Variant, VariantId},
    background::{Aspect, Background, Fill},
    i18n::Msg,
    storage::{MediaFile, MediaProperties, Song},
    t,
    theme::{Theme, ThemeId},
};

pub(super) type Open = (VisualTestContext, Entity<Operator>, tempfile::TempDir);

const NAVY: [u8; 3] = [20, 30, 90];

pub(super) fn navy() -> Theme {
    let mut theme = Theme::new("Evening Navy");
    theme.id = ThemeId([0x11; 16]);
    theme.format.bold = Some(true);
    theme.background = Some(Background::color(NAVY));
    theme
}

fn pale() -> Theme {
    let mut theme = Theme::new("Pale");
    theme.id = ThemeId([0x22; 16]);
    theme.background = Some(Background::color([240, 240, 200]));
    theme
}

/// The hymn (three slides) twice and the canticle; two images and two themes.
pub(super) fn open(cx: &mut TestAppContext) -> Open {
    open_as(cx, |_| (), None)
}

fn open_as(
    cx: &mut TestAppContext,
    change: impl Fn(&mut Song),
    song_theme: Option<ThemeId>,
) -> Open {
    open_with(cx, "apply", change, song_theme)
}

/// `open` with a renderer in `mode`, a hymn that `change` made, and its theme
/// in the library.
pub(super) fn open_with(
    cx: &mut TestAppContext,
    mode: &'static str,
    change: impl Fn(&mut Song),
    song_theme: Option<ThemeId>,
) -> Open {
    let dir = tempfile::tempdir().unwrap();
    let images = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&images).unwrap();
    for (name, shade) in [("Moon.png", 60), ("Sun.png", 200)] {
        std::fs::write(images.join(name), png(4, 3, [shade, 9, 9, 255])).unwrap();
    }
    let library = library_with_songs(&dir);
    let mut repository = Repository::open(&library).unwrap();
    repository.save_theme(&navy()).unwrap();
    repository.save_theme(&pale()).unwrap();
    let moon = MediaFile::Image("Moon.png".into());
    let stretched = MediaProperties {
        aspect: Some(Aspect::Stretch),
        ..Default::default()
    };
    repository.save_media(&moon, &stretched).unwrap();
    for version in repository.heads(false, None).unwrap() {
        let mut song = repository.song(version).unwrap();
        if song.title == "Signal Hymn" {
            let before = song.clone();
            change(&mut song);
            if song != before {
                repository.save_song(Some(version), song).unwrap();
            }
            repository.set_song_theme(version.id, song_theme).unwrap();
        }
    }
    drop(repository);
    let (mut cx, operator, _) = with_library(cx, Some(library), mode);
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "listed", |o| {
        o.catalog.len() == 2 && o.images.len() == 2 && o.themes.loaded
    });
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "add-to-schedule");
    add_song(&mut cx, &operator, SECOND_SONG);
    (cx, operator, dir)
}

pub(super) fn tab(cx: &mut VisualTestContext, name: &'static str) {
    click(cx, name);
    cx.run_until_parked();
}

pub(super) fn show(cx: &mut VisualTestContext, operator: &Entity<Operator>, row: &'static str) {
    click(cx, row);
    settle(cx, operator, "previewed", |o| {
        let shown = o.preview.as_ref();
        shown.is_some_and(|p| p.entry == o.selected_entry && p.resolved.is_some())
    });
    cx.run_until_parked();
}

/// What is behind each slide in Preview.
pub(super) fn behind(o: &Operator) -> Vec<String> {
    let slides = o.preview.iter().flat_map(|item| item.slides.iter());
    slides
        .map(|slide| match slide.background.as_ref().map(|b| &b.fill) {
            Some(Fill::Media(Some(image))) => image.name.clone(),
            Some(Fill::Color(color)) if *color == NAVY => "navy".into(),
            Some(other) => format!("{other:?}"),
            None => "black".into(),
        })
        .collect()
}

pub(super) fn versions(o: &Operator) -> Vec<sela::storage::Version> {
    o.schedule.entries().iter().map(|e| e.version).collect()
}

pub(super) fn done(o: &Operator) -> bool {
    !o.playlists_waiting() && o.request.is_none()
}

/// Everything asked for is stored and Preview shows it.
pub(super) fn rest(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    settle(cx, operator, "at rest", |o| {
        done(o)
            && o.preview.as_ref().is_some_and(|p| {
                let entry = o.selected_entry.and_then(|id| o.schedule.get(id));
                entry.is_none_or(|e| (p.entry, p.version) == (Some(e.id), e.version))
                    && p.theme_view() == o.wanted_theme(p)
                    && p.resolved.is_some()
            })
    });
    cx.run_until_parked();
}

/// The hymn of the Songs tab in Preview.
fn show_library(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    tab(cx, "Songs");
    let row = song_row(cx, operator, "Signal Hymn");
    click(cx, row);
    let hymn = operator.read_with(cx, |o, _| version_of(o, "Signal Hymn"));
    settle(cx, operator, "the library song", |o| {
        let shown = o.preview.as_ref();
        shown.is_some_and(|p| p.entry.is_none() && p.version == hymn && p.resolved.is_some())
    });
    cx.run_until_parked();
}

fn on_live(o: &Operator) -> Option<&str> {
    let on_screen = o.on_screen().is_some();
    o.live
        .as_ref()
        .filter(|_| on_screen)
        .map(|item| item.theme_name.as_str())
}

const RED: fn(&mut Song) = |song| song.master = Some(Background::color([200, 0, 0]));

#[gpui::test]
fn a_picture_on_a_song_is_behind_all_its_slides_and_on_no_other_item(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show(&mut cx, &operator, "schedule-item-0");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Verse 1")
    });
    let before = operator.read_with(&cx, |o, _| versions(o));
    let on_air = operator.read_with(&cx, |o, _| super::video_playback::live_version(o));

    tab(&mut cx, "Media");
    // Go Live moved on to the copy, so Preview shows another item.
    drag(&mut cx, "image-0", "schedule-item-0");
    settle(&mut cx, &operator, "changed", |o| {
        versions(o)[0] != before[0]
    });
    show(&mut cx, &operator, "schedule-item-0");
    operator.read_with(&cx, |o, _| {
        assert!(!behind(o).is_empty() && behind(o).iter().all(|b| b == "Moon.png"));
        let now = versions(o);
        assert_eq!(now[1..], before[1..], "the copy and the other song");
        assert!(o.schedule.is_dirty());
        assert_eq!(
            super::video_playback::live_version(o),
            on_air,
            "Live waits for Go Live"
        );
    });
    let library = Repository::open(&dir.path().join("library.sqlite")).unwrap();
    assert_eq!(library.heads(false, None).unwrap().len(), 2);

    // Between two rows it is still an item of its own.
    let row = cx.debug_bounds("schedule-item-1").unwrap();
    let above = row.top_center() + gpui::point(px(0.), px(2.));
    drag_to(&mut cx, "image-1", above);
    settle(&mut cx, &operator, "between", |o| versions(o).len() == 4);
}

#[gpui::test]
fn a_picture_on_one_slide_in_preview_is_behind_that_one(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    let count = operator.read_with(&cx, |o, _| behind(o).len());
    assert!(count > 1);
    click(&mut cx, "preview-slide-1");
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "Preview");
    settle(&mut cx, &operator, "all", |o| behind(o)[0] == "Moon.png");
    cx.run_until_parked();
    drag(&mut cx, "image-1", "preview-slide-1");
    settle(&mut cx, &operator, "the second", |o| {
        behind(o)[1] == "Sun.png"
    });
    operator.read_with(&cx, |o, _| {
        assert!(behind(o).iter().skip(2).all(|b| b == "Moon.png"));
        assert_eq!(behind(o)[0], "Moon.png");
        assert_eq!(o.preview_slide, 1, "Preview stays where it was");
    });
}

#[gpui::test]
fn with_ctrl_a_picture_is_a_slide_after_the_words(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    let count = operator.read_with(&cx, |o, _| behind(o).len());
    tab(&mut cx, "Media");
    let end = cx.debug_bounds("schedule-item-0").unwrap().center();
    // Not on its middle: with Ctrl the whole row takes it.
    let by = end + gpui::point(px(0.), px(-12.)) - cx.debug_bounds("image-0").unwrap().center();
    super::playlist::ctrl_drag(&mut cx, "image-0", by);
    settle(&mut cx, &operator, "one more", |o| {
        behind(o).len() == count + 1
    });
    operator.read_with(&cx, |o, _| {
        let slides = &o.preview.as_ref().unwrap().slides;
        assert_eq!(slides[count].label, "Moon");
        assert_eq!(behind(o)[..count], vec!["black"; count]);
        assert_eq!(versions(o).len(), 3);
    });
}

#[gpui::test]
fn a_theme_on_a_row_replaces_what_the_item_had(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    let before = operator.read_with(&cx, |o, _| versions(o));
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "schedule-item-0");
    settle(&mut cx, &operator, "the moon", |o| {
        behind(o)[0] == "Moon.png"
    });

    tab(&mut cx, "Themes");
    for row in ["schedule-item-0", "schedule-item-2"] {
        drag(&mut cx, "theme-1", row);
        settle(&mut cx, &operator, "read", done);
    }
    settle(&mut cx, &operator, "navy", |o| {
        behind(o).iter().all(|b| b == "navy")
    });
    operator.read_with(&cx, |o, _| {
        let themes: Vec<_> = o
            .schedule
            .entries()
            .iter()
            .map(|e| {
                e.theme
                    .as_ref()
                    .filter(|t| t.explicit)
                    .map(|t| t.theme.id.0[0])
            })
            .collect();
        assert_eq!(themes, [Some(0x11), None, Some(0x11)]);
        // It had no look of its own, so it still follows its library song.
        assert_eq!(versions(o)[2], before[2]);
        assert_eq!(o.preview.as_ref().unwrap().theme_name, "Evening Navy");
    });
}

#[gpui::test]
fn a_theme_on_one_slide_changes_that_one(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "preview-slide-1");
    settle(&mut cx, &operator, "the second", |o| behind(o)[1] == "navy");
    operator.read_with(&cx, |o, _| {
        let slides = &o.preview.as_ref().unwrap().slides;
        assert_eq!(slides[1].format.bold, Some(true));
        assert_eq!(behind(o)[0], "black");
        assert_ne!(slides[0].format.bold, Some(true));
    });
}

/// The elements of `pale` in the library are now these.
fn furnish(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    dir: &tempfile::TempDir,
    words: &[&str],
) {
    let mut theme = pale();
    let frame = sela::element::Frame {
        left: 0,
        top: 0,
        width: 400,
        height: 90,
    };
    theme.elements.list = words
        .iter()
        .map(|words| sela::element::Element {
            words: (*words).into(),
            ..sela::element::Element::text(frame)
        })
        .collect();
    let mut repository = Repository::open(&dir.path().join("library.sqlite")).unwrap();
    repository.save_theme(&theme).unwrap();
    drop(repository);
    operator.update(cx, |o, _| o.themes.stale = true);
    settle(cx, operator, "furnished", |o| {
        let mut themes = o.themes.set.themes.iter();
        themes.any(|t| t.elements.list.len() == words.len())
    });
}

/// The words of what stands on each slide in Preview.
fn standing(o: &Operator) -> Vec<Vec<String>> {
    let slides = o.preview.iter().flat_map(|item| item.slides.iter());
    let words = |s: &sela::slides::Slide| {
        let list = s.elements.list.iter();
        list.map(|e| e.words.clone()).collect()
    };
    slides.map(words).collect()
}

#[gpui::test]
fn what_stands_on_a_theme_comes_with_it_to_one_slide_or_all(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    furnish(&mut cx, &operator, &dir, &["Church"]);
    show(&mut cx, &operator, "schedule-item-0");
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-2", "preview-slide-1");
    settle(&mut cx, &operator, "the second", |o| {
        standing(o).get(1).is_some_and(|words| words == &["Church"])
    });
    operator.read_with(&cx, |o, _| {
        let others = standing(o);
        assert!(others[0].is_empty() && others[2].is_empty());
    });
    rest(&mut cx, &operator);
    // Another theme on that slide takes it away.
    drag(&mut cx, "theme-1", "preview-slide-1");
    settle(&mut cx, &operator, "gone", |o| {
        behind(o)[1] == "navy" && standing(o)[1].is_empty()
    });
    rest(&mut cx, &operator);
    // On the whole item every slide has it, once.
    drag(&mut cx, "theme-2", "schedule-item-0");
    settle(&mut cx, &operator, "all", |o| {
        standing(o).iter().all(|words| words == &["Church"])
    });
}

#[gpui::test]
fn a_theme_with_too_much_for_a_slide_is_refused(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = {
        let own = |song: &mut Song| {
            let mut text = sela::element::Element::text(sela::element::Frame {
                left: 0,
                top: 0,
                width: 400,
                height: 90,
            });
            text.words = "own ".repeat(500);
            song.sections[1].elements.list = vec![text];
        };
        open_as(cx, own, None)
    };
    show(&mut cx, &operator, "schedule-item-0");
    let before = operator.read_with(&cx, |o, _| versions(o));
    tab(&mut cx, "Themes");
    let long = "c".repeat(sela::element::MAX_WORDS);
    // Too many words, then too many elements.
    for (words, wanted) in [
        (vec![long.as_str(); 15], t!(Msg::SongWouldExceed).to_owned()),
        (vec!["Church"; 32], t!(Msg::ElementsFull, max = 32)),
    ] {
        furnish(&mut cx, &operator, &dir, &words);
        drag(&mut cx, "theme-2", "preview-slide-1");
        settle(&mut cx, &operator, "refused", |o| {
            let said = o.themes.message.as_ref();
            said.is_some_and(|(why, bad)| *bad && *why == wanted)
        });
        rest(&mut cx, &operator);
        operator.read_with(&cx, |o, _| {
            assert_eq!(versions(o), before);
            assert_eq!(standing(o)[1].len(), 1);
        });
    }
    // The whole item can have it: nothing is stored with its slides.
    drag(&mut cx, "theme-2", "schedule-item-0");
    settle(&mut cx, &operator, "all", |o| standing(o)[1].len() == 33);
}

/// EasyWorship's Compose: a theme tried on a library song in Preview.
#[gpui::test]
fn a_double_click_on_a_theme_tries_it_in_preview(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = open(cx);
    let row = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, row);
    let library = |o: &Operator| o.preview.as_ref().is_some_and(|p| p.entry.is_none());
    settle(&mut cx, &operator, "the library song", library);
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "preview-slide-1");
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.themes.message,
            Some((
                "Add the song to the Schedule to change one slide".into(),
                true
            ))
        );
    });
    double_click(&mut cx, "theme-1");
    settle(&mut cx, &operator, "navy", |o| behind(o)[0] == "navy");

    // Added like this, it looks like this; the library does not know.
    tab(&mut cx, "Songs");
    click(&mut cx, "add-to-schedule");
    operator.read_with(&cx, |o, _| {
        let last = o.schedule.entries().last().unwrap();
        assert_eq!(last.theme.as_ref().unwrap().theme, navy());
    });
    let stored = Repository::open(&dir.path().join("library.sqlite")).unwrap();
    let hymn = operator.read_with(&cx, |o, _| version_of(o, "Signal Hymn"));
    assert_eq!(stored.song_theme(hymn.id).unwrap(), None);

    // Another song and back: it was only tried.
    for (title, look) in [(SECOND_SONG, "black"), ("Signal Hymn", "black")] {
        let row = song_row(&mut cx, &operator, title);
        click(&mut cx, row);
        let wanted = operator.read_with(&cx, |o, _| version_of(o, title));
        settle(&mut cx, &operator, title, |o| {
            o.preview.as_ref().is_some_and(|p| p.version == wanted) && behind(o)[0] == look
        });
    }
}

/// The look the song has of its own gives way, as on an item.
#[gpui::test]
fn a_tried_theme_replaces_the_look_of_the_song_and_goes_live_at_once(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_as(cx, RED, None);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show_library(&mut cx, &operator);
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-1");
    // Preview still shows the song without it.
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| on_live(o).is_some());
    operator.read_with(&cx, |o, _| {
        assert_eq!(on_live(o), Some("Evening Navy"));
        assert_eq!(behind(o), ["navy"; 3]);
    });

    tab(&mut cx, "Songs");
    click(&mut cx, "add-to-schedule");
    settle(&mut cx, &operator, "added", done);
    show(&mut cx, &operator, "schedule-item-3");
    operator.read_with(&cx, |o, _| assert_eq!(behind(o), ["navy"; 3]));

    // The same on an item, which has to be stored first.
    show(&mut cx, &operator, "schedule-item-0");
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-2");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| on_live(o) == Some("Pale"));
    // And on one that only follows the theme: its song stays the same.
    show(&mut cx, &operator, "schedule-item-2");
    double_click(&mut cx, "theme-1");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| on_live(o) != Some("Pale"));
    assert_eq!(
        operator.read_with(&cx, |o, _| on_live(o).map(str::to_owned)),
        Some("Evening Navy".into())
    );
}

#[gpui::test]
fn a_tried_theme_ends_with_the_song_it_was_tried_on(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show_library(&mut cx, &operator);
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-1");
    settle(&mut cx, &operator, "navy", |o| behind(o)[0] == "navy");
    // An item with the very same song.
    show(&mut cx, &operator, "schedule-item-0");
    operator.read_with(&cx, |o, _| {
        assert_eq!(behind(o)[0], "black");
        assert_eq!(o.themes.message, None);
    });
    show_library(&mut cx, &operator);
    operator.read_with(&cx, |o, _| assert_eq!(behind(o)[0], "black"));

    // A theme given to the song in the library is the newer wish.
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-1");
    settle(&mut cx, &operator, "navy", |o| behind(o)[0] == "navy");
    click(&mut cx, "theme-2");
    click(&mut cx, "theme-apply-song");
    settle(&mut cx, &operator, "pale", |o| {
        o.preview.as_ref().is_some_and(|p| p.theme_name == "Pale")
    });

    // A search that hides the song leaves nothing to try it on.
    let input = operator.read_with(&cx, |o, _| o.search_input.clone());
    cx.update(|window, cx| {
        use gpui::EntityInputHandler as _;
        input.update(cx, |field, cx| {
            field.replace_text_in_range(Some(0..0), "Quiet", window, cx)
        });
    });
    cx.run_until_parked();
    settle(&mut cx, &operator, "hidden", |o| o.selected_song.is_none());
    double_click(&mut cx, "theme-1");
    operator.read_with(&cx, |o, _| {
        let message = Some(("Select a song in Songs first.".into(), true));
        assert_eq!(o.themes.message, message);
    });
}

#[gpui::test]
fn the_last_thing_dropped_wins(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    tab(&mut cx, "Media");
    for file in ["image-0", "image-1", "image-0"] {
        drag(&mut cx, file, "schedule-item-0");
    }
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(behind(o), ["Moon.png"; 3]);
        let shown = o.preview.as_ref().unwrap().slides[0].background.as_ref();
        assert_eq!(shown.unwrap().aspect, Aspect::Stretch, "as the file is set");
    });
    drag(&mut cx, "image-1", "schedule-item-0");
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-1", "schedule-item-0");
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| assert_eq!(behind(o), ["navy"; 3]));
}

/// Two arrangements for a song of three slides.
pub(super) fn two_orders(song: &mut Song) {
    for order in [[0, 1, 2], [2, 0, 1]] {
        song.variants.push(Variant {
            id: VariantId(SectionId::allocate().0),
            name: format!("{order:?}"),
            occurrences: order
                .map(|at| Occurrence {
                    id: OccurrenceId(SectionId::allocate().0),
                    section: song.sections[at].id,
                })
                .to_vec(),
        });
    }
}

#[gpui::test]
fn a_drop_stays_on_its_slide_when_the_order_changes(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_as(cx, two_orders, None);
    show(&mut cx, &operator, "schedule-item-0");
    let label = |o: &Operator, at: usize| o.preview.as_ref().unwrap().slides[at].label.clone();
    let second = operator.read_with(&cx, |o, _| label(o, 1));
    tab(&mut cx, "Media");
    drag(&mut cx, "image-0", "preview-slide-1");
    operator.update(&mut cx, |o, _| o.cycle_arrangement());
    settle(&mut cx, &operator, "the moon", |o| {
        behind(o).iter().any(|b| b == "Moon.png")
    });
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let at = behind(o).iter().position(|b| b == "Moon.png").unwrap();
        assert_eq!((at, label(o, at)), (2, second));
        assert_eq!(behind(o)[..2], ["black"; 2]);
    });
}

/// The item keeps the theme of its song, and can go back to it.
#[gpui::test]
fn a_changed_item_still_knows_the_theme_of_its_song(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_as(cx, |_| (), Some(navy().id));
    tab(&mut cx, "Media");
    // Preview shows another row, so nothing has looked its theme up yet.
    drag(&mut cx, "image-0", "schedule-item-0");
    settle(&mut cx, &operator, "stored", done);
    show(&mut cx, &operator, "schedule-item-0");
    let theme = |o: &Operator| o.preview.as_ref().unwrap().theme_name.clone();
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            (theme(o).as_str(), behind(o)[0].as_str()),
            ("Evening Navy", "Moon.png")
        );
    });
    tab(&mut cx, "Themes");
    drag(&mut cx, "theme-2", "schedule-item-0");
    rest(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| theme(o)), "Pale");
    click(&mut cx, "theme-item-song-theme");
    rest(&mut cx, &operator);
    assert_eq!(operator.read_with(&cx, |o, _| theme(o)), "Evening Navy");
}

#[gpui::test]
fn words_typed_for_an_item_and_a_drop_on_it_do_not_undo_each_other(cx: &mut TestAppContext) {
    use super::item_edit::{OK, edit, press, retitle};
    let (mut cx, operator, _dir) = open(cx);
    let first = |o: &Operator| o.schedule.entries()[0].clone();
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    retitle(&mut editor_cx, &editor, "Typed");
    tab(&mut cx, "Media");
    let before = operator.read_with(&cx, |o, _| first(o).version);
    drag(&mut cx, "image-0", "schedule-item-0");
    settle(&mut cx, &operator, "refused", |o| {
        done(o) && o.schedule_message.is_some()
    });
    operator.read_with(&cx, |o, _| {
        let message = Some("Save or discard in the Schedule Editor first");
        assert_eq!(o.schedule_message.as_deref(), message);
        assert_eq!(first(o).version, before);
    });

    // Stored while a drop is on its way to the library: both are kept.
    let id = operator.read_with(&cx, |o, _| first(o).id);
    let moon = MediaFile::Image("Moon.png".into());
    let to = MediaUse::Join(id, Becomes::Background(None));
    operator.update(&mut cx, |o, _| o.want_media(moon, to));
    settle(&mut cx, &operator, "storing", |o| {
        let storing = |job: &PlaylistJob| matches!(job, PlaylistJob::Store(_));
        matches!(&o.request, Some(Request::Playlist(job)) if storing(job))
    });
    press(&mut editor_cx, &editor, OK);
    let end = Instant::now() + Duration::from_secs(10);
    while operator.read_with(&cx, |o, _| first(o).title != "Typed") {
        assert!(Instant::now() < end, "the words are stored");
        editor.update(&mut editor_cx, |e, cx| e.probe_poll(cx));
        std::thread::sleep(Duration::from_millis(2));
    }
    settle(&mut cx, &operator, "both", |o| {
        done(o) && first(o).title == "Typed"
    });
    show(&mut cx, &operator, "schedule-item-0");
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            (first(o).title.as_str(), behind(o)[0].as_str()),
            ("Typed", "Moon.png")
        );
    });

    // An editor without new words would only refuse what is typed later.
    let windows = editor_windows(&cx).len();
    let _open = edit(&mut cx, &operator, 0);
    assert_eq!(editor_windows(&cx).len(), windows + 1);
    drag(&mut cx, "image-1", "schedule-item-0");
    rest(&mut cx, &operator);
    assert_eq!(
        operator.read_with(&cx, |o, _| behind(o)[0].clone()),
        "Sun.png"
    );
    assert_eq!(editor_windows(&cx).len(), windows);
}

/// Nothing is let go over Preview without a word.
#[gpui::test]
fn a_drop_preview_cannot_take_says_why(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    show_library(&mut cx, &operator);
    tab(&mut cx, "Media");
    let count = operator.read_with(&cx, |o, _| versions(o).len());
    for target in ["Preview", "preview-slide-1"] {
        operator.update(&mut cx, |o, _| o.media_message = None);
        drag(&mut cx, "image-0", target);
        operator.read_with(&cx, |o, _| {
            let message = "Drop files on an item in the Schedule";
            assert_eq!(o.media_message.as_deref(), Some(message));
            assert!(!o.playlists_waiting() && versions(o).len() == count);
        });
    }

    // The slide goes while the theme for it waits: a Go Live meant that look.
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show(&mut cx, &operator, "schedule-item-0");
    let id = operator.read_with(&cx, |o, _| o.schedule.entries()[0].id);
    let gone = Some(SlidePart::Words(SectionId::allocate()));
    operator.update(&mut cx, |o, _| o.theme_to_item(&navy(), id, gone));
    click(&mut cx, "go-live");
    polls(&mut cx, &operator, 40);
    operator.read_with(&cx, |o, _| {
        let message = Some(("That slide is no longer in the item".into(), true));
        assert_eq!(o.themes.message, message);
        assert!(done(o) && o.live.is_none() && !o.waits_to_go_live());
    });
    // A theme it already has changes nothing, so nothing is loaded again.
    operator.update(&mut cx, |o, _| {
        let has = o.schedule.entries()[0].theme.clone().unwrap().theme;
        o.theme_to_item(&has, id, None);
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| on_live(o).is_some());
}

fn polls(cx: &mut VisualTestContext, operator: &Entity<Operator>, count: usize) {
    for _ in 0..count {
        operator.update(cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The song already follows the theme in the library, under a look of its own.
#[gpui::test]
fn the_theme_a_song_already_has_can_be_tried_and_given(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open_as(cx, RED, Some(navy().id));
    show_library(&mut cx, &operator);
    let own = operator.read_with(&cx, |o, _| behind(o));
    assert!(own.iter().all(|b| b != "navy"));
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-1");
    settle(&mut cx, &operator, "tried", |o| behind(o) == ["navy"; 3]);
    // The library keeps the look of the song, and Preview says so.
    click(&mut cx, "theme-apply-song");
    settle(&mut cx, &operator, "as in the library", |o| {
        behind(o) == own
    });
}

#[gpui::test]
fn the_slide_chosen_on_a_song_stays_when_a_theme_is_tried(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show_library(&mut cx, &operator);
    click(&mut cx, "preview-slide-1");
    tab(&mut cx, "Themes");
    double_click(&mut cx, "theme-1");
    settle(&mut cx, &operator, "navy", |o| behind(o)[0] == "navy");
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_slide), 1);
    // Preview still shows the theme before.
    double_click(&mut cx, "theme-2");
    double_click(&mut cx, "preview-slide-2");
    settle(&mut cx, &operator, "live", |o| on_live(o).is_some());
    operator.read_with(&cx, |o, _| {
        assert_eq!((on_live(o), o.live_slide), (Some("Pale"), Some(2)));
    });
}

/// The audience never gets the look before in its place.
#[gpui::test]
fn a_go_live_ends_with_the_change_it_waited_for(cx: &mut TestAppContext) {
    use super::item_edit::{edit, retitle};
    let (mut cx, operator, dir) = open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    let nothing = |cx: &VisualTestContext, why: &str| {
        operator.read_with(cx, |o, _| {
            let said = o.schedule_message.as_deref().unwrap_or_default();
            assert!(said.contains(why), "{said}");
            assert!(done(o) && o.live.is_none() && !o.waits_to_go_live());
        });
    };
    let theme_then_live = |cx: &mut VisualTestContext| {
        tab(cx, "Themes");
        drag(cx, "theme-1", "preview-slide-0");
        click(cx, "go-live");
    };

    show(&mut cx, &operator, "schedule-item-0");
    let lock = rusqlite::Connection::open(dir.path().join("library.sqlite")).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    theme_then_live(&mut cx);
    settle(&mut cx, &operator, "not stored", |o| {
        o.schedule_message.is_some()
    });
    polls(&mut cx, &operator, 20);
    nothing(&cx, "Locked");
    lock.execute_batch("ROLLBACK").unwrap();

    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    retitle(&mut editor_cx, &editor, "Typed");
    show(&mut cx, &operator, "schedule-item-0");
    theme_then_live(&mut cx);
    settle(&mut cx, &operator, "refused", |o| {
        o.schedule_message.is_some()
    });
    polls(&mut cx, &operator, 20);
    nothing(&cx, "Save or discard in the Schedule Editor first");
}

#[gpui::test]
fn a_file_that_is_still_read_holds_back_only_its_own_item(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = open(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    show(&mut cx, &operator, "schedule-item-0");
    // Nobody reads this one.
    let slow = |into| Want::Add {
        into,
        file: MediaFile::Image("Slow.png".into()),
        stored: None,
        becomes: Becomes::Background(None),
    };
    operator.update(&mut cx, |o, _| {
        let ids: Vec<_> = o.schedule.entries().iter().map(|e| e.id).collect();
        o.want_playlist(slow(ids[2]));
        o.theme_to_item(&navy(), ids[2], None);
        o.theme_to_item(&navy(), ids[0], None);
        o.go_live_requested();
    });
    settle(&mut cx, &operator, "live", |o| on_live(o).is_some());
    polls(&mut cx, &operator, 20);
    operator.update(&mut cx, |o, cx| {
        assert_eq!(on_live(o), Some("Evening Navy"));
        let themed = |at: usize| {
            let theme = o.schedule.entries()[at].theme.as_ref();
            theme.is_some_and(|t| t.explicit)
        };
        assert!(themed(0) && !themed(2), "after its file");
        assert!(o.playlists_waiting());
        o.clear_schedule(cx);
        assert!(!o.playlists_waiting(), "a new Schedule waits for nothing");
    });
}
