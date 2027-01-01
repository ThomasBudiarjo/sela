//! Options › Main Output: Default Font, Song Font and "Show Verse/Chorus Label"
//! with its Label Font (M1-16a, EW8-OBS-056). What a slide or its theme says comes
//! first, then the Song Font, then the Default Font, then Sela's own look.
use crate::{
    format::SlideFormat,
    scene::Side,
    slides::{MAX_TEXT_BYTES, Projection, Reference, Verse, VerseFont},
};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Sizes of a label beside the words, in percent.
pub const LABEL_SIZES: std::ops::RangeInclusive<u8> = 30..=100;

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct OutputFonts {
    /// Of the words of songs and Bible verses.
    pub default: SlideFormat,
    pub song: SlideFormat,
    pub show_label: bool,
    /// Its font, style, underline and color. The rest follows the words.
    pub label: SlideFormat,
    pub label_percent: u8,
}

impl Default for OutputFonts {
    fn default() -> Self {
        Self {
            default: SlideFormat::default(),
            song: SlideFormat::default(),
            show_label: false,
            // As in the picture of EasyWorship's manual, Main Song.
            label: SlideFormat {
                underline: Some(true),
                ..SlideFormat::default()
            },
            label_percent: 100,
        }
    }
}

impl OutputFonts {
    /// Tells two choices apart.
    pub fn stamp(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }

    /// Gives the slides of a song what neither they nor their theme say, and its
    /// labels where they begin: the further pages of a part have none, as the
    /// slides without a label in EasyWorship.
    pub fn dress(&self, song: &mut Projection) {
        let base = self.song.over(&self.default);
        for (slide, page) in song.slides.iter_mut().zip(&song.pages) {
            slide.format = slide.format.over(&base);
            let label = slide.label.trim();
            let first = page.is_none_or(|page| page.number == 1);
            let fits = label.len() + 1 + slide.text.len() <= MAX_TEXT_BYTES;
            if !self.show_label || label.is_empty() || slide.text.is_empty() || !first || !fits {
                continue;
            }
            slide.verse = Some(Verse {
                reference: Some(Reference {
                    text: label.to_owned(),
                    before: true,
                    side: Side::Words,
                    spaced: false,
                    only: false,
                    shown: true,
                }),
                reference_font: self.label_font(),
                ..Verse::default()
            });
        }
    }

    fn label_font(&self) -> VerseFont {
        let label = &self.label;
        let style = (label.bold, label.italic);
        VerseFont {
            name: label.font.clone(),
            style: (style != (None, None))
                .then_some((style.0 == Some(true), style.1 == Some(true))),
            color: label.color,
            underline: label.underline,
            percent: self.label_percent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fonts::Resolved,
        format::Size,
        scene::{ContentVersion, Extent, PreparedCue, RendererCapabilities},
        slides::{self, Page, Slide},
    };

    fn slide(label: &str, text: &str) -> Slide {
        Slide {
            label: label.into(),
            text: text.into(),
            format: SlideFormat::default(),
            background: None,
            verse: None,
            elements: Default::default(),
        }
    }

    fn projection(slides: Vec<Slide>, pages: Vec<Option<Page>>) -> Projection {
        Projection {
            sections: Vec::new(),
            slides,
            pages,
        }
    }

    #[test]
    fn a_slide_comes_before_the_song_font_and_that_before_the_default_font() {
        let color = |n| Some([n; 3]);
        let fonts = OutputFonts {
            default: SlideFormat {
                color: color(1),
                italic: Some(true),
                bold: Some(true),
                ..SlideFormat::default()
            },
            song: SlideFormat {
                color: color(2),
                bold: Some(false),
                ..SlideFormat::default()
            },
            ..OutputFonts::default()
        };
        let mut own = slide("", "a");
        own.format.color = color(3);
        let mut song = projection(vec![own, slide("", "b")], vec![None, None]);
        fonts.dress(&mut song);
        let of = |at: usize| {
            let format = &song.slides[at].format;
            (format.color, format.bold, format.italic)
        };
        assert_eq!(of(0), (color(3), Some(false), Some(true)));
        assert_eq!(of(1), (color(2), Some(false), Some(true)));
    }

    #[test]
    fn a_label_is_above_the_first_page_of_a_part_with_words() {
        let page = |number| Some(Page { number, of: 2 });
        let long = "x".repeat(MAX_TEXT_BYTES - 3);
        let slides = vec![
            slide(" Verse 1 ", "a"),
            slide("Verse 1", "b"),
            slide("", "c"),
            slide("Tag", ""),
            slide("Tag", &long),
        ];
        let mut song = projection(slides, vec![page(1), page(2), None, None, None]);
        let mut fonts = OutputFonts::default();
        fonts.dress(&mut song);
        assert!(song.slides.iter().all(|slide| slide.verse.is_none()), "off");
        fonts.show_label = true;
        fonts.dress(&mut song);
        let shown = |slide: &Slide| {
            let verse = slide.verse.as_ref()?;
            verse.reference.as_ref().map(|label| label.text.clone())
        };
        let shown: Vec<_> = song.slides.iter().map(shown).collect();
        assert_eq!(shown, [Some("Verse 1".into()), None, None, None, None]);
        assert_eq!(song.slides[0].text, "a", "the words stay as they are");
    }

    fn cue(
        slide: &Slide,
        font: SlideFormat,
        resolve: impl Fn(&SlideFormat) -> Resolved,
    ) -> Option<PreparedCue> {
        let strip = slides::Footer {
            font,
            ..slides::Footer::plain("Signal Hymn\n(c) 2020")
        };
        slides::cue_with_footer(
            ContentVersion { id: 1, revision: 1 },
            slide,
            Some(&strip),
            &slide.faces(resolve),
            Extent {
                width: 1920,
                height: 1080,
            },
            RendererCapabilities {
                max_texture_dimension: 8192,
            },
            None,
            slides::color_background([0; 3]),
        )
        .ok()
    }

    fn labelled(mut slide: Slide) -> Slide {
        let fonts = OutputFonts {
            show_label: true,
            ..OutputFonts::default()
        };
        slide.format = SlideFormat::default().over(&slide.format);
        let mut song = projection(vec![slide], vec![None]);
        fonts.dress(&mut song);
        song.slides.remove(0)
    }

    #[test]
    fn a_label_never_keeps_the_words_off_the_screen() {
        for label in ["副歌", "Coro 🎤", "Verse\t1"] {
            let cue = cue(
                &labelled(slide(label, "Holy")),
                SlideFormat::default(),
                Resolved::bundled,
            );
            assert_eq!(cue.unwrap().text().unwrap().content(), "Holy", "{label:?}");
        }
    }

    #[test]
    fn a_label_its_font_cannot_write_is_in_that_of_the_words() {
        let fonts = crate::fonts::Fonts::new();
        let inter = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/inter");
        fonts.install_catalog(crate::fonts::Catalog::scan([inter.into()]));
        // Inter has this letter, and the bundled font does not.
        let mut words = slide("Vers \u{52f}", "Holy");
        words.format.font = Some("Inter".into());
        let mut words = labelled(words);
        words.verse.as_mut().unwrap().reference_font.name = Some("No Such Font".into());
        let cue = cue(&words, SlideFormat::default(), |f| fonts.resolve(f));
        let cue = cue.unwrap();
        assert_eq!(cue.text().unwrap().content(), "Vers \u{52f}\nHoly");
    }

    #[test]
    fn a_label_changes_neither_the_strip_nor_what_is_refused() {
        let words: Vec<_> = (0..12).map(|n| format!("line {n}")).collect();
        let of = |size| {
            let mut one = slide("Verse 1", &words.join("\n"));
            one.format.size = Some(Size::Fixed(size));
            let built = |slide| cue(&slide, SlideFormat::default(), Resolved::bundled);
            [built(one.clone()), built(labelled(one))]
        };
        for (size, shown) in [
            (40, Some(true)),
            (56, Some(true)),
            (62, Some(false)),
            (66, None),
        ] {
            let strips = of(size).map(|cue| cue.map(|cue| cue.footer().is_some()));
            assert_eq!(strips, [shown; 2], "{size}");
        }
    }

    #[test]
    fn a_strip_is_slanted_only_by_its_own_font() {
        let italic = SlideFormat {
            italic: Some(true),
            ..SlideFormat::default()
        };
        let bold = SlideFormat {
            bold: Some(true),
            ..SlideFormat::default()
        };
        let slanted = |words: &SlideFormat, font: &SlideFormat| {
            let mut one = slide("", "a");
            one.format = words.clone();
            let cue = cue(&one, font.clone(), Resolved::bundled).unwrap();
            cue.footer().unwrap().style().synth_italic
        };
        let none = SlideFormat::default();
        let all = [
            slanted(&italic, &none),
            slanted(&italic, &bold),
            slanted(&italic, &italic),
            slanted(&none, &italic),
        ];
        assert_eq!(all, [false, false, true, true]);
    }

    #[test]
    fn a_strip_without_words_is_white() {
        let mut one = slide("", "");
        one.format.color = Some([200, 0, 0]);
        let color = |font| {
            cue(&one, font, Resolved::bundled)
                .unwrap()
                .footer()
                .unwrap()
                .style()
                .color
        };
        assert_eq!(color(SlideFormat::default()), [255; 3]);
        let own = SlideFormat {
            color: Some([0, 9, 0]),
            ..SlideFormat::default()
        };
        assert_eq!(color(own), [0, 9, 0]);
    }
}
