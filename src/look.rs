//! What a picture, a video or a theme dropped on an item of the Schedule makes
//! of its song (M1-09b, EW8-OBS-109). The result belongs to that item alone.
use crate::{
    arrangement::{Occurrence, OccurrenceId, SectionId},
    background::{Aspect, Background, Fill},
    deck::{self, MAX_SLIDES},
    element::{Masters, SlideKind},
    format::{Align, Margins, Outline, Shadow, Size, SlideFormat, VAlign},
    playback::Clip,
    slides::INSET,
    storage::{Section, Song},
    theme::{Theme, ThemeId},
};

/// A file's slide as a background: it fills the output and repeats unless its
/// own settings say otherwise, and is not cut to a part.
pub fn as_background(
    file: &Background,
    aspect: Option<Aspect>,
    repeat: Option<bool>,
) -> Background {
    let mut background = file.clone();
    background.aspect = aspect.unwrap_or_default();
    if let Fill::Video {
        repeat: repeats,
        clip,
        ..
    } = &mut background.fill
    {
        *repeats = repeat.unwrap_or(true);
        *clip = Clip::default();
    }
    background
}

/// A slide that is only a picture or a video of its own keeps it: that is what
/// it shows, not what is behind it, also when text boxes stand on it. One with
/// words in the boxes of a presentation has it behind them (M4-01b).
pub(crate) fn is_picture(section: &Section) -> bool {
    section.background.is_some()
        && deck::wordless(section, None).is_some()
        && section.elements.spoken().is_empty()
}

/// `background` behind the slide `at`, or behind all of them, also those that
/// had one of their own.
pub fn with_background(song: &Song, at: Option<SectionId>, background: &Background) -> Song {
    let mut song = song.clone();
    match at {
        Some(id) => {
            for section in song.sections.iter_mut().filter(|s| s.id == id) {
                section.background = Some(background.clone());
            }
        }
        None => {
            for section in song.sections.iter_mut().filter(|s| !is_picture(s)) {
                section.background = None;
            }
            clear_masters(&mut song);
            song.master = Some(background.clone());
        }
    }
    song
}

/// The masters without backgrounds of their own. What stands on them stays.
fn clear_masters(song: &mut Song) {
    let mut masters = song.masters().clone();
    for kind in SlideKind::ALL {
        masters.of_mut(kind).background = None;
    }
    song.set_masters(masters);
}

/// The presentation without the theme in it, so that it follows that of its item
/// or of the library. What its slides have of their own stays.
pub fn without_theme(song: &Song) -> Song {
    let mut song = song.clone();
    let theme = song.masters().theme().map(|theme| theme.id);
    if theme == Some(ThemeId::BUILT_IN) {
        // All that is not as Sela has it is the operator's.
        song.set_masters(song.masters().clone().without_theme());
        song.master = song.master.filter(|own| *own != said(None));
    } else if theme.is_some() {
        let bare = Masters::built_in().clone().timed_as(song.masters());
        song.set_masters(bare);
        song.master = None;
    }
    song
}

/// The song without a look of its own, so that all of it follows its theme. The
/// boxes of a presentation stand where its masters have them; a theme in it goes
/// with its masters.
pub fn plain(song: &Song) -> Song {
    let mut song = without_theme(song);
    for section in &mut song.sections {
        if !is_picture(section) {
            section.background = None;
        }
        section.format = SlideFormat {
            timing: section.format.timing,
            ..SlideFormat::default()
        };
        section.elements = section.elements.undressed();
    }
    clear_masters(&mut song);
    song.master = None;
    let masters = song.masters().clone();
    for section in &mut song.sections {
        masters.renew(&mut section.elements);
    }
    song
}

/// The presentation with `theme` in it: its masters are those of the theme, and
/// every slide follows them, whatever it had of its own. Words, times and
/// other elements of the slides stay.
pub fn with_own_theme(song: &Song, theme: &Theme) -> Song {
    let mut song = plain(song);
    song.set_masters(Masters::of_theme(theme).timed_as(song.masters()));
    song.master = Some(said(theme.background.as_ref()));
    song
}

/// The background of a theme, also when it is black.
fn said(background: Option<&Background>) -> Background {
    background.cloned().unwrap_or(Background {
        fill: Fill::None,
        aspect: Aspect::default(),
    })
}

/// One slide as `theme` has it, whatever theme the others follow. A theme that
/// names no font leaves that to theirs.
pub fn with_theme(song: &Song, at: SectionId, theme: &Theme) -> Song {
    let mut song = song.clone();
    let masters = theme.masters();
    for section in song.sections.iter_mut().filter(|s| s.id == at) {
        section.format = SlideFormat {
            timing: section.format.timing,
            ..theme.format.over(&built_in())
        };
        let kind = section.elements.kind;
        masters.renew(&mut section.elements);
        for element in section.elements.list.iter_mut().filter(|e| !e.locked) {
            if element.role.is_some() {
                element.format = element.format.over(&SlideFormat {
                    margins: None,
                    ..built_in()
                });
            }
        }
        if !is_picture(section) {
            let own = kind.and_then(|kind| masters.of(kind).background.as_ref());
            section.background = Some(said(own.or(theme.background.as_ref())));
            section.elements = section.elements.dressed(&match kind {
                Some(_) => masters.backdrop(kind),
                None => theme.elements.clone(),
            });
        }
    }
    song
}

/// The built-in look with every field said, so that no theme fills it in.
fn built_in() -> SlideFormat {
    let inset = INSET as u16;
    SlideFormat {
        font: None,
        bold: Some(false),
        italic: Some(false),
        underline: Some(false),
        size: Some(Size::Auto),
        color: Some([255; 3]),
        align: Some(Align::Center),
        valign: Some(VAlign::Middle),
        outline: Some(Outline {
            enabled: false,
            color: [0; 3],
            size: 1,
            opacity: 100,
            edge: Default::default(),
        }),
        shadow: Some(Shadow {
            enabled: false,
            color: [0; 3],
            angle: 315,
            offset: 0,
            blur: 0,
            opacity: 100,
        }),
        margins: Some(Margins {
            left: inset,
            right: inset,
            top: inset,
            bottom: inset,
        }),
        timing: None,
        capitals: None,
        script: None,
        opacity: None,
        wrap: None,
    }
}

/// `file`, the song of one picture or video, as the last slide of `song` and
/// of each of its arrangements. `None` when it does not fit.
pub fn with_slide(song: &Song, file: &Song) -> Option<Song> {
    let mut slide = file.sections.first()?.clone();
    slide.id = SectionId::allocate();
    slide.label = file.title.clone();
    slide
        .label
        .truncate(file.title.floor_char_boundary(deck::MAX_LABEL));
    let mut song = song.clone();
    for variant in &mut song.variants {
        variant.occurrences.push(Occurrence {
            id: OccurrenceId(SectionId::allocate().0),
            section: slide.id,
        });
    }
    song.sections.push(slide);
    (song.sections.len() <= MAX_SLIDES && song.validate().is_ok()).then_some(song)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arrangement::{Variant, VariantId},
        background::{ImageRef, VideoRef},
        storage::Id,
        theme,
        timing::{Advance, Timing},
    };

    fn image(name: &str) -> Background {
        Background::image(ImageRef {
            name: format!("{name}.png"),
            sha256: [1; 32],
        })
    }

    const TIMED: Option<Timing> = Some(Timing {
        advance: Advance::Fixed,
        delay: 5,
        looped: false,
    });

    /// Red words with a color of their own, bare words, no words, a picture.
    fn song() -> Song {
        let section = |n: u8, lyrics: &str, background| Section {
            elements: Default::default(),
            id: SectionId(Id([n; 16])),
            label: format!("Slide {n}"),
            lyrics: lyrics.into(),
            format: SlideFormat::default(),
            background,
        };
        let mut sections = vec![
            section(1, "One", Some(Background::color([9; 3]))),
            section(2, "Two", None),
            section(3, "", None),
            section(4, " ", Some(image("own"))),
        ];
        sections[0].format.color = Some([255, 0, 0]);
        sections[0].format.timing = TIMED;
        let occurrences = [2, 1, 4]
            .map(|n| Occurrence {
                id: OccurrenceId(Id([n; 16])),
                section: SectionId(Id([n; 16])),
            })
            .to_vec();
        Song {
            masters: Default::default(),
            title: "Hymn".into(),
            authors: "A".into(),
            copyright: String::new(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            sections,
            variants: vec![Variant {
                id: VariantId(Id([8; 16])),
                name: "Short".into(),
                occurrences,
            }],
            master: Some(image("master")),
            looping: false,
        }
    }

    /// What each section shows under `look`.
    fn shown(song: &Song, look: &Theme) -> Vec<Option<Background>> {
        let song = theme::apply(song, look);
        let resolved = |s: &Section| s.background.clone().or_else(|| song.master.clone());
        song.sections.iter().map(resolved).collect()
    }

    fn navy() -> Theme {
        let mut theme = Theme::new("Navy");
        theme.format.color = Some([1, 2, 3]);
        theme.background = Some(Background::color([0, 0, 90]));
        theme
    }

    #[test]
    fn a_background_reaches_every_slide_but_a_picture() {
        let new = image("new");
        let all = with_background(&song(), None, &new);
        all.validate().unwrap();
        let (new, own) = (Some(new), Some(image("own")));
        let built_in = Theme::built_in();
        assert_eq!(
            shown(&all, &built_in),
            [new.clone(), new.clone(), new.clone(), own.clone()]
        );
        assert_eq!(all.sections[0].format, song().sections[0].format);

        let one = with_background(&song(), Some(SectionId(Id([2; 16]))), new.as_ref().unwrap());
        let master = Some(image("master"));
        assert_eq!(
            shown(&one, &built_in),
            [Some(Background::color([9; 3])), new, master, own]
        );
    }

    #[test]
    fn a_picture_with_a_text_box_on_it_is_still_kept() {
        let mut song = song();
        let text = crate::element::Element::text(crate::element::tests::FRAME);
        song.sections[3].elements.list.push(text);
        let own = Some(image("own"));
        assert_eq!(plain(&song).sections[3].background, own);
        assert_eq!(
            with_background(&song, None, &image("new")).sections[3].background,
            own
        );
    }

    /// Also over the master of its kind. What stands on that stays (M4-01b).
    #[test]
    fn a_dropped_background_is_behind_slides_of_every_kind() {
        use crate::element::{Elements, tests};
        let mut slides = song();
        slides.sections.truncate(1);
        slides.sections[0].lyrics = String::new();
        slides.sections[0].background = None;
        slides.sections[0].elements = Elements::of_kind(SlideKind::Blank);
        slides.variants.clear();
        let [logo, sky] = ["Logo.png", "Sky.png"].map(tests::picture);
        let pins = [logo, sky].map(|e| e.image().unwrap().clone());
        let [logo, sky] = pins;
        slides.set_masters(tests::masters(logo, sky.clone()));
        let built_in = Theme::built_in();
        assert_eq!(shown(&slides, &built_in), [Some(Background::image(sky))]);
        let new = image("new");
        let dropped = with_background(&slides, None, &new);
        assert_eq!(shown(&dropped, &built_in), [Some(new)]);
        assert_eq!(shown(&plain(&slides), &navy()), [navy().background]);
        for song in [dropped, plain(&slides)] {
            assert_eq!(song.masters().standing(None).list.len(), 2);
        }
    }

    /// It is not only a picture: its words are in a text box (M4-01b).
    #[test]
    fn a_written_slide_over_a_picture_follows_a_theme() {
        use crate::element::{Elements, Role, SlideKind};
        let mut slides = song();
        slides.sections.truncate(1);
        let slide = &mut slides.sections[0];
        slide.lyrics = String::new();
        slide.background = Some(image("Sun"));
        slide.elements = Elements::of_kind(SlideKind::Title);
        slide.elements.holding_mut(Role::Title).unwrap().words = "Welcome".into();
        assert_eq!(plain(&slides).sections[0].background, None);
        let at = slides.sections[0].id;
        let dropped = with_theme(&slides, at, &navy());
        assert_eq!(dropped.sections[0].background, navy().background);
        assert_eq!(dropped.sections[0].said(), "Welcome");
        // Without a word on it the picture is what it shows.
        slides.sections[0].elements = Elements::of_kind(SlideKind::Title);
        assert_eq!(plain(&slides).sections[0].background, Some(image("Sun")));
    }

    #[test]
    fn a_theme_in_a_presentation_is_its_look_until_it_is_taken_out() {
        use crate::element::{Role, SlideKind, tests::FRAME};
        use theme::tests::{church, slides_of};
        let mut bare = slides_of(&[SlideKind::Title, SlideKind::TitleContent]);
        bare.sections[1].format.timing = TIMED;
        // A green title, a photo behind it, a shape, and a box that is locked.
        let mut song = bare.clone();
        let title = song.sections[0].elements.holding_mut(Role::Title).unwrap();
        title.format.color = Some([0, 200, 0]);
        title.frame.left = 5;
        song.sections[0].background = Some(image("photo"));
        let shape = crate::element::Element::text(FRAME);
        song.sections[0].elements.add(shape.clone());
        let locked = &mut song.sections[1].elements.list[0];
        locked.locked = true;
        locked.frame.left = 7;
        let locked = locked.clone();

        let theme = church();
        let themed = with_own_theme(&song, &theme);
        themed.validate().unwrap();
        let from = themed.masters().theme().unwrap();
        assert_eq!((from.id, &from.name), (theme.id, &theme.name));
        assert_eq!(themed.master, theme.background);
        let slide = &themed.sections[0];
        assert_eq!(
            (&slide.background, slide.said()),
            (&None, song.sections[0].said())
        );
        let title = slide.elements.holding(Role::Title).unwrap();
        assert_eq!(title.format.color, Some([200, 0, 0]));
        assert_eq!(title.frame, SlideKind::Title.space(Role::Title).frame);
        assert!(slide.elements.list.contains(&shape));
        assert_eq!(themed.sections[1].elements.list[0], locked);
        assert_eq!(themed.sections[1].format.timing, TIMED);
        // No theme of the library or of the item shows on it.
        let shown = theme::apply(&themed, &navy());
        assert_eq!(shown, *themed.laid_out());
        assert_eq!(shown.master, theme.background);
        let logos = |song: &Song, at: usize| {
            let list = song.sections[at].elements.list.iter();
            list.filter(|e| e.file() == Some("Logo.png")).count()
        };
        assert_eq!((logos(&shown, 0), logos(&shown, 1)), (1, 1));
        // A theme without a background is black, whatever else there is.
        let black = with_own_theme(&song, &Theme::new("Black")).master;
        assert_eq!(black.map(|b| b.fill), Some(Fill::None));
        // One more in its place leaves nothing of the first.
        let second = Theme::new("Second");
        assert_eq!(
            with_own_theme(&themed, &second),
            with_own_theme(&song, &second)
        );

        // Out again: boxes that followed it are as they were.
        let mut own = themed.clone();
        let title = own.sections[0].elements.holding_mut(Role::Title).unwrap();
        title.format.color = Some([0, 200, 0]);
        let out = without_theme(&own);
        assert!(out.masters().theme().is_none() && out.master.is_none());
        let title = out.sections[0].elements.holding(Role::Title).unwrap();
        assert_eq!(title.format.color, Some([0, 200, 0]), "its own stays");
        let body = |song: &Song| song.sections[1].elements.holding(Role::Content).cloned();
        assert_eq!(body(&out), body(&bare));
        assert_eq!(without_theme(&song), song);
        let plain = plain(&own);
        let title = plain.sections[0].elements.holding(Role::Title).unwrap();
        assert_eq!(title.format, SlideKind::Title.space(Role::Title).format);
        assert_eq!(
            (plain.master, plain.sections[1].format.timing),
            (None, TIMED)
        );
    }

    /// A new presentation has Sela's own theme in it, so this is every one made
    /// before there is another default.
    #[test]
    fn what_was_put_on_the_masters_outlives_the_built_in_theme() {
        use crate::element::{Role, SlideKind, tests::picture};
        let bare = theme::tests::slides_of(&[SlideKind::Title]);
        let mut song = with_own_theme(&bare, &Theme::built_in());
        assert_eq!(without_theme(&song), bare);
        let mut all = song.masters().elements(None).clone();
        all.holding_mut(Role::Title).unwrap().format.color = Some([1, 2, 3]);
        all.add(picture("Ours.png"));
        all.boxes_in_front(None);
        song.set_masters(song.masters().with(None, all));
        song.master = Some(image("ours"));
        let out = without_theme(&song);
        assert!(out.masters().theme().is_none());
        assert_eq!(out.master, song.master);
        for song in [out, plain(&song)] {
            let shown = theme::apply(&song, &navy());
            let slide = &shown.sections[0].elements;
            assert!(slide.list.iter().any(|e| e.file() == Some("Ours.png")));
            let title = slide.holding(Role::Title).unwrap();
            assert_eq!(title.format.color, Some([1, 2, 3]));
        }
    }

    #[test]
    fn the_theme_in_a_presentation_says_whether_its_copyright_shows() {
        let mut song = theme::tests::slides_of(&[SlideKind::Title]);
        song.copyright = "(c) Somebody".into();
        for shown in [true, false] {
            let [own, other] = [shown, !shown].map(|show_copyright| Theme {
                show_copyright,
                ..Theme::new("T")
            });
            let themed = with_own_theme(&song, &own);
            assert_eq!(theme::copyright_of(&themed, &other).is_some(), shown);
            assert_eq!(theme::copyright_strip(&themed, &other).is_some(), shown);
        }
    }

    #[test]
    fn the_times_of_masters_stay_when_a_theme_comes_and_goes() {
        use crate::element::SlideKind;
        let mut song = theme::tests::slides_of(&[SlideKind::Title]);
        song.set_masters(song.masters().with_timing(None, TIMED));
        let themed = with_own_theme(&song, &theme::tests::church());
        assert_eq!(themed.masters().timing(Some(SlideKind::Title)), TIMED);
        assert_eq!(themed.sections[0].format.timing, TIMED);
        assert_eq!(without_theme(&themed), song);
    }

    /// A slide of an older presentation has its words in no box.
    #[test]
    fn words_in_no_box_look_as_the_theme_in_the_presentation() {
        let mut song = theme::tests::song();
        song.sections.truncate(1);
        song.sections[0].format = SlideFormat::default();
        let mut church = theme::tests::church();
        church.format.size = Some(Size::Fixed(40));
        church.format.valign = Some(VAlign::Bottom);
        let themed = with_own_theme(&song, &church);
        assert_eq!(themed.sections[0].format, SlideFormat::default());
        let shown = theme::apply(&themed, &navy());
        assert_eq!(shown.sections[0].format, church.format);
        assert_eq!(without_theme(&themed).sections, song.sections);
    }

    #[test]
    fn a_theme_on_one_slide_of_a_presentation_has_its_masters() {
        use crate::element::{Role, SlideKind, tests::picture};
        let song = theme::tests::slides_of(&[SlideKind::Title, SlideKind::TitleContent]);
        let church = theme::tests::church();
        let mut masters = church.masters();
        let titles = &mut masters.of_mut(SlideKind::Title).elements;
        titles.list.insert(0, picture("Title.png"));
        let church = church.with_masters(masters);
        let one = with_theme(&song, song.sections[0].id, &church);
        one.validate().unwrap();
        // Also under the theme of its item.
        let shown = theme::apply(&one, &navy());
        let title = shown.sections[0].elements.holding(Role::Title).unwrap();
        assert_eq!(title.format.color, Some([200, 0, 0]));
        assert_eq!(
            shown.sections[0].background,
            Some(Background::color([60; 3]))
        );
        let named = |song: &Song| song.sections[0].elements.fills().count();
        assert_eq!(named(&shown), 2, "also that of its kind");
        let other = shown.sections[1].elements.holding(Role::Title).unwrap();
        assert_eq!(other.format.color, navy().format.color);
        // And under one in the presentation.
        let church = with_own_theme(&song, &church);
        let pale = with_theme(&church, song.sections[0].id, &Theme::new("Pale"));
        let shown = pale.laid_out();
        let title = shown.sections[0].elements.holding(Role::Title).unwrap();
        assert_eq!(title.format.color, Some([255; 3]));
        assert_eq!(named(&shown), 0);
    }

    #[test]
    fn a_plain_song_follows_its_theme_and_keeps_its_times() {
        let bare = plain(&song());
        bare.validate().unwrap();
        let theme = navy();
        let navy = theme.background.clone();
        assert_eq!(
            shown(&bare, &theme),
            [navy.clone(), navy.clone(), navy, Some(image("own"))]
        );
        let themed = theme::apply(&bare, &theme);
        assert!(
            themed
                .sections
                .iter()
                .all(|s| s.format.color == Some([1, 2, 3]))
        );
        assert_eq!(bare.sections[0].format.timing, TIMED);
        assert_eq!(plain(&bare), bare, "nothing left to take away");
        // Its own elements are no look; those of a theme on one slide are.
        let mut boxed = song();
        boxed.sections[0].elements = crate::element::tests::rich();
        let mut church = theme;
        church.elements = crate::element::tests::rich();
        let place = SectionId(Id([1; 16]));
        let one = with_theme(&boxed, place, &church);
        one.validate().unwrap();
        assert_eq!(one.sections[0].elements.list.len(), 6);
        assert_eq!(plain(&one).sections[0].elements, boxed.sections[0].elements);
        // The theme of the item adds nothing to that slide.
        let themed = theme::apply(&one, &church);
        assert_eq!(themed.sections[0].elements, one.sections[0].elements);
        assert_eq!(themed.sections[1].elements, church.elements);
        // Nor does a theme for one slide change what is only a picture.
        let picture = with_theme(&boxed, SectionId(Id([4; 16])), &church);
        assert!(picture.sections[3].elements.is_default());
    }

    #[test]
    fn a_theme_on_one_slide_wins_over_that_of_the_item() {
        let mut item = navy();
        item.format.bold = Some(true);
        item.format.align = Some(Align::Left);
        // Says nothing of weight, alignment or background: they are as built in.
        let mut pale = Theme::new("Pale");
        pale.format.color = Some([250; 3]);
        let one = with_theme(&song(), SectionId(Id([1; 16])), &pale);
        one.validate().unwrap();
        let themed = theme::apply(&one, &item);
        let first = &themed.sections[0];
        assert_eq!(
            (first.format.color, first.format.bold, first.format.align),
            (Some([250; 3]), Some(false), Some(Align::Center))
        );
        assert_eq!(first.format.timing, TIMED);
        assert_eq!(
            first.background.as_ref().map(|b| &b.fill),
            Some(&Fill::None)
        );
        assert_eq!(
            themed.sections[1].format.bold,
            Some(true),
            "the others follow"
        );
        assert_eq!(one.sections[1], song().sections[1]);
    }

    #[test]
    fn a_file_becomes_the_last_slide_of_every_arrangement() {
        let mut file = song();
        file.title = "é".repeat(200);
        file.variants.clear();
        file.sections = vec![song().sections[3].clone()];
        let longer = with_slide(&song(), &file).unwrap();
        longer.validate().unwrap();
        let last = longer.sections.last().unwrap();
        assert_eq!(last.label, "é".repeat(128));
        assert_eq!(
            longer.variants[0].occurrences.last().unwrap().section,
            last.id
        );
        let mut full = song();
        full.variants.clear();
        while full.sections.len() < MAX_SLIDES {
            let mut next = full.sections[1].clone();
            next.id = SectionId::allocate();
            full.sections.push(next);
        }
        assert_eq!(with_slide(&full, &file), None);
    }

    #[test]
    fn a_file_fills_the_output_and_repeats_unless_it_is_set_otherwise() {
        let clip = Clip {
            start: 2000,
            ..Clip::default()
        };
        let mut file = Background::video(VideoRef {
            name: "a.mp4".into(),
            bytes: 1,
            fingerprint: [0; 32],
        });
        file.aspect = Aspect::Maintain;
        if let Fill::Video {
            repeat, clip: part, ..
        } = &mut file.fill
        {
            (*repeat, *part) = (false, clip);
        }
        let of = |b: &Background| match &b.fill {
            Fill::Video { repeat, clip, .. } => (b.aspect, *repeat, *clip == Clip::default()),
            _ => unreachable!(),
        };
        assert_eq!(
            of(&as_background(&file, None, None)),
            (Aspect::Zoom, true, true)
        );
        let own = as_background(&file, Some(Aspect::Stretch), Some(false));
        assert_eq!(of(&own), (Aspect::Stretch, false, true));
    }

    /// Pages of a long slide are the same slide; places follow the arrangement.
    #[test]
    fn a_place_in_preview_leads_to_its_section() {
        let mut long = song();
        long.sections[1].lyrics = vec!["line"; 3 * crate::slides::PAGE_LINES].join("\n");
        let chosen = Some(long.variants[0].id);
        let shown = crate::slides::project(&long, chosen);
        let places: Vec<u8> = shown.sections.iter().map(|id| id.0.0[0]).collect();
        let all = shown.slides.len();
        assert!(all > 4);
        assert_eq!(places[..all - 2], vec![2; all - 2]);
        assert_eq!(places[all - 2..], [1, 4]);
    }
}
