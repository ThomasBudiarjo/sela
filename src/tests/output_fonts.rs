//! Default Font, Song Font, Label Font and Copyright Font of Options, and the
//! fonts of presentations (M1-16a, EW8-OBS-056, EW8-OBS-122).
use super::item_look::{Open, navy, open, rest, show, tab};
use super::*;
use sela::element::{Elements, Role, SlideKind};
use sela::format::{Align, Size, SlideFormat};
use sela::scene::Part;

fn options(cx: &mut VisualTestContext, operator: &Entity<Operator>, song: bool) {
    settle(cx, operator, "settings", |o| o.settings_loaded());
    cx.update(|window, cx| operator.update(cx, |o, cx| o.open_options(window, cx)));
    cx.run_until_parked();
    if song {
        click(cx, "options-tab-song");
    }
    cx.run_until_parked();
}

/// Opens a list by its button and takes one of its choices.
fn pick(cx: &mut VisualTestContext, field: &'static str, choice: &'static str) {
    click(cx, field);
    cx.run_until_parked();
    click(cx, choice);
    cx.run_until_parked();
}

fn ok(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    click(cx, "dialog-confirm");
    rest(cx, operator);
}

fn formats(o: &Operator) -> Vec<SlideFormat> {
    let slides = o.preview.iter().flat_map(|item| item.slides.iter());
    slides.map(|slide| slide.format.clone()).collect()
}

/// The label drawn above the words of each slide in Preview.
fn labels(o: &Operator) -> Vec<Option<String>> {
    let slides = o.preview.iter().flat_map(|item| item.slides.iter());
    let label = |slide: &sela::slides::Slide| {
        let verse = slide.verse.as_ref()?;
        Some(verse.reference.as_ref()?.text.clone())
    };
    slides.map(label).collect()
}

fn opened(cx: &mut TestAppContext) -> Open {
    let (mut cx, operator, dir) = open(cx);
    show(&mut cx, &operator, "schedule-item-0");
    (cx, operator, dir)
}

#[gpui::test]
fn the_song_font_comes_before_the_default_font_and_after_the_theme(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    options(&mut cx, &operator, false);
    settings_ui::scroll_options(&mut cx, -2000.);
    click(&mut cx, "options-default-font");
    cx.run_until_parked();
    settings_ui::scroll_options(&mut cx, -2000.);
    // Italic, and the largest size of the list but one.
    pick(&mut cx, "font-style", "font-style-3");
    pick(&mut cx, "font-size", "font-size-3");
    click(&mut cx, "options-tab-song");
    click(&mut cx, "options-song-font");
    pick(&mut cx, "font-size", "font-size-5");
    ok(&mut cx, &operator);
    let shown = operator.read_with(&cx, |o, _| formats(o));
    assert!(shown.len() > 1);
    for format in &shown {
        assert_eq!(format.italic, Some(true), "of the default font");
        assert_eq!(format.size, Some(Size::Fixed(42)), "of the song font");
    }
    // A theme that is bold stays so.
    operator.update(&mut cx, |o, _| {
        let id = o.selected_entry.unwrap();
        o.schedule.set_theme(&[id], Some(&navy()));
    });
    rest(&mut cx, &operator);
    let shown = operator.read_with(&cx, |o, _| formats(o));
    assert!(
        shown
            .iter()
            .all(|f| f.bold == Some(true) && f.size == Some(Size::Fixed(42)))
    );
}

#[gpui::test]
fn labels_are_shown_when_asked_for_and_live_keeps_what_it_has(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    options(&mut cx, &operator, true);
    // Without labels their font has nothing to do.
    click(&mut cx, "options-label-font");
    assert!(cx.debug_bounds("options-label-font-panel").is_none());
    click(&mut cx, "options-label-show");
    cx.run_until_parked();
    click(&mut cx, "options-label-font");
    pick(&mut cx, "font-size", "font-size-3");
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    ok(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(submitted(o), sent, "the slide on Live is not sent again");
        let slides = o.preview.iter().flat_map(|item| item.slides.iter());
        let wanted: Vec<_> = slides.map(|slide| Some(slide.label.clone())).collect();
        assert!(!wanted.is_empty() && labels(o) == wanted, "{:?}", labels(o));
        let slide = &o.preview.as_ref().unwrap().slides[0];
        let font = &slide.verse.as_ref().unwrap().reference_font;
        assert_eq!((font.percent, font.underline), (60, Some(true)));
        assert!(!slide.said().contains(&slide.label), "no word of the song");
        let live = o.live.as_ref().unwrap();
        assert!(live.slides.iter().all(|slide| slide.verse.is_none()));
    });
    // Turned off, they are gone.
    options(&mut cx, &operator, true);
    click(&mut cx, "options-label-show");
    ok(&mut cx, &operator);
    assert!(operator.read_with(&cx, |o, _| labels(o).iter().all(Option::is_none)));
}

#[gpui::test]
fn effects_and_margins_start_from_the_ones_of_easyworship(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = opened(cx);
    options(&mut cx, &operator, true);
    click(&mut cx, "options-song-font");
    click(&mut cx, "options-tab-outline");
    // Nothing of an outline can be chosen before there is one.
    click(&mut cx, "outline-size");
    cx.run_until_parked();
    assert!(cx.debug_bounds("outline-size-0").is_none());
    pick(&mut cx, "outline-style", "outline-style-2");
    pick(&mut cx, "outline-size", "outline-size-2");
    click(&mut cx, "options-tab-shadow");
    pick(&mut cx, "shadow-style", "shadow-style-2");
    click(&mut cx, "options-tab-margins");
    pick(&mut cx, "margin-left", "margin-left-7");
    ok(&mut cx, &operator);
    let format = operator.read_with(&cx, |o, _| formats(o)[0].clone());
    let (outline, shadow) = (format.outline.unwrap(), format.shadow.unwrap());
    assert!(outline.enabled && shadow.enabled);
    assert_eq!((outline.size, outline.opacity), (3, 100));
    assert_eq!(
        (shadow.angle, shadow.offset, shadow.blur, shadow.opacity),
        (315, 16, 8, 90)
    );
    let margins = format.margins.unwrap();
    assert_eq!(
        (margins.left, margins.top, margins.right, margins.bottom),
        (96, 32, 32, 32)
    );
    settle(&mut cx, &operator, "stored", |o| o.settings_idle());
    let text = std::fs::read_to_string(dir.path().join("settings.txt")).unwrap();
    let stored = sela::settings::parse(&text).unwrap();
    assert_eq!(stored.fonts.song, format);
    // Reset and Cancel keep them, Reset and OK do not.
    for (button, kept) in [("dialog-cancel", true), ("dialog-confirm", false)] {
        options(&mut cx, &operator, true);
        click(&mut cx, "options-song-font");
        click(&mut cx, "font-reset");
        click(&mut cx, button);
        rest(&mut cx, &operator);
        let now = operator.read_with(&cx, |o, _| formats(o)[0].clone());
        assert_eq!(now == format, kept, "{button}");
    }
}

#[gpui::test]
fn keys_change_a_font_and_escape_closes_its_list_first(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    options(&mut cx, &operator, true);
    click(&mut cx, "options-copyright-font");
    click(&mut cx, "font-underline");
    cx.run_until_parked();
    assert!(cx.debug_bounds("font-underline-0").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("font-underline-0").is_none(), "the list");
    assert!(
        cx.debug_bounds("options-dialog").is_some(),
        "not the dialog"
    );
    // A size between two of the list steps to its neighbors.
    operator.update(&mut cx, |o, _| {
        let draft = o.settings.fonts.draft.as_mut().unwrap();
        draft.copyright.size = Some(Size::Fixed(25));
    });
    click(&mut cx, "font-size");
    cx.simulate_keystrokes("escape down");
    let size = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| {
            o.settings.fonts.draft.as_ref().unwrap().copyright.size
        })
    };
    assert_eq!(size(&cx), Some(Size::Fixed(28)));
    cx.simulate_keystrokes("up");
    assert_eq!(size(&cx), Some(Size::Fixed(24)));
    // After its last field come Reset, the next check box and License Info.
    click(&mut cx, "font-align");
    cx.simulate_keystrokes("escape tab enter");
    assert_eq!(size(&cx), None, "Reset");
    operator.update(&mut cx, |o, _| {
        let draft = o.settings.fonts.draft.as_mut().unwrap();
        draft.copyright.size = Some(Size::Fixed(24));
    });
    cx.simulate_keystrokes("tab");
    assert!(cx.update(|window, cx| operator.read(cx).settings.song.check_focused(1, window)));
    click(&mut cx, "dialog-confirm");
    let font = operator.read_with(&cx, |o, _| o.settings.current.copyright.font.clone());
    assert_eq!(font.size, Some(Size::Fixed(24)));
}

#[gpui::test]
fn verses_have_the_default_font_and_not_that_of_songs(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    operator.update(&mut cx, |o, _| {
        o.scripture.bundles = super::scripture::bundles();
        o.settings.current.fonts.default.color = Some([9, 8, 7]);
        o.settings.current.fonts.song.color = Some([1, 1, 1]);
        o.settings.current.fonts.show_label = true;
    });
    tab(&mut cx, "Scriptures");
    settle(&mut cx, &operator, "translations", |o| {
        !o.scripture.translations.is_empty()
    });
    super::scripture::type_box(&mut cx, &operator, "Psalm 119:1-3");
    settle(&mut cx, &operator, "the psalm", |o| {
        o.preview
            .as_ref()
            .is_some_and(|item| !item.verses.is_empty())
    });
    let color = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| {
            let slide = &o.preview.as_ref().unwrap().slides[0];
            slide.part_format(Part::Words).unwrap().color
        })
    };
    assert_eq!(color(&cx), Some([9, 8, 7]));
    // Options reach verses in Preview at once.
    operator.update(&mut cx, |o, _| {
        o.settings.current.fonts.default.color = Some([5, 5, 5]);
    });
    settle(&mut cx, &operator, "dressed", |o| {
        o.preview
            .as_ref()
            .is_some_and(|item| item.slides[0].format.color == Some([5; 3]))
    });
}

#[gpui::test]
fn the_copyright_font_is_looked_for_again_once_the_fonts_are_known(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    let faces = |o: &Operator| o.preview.as_ref().unwrap().resolved.clone().unwrap();
    for (font, again) in [(None, false), (Some("FreeSans"), true)] {
        operator.update(&mut cx, |o, _| {
            let mut song = slide_tiles::long_song(1, 1);
            song.copyright = "(c) 2020".into();
            let strip = sela::slides::CopyrightStrip::of(&song).map(std::sync::Arc::new);
            o.preview.as_mut().unwrap().copyright = strip;
            o.settings.current.copyright.font.font = font.map(Into::into);
        });
        let was = operator.read_with(&cx, |o, _| faces(o));
        operator.update(&mut cx, |o, cx| o.fonts_scanned(cx));
        rest(&mut cx, &operator);
        let now = operator.read_with(&cx, |o, _| faces(o));
        assert_eq!(!std::sync::Arc::ptr_eq(&was, &now), again, "{font:?}");
    }
}

#[gpui::test]
fn a_presentation_has_fonts_of_its_own_and_no_label(cx: &mut TestAppContext) {
    let titled = |song: &mut sela::storage::Song| {
        let mut elements = Elements::of_kind(SlideKind::Title);
        for (role, words) in [(Role::Title, "Welcome"), (Role::Subtitle, "to all")] {
            elements.holding_mut(role).unwrap().words = words.into();
        }
        song.sections[0].elements = elements;
        song.sections[0].lyrics = "".into();
    };
    let (mut cx, operator, dir) = super::item_look::open_with(cx, "apply", titled, None);
    show(&mut cx, &operator, "schedule-item-0");
    operator.update(&mut cx, |o, _| {
        o.settings.current.fonts.default.underline = Some(true);
        o.settings.current.fonts.song.italic = Some(true);
        o.settings.current.fonts.show_label = true;
    });
    options(&mut cx, &operator, false);
    click(&mut cx, "options-tab-presentations");
    cx.run_until_parked();
    // By keys from the tab: its two neighbors, then the three buttons.
    cx.simulate_keystrokes("tab tab tab enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("options-title-font-panel").is_some());
    pick(&mut cx, "font-size", "font-size-7");
    click(&mut cx, "options-tab-format");
    assert!(
        cx.debug_bounds("options-listed").is_none(),
        "for songs only"
    );
    pick(&mut cx, "capitals", "capitals-3");
    click(&mut cx, "options-subtitle-font");
    pick(&mut cx, "font-style", "font-style-2");
    click(&mut cx, "options-content-font");
    cx.run_until_parked();
    assert!(cx.debug_bounds("options-subtitle-font-panel").is_none());
    settings_ui::scroll_options(&mut cx, -2000.);
    pick(&mut cx, "font-align", "font-align-1");
    ok(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let item = o.preview.as_ref().unwrap();
        assert!(item.is_presentation());
        assert_eq!(item.fonts_stamp, o.settings.current.fonts.stamp());
        assert!(labels(o).iter().all(Option::is_none));
        assert!(formats(o).iter().all(|f| f.italic.is_none()));
        let slide = &item.slides[0];
        assert_eq!(slide.said(), "WELCOME\nto all");
        let of = |role| slide.elements.holding(role).unwrap().format.clone();
        let (title, subtitle) = (of(Role::Title), of(Role::Subtitle));
        assert_eq!(title.size, Some(Size::Fixed(54)));
        assert_eq!((title.bold, subtitle.bold), (None, Some(true)));
        assert_eq!(subtitle.size, Some(Size::Fixed(64)), "that of its box");
        for format in [&title, &subtitle] {
            assert_eq!(format.underline, Some(true), "of the default font");
            assert_eq!(format.align, Some(Align::Center));
        }
        // Words that are in no box have the Content Font.
        assert!(item.slides.len() > 1);
        assert!(formats(o).iter().all(|f| f.align == Some(Align::Left)));
    });
    settle(&mut cx, &operator, "stored", |o| o.settings_idle());
    let text = std::fs::read_to_string(dir.path().join("settings.txt")).unwrap();
    let fonts = operator.read_with(&cx, |o, _| o.settings.current.fonts.clone());
    assert_eq!(sela::settings::parse(&text).unwrap().fonts, fonts);
}

#[gpui::test]
fn live_keeps_its_faces_when_options_change(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output connection", connected);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.on_screen().is_some());
    let faces = |o: &Operator, live: bool| {
        let item = if live { &o.live } else { &o.preview };
        item.as_ref().unwrap().resolved.clone().unwrap()
    };
    let was = operator.read_with(&cx, |o, _| faces(o, true));
    operator.update(&mut cx, |o, _| {
        o.settings.current.fonts.song.bold = Some(true);
    });
    rest(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let bytes = |faces: &[sela::fonts::Resolved]| faces[0].face().bytes().to_vec();
        assert!(bytes(&faces(o, false)) != bytes(&was), "Preview is bold");
        assert!(std::sync::Arc::ptr_eq(&faces(o, true), &was));
    });
}

#[gpui::test]
fn a_label_font_goes_back_with_reset_and_closes_with_its_box(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    options(&mut cx, &operator, true);
    click(&mut cx, "options-label-show");
    cx.run_until_parked();
    click(&mut cx, "options-label-font");
    pick(&mut cx, "font-size", "font-size-3");
    pick(&mut cx, "font-underline", "font-underline-1");
    let draft = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| {
            let fonts = &o.settings.fonts.draft.as_ref().unwrap().fonts;
            (fonts.label_percent, fonts.label.underline)
        })
    };
    assert_eq!(draft(&cx), (60, Some(false)));
    click(&mut cx, "font-reset");
    assert_eq!(draft(&cx), (100, Some(true)));
    // Off and on again, its menu is not open.
    click(&mut cx, "options-label-show");
    click(&mut cx, "options-label-show");
    cx.run_until_parked();
    assert!(cx.debug_bounds("options-label-font-panel").is_none());
    assert!(cx.debug_bounds("options-label-font").is_some());
}

#[gpui::test]
fn a_font_that_is_not_installed_is_named_in_preview(cx: &mut TestAppContext) {
    let copyright = |song: &mut sela::storage::Song| song.copyright = "1999 Somebody".into();
    let (mut cx, operator, _dir) = super::item_look::open_with(cx, "apply", copyright, None);
    settle(&mut cx, &operator, "the fonts", |_| {
        sela::fonts::shared().catalog().is_some()
    });
    show(&mut cx, &operator, "schedule-item-0");
    operator.update(&mut cx, |o, _| {
        let strip = &mut o.settings.current.copyright;
        strip.font.font = Some("No Such Strip".into());
        o.settings.current.fonts.song.font = Some("No Such Song".into());
    });
    rest(&mut cx, &operator);
    let named = |cx: &VisualTestContext, name: &str| {
        operator.read_with(cx, |o, _| {
            o.theme_notes().iter().filter(|n| n.contains(name)).count()
        })
    };
    assert_eq!(
        (named(&cx, "No Such Song"), named(&cx, "No Such Strip")),
        (1, 1)
    );
    operator.update(&mut cx, |o, _| o.settings.current.copyright.display = false);
    assert_eq!(named(&cx, "No Such Strip"), 0, "it is not drawn");
}

/// The words of the slides in Preview, as they are shown.
fn words(o: &Operator) -> Vec<String> {
    let slides = o.preview.iter().flat_map(|item| item.slides.iter());
    slides.map(|slide| slide.text.clone()).collect()
}

#[gpui::test]
fn capitals_change_what_is_shown_and_not_the_song(cx: &mut TestAppContext) {
    let (mut cx, operator, dir) = opened(cx);
    let written = operator.read_with(&cx, |o, _| words(o));
    let stored = operator.read_with(&cx, |o, _| o.schedule.entries().to_vec());
    options(&mut cx, &operator, false);
    settings_ui::scroll_options(&mut cx, -2000.);
    click(&mut cx, "options-default-font");
    cx.run_until_parked();
    settings_ui::scroll_options(&mut cx, -2000.);
    click(&mut cx, "options-tab-format");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("options-listed").is_none(),
        "for songs only"
    );
    pick(&mut cx, "capitals", "capitals-3");
    ok(&mut cx, &operator);
    let upper: Vec<_> = written.iter().map(|text| text.to_uppercase()).collect();
    assert_ne!(written, upper);
    operator.read_with(&cx, |o, _| {
        assert_eq!(words(o), upper);
        assert_eq!(o.schedule.entries(), stored, "the song is as written");
    });
    // As written for songs, but for a word of the list.
    let word = written[0].split(' ').next_back().unwrap().to_lowercase();
    options(&mut cx, &operator, true);
    click(&mut cx, "options-song-font");
    click(&mut cx, "options-tab-format");
    pick(&mut cx, "capitals", "capitals-1");
    assert!(cx.debug_bounds("options-listed-words").is_none());
    // By keys: after the list are the check box and the words.
    click(&mut cx, "capitals");
    cx.simulate_keystrokes("escape tab enter tab ctrl-a");
    cx.simulate_input(&format!("zzz {word}"));
    ok(&mut cx, &operator);
    let fonts = operator.read_with(&cx, |o, _| o.settings.current.fonts.clone());
    assert!(fonts.listed.on);
    assert_eq!(fonts.listed.words, ["zzz", word.as_str()]);
    let shown = operator.read_with(&cx, |o, _| words(o));
    let mut capital = word.clone();
    capital[..1].make_ascii_uppercase();
    assert_eq!(
        shown,
        written
            .iter()
            .map(|t| t.replace(&word, &capital))
            .collect::<Vec<_>>()
    );
    assert_ne!(shown, written);
    settle(&mut cx, &operator, "stored", |o| o.settings_idle());
    let text = std::fs::read_to_string(dir.path().join("settings.txt")).unwrap();
    assert_eq!(sela::settings::parse(&text).unwrap().fonts, fonts);
    // What was typed before Cancel is gone when the window opens again.
    options(&mut cx, &operator, true);
    click(&mut cx, "options-song-font");
    click(&mut cx, "options-tab-format");
    click(&mut cx, "capitals");
    cx.simulate_keystrokes("escape tab tab ctrl-a");
    cx.simulate_input("other");
    click(&mut cx, "dialog-cancel");
    options(&mut cx, &operator, false);
    ok(&mut cx, &operator);
    let kept = operator.read_with(&cx, |o, _| o.settings.current.fonts.clone());
    assert_eq!(kept, fonts);
    // Reset gives the first words back, and nothing changes them.
    options(&mut cx, &operator, true);
    click(&mut cx, "options-song-font");
    click(&mut cx, "font-reset");
    ok(&mut cx, &operator);
    let fonts = operator.read_with(&cx, |o, _| o.settings.current.fonts.clone());
    assert_eq!(fonts.listed, sela::capitals::Listed::default());
    assert_eq!(
        operator.read_with(&cx, |o, _| words(o)),
        upper,
        "of the default font"
    );
}

#[gpui::test]
fn verses_have_capitals_by_verse_and_no_listed_words(cx: &mut TestAppContext) {
    use sela::capitals::{Capitals, Listed};
    let (mut cx, operator, _dir) = opened(cx);
    operator.update(&mut cx, |o, _| {
        o.scripture.bundles = super::scripture::bundles();
        let fonts = &mut o.settings.current.fonts;
        fonts.listed = Listed {
            on: true,
            words: Listed::parse("steady, reader"),
        };
    });
    tab(&mut cx, "Scriptures");
    settle(&mut cx, &operator, "translations", |o| {
        !o.scripture.translations.is_empty()
    });
    super::scripture::type_box(&mut cx, &operator, "Psalm 119:1-3");
    settle(&mut cx, &operator, "the psalm", |o| {
        o.preview
            .as_ref()
            .is_some_and(|item| !item.verses.is_empty())
    });
    // Lines are wrapped by width, which capitals change: one line of words.
    let shown = |cx: &VisualTestContext| {
        let text = operator.read_with(cx, |o, _| words(o).join(" "));
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let written = shown(&cx);
    let set = |cx: &mut VisualTestContext, how| {
        operator.update(cx, |o, _| {
            o.settings.current.fonts.default.capitals = Some(how);
        });
        rest(cx, &operator);
    };
    set(&mut cx, Capitals::Words);
    assert_eq!(shown(&cx), written.to_uppercase());
    operator.read_with(&cx, |o, _| {
        for slide in o.preview.as_ref().unwrap().slides.iter() {
            for number in &slide.verse.as_ref().unwrap().numbers {
                let number = &slide.text[number.clone()];
                assert!(number.trim().parse::<u32>().is_ok(), "{number:?}");
            }
        }
    });
    set(&mut cx, Capitals::Lines);
    // Each verse begins with a capital already: no wrapped line begins anew.
    assert_eq!(shown(&cx), written);
}

#[gpui::test]
fn the_other_details_of_a_font_are_chosen_and_stored(cx: &mut TestAppContext) {
    use sela::format::{Join, LineEdge, LinePlace, Script};
    let (mut cx, operator, dir) = opened(cx);
    let written = operator.read_with(&cx, |o, _| words(o));
    options(&mut cx, &operator, true);
    click(&mut cx, "options-song-font");
    pick(&mut cx, "font-script", "font-script-2");
    pick(&mut cx, "font-opacity", "font-opacity-4");
    click(&mut cx, "options-tab-outline");
    // Without an outline it has no corners.
    click(&mut cx, "outline-join");
    cx.run_until_parked();
    assert!(cx.debug_bounds("outline-join-0").is_none());
    pick(&mut cx, "outline-style", "outline-style-3");
    pick(&mut cx, "outline-join", "outline-join-2");
    let edge = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| {
            let draft = o.settings.fonts.draft.as_ref().unwrap();
            let outline = draft.fonts.song.outline.unwrap();
            (outline.enabled, outline.edge)
        })
    };
    let center = LineEdge {
        place: LinePlace::Center,
        join: Join::Miter,
    };
    assert_eq!(edge(&cx), (true, center));
    // Off and on again, its corners are as they were; inside there are none.
    pick(&mut cx, "outline-style", "outline-style-1");
    assert_eq!(edge(&cx), (false, center));
    pick(&mut cx, "outline-style", "outline-style-4");
    click(&mut cx, "outline-join");
    cx.run_until_parked();
    assert!(cx.debug_bounds("outline-join-0").is_none());
    let inner = LineEdge {
        place: LinePlace::Inner,
        ..center
    };
    assert_eq!(edge(&cx), (true, inner));
    click(&mut cx, "options-tab-format");
    pick(&mut cx, "word-wrap", "word-wrap-2");
    ok(&mut cx, &operator);
    let format = operator.read_with(&cx, |o, _| formats(o)[0].clone());
    assert_eq!(format.script, Some(Script::Super));
    assert_eq!((format.opacity, format.wrap), (Some(40), Some(true)));
    assert_eq!(format.outline.unwrap().edge, inner);
    assert_eq!(operator.read_with(&cx, |o, _| words(o)), written);
    settle(&mut cx, &operator, "stored", |o| o.settings_idle());
    let text = std::fs::read_to_string(dir.path().join("settings.txt")).unwrap();
    assert_eq!(sela::settings::parse(&text).unwrap().fonts.song, format);
    // Automatic is the first choice again, and the strip has an opacity too.
    options(&mut cx, &operator, true);
    click(&mut cx, "options-song-font");
    pick(&mut cx, "font-opacity", "font-opacity-0");
    click(&mut cx, "options-song-font");
    cx.run_until_parked();
    click(&mut cx, "options-copyright-font");
    pick(&mut cx, "font-opacity", "font-opacity-10");
    ok(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert_eq!(formats(o)[0].opacity, None);
        assert_eq!(o.settings.current.copyright.font.opacity, Some(100));
    });
}

fn title_slide(song: &mut sela::storage::Song) {
    let mut elements = Elements::of_kind(SlideKind::Title);
    elements.holding_mut(Role::Title).unwrap().words = "Welcome".into();
    song.sections[0].elements = elements;
    song.sections[0].lyrics = "".into();
}

#[gpui::test]
fn a_missing_font_of_a_box_is_named_and_one_that_is_not_drawn_is_not(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = super::item_look::open_with(cx, "apply", title_slide, None);
    settle(&mut cx, &operator, "the fonts", |_| {
        sela::fonts::shared().catalog().is_some()
    });
    show(&mut cx, &operator, "schedule-item-0");
    operator.update(&mut cx, |o, _| {
        let fonts = &mut o.settings.current.fonts;
        fonts.title.font = Some("No Such Title".into());
        fonts.subtitle.font = Some("No Such Subtitle".into());
        fonts.content.font = Some("No Such Content".into());
    });
    rest(&mut cx, &operator);
    let notes = operator.read_with(&cx, |o, _| o.theme_notes());
    assert!(
        notes.len() == 1 && notes[0].contains("No Such Title"),
        "{notes:?}"
    );
}

#[gpui::test]
fn a_font_of_presentations_does_not_make_a_song_another_item(cx: &mut TestAppContext) {
    let (mut cx, operator, _dir) = opened(cx);
    let item = |cx: &VisualTestContext| {
        operator.read_with(cx, |o, _| o.preview.as_ref().unwrap().projected())
    };
    let was = item(&cx);
    operator.update(&mut cx, |o, _| {
        o.settings.current.fonts.title.bold = Some(true);
    });
    rest(&mut cx, &operator);
    assert!(item(&cx) == was);
    operator.update(&mut cx, |o, _| {
        o.settings.current.fonts.song.bold = Some(true);
    });
    rest(&mut cx, &operator);
    assert!(item(&cx) != was);
}
