//! Presentations made of pictures and videos (M4-02, EW8-OBS-105): what may
//! be combined, and into what. They are songs of slides without words, like an
//! imported PowerPoint file (M4-06), so everything that shows, saves or checks
//! a song does the same for them.
use crate::arrangement::SectionId;
use crate::background::{Background, Fill, Plan, plan, resolve};
use crate::storage::{Id, Section, Song};

/// Slides of one song (`Song::validate`).
pub const MAX_SLIDES: usize = 128;
pub(crate) const MAX_LABEL: usize = 256;

/// The one slide of an image or a video that is an item of its own.
pub const MEDIA_SLIDE: SectionId = SectionId(Id(*b"sela-media-slide"));
const DECK_SLIDE: [u8; 16] = *b"sela-deck-slide\0";

/// Slides made here have the same identities in every presentation: these say
/// nothing about where a slide comes from.
pub fn says_origin(id: SectionId) -> bool {
    id != MEDIA_SLIDE && id.0.0[..15] != DECK_SLIDE[..15]
}

/// What a slide without words shows, `master` being that of its song.
pub(crate) fn picture<'a>(
    section: &'a Section,
    master: Option<&'a Background>,
) -> Option<&'a Background> {
    wordless(section, master).filter(|_| section.elements.is_empty())
}

/// The same, whether elements stand on it or not.
pub(crate) fn wordless<'a>(
    section: &'a Section,
    master: Option<&'a Background>,
) -> Option<&'a Background> {
    let background = resolve(section.background.as_ref(), master)?;
    let shown = matches!(plan(Some(background)), Plan::Image(..) | Plan::Video(..));
    (shown && section.lyrics.trim().is_empty()).then_some(background)
}

/// Whether every slide is only a picture or a video. Masters show nothing on
/// such slides unless they are of a kind.
pub fn is_deck(song: &Song) -> bool {
    !song.sections.is_empty()
        && song.variants.is_empty()
        && (song.masters.is_none() || song.sections.iter().all(|s| s.elements.kind.is_none()))
        && song
            .sections
            .iter()
            .all(|s| picture(s, song.master.as_ref()).is_some())
}

/// Whether it is a presentation: such pictures, or slides of the Presentation
/// Editor (M4-01b).
pub fn is_presentation(song: &Song) -> bool {
    is_deck(song) || song.masters.is_some() || song.sections.iter().any(|s| s.elements.says_kind())
}

pub fn is_video(section: &Section) -> bool {
    matches!(&section.background, Some(b) if matches!(b.fill, Fill::Video { .. }))
}

/// The slides of `decks` one after another, as one that loops if any of them
/// did, with the masters of the first. A slide that was an item of its own is called what the item was.
/// `None` when they are more than fit, or not all of them are decks.
pub fn join(title: &str, decks: &[&Song]) -> Option<Song> {
    let slides: usize = decks.iter().map(|deck| deck.sections.len()).sum();
    if slides > MAX_SLIDES || !decks.iter().all(|deck| is_deck(deck)) {
        return None;
    }
    let mut sections = Vec::with_capacity(slides);
    for deck in decks {
        for section in &deck.sections {
            let mut section = section.clone();
            section.background = picture(&section, deck.master.as_ref()).cloned();
            if deck.sections.len() == 1 && section.label.is_empty() {
                let end = deck.title.floor_char_boundary(MAX_LABEL);
                section.label = deck.title[..end].to_owned();
            }
            sections.push(section);
        }
    }
    number(&mut sections);
    Some(Song {
        title: title.to_owned(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        sections,
        variants: Vec::new(),
        master: None,
        masters: decks.first().and_then(|deck| deck.masters.clone()),
        looping: decks.iter().any(|deck| deck.looping),
    })
}

/// Slides of files all come with the same identity, and a song needs different
/// ones. By place, so the same slides are stored once.
fn number(sections: &mut [Section]) {
    for (place, section) in sections.iter_mut().enumerate() {
        let mut id = DECK_SLIDE;
        id[15] = place as u8;
        section.id = SectionId(Id(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::background::ImageRef;

    fn image(name: &str) -> Background {
        Background::image(ImageRef {
            name: format!("{name}.png"),
            sha256: [1; 32],
        })
    }

    fn deck(title: &str, labels: &[&str]) -> Song {
        Song {
            masters: Default::default(),
            title: title.into(),
            authors: String::new(),
            copyright: String::new(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            sections: labels
                .iter()
                .map(|label| Section {
                    elements: Default::default(),
                    id: SectionId(Id([7; 16])),
                    label: (*label).into(),
                    lyrics: String::new(),
                    format: Default::default(),
                    background: Some(image("own")),
                })
                .collect(),
            variants: Vec::new(),
            master: None,
            looping: false,
        }
    }

    #[test]
    fn files_and_presentations_become_one_valid_song() {
        let (sun, moon) = (deck("Sun", &[""]), deck("Moon", &[""]));
        let mut talk = deck("Talk", &["", "Two"]);
        // Its second slide shows what the whole song does.
        talk.master = Some(image("master"));
        talk.sections[1].background = None;
        talk.looping = true;
        // They show nothing on it.
        let file = |name: &str| ImageRef {
            name: name.into(),
            sha256: [2; 32],
        };
        let masters = crate::element::tests::masters(file("Logo.png"), file("Sky.png"));
        talk.set_masters(masters);
        let joined = join("Before", &[&sun, &talk, &moon, &sun]).unwrap();
        joined.validate().unwrap();
        assert!(is_deck(&joined) && joined.looping);
        let labels: Vec<_> = joined.sections.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["Sun", "", "Two", "Moon", "Sun"]);
        assert_eq!(joined.sections[2].background, Some(image("master")));
        assert_eq!(joined.title, "Before");
        // A file that joins a presentation leaves it its masters.
        let grown = join("Talk", &[&talk, &sun]).unwrap();
        assert_eq!(grown.masters, talk.masters);
    }

    #[test]
    fn words_and_too_many_slides_are_refused() {
        let sun = deck("Sun", &[""]);
        let mut words = sun.clone();
        words.sections[0].lyrics = "Amazing grace".into();
        let mut bare = sun.clone();
        bare.sections[0].background = None;
        let mut boxed = sun.clone();
        boxed.sections[0].elements = crate::element::tests::rich();
        for other in [&words, &bare, &boxed, &deck("Empty", &[])] {
            assert!(!is_deck(other));
            assert_eq!(join("Both", &[&sun, other]), None);
        }
        let most = deck("Most", &["x"; MAX_SLIDES - 1]);
        assert!(join("Full", &[&most, &sun]).is_some());
        assert_eq!(join("Over", &[&most, &sun, &sun]), None);
    }

    #[test]
    fn a_long_title_is_cut_between_characters() {
        let long = deck(&"é".repeat(MAX_LABEL), &[""]);
        let joined = join("Long", &[&long, &long]).unwrap();
        joined.validate().unwrap();
        assert_eq!(joined.sections[0].label, "é".repeat(MAX_LABEL / 2));
    }
}
