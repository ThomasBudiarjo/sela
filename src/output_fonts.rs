//! Options › Main Output: Default Font, Song Font and "Show Verse/Chorus Label"
//! with its Label Font (M1-16a, EW8-OBS-056). What a slide or its theme says comes
//! first, then the Song Font, then the Default Font, then Sela's own look.
use crate::{
    capitals::{self, Capitals, Listed},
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
    /// Of songs only: no list changes the text of a Bible.
    pub listed: Listed,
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
            listed: Listed::default(),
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

    /// Gives the slides of a song what neither they nor their theme say, its
    /// capitals, and its labels where they begin: the further pages of a part have none, as the
    /// slides without a label in EasyWorship.
    pub fn dress(&self, song: &mut Projection) {
        let base = self.song.over(&self.default);
        let listed = self.listed.wanted();
        for (slide, page) in song.slides.iter_mut().zip(&song.pages) {
            slide.format = slide.format.over(&base);
            if slide.format.capitals.is_some() || !listed.is_empty() {
                let text = capitals::write(&slide.text, slide.format.capitals, &listed);
                // Some capitals are longer, such as SS: too long is as written.
                if text.len() <= MAX_TEXT_BYTES && text != slide.text {
                    slide.text = text;
                    if !slide.format.in_capitals() {
                        // The listed words make a line wider too.
                        slide.format.capitals = Some(Capitals::Lines);
                    }
                }
            }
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
        format::{Join, LineEdge, LinePlace, Outline, Size},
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
    fn a_song_is_shown_in_the_capitals_that_come_first() {
        let mut fonts = OutputFonts::default();
        fonts.default.capitals = Some(Capitals::Words);
        fonts.listed.words = Listed::parse("lord");
        let long = "\u{390}".repeat(MAX_TEXT_BYTES / 2);
        let shown = |fonts: &OutputFonts, text: &str| {
            let mut song = projection(vec![slide("verse 1", text)], vec![None]);
            fonts.dress(&mut song);
            let slide = song.slides.remove(0);
            (slide.text, slide.label)
        };
        let of = |fonts: &OutputFonts| shown(fonts, "my lord\nsings").0;
        assert_eq!(of(&fonts), "MY LORD\nSINGS");
        assert_eq!(shown(&fonts, "a").1, "verse 1", "the label is as written");
        assert_eq!(shown(&fonts, &long).0, long, "what fits is not made longer");
        fonts.song.capitals = Some(Capitals::AsWritten);
        assert_eq!(of(&fonts), "my lord\nsings");
        let plain = fonts.stamp();
        fonts.listed.on = true;
        assert_eq!(of(&fonts), "my Lord\nsings");
        assert_ne!(fonts.stamp(), plain);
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

    #[test]
    fn a_strip_is_as_clear_as_the_words_unless_its_font_says() {
        let opacity = |words: &str, own| {
            let mut one = slide("", words);
            one.format.opacity = Some(40);
            let font = SlideFormat {
                opacity: own,
                ..SlideFormat::default()
            };
            let cue = cue(&one, font, Resolved::bundled).unwrap();
            cue.footer().unwrap().style().opacity
        };
        assert_eq!(opacity("a", None), 40);
        assert_eq!(opacity("a", Some(100)), 100);
        assert_eq!(opacity("", None), 100, "there are no words");
        assert_eq!(opacity("", Some(70)), 70);
    }

    /// An outline as wide as the letters of the strip would leave nothing of them.
    #[test]
    fn an_inner_outline_is_around_the_letters_of_the_strip() {
        let mut one = slide("", "Holy");
        let drawn = |slide: &Slide| {
            let cue = cue(slide, SlideFormat::default(), Resolved::bundled).unwrap();
            crate::text::layers(&cue).unwrap()
        };
        let plain = drawn(&one);
        one.format.outline = Some(Outline {
            enabled: true,
            color: [0; 3],
            size: 20,
            opacity: 100,
            edge: LineEdge {
                place: LinePlace::Inner,
                join: Join::Miter,
            },
        });
        let inner = drawn(&one);
        // The last lines of the screen have the strip only.
        let strip = 1920 * 950..;
        let ink = |mask: &[u8]| mask.iter().filter(|a| **a > 128).count();
        assert!(ink(&plain.fill[strip.clone()]) > 500);
        assert_eq!(inner.fill[strip.clone()], plain.fill[strip.clone()]);
        assert!(ink(&inner.outline[strip.clone()]) > 2 * ink(&inner.fill[strip.clone()]));
        assert!(ink(&inner.fill[..strip.start]) < ink(&plain.fill[..strip.start]));
    }

    fn in_capitals(mut slide: Slide, size: u16) -> Slide {
        slide.format.size = Some(Size::Fixed(size));
        let mut fonts = OutputFonts::default();
        fonts.song.capitals = Some(Capitals::Words);
        let mut song = projection(vec![slide], vec![None]);
        fonts.dress(&mut song);
        song.slides.remove(0)
    }

    #[test]
    fn capitals_make_a_fixed_size_smaller_and_refuse_nothing() {
        let line = "amazing grace how sweet the sound that saved a wretch";
        let built = |slide| cue(&slide, SlideFormat::default(), Resolved::bundled);
        let shown = built(in_capitals(slide("", line), 60)).expect("shown as written at 60");
        assert!((40..60).contains(&shown.text().unwrap().font_size()));
        assert!(shown.footer().is_some(), "the strip is not in the way");
        assert_eq!(
            built(in_capitals(slide("", "one"), 60))
                .unwrap()
                .text()
                .unwrap()
                .font_size(),
            60
        );
        // Nor do listed words, at the largest size that fits as written.
        let mut fonts = OutputFonts::default();
        fonts.listed.on = true;
        fonts.listed.words = Listed::parse("sweet the that");
        let fixed = |size| {
            let mut one = slide("", line);
            one.format.size = Some(Size::Fixed(size));
            one
        };
        let most = (40..80).rev().find(|size| built(fixed(*size)).is_some());
        let mut song = projection(vec![fixed(most.unwrap())], vec![None]);
        fonts.dress(&mut song);
        assert!(built(song.slides.remove(0)).is_some());
        // Too many lines are refused as before.
        let many = ["a"; 12].join("\n");
        assert!(built(in_capitals(slide("", &many), 66)).is_none());
    }

    #[test]
    fn a_font_without_a_capital_keeps_no_slide_off_the_screen() {
        let fonts = crate::fonts::Fonts::new();
        let inter = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts/inter");
        fonts.install_catalog(crate::fonts::Catalog::scan([inter]));
        let format = SlideFormat {
            font: Some("Inter".into()),
            ..SlideFormat::default()
        };
        let face = fonts.resolve(&format);
        assert!(face.warning().is_none());
        let upper = |c: char| c.to_uppercase().collect::<String>();
        let mut letters = ('\u{e0}'..'\u{2000}').filter(|c| {
            face.writes(&c.to_string())
                && !face.writes(&upper(*c))
                && Resolved::bundled(&format).writes(&upper(*c))
        });
        let mut one = slide("", &format!("a{}", letters.next().expect("one of them")));
        one.format = format;
        let built = |slide: &Slide| {
            cue(slide, SlideFormat::default(), |f: &SlideFormat| {
                fonts.resolve(f)
            })
            .is_some()
        };
        assert!(built(&one), "as written");
        let one = in_capitals(one, 60);
        assert!(built(&one), "{}", one.text);
    }
}
