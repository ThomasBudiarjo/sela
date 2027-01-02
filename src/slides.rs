//! Provisional song-to-slide projection and text cue construction. No GPUI types.
//! One slide per section occurrence of the chosen arrangement (default: the
//! first), else per stored section. A section whose text overflows the
//! minimum font size becomes several slides (`paginate`). Themes are not
//! implemented.
use crate::{
    arrangement::{SectionId, Variant, VariantId},
    background::{self, Background, Fill},
    element::{Elements, Pictures, paint},
    fonts::Resolved,
    format::{Align, MAX_OPACITY, Shadow, Size, SlideFormat, VAlign},
    scene::{
        ContentVersion, Extent, Insets, MAX_SCENE_BYTES, Marks, OutlineStyle, OwnedText, Part,
        PartFace, PartFaces, PartLook, PrepareError, PreparedBackground, PreparedCue,
        RendererCapabilities, ShadowStyle, Side, TextStyle,
    },
    storage::{Section, Song, Version},
};
use std::{
    borrow::Cow,
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

/// Reference canvas for point-valued formats (fixed size, outline size, shadow
/// offset and blur): values are defined at 1080 lines and scale with the
/// output height (Sela's rule, not observed EasyWorship behavior).
pub const REFERENCE_HEIGHT: u32 = 1080;
/// Renderer text inset on each side when a slide has no margins; the
/// audience preparer lays text out with `lyrics_box` from the same value.
pub const INSET: u32 = 32;
const SLIDE_BITS: u32 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slide {
    pub label: String,
    pub text: String,
    pub format: SlideFormat,
    /// Resolved background: the section's own, else the song master; `None`
    /// is black.
    pub background: Option<Background>,
    /// What a slide of Bible verses shows besides its words.
    pub verse: Option<Verse>,
    pub elements: Elements,
}

impl Slide {
    /// It shows Bible verses. The label of a song above its words is a reference
    /// too (`OutputFonts::dress`), beside the words.
    pub fn is_scripture(&self) -> bool {
        let verse = self.verse.as_ref();
        verse.is_some_and(|verse| {
            let reference = verse.reference.as_ref();
            reference.is_none_or(|r| r.side != Side::Words)
        })
    }

    /// Its long lines are broken where the box ends (EW "Word Wrapping"). Verses come
    /// with their lines (`scripture::passage`).
    fn wraps(&self) -> bool {
        self.format.wrap == Some(true) && !self.is_scripture()
    }

    /// Its words, for lists, the stage and a screen reader. On a slide of a
    /// presentation they are in its text boxes (M4-01b).
    pub fn said(&self) -> Cow<'_, str> {
        self.elements.said(&self.text)
    }
}

/// A slide of Bible verses (M4-04a), or one of a song with its label as the
/// reference (M1-16a). The reference is not part of the slide's
/// text, so lists, the stage and a screen reader have the words alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verse {
    /// The verse numbers in the slide's text, as byte ranges.
    pub numbers: Vec<Range<usize>>,
    pub reference: Option<Reference>,
    pub number_font: VerseFont,
    pub reference_font: VerseFont,
}

impl Verse {
    /// The reference, when the slide has one to show.
    fn shown(&self) -> Option<&Reference> {
        let reference = self.reference.as_ref();
        reference.filter(|r| r.shown && !r.text.is_empty())
    }
}

/// A font of Options › Scripture. What is not set follows the words of the
/// slide; for the words themselves their theme comes first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerseFont {
    pub name: Option<String>,
    /// Bold, and italic.
    pub style: Option<(bool, bool)>,
    pub color: Option<[u8; 3]>,
    /// Only a label has a choice of its own.
    pub underline: Option<bool>,
    /// Of the words' size. The words have their size from the theme or the box.
    pub percent: u8,
}

impl Default for VerseFont {
    fn default() -> Self {
        Self {
            name: None,
            style: None,
            color: None,
            underline: None,
            percent: PartLook::PERCENT,
        }
    }
}

impl VerseFont {
    pub fn format(&self) -> SlideFormat {
        SlideFormat {
            font: self.name.clone(),
            bold: self.style.map(|(bold, _)| bold),
            italic: self.style.map(|(_, italic)| italic),
            color: self.color,
            ..SlideFormat::default()
        }
    }

    fn look(&self) -> PartLook {
        PartLook {
            percent: self.percent,
            color: self.color,
            underline: self.underline,
        }
    }
}

impl Slide {
    /// How `part` is written; `None` when the slide does not show it.
    pub fn part_format(&self, part: Part) -> Option<SlideFormat> {
        let own = match (part, self.verse.as_ref()) {
            (Part::Words, _) => return Some(self.format.clone()),
            (Part::Number, Some(verse)) if !verse.numbers.is_empty() => &verse.number_font,
            (Part::Reference, Some(verse)) if verse.shown().is_some() => &verse.reference_font,
            _ => return None,
        };
        Some(own.format().over(&self.format))
    }

    /// The faces of the slide, each looked for with `resolve`. A font for the
    /// numbers or the reference that cannot write them is not used: it would
    /// keep the whole slide off the screen.
    pub fn faces(&self, resolve: impl Fn(&SlideFormat) -> Resolved) -> Resolved {
        let face = |f: &SlideFormat| (f.font.clone(), f.bold, f.italic);
        let mut words = resolve(&self.format);
        // It may have the letters and not their capitals.
        if self.format.in_capitals() {
            words = words.covering(&self.text, &self.format);
        }
        let own = |part| {
            let format = self.part_format(part)?;
            let verse = self.verse.as_ref()?;
            let text = match part {
                Part::Reference => verse.shown()?.text.clone(),
                _ => {
                    let numbers = verse.numbers.iter();
                    numbers.filter_map(|n| self.text.get(n.clone())).collect()
                }
            };
            let same = face(&format) == face(&self.format);
            let found = if same {
                words.clone()
            } else {
                resolve(&format)
            };
            let found = found.covering(&text, &format);
            if !found.writes(&text) && words.writes(&text) {
                return None;
            }
            (!same || found.lacks_letters()).then_some(found)
        };
        let (number, reference) = (own(Part::Number), own(Part::Reference));
        let boxes = self.elements.list.iter().map(|element| {
            let own = resolve(&element.format);
            own.covering(&element.words, &element.format)
        });
        let boxes = boxes.collect();
        words.with_parts(number, reference).with_boxes(boxes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub text: String,
    /// Above the words instead of below them.
    pub before: bool,
    pub side: Side,
    /// An empty line between it and the words.
    pub spaced: bool,
    /// The words are hidden.
    pub only: bool,
    /// The slide's theme shows it.
    pub shown: bool,
}

/// How far a verse number is raised, in the words' size: its top stays level
/// with the capitals, so one as large as the words is not raised.
pub fn number_raise(scale: f32) -> f32 {
    (1. - scale) * 0.8
}

/// How far an indented reference stays off the right edge of a text box.
pub fn reference_indent(width: u32) -> u32 {
    width / 16
}

/// The text of a slide as the audience gets it, with its marks. `words` are those
/// of the slide, broken into lines (`broken`).
///
/// A label that cannot be written is left out: the words would be missing too.
fn composed<'a>(slide: &'a Slide, words: &'a str, resolved: &Resolved) -> (Cow<'a, str>, Marks) {
    let Some(verse) = &slide.verse else {
        return (Cow::Borrowed(words), Marks::default());
    };
    let mut marks = Marks {
        numbers: verse.numbers.clone(),
        number_look: verse.number_font.look(),
        reference_look: verse.reference_font.look(),
        ..Marks::default()
    };
    let written = |reference: &&Reference| {
        reference.side != Side::Words || resolved.part(Part::Reference).writes(&reference.text)
    };
    let Some(reference) = verse.shown().filter(written) else {
        return (Cow::Borrowed(words), marks);
    };
    marks.side = reference.side;
    if reference.only || words.is_empty() {
        marks.numbers.clear();
        marks.reference = Some(0..reference.text.len());
        return (Cow::Borrowed(&reference.text), marks);
    }
    // The empty line has the reference's height: it belongs to its range.
    let gap = if reference.spaced { "\n" } else { "" };
    let content = if reference.before {
        let line = format!("{}{gap}", reference.text);
        let moved = line.len() + 1;
        for number in &mut marks.numbers {
            *number = number.start + moved..number.end + moved;
        }
        marks.reference = Some(0..line.len());
        format!("{line}\n{words}")
    } else {
        let start = words.len() + 1;
        let content = format!("{words}\n{gap}{}", reference.text);
        marks.reference = Some(start..content.len());
        content
    };
    (Cow::Owned(content), marks)
}

/// Text sizing across one item's slides. Auto slides are always resized to fit
/// ("Resize text to fit element"); `Normalized` also uses the smallest fitted
/// size for every Auto slide. Fixed-size slides keep their size and never
/// shrink the others. EasyWorship's default is unobserved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sizing {
    #[default]
    PerSlide,
    Normalized,
}

/// One audience slide of a section that was split because its text does not
/// fit at the minimum font size: page `number` of `of` (both 1-based).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    pub number: u16,
    pub of: u16,
}

/// A song's audience slides plus, per slide, its page when the section was
/// split and the section it shows. All of them always have the same length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Projection {
    pub slides: Vec<Slide>,
    pub pages: Vec<Option<Page>>,
    pub sections: Vec<SectionId>,
}

/// Minimum font size, in 1080-line reference pixels, a paginated slide may
/// need. Pagination uses the reference canvas rather than the output size, so
/// breaks are identical for every output and in the editor preview.
const MIN_FONT: f32 = 48.;
/// Lines that fit the reference text area at `MIN_FONT`.
pub const PAGE_LINES: usize = {
    let area = (REFERENCE_HEIGHT - 2 * INSET) as f32;
    (area / (MIN_FONT * LINE_HEIGHT)) as usize
};
/// Per-page byte budget, under the audience preparer's text limit.
const PAGE_BYTES: usize = MAX_TEXT_BYTES - 96;

/// Splits slide text that does not fit at the minimum font size into pages:
/// whole lines, balanced so no page is a one-line orphan. A single line over
/// the byte budget is cut at grapheme cluster boundaries, so a base letter
/// never loses its combining marks. Pure and deterministic: the same text
/// always gives the same pages.
pub fn paginate(text: &str) -> Vec<String> {
    use unicode_segmentation::UnicodeSegmentation;
    let mut lines: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        if line.len() <= PAGE_BYTES {
            lines.push(line);
            continue;
        }
        let mut start = 0;
        let mut end = 0;
        for (offset, cluster) in line.grapheme_indices(true) {
            if offset + cluster.len() - start > PAGE_BYTES && end > start {
                lines.push(&line[start..end]);
                start = end;
            }
            end = offset + cluster.len();
        }
        lines.push(&line[start..]);
    }
    let mut pages = lines.len().div_ceil(PAGE_LINES).max(1);
    loop {
        let (base, extra) = (lines.len() / pages, lines.len() % pages);
        let mut out = Vec::with_capacity(pages);
        let mut at = 0;
        for page in 0..pages {
            let take = base + usize::from(page < extra);
            out.push(lines[at..at + take].join("\n"));
            at += take;
        }
        if pages >= lines.len().max(1) || out.iter().all(|p| p.len() <= PAGE_BYTES) {
            return out
                .into_iter()
                .map(|page| page.trim_matches('\n').to_owned())
                .collect();
        }
        pages += 1;
    }
}

/// The arrangement `chosen` names when the song has it, else the first one.
pub fn variant_of(song: &Song, chosen: Option<VariantId>) -> Option<&Variant> {
    chosen
        .and_then(|id| song.variants.iter().find(|v| v.id == id))
        .or_else(|| song.variants.first())
}

/// The slides of the first arrangement.
pub fn slides(song: &Song) -> Vec<Slide> {
    project(song, None).slides
}

/// The chosen arrangement's order if it has occurrences and all of them
/// resolve; otherwise stored section order, so no lyrics are hidden.
fn ordered(song: &Song, chosen: Option<VariantId>) -> Vec<&Section> {
    let ordered = variant_of(song, chosen).and_then(|variant| {
        variant
            .occurrences
            .iter()
            .map(|o| song.sections.iter().find(|s| s.id == o.section))
            .collect::<Option<Vec<_>>>()
            .filter(|sections| !sections.is_empty())
    });
    ordered.unwrap_or_else(|| song.sections.iter().collect())
}

/// The song's slides, in the order of its `chosen` arrangement. A section that
/// overflows the minimum font size becomes consecutive pages.
pub fn project(song: &Song, chosen: Option<VariantId>) -> Projection {
    let mut out = Projection {
        slides: Vec::new(),
        pages: Vec::new(),
        sections: Vec::new(),
    };
    let song = &*song.laid_out();
    for section in ordered(song, chosen) {
        let split = section_pages(section, song.master.as_ref());
        let of = u16::try_from(split.len()).unwrap_or(u16::MAX);
        for (index, slide) in split.into_iter().enumerate() {
            out.slides.push(slide);
            out.sections.push(section.id);
            out.pages.push((of > 1).then(|| Page {
                number: u16::try_from(index + 1).unwrap_or(u16::MAX),
                of,
            }));
        }
    }
    out
}

/// The audience slides of one section: its `section_slide`, split into pages
/// when that text overflows. The editor preview and its split badge use this
/// too, so they always match the audience.
pub fn section_pages(section: &Section, master: Option<&Background>) -> Vec<Slide> {
    let slide = section_slide(section, master);
    let pages = paginate(&slide.text);
    if pages.len() < 2 {
        return vec![slide];
    }
    pages
        .into_iter()
        .map(|text| Slide {
            text,
            ..slide.clone()
        })
        .collect()
}

/// One section's slide: trailing spaces and surrounding blank lines dropped.
pub fn section_slide(section: &Section, master: Option<&Background>) -> Slide {
    let mut background = background::resolve(section.background.as_ref(), master).cloned();
    let mut elements = section.elements.clone();
    let repeats = section.format.timing.and_then(|timing| timing.repeats());
    if let Some(repeats) = repeats {
        // A video beside the words may go on when the slide ends by itself.
        let beside = elements.fills_mut().filter(|_| repeats);
        for fill in background.iter_mut().chain(beside) {
            if let Fill::Video { repeat, .. } = &mut fill.fill {
                *repeat = repeats;
            }
        }
    }
    Slide {
        background,
        verse: None,
        elements,
        label: section.label.clone(),
        text: section
            .lyrics
            .lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            .trim_matches('\n')
            .to_owned(),
        format: section.format.clone(),
    }
}

/// The size cap `cue` should use for Auto slides of this item, if any.
/// `resolved` must be parallel to `slides`; Fixed-size slides are excluded
/// because their size does not come from the fit.
pub fn size_cap(
    slides: &[Slide],
    resolved: &[Resolved],
    extent: Extent,
    sizing: Sizing,
) -> Option<u16> {
    size_cap_with_footer(slides, resolved, extent, sizing, None)
}

/// A copyright strip (`CopyrightStrip::text`) and its font.
#[derive(Clone)]
pub struct Footer<'a> {
    pub text: &'a str,
    pub font: SlideFormat,
    /// Looks for a face, when the font has one of its own.
    pub resolve: &'a dyn Fn(&SlideFormat) -> Resolved,
}

impl<'a> Footer<'a> {
    /// In the font of the words.
    pub fn plain(text: &'a str) -> Self {
        Self {
            text,
            font: SlideFormat::default(),
            resolve: &Resolved::bundled,
        }
    }

    /// Its face and style under words of `format` in `resolved`. A font that
    /// lacks a letter of it is not used: the strip would be missing.
    fn face(&self, format: &SlideFormat, resolved: &Resolved) -> (Resolved, TextStyle) {
        let words = SlideFormat {
            font: format.font.clone(),
            bold: format.bold,
            color: format.color,
            opacity: format.opacity,
            ..SlideFormat::default()
        };
        let own = SlideFormat {
            outline: None,
            shadow: None,
            valign: Some(VAlign::Bottom),
            ..self.font.over(&words)
        };
        let same = (&own.font, own.bold, own.italic) == (&words.font, words.bold, None);
        if same {
            let style = TextStyle {
                italic: false,
                synth_bold: false,
                synth_italic: false,
                ..style_of(&own, resolved)
            };
            return (resolved.clone(), style);
        }
        let face = (self.resolve)(&own).covering(self.text, &own);
        let style = style_of(&own, &face);
        (face, style)
    }
}

/// `size_cap` for slides that each carry the copyright strip `footer`, whose
/// height the text area gives up (see `cue_with_footer`).
pub fn size_cap_with_footer(
    slides: &[Slide],
    resolved: &[Resolved],
    extent: Extent,
    sizing: Sizing,
    footer: Option<&Footer>,
) -> Option<u16> {
    match sizing {
        Sizing::PerSlide => None,
        Sizing::Normalized => slides
            .iter()
            .zip(resolved)
            .filter(|(s, _)| !matches!(s.format.size, Some(Size::Fixed(_))))
            .filter_map(|(s, r)| {
                let strip = footer.and_then(|f| footer_plan(f, &s.format, r, extent));
                fit_slide(s, r, slide_box(&s.format, extent, strip.as_ref())?)
            })
            .min(),
    }
}

/// The copyright strip's font size, as a share of the output height.
const FOOTER_EM: f32 = 0.032;
/// Below this output height the strip is not drawn: it would leave no room.
const FOOTER_MIN_HEIGHT: u32 = 360;
/// The largest size a Copyright Font may have, at 1080 lines.
pub const MAX_FOOTER_SIZE: u16 = 72;
/// "Title - Author" and the copyright, plus an optional licensing line.
const FOOTER_LINES: std::ops::RangeInclusive<usize> = 2..=3;
/// Longest License Info text kept (Options › Main Output › Song).
pub const MAX_LICENSE_INFO: usize = 256;
/// Pixel height of `lines` lines of strip text at `size`; the audience raster
/// and the cue reserve the same box.
pub fn footer_height(lines: usize, size: u16) -> u32 {
    (lines as f32 * f32::from(size) * LINE_HEIGHT).ceil() as u32 + 2
}

/// The strip text of a song with the default options, or `None` for a song
/// without copyright text; see `CopyrightStrip`.
pub fn copyright_strip(song: &Song) -> Option<String> {
    CopyrightStrip::of(song).map(|strip| strip.text(&CopyrightOptions::default()))
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Options › Main Output › Song › Copyright Info (EW8-OBS-055, EW8-OBS-056):
/// "Display Copyright Information" (on), "Show on first displayed slide only"
/// (off), the License Info box (empty) and the Copyright Font, with EW's observed
/// defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyrightOptions {
    pub display: bool,
    /// UNOBSERVED best guess: "first displayed slide" is the item's first
    /// slide in presentation order (slide 1 of the chosen arrangement), not
    /// whichever slide happens to go live first.
    pub first_slide_only: bool,
    /// One line, at most `MAX_LICENSE_INFO` bytes; see `CopyrightStrip::text`.
    pub license_info: String,
    /// What it does not say is as the words of the slide are.
    pub font: SlideFormat,
}

impl Default for CopyrightOptions {
    fn default() -> Self {
        Self {
            display: true,
            first_slide_only: false,
            license_info: String::new(),
            font: SlideFormat::default(),
        }
    }
}

impl CopyrightOptions {
    /// Whether slide `index` of an item draws the strip.
    pub fn shown_on(&self, index: usize) -> bool {
        self.display && (!self.first_slide_only || index == 0)
    }

    /// License Info as stored: one line without control characters,
    /// trimmed, at most `MAX_LICENSE_INFO` bytes on a character boundary.
    pub fn clean_license(text: &str) -> String {
        let mut line = one_line(&text.replace(char::is_control, " "));
        if line.len() > MAX_LICENSE_INFO {
            let mut end = MAX_LICENSE_INFO;
            while !line.is_char_boundary(end) {
                end -= 1;
            }
            line.truncate(end);
            line = line.trim_end().to_owned();
        }
        line
    }
}

/// What a song contributes to its copyright strip (EW8-OBS-063): "Title -
/// Author" over the Copyright line. Administrator is not drawn (unobserved).
/// Line breaks inside a field become spaces so each part is one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyrightStrip {
    first: String,
    copyright: String,
    song_number: String,
}

impl CopyrightStrip {
    /// `None` for a song without copyright text: it shows no strip.
    pub fn of(song: &Song) -> Option<Self> {
        let copyright = one_line(&song.copyright);
        if copyright.is_empty() {
            return None;
        }
        let (title, authors) = (one_line(&song.title), one_line(&song.authors));
        let first = if authors.is_empty() {
            title
        } else {
            format!("{title} - {authors}")
        };
        Some(Self {
            first,
            copyright,
            song_number: one_line(&song.song_number),
        })
    }

    /// The strip text under `options`. A non-empty License Info adds a third
    /// line, "CCLI Song # N · License Info" ("CCLI Song # N · " only when the
    /// song has a Song Number). UNOBSERVED best guess (EW8-OBS-063).
    pub fn text(&self, options: &CopyrightOptions) -> String {
        let license = CopyrightOptions::clean_license(&options.license_info);
        let mut text = format!("{}\n{}", self.first, self.copyright);
        if !license.is_empty() {
            text.push('\n');
            if !self.song_number.is_empty() {
                text.push_str(&format!("CCLI Song # {} \u{b7} ", self.song_number));
            }
            text.push_str(&license);
        }
        text
    }
}

/// A strip as it is drawn.
struct Strip {
    size: u16,
    height: u32,
    text: String,
    face: Resolved,
    style: TextStyle,
}

/// The strip as drawn, or `None` when it
/// cannot be drawn (small output, a glyph the face lacks, too much text).
///
/// The size fits "Title - Author" and the copyright line to the width. A
/// licensing (third) line never shrinks them: one wider than the strip is
/// cut at a character boundary and ends in an ellipsis, and dropped when not
/// even that fits. UNOBSERVED best guess (PP-SB-11): how EW lays out a
/// License Info longer than the output width.
fn footer_plan(
    footer: &Footer,
    format: &SlideFormat,
    resolved: &Resolved,
    extent: Extent,
) -> Option<Strip> {
    let text = footer.text;
    let lines: Vec<&str> = text.lines().collect();
    if extent.height < FOOTER_MIN_HEIGHT
        || text.len() > MAX_TEXT_BYTES
        || !FOOTER_LINES.contains(&lines.len())
    {
        return None;
    }
    let width = extent.width.checked_sub(2 * INSET).filter(|w| *w > 0)? as f32;
    let (own, style) = footer.face(format, resolved);
    let face = ttf_parser::Face::parse(own.face().bytes(), own.face().index()).ok()?;
    let em = f32::from(face.units_per_em());
    let bold = if style.synth_bold { SYNTH_BOLD_EM } else { 0. };
    let slant = if style.synth_italic {
        SYNTH_ITALIC_EM
    } else {
        0.
    };
    let advance = |c: char| -> Option<f32> {
        Some(f32::from(face.glyph_hor_advance(face.glyph_index(c)?).unwrap_or(0)) / em)
    };
    let measure = |line: &str| -> Option<f32> {
        let letters: Option<f32> = line.chars().map(advance).sum();
        Some(letters? + bold + slant)
    };
    let mut widest: f32 = 0.;
    for line in &lines[..2] {
        widest = widest.max(measure(line)?);
    }
    let share = match footer.font.size {
        Some(Size::Fixed(size)) => f32::from(size.min(MAX_FOOTER_SIZE)) / REFERENCE_HEIGHT as f32,
        _ => FOOTER_EM,
    };
    let target = (extent.height as f32 * share).round().max(10.);
    let size = (width / (widest * 1.05).max(f32::EPSILON))
        .min(target)
        .floor();
    if size < 8. {
        return None;
    }
    let room = width / (size * 1.05);
    let mut drawn = format!("{}\n{}", lines[0], lines[1]);
    if let Some(license) = lines.get(2) {
        let fitted = if measure(license)? <= room {
            Some((*license).to_owned())
        } else {
            let ellipsis = if advance('\u{2026}').is_some() {
                "\u{2026}"
            } else {
                "..."
            };
            let mut used = measure(ellipsis)?;
            let mut cut = String::new();
            for c in license.chars() {
                used += advance(c)?;
                if used > room {
                    break;
                }
                cut.push(c);
            }
            let cut = cut.trim_end();
            (!cut.is_empty()).then(|| format!("{cut}{ellipsis}"))
        };
        if let Some(line) = fitted {
            drawn.push('\n');
            drawn.push_str(&line);
        }
    }
    let lines = drawn.lines().count();
    Some(Strip {
        size: size as u16,
        height: footer_height(lines, size as u16),
        text: drawn,
        face: own,
        style,
    })
}

/// Where the lyrics are laid out, in output pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextBox {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A format's margins (1080-reference px) scaled to `extent`'s height, like
/// the other point-valued format fields; `None` keeps the fixed inset.
pub fn insets(format: &SlideFormat, extent: Extent) -> Option<Insets> {
    let margins = format.margins?;
    let scale =
        |v: u16| (f32::from(v) * extent.height as f32 / REFERENCE_HEIGHT as f32).round() as u32;
    Some(Insets {
        left: scale(margins.left),
        right: scale(margins.right),
        top: scale(margins.top),
        bottom: scale(margins.bottom),
    })
}

/// The lyrics box: the canvas inside `insets` (the fixed `INSET` when
/// `None`), ending above a copyright strip `footer` px tall, which keeps the
/// fixed inset box's bottom (`footer_plan`). The cue fit and the audience
/// raster both use this, so the fitted size is the drawn size. `None` when no
/// room is left or the box exceeds the renderer's text area.
pub fn lyrics_box(extent: Extent, insets: Option<Insets>, footer: u32) -> Option<TextBox> {
    let insets = insets.unwrap_or(Insets::uniform(INSET));
    let right = extent.width.checked_sub(insets.right)?;
    let mut bottom = extent.height.checked_sub(insets.bottom)?;
    if footer > 0 {
        bottom = bottom.min(extent.height.checked_sub(INSET + footer)?);
    }
    let width = right.checked_sub(insets.left)?;
    let height = bottom.checked_sub(insets.top)?;
    let side = 1..=MAX_TEXT_AREA;
    (side.contains(&width) && side.contains(&height)).then_some(TextBox {
        x: insets.left,
        y: insets.top,
        width,
        height,
    })
}

/// The lyrics box of one slide at `extent` with the planned strip, if any.
fn slide_box(format: &SlideFormat, extent: Extent, strip: Option<&Strip>) -> Option<TextBox> {
    lyrics_box(
        extent,
        insets(format, extent),
        strip.map_or(0, |strip| strip.height),
    )
}

/// The box a slide of Bible verses is laid out in, counted at 1080 lines as the
/// sizes of words are.
pub fn verse_room(format: &SlideFormat, output: Extent) -> crate::scripture::passage::Room {
    let counted = |side: u32| side * REFERENCE_HEIGHT / output.height;
    let room = slide_box(format, output, None);
    let (width, height) = room.map_or((1856, 1016), |room| {
        (counted(room.width), counted(room.height))
    });
    let fixed = match format.size {
        Some(Size::Fixed(size)) => Some(size),
        _ => None,
    };
    crate::scripture::passage::Room {
        width,
        height,
        fixed,
        bold: format.bold == Some(true),
        italic: format.italic == Some(true),
    }
}

/// Identity of slide `index` of one immutable song revision.
pub fn slide_version(song: Version, index: usize) -> Option<ContentVersion> {
    let revision = u64::try_from(song.revision).ok().filter(|r| *r > 0)?;
    let index = u64::try_from(index).ok().filter(|i| *i < 1 << SLIDE_BITS)?;
    Some(ContentVersion {
        id: u128::from_le_bytes(song.id.0),
        revision: revision.checked_mul(1 << SLIDE_BITS)? | index,
    })
}

/// Inverse of `slide_version` for the same song revision.
pub fn slide_index(song: Version, version: ContentVersion) -> Option<usize> {
    let index = (version.revision & ((1 << SLIDE_BITS) - 1)) as usize;
    (slide_version(song, index)? == version).then_some(index)
}

/// The slide's formatted text over a prepared background: the resolved face,
/// a fitted or fixed size, and the style `fit_size` keeps inside the inset.
/// `resolved` must come from the same `SlideFormat` (bundled resolution for
/// the default look, `fonts::Fonts` for an installed family). An image
/// background must already be fitted to `extent` (`background::fit`) so the
/// renderer composites it 1:1.
pub fn cue(
    version: ContentVersion,
    slide: &Slide,
    resolved: &Resolved,
    extent: Extent,
    caps: RendererCapabilities,
    cap: Option<u16>,
    background: PreparedBackground,
) -> Result<PreparedCue, PrepareError> {
    let cue = cue_with_footer(
        version, slide, None, resolved, extent, caps, cap, background,
    )?;
    let none = Pictures::default();
    let go = AtomicBool::new(false);
    let cue = with_elements(cue, slide, resolved, &none, &paint::Play::Still, &go);
    cue.map(|(cue, _)| cue)
}

/// `cue` with the elements of its slide, drawn here unless `cancel` is set, and
/// the files among them that cannot be shown. Reads those of pictures, and that
/// of a video which stands still.
pub fn with_elements(
    cue: PreparedCue,
    slide: &Slide,
    resolved: &Resolved,
    pictures: &Pictures,
    play: &paint::Play,
    cancel: &AtomicBool,
) -> Result<(PreparedCue, paint::Missing), PrepareError> {
    if slide.elements.is_empty() {
        return Ok((cue, Vec::new()));
    }
    let room = MAX_SCENE_BYTES - cue.resource_bytes();
    let output = cue.extent();
    let drawn = paint::sheets(
        &slide.elements,
        resolved,
        pictures,
        play,
        output,
        room,
        cancel,
    );
    if cancel.load(Ordering::Acquire) {
        return Err(PrepareError::Cancelled);
    }
    Ok((cue.with_sheets(drawn.sheets, drawn.film)?, drawn.missing))
}

/// The words of `cue`, still without elements, plus the copyright strip `footer` (`copyright_strip`) drawn centred
/// at the bottom of the text area. The lyrics are fitted above the strip and
/// never reach it: a Fixed size that fits only without the strip drops the
/// strip, like a strip that cannot be drawn at all (see `footer_plan`),
/// instead of failing the cue.
#[allow(clippy::too_many_arguments)]
pub fn cue_with_footer(
    version: ContentVersion,
    slide: &Slide,
    footer: Option<&Footer>,
    resolved: &Resolved,
    extent: Extent,
    caps: RendererCapabilities,
    cap: Option<u16>,
    background: PreparedBackground,
) -> Result<PreparedCue, PrepareError> {
    if let PreparedBackground::Image { extent: image, .. } = &background
        && *image != extent
    {
        return Err(PrepareError::InvalidImage);
    }
    let mut strip = footer.and_then(|f| footer_plan(f, &slide.format, resolved, extent));
    let text = if composed(slide, &slide.text, resolved).0.is_empty() {
        None
    } else {
        // The strip takes height only.
        let width = slide_box(&slide.format, extent, None).map_or(0, |room| room.width);
        // A Fixed size that would not fit is refused like other unshowable
        // text; the raster still checks the shaped glyphs exactly.
        let (size, words) = match slide.format.size {
            Some(Size::Fixed(fixed)) => {
                let scaled = (f32::from(fixed) * extent.height as f32 / REFERENCE_HEIGHT as f32)
                    .round()
                    .max(1.) as u16;
                let words = broken(slide, resolved, width, scaled);
                let (content, marks) = composed(slide, &words, resolved);
                // A label takes neither the strip away nor a refusal.
                let label = marks.side == Side::Words && marks.reference.is_some();
                let bare = Marks::default();
                let (own, own_marks) = match label {
                    true => (&*words, &bare),
                    false => (&*content, &marks),
                };
                // Nor do capitals, which only make the lines wider than they were
                // written: the number of the written lines alone decides.
                let wider = slide.format.in_capitals();
                let written = match slide.wraps() {
                    true => &slide.text,
                    false => own,
                };
                let lines = written.split('\n').count() as f32;
                let high = |room: TextBox| {
                    let size =
                        (room.height as f32 / (lines * LINE_HEIGHT)).min(room.height as f32 / 6.);
                    Some(size.min(f32::from(MAX_FONT_SIZE)).floor() as u16)
                };
                let fits = |strip: Option<&Strip>| {
                    slide_box(&slide.format, extent, strip)
                        .and_then(|room| match wider {
                            true => high(room),
                            false => fit_in(own, own_marks, resolved, room),
                        })
                        .is_some_and(|fits| scaled <= fits)
                };
                if !fits(strip.as_ref()) {
                    strip = None;
                }
                let most = slide_box(&slide.format, extent, strip.as_ref())
                    .and_then(|room| fit_slide(slide, resolved, room))
                    .ok_or(PrepareError::InvalidScene)?;
                // The lines of verses are Sela's, not the operator's.
                if (slide.verse.is_none() || label) && !fits(strip.as_ref()) {
                    return Err(PrepareError::InvalidScene);
                }
                // Capitals and a label can make it smaller, with fewer breaks.
                let size = scaled.min(most);
                (size, broken(slide, resolved, width, size))
            }
            _ => {
                let size = slide_box(&slide.format, extent, strip.as_ref())
                    .and_then(|room| fit_slide(slide, resolved, room))
                    .ok_or(PrepareError::InvalidScene)?;
                let size = cap.map_or(size, |cap| size.min(cap.max(1)));
                (size, broken(slide, resolved, width, size))
            }
        };
        let (content, marks) = composed(slide, &words, resolved);
        Some(OwnedText {
            content: content.into_owned(),
            marks,
            faces: PartFaces {
                number: part_face(slide, resolved, Part::Number),
                reference: part_face(slide, resolved, Part::Reference),
            },
            font_version: resolved.face().version(),
            font: resolved.face().bytes_arc(),
            face_index: resolved.face().index(),
            font_size: size,
            style: style_of(&slide.format, resolved),
        })
    };
    let mut cue = PreparedCue::from_owned(version, extent, background, text, caps)?;
    if let Some(insets) = insets(&slide.format, extent).filter(|_| cue.text().is_some()) {
        cue = cue.with_insets(insets)?;
    }
    if let (Some(strip), None, Some(footer)) = (&mut strip, cue.text(), footer) {
        // There are no words whose color and opacity it could have.
        let plain = TextStyle::default();
        strip.style.color = footer.font.color.unwrap_or(plain.color);
        strip.style.opacity = footer.font.opacity.unwrap_or(plain.opacity);
    }
    match strip {
        Some(strip) => cue.with_footer(OwnedText {
            content: strip.text,
            marks: Marks::default(),
            faces: PartFaces::default(),
            font_version: strip.face.face().version(),
            font: strip.face.face().bytes_arc(),
            face_index: strip.face.face().index(),
            font_size: strip.size,
            style: strip.style,
        }),
        None => Ok(cue),
    }
}

/// A color plan's opaque cue background; image plans are prepared by the
/// image worker.
pub fn color_background(rgb: [u8; 3]) -> PreparedBackground {
    PreparedBackground::Color([rgb[0], rgb[1], rgb[2], 255])
}

/// The face of a part, when it is not the words'.
fn part_face(slide: &Slide, resolved: &Resolved, part: Part) -> Option<PartFace> {
    let own = resolved.part(part);
    if std::ptr::eq(own, resolved) {
        return None;
    }
    Some(PartFace {
        version: own.face().version(),
        font: own.face().bytes_arc(),
        index: own.face().index(),
        italic: slide.part_format(part)?.italic == Some(true),
        synth_bold: own.synth_bold(),
    })
}

/// Format plus resolution folded into the cue's style. `None` format fields
/// keep today's look: white, centered both ways, no underline or effects.
pub(crate) fn style_of(format: &SlideFormat, resolved: &Resolved) -> TextStyle {
    TextStyle {
        color: format.color.unwrap_or([255, 255, 255]),
        opacity: format.opacity.unwrap_or(MAX_OPACITY),
        script: format.script.unwrap_or_default(),
        align: format.align.unwrap_or(Align::Center),
        valign: format.valign.unwrap_or(VAlign::Middle),
        underline: format.underline == Some(true),
        italic: format.italic == Some(true),
        synth_bold: resolved.synth_bold(),
        synth_italic: resolved.synth_italic(),
        outline: format.outline.filter(|o| o.enabled).map(|o| OutlineStyle {
            color: o.color,
            size: o.size,
            opacity: o.opacity,
            edge: o.edge,
        }),
        shadow: format
            .shadow
            .filter(|s| s.enabled)
            .map(|s| shadow_style(&s)),
    }
}

pub(crate) fn shadow_style(shadow: &Shadow) -> ShadowStyle {
    ShadowStyle {
        color: shadow.color,
        angle: shadow.angle,
        offset: shadow.offset,
        blur: shadow.blur,
        opacity: shadow.opacity,
    }
}

// Audience text preparer bounds (`audience::text`); a cue outside them would
// only be rejected after delivery.
const MAX_FONT_SIZE: u16 = 288;
pub(crate) const MAX_LINES: usize = 32;
pub(crate) const MAX_TEXT_BYTES: usize = 4096;
const MAX_TEXT_AREA: u32 = 4096;
pub const LINE_HEIGHT: f32 = 1.3;
/// Margins for effects the advances do not cover: synthetic bold dilation
/// (size/48 per side) and the fake-italic shear (tan 14 degrees of ascent).
const SYNTH_BOLD_EM: f32 = 1. / 48. * 2.;
pub(crate) const SYNTH_ITALIC_EM: f32 = 0.25;

/// Fits from the resolved face's unshaped advances with a 5% margin for
/// shaping differences plus synthetic-style margins; `None` when the renderer
/// would reject the text, including a glyph the font lacks.
#[cfg(test)]
fn fit_size(text: &str, resolved: &Resolved, extent: Extent) -> Option<u16> {
    fit_in(
        text,
        &Marks::default(),
        resolved,
        lyrics_box(extent, None, 0)?,
    )
}

/// `fit_size` inside an explicit lyrics box. A short text stays a sixth of it.
fn fit_in(text: &str, marks: &Marks, resolved: &Resolved, room: TextBox) -> Option<u16> {
    let size = fill_in(text, marks, resolved, room)?.min(room.height as f32 / 6.);
    (size >= 1.).then_some(size.floor() as u16)
}

/// The words of `slide` for this size: `wrapped` when its format says so.
fn broken<'a>(slide: &'a Slide, resolved: &Resolved, width: u32, size: u16) -> Cow<'a, str> {
    match slide.wraps() {
        true => wrapped(&slide.text, resolved, width, size),
        false => Cow::Borrowed(&slide.text),
    }
}

/// `words` with a break where a line of this size would be wider than the box. A
/// word that is wider by itself stays whole.
fn wrapped<'a>(words: &'a str, resolved: &Resolved, width: u32, size: u16) -> Cow<'a, str> {
    let Some(measure) = Measure::of(resolved, Part::Words, 1.) else {
        return Cow::Borrowed(words);
    };
    // As `fill_in` counts, so that the fitted size is one the lines fit at.
    let most = (width as f32 / f32::from(size) - measure.margin) / SHAPING;
    let length = |text: &str| -> f32 { text.chars().filter_map(|c| measure.advance(c)).sum() };
    let mut text = String::with_capacity(words.len());
    for (at, line) in words.split('\n').enumerate() {
        if at > 0 {
            text.push('\n');
        }
        // From `start` to `end` is on this line; `used` is its length.
        let (mut start, mut end, mut used) = (0, 0, 0.);
        for (next, _) in unicode_linebreak::linebreaks(line) {
            let piece = &line[end..next];
            let before = &line[start..end];
            if used + length(piece.trim_end()) > most && !before.trim().is_empty() {
                text.push_str(before.trim_end());
                text.push('\n');
                (start, used) = (end, 0.);
            }
            used += length(piece);
            end = next;
        }
        text.push_str(&line[start..]);
    }
    Cow::Owned(text)
}

/// `fit_in` of a whole slide. Smaller letters break into fewer lines, so what fits
/// at one size fits at every smaller one.
fn fit_slide(slide: &Slide, resolved: &Resolved, room: TextBox) -> Option<u16> {
    let fit = |words: &str| {
        let (text, marks) = composed(slide, words, resolved);
        (!text.is_empty()).then(|| fit_in(&text, &marks, resolved, room))?
    };
    let whole = fit(&slide.text);
    if !slide.wraps() {
        return whole;
    }
    let fits = |size| fit(&broken(slide, resolved, room.width, size)) >= Some(size);
    largest(whole, fits)
}

/// The largest size that fits. `whole` is what fits without breaks: a long line may
/// fit at no size at all.
fn largest(whole: Option<u16>, fits: impl Fn(u16) -> bool) -> Option<u16> {
    let (mut low, mut high) = (whole.unwrap_or(0), MAX_FONT_SIZE);
    while low < high {
        let size = high - (high - low) / 2;
        match fits(size) {
            true => low = size,
            false => high = size - 1,
        }
    }
    (low > 0).then_some(low)
}

/// The words of an element with their breaks, and their size in output pixels: its
/// own, or as large as fits, and never more than that.
pub(crate) fn box_words<'a>(
    text: &'a str,
    resolved: &Resolved,
    format: &SlideFormat,
    (width, height): (u32, u32),
    scale: f32,
) -> Option<(Cow<'a, str>, u16)> {
    let room = TextBox {
        x: 0,
        y: 0,
        width,
        height,
    };
    let own = match format.size {
        Some(Size::Fixed(size)) => (f32::from(size) * scale).round().max(1.),
        _ => f32::from(MAX_FONT_SIZE),
    };
    let fit = |text: &str| {
        let size = fill_in(text, &Marks::default(), resolved, room)?.min(own);
        (size >= 1.).then_some(size.floor() as u16)
    };
    let whole = fit(text);
    if format.wrap != Some(true) {
        return Some((text.into(), whole?));
    }
    let broken = |size| wrapped(text, resolved, width, size);
    let size = largest(whole, |size| fit(&broken(size)) >= Some(size))?;
    Some((broken(size), size))
}

/// Shaped, letters can be a bit wider than one by one.
const SHAPING: f32 = 1.05;

/// How wide the letters of a part are, in the size of the words.
struct Measure<'a> {
    face: ttf_parser::Face<'a>,
    unit: f32,
    /// What a synthetic style adds to a line.
    margin: f32,
}

impl<'a> Measure<'a> {
    fn of(resolved: &'a Resolved, part: Part, scale: f32) -> Option<Self> {
        let own = resolved.part(part);
        let face = ttf_parser::Face::parse(own.face().bytes(), own.face().index()).ok()?;
        let bold = if own.synth_bold() { SYNTH_BOLD_EM } else { 0. };
        let italic = if own.synth_italic() {
            SYNTH_ITALIC_EM
        } else {
            0.
        };
        Some(Self {
            unit: scale / f32::from(face.units_per_em()),
            margin: (bold + italic) * scale,
            face,
        })
    }

    /// `None` when the font lacks the letter.
    fn advance(&self, c: char) -> Option<f32> {
        let glyph = self.face.glyph_index(c)?;
        Some(f32::from(self.face.glyph_hor_advance(glyph).unwrap_or(0)) * self.unit)
    }
}

/// The largest size at which `text` fills `room`.
fn fill_in(text: &str, marks: &Marks, resolved: &Resolved, room: TextBox) -> Option<f32> {
    if text.len() > MAX_TEXT_BYTES || text.split('\n').count() > MAX_LINES {
        return None;
    }
    let width = room.width as f32;
    let height = room.height as f32;
    let measure = |part| Measure::of(resolved, part, marks.scale(part));
    let words = measure(Part::Words)?;
    let (number, reference) = (measure(Part::Number)?, measure(Part::Reference)?);
    let small = marks.scale(Part::Reference);
    let mut widest: f32 = 0.;
    let mut lines: f32 = 0.;
    let mut start = 0;
    for line in text.split('\n') {
        let (mut advance, mut synth) = (0., words.margin);
        for (at, c) in line.char_indices() {
            let own = match marks.part(start + at) {
                Part::Words => &words,
                Part::Number => &number,
                Part::Reference => &reference,
            };
            advance += own.advance(c)?;
            // What a slanted letter needs, it needs at the end of the line.
            synth = own.margin;
        }
        if marks.is_reference_line(start) {
            lines += small;
            if marks.side == Side::Indented {
                advance *= width / (width - reference_indent(room.width) as f32);
            }
        } else {
            lines += 1.;
        }
        widest = widest.max(advance * SHAPING + synth);
        start += line.len() + 1;
    }
    let size = (height / (lines * LINE_HEIGHT)).min(width / widest.max(f32::EPSILON));
    Some(size.min(f32::from(MAX_FONT_SIZE)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arrangement::SectionId,
        fonts,
        format::{Margins, Shadow, Size},
        storage::{Id, Section},
    };

    fn song(sections: &[(&str, &str)]) -> Song {
        Song {
            masters: Default::default(),
            title: "Signal Hymn".into(),
            authors: String::new(),
            copyright: String::new(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            variants: Vec::new(),
            sections: sections
                .iter()
                .map(|(label, lyrics)| Section {
                    elements: Default::default(),
                    id: SectionId::allocate(),
                    label: (*label).into(),
                    lyrics: (*lyrics).into(),
                    format: Default::default(),
                    background: None,
                })
                .collect(),
            master: None,
            looping: false,
        }
    }
    fn black() -> PreparedBackground {
        color_background(background::BLACK)
    }
    fn resolved(slides: &[Slide]) -> Vec<Resolved> {
        slides
            .iter()
            .map(|s| Resolved::bundled(&s.format))
            .collect()
    }
    const CAPS: RendererCapabilities = RendererCapabilities {
        max_texture_dimension: 4096,
    };
    const EXTENT: Extent = Extent {
        width: 1920,
        height: 1080,
    };

    #[test]
    fn margins_move_the_lyrics_box_and_travel_with_the_cue() {
        use crate::format::Margins;
        let line = "A line wide enough to fill the width";
        let plain = Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: line.into(),
            format: SlideFormat::default(),
            background: None,
        };
        let face = Resolved::bundled(&plain.format);
        let version = ContentVersion { id: 3, revision: 1 };
        let base = cue(version, &plain, &face, EXTENT, CAPS, None, black()).unwrap();
        assert_eq!(base.insets(), None, "no margins keeps the fixed inset");
        let narrow = Slide {
            format: SlideFormat {
                margins: Some(Margins {
                    left: 480,
                    right: 0,
                    top: 0,
                    bottom: 270,
                }),
                ..Default::default()
            },
            ..plain.clone()
        };
        let boxed = cue(version, &narrow, &face, EXTENT, CAPS, None, black()).unwrap();
        // 1080-reference values on a 1080 output are pixels.
        assert_eq!(
            boxed.insets(),
            Some(Insets {
                left: 480,
                right: 0,
                top: 0,
                bottom: 270,
            })
        );
        let (wide, tight) = (
            base.text().unwrap().font_size(),
            boxed.text().unwrap().font_size(),
        );
        assert!(tight < wide, "{tight} < {wide}: the box is narrower");
        // The same reference margins scale with a 720-line output.
        let small = Extent {
            width: 1280,
            height: 720,
        };
        let scaled = cue(version, &narrow, &face, small, CAPS, None, black()).unwrap();
        assert_eq!(scaled.insets().unwrap().left, 320);
        // The strip keeps the fixed box's bottom; lyrics end above both.
        let footer = 60;
        let room = lyrics_box(EXTENT, insets(&narrow.format, EXTENT), footer).unwrap();
        assert_eq!((room.x, room.y), (480, 0));
        assert_eq!(room.height, 1080 - 270);
        let low = SlideFormat {
            margins: Some(Margins::default()),
            ..Default::default()
        };
        let room = lyrics_box(EXTENT, insets(&low, EXTENT), footer).unwrap();
        assert_eq!(room.height, 1080 - INSET - footer);
        // No room at all is refused rather than drawn outside the canvas.
        assert_eq!(
            lyrics_box(
                Extent {
                    width: 100,
                    height: 100
                },
                Some(Insets::uniform(60)),
                0
            ),
            None
        );
        assert!(
            PreparedCue::from_owned(version, EXTENT, black(), None, CAPS)
                .unwrap()
                .with_insets(Insets {
                    left: 1000,
                    right: 920,
                    top: 0,
                    bottom: 0
                })
                .is_err()
        );
    }

    #[test]
    fn themed_long_and_short_text_fit_every_landscape_output() {
        use crate::theme::{Theme, apply};
        let theme = Theme {
            format: SlideFormat {
                margins: Some(crate::format::Margins {
                    left: 200,
                    right: 200,
                    top: 120,
                    bottom: 120,
                }),
                ..crate::theme::tests::styled().format
            },
            ..crate::theme::tests::styled()
        };
        let auto = Theme {
            format: SlideFormat {
                size: Some(Size::Auto),
                ..theme.format.clone()
            },
            ..theme.clone()
        };
        let long = (1..=8)
            .map(|n| format!("line {n} of a long synthetic verse for the fit"))
            .collect::<Vec<_>>()
            .join("\n");
        let song = song(&[("Short", "Amen"), ("Long", &long)]);
        for (width, height) in [
            (1920, 1080),
            (1280, 720),
            (1024, 768),
            (1920, 1200),
            (2560, 1080),
        ] {
            let extent = Extent { width, height };
            for theme in [&theme, &auto] {
                let themed = apply(&song, theme);
                let slides = slides(&themed);
                for slide in &slides {
                    let face = Resolved::bundled(&slide.format);
                    let room = lyrics_box(extent, insets(&slide.format, extent), 0).unwrap();
                    match cue(version_of(1), slide, &face, extent, CAPS, None, black()) {
                        Ok(cue) => {
                            let text = cue.text().unwrap();
                            assert!(
                                u32::from(text.font_size()) * 13 / 10 <= room.height,
                                "{width}x{height}"
                            );
                            assert_eq!(cue.insets(), insets(&slide.format, extent));
                        }
                        // A fixed 64 point long verse may not fit a small
                        // box: refused, never clipped (EW8-OBS-028 fixed size).
                        Err(error) => {
                            assert_eq!(error, PrepareError::InvalidScene);
                            assert!(matches!(slide.format.size, Some(Size::Fixed(_))));
                            assert!(slide.text.lines().count() > 1, "{width}x{height}");
                        }
                    }
                }
            }
            // Auto size always fits, short and long alike.
            let themed = apply(&song, &auto);
            for slide in slides(&themed) {
                let face = Resolved::bundled(&slide.format);
                assert!(cue(version_of(1), &slide, &face, extent, CAPS, None, black()).is_ok());
            }
        }
    }

    fn version_of(n: u64) -> ContentVersion {
        ContentVersion {
            id: 77,
            revision: n,
        }
    }

    #[test]
    fn sections_become_trimmed_slides_in_order() {
        let slides = slides(&song(&[
            ("Verse 1", "Line one  \r\nLine two\r\n\r\n"),
            ("Chorus", ""),
        ]));
        assert_eq!(
            slides,
            [
                Slide {
                    elements: Default::default(),
                    verse: None,
                    label: "Verse 1".into(),
                    text: "Line one\nLine two".into(),
                    format: Default::default(),
                    background: None,
                },
                Slide {
                    elements: Default::default(),
                    verse: None,
                    label: "Chorus".into(),
                    text: String::new(),
                    format: Default::default(),
                    background: None,
                }
            ]
        );
    }

    #[test]
    fn slides_resolve_their_own_background_else_the_master() {
        use crate::background::{Background, tests::image};
        let mut song = song(&[("A", "one"), ("B", "two")]);
        song.sections[1].background = Some(image("own.png"));
        let backgrounds = |song: &Song| {
            slides(song)
                .into_iter()
                .map(|s| s.background)
                .collect::<Vec<_>>()
        };
        assert_eq!(backgrounds(&song), [None, Some(image("own.png"))]);
        song.master = Some(Background::color([0, 0, 255]));
        assert_eq!(
            backgrounds(&song),
            [Some(Background::color([0, 0, 255])), Some(image("own.png"))]
        );
    }

    #[test]
    fn slide_versions_round_trip_and_reject_other_revisions() {
        let song = Version {
            id: Id([7; 16]),
            revision: 3,
        };
        let version = slide_version(song, 5).unwrap();
        assert_eq!(slide_index(song, version), Some(5));
        assert_ne!(slide_version(song, 4), Some(version));
        let other = Version {
            revision: 4,
            ..song
        };
        assert_eq!(slide_index(other, version), None);
        assert_eq!(slide_version(song, 1 << 16), None);
        assert_eq!(
            slide_version(
                Version {
                    revision: 0,
                    ..song
                },
                0
            ),
            None
        );
    }

    #[test]
    fn copyright_strip_needs_copyright_text_and_is_two_lines() {
        let mut s = song(&[("A", "one")]);
        assert_eq!(copyright_strip(&s), None);
        s.copyright = "  \n ".into();
        assert_eq!(copyright_strip(&s), None);
        s.copyright = "(c) 2020\nSome Owner".into();
        assert_eq!(
            copyright_strip(&s).as_deref(),
            Some("Signal Hymn\n(c) 2020 Some Owner")
        );
        s.authors = "A. Writer".into();
        assert_eq!(
            copyright_strip(&s).as_deref(),
            Some("Signal Hymn - A. Writer\n(c) 2020 Some Owner")
        );
    }

    #[test]
    fn copyright_options_pick_the_slides_and_add_a_licensing_line() {
        let mut s = song(&[("A", "one")]);
        s.copyright = "(c) 2020 Some Owner".into();
        let strip = CopyrightStrip::of(&s).unwrap();
        let defaults = CopyrightOptions::default();
        assert!(defaults.display && !defaults.first_slide_only);
        assert!((0..4).all(|i| defaults.shown_on(i)), "every slide");
        let first = CopyrightOptions {
            first_slide_only: true,
            ..Default::default()
        };
        assert!(first.shown_on(0) && !first.shown_on(1) && !first.shown_on(7));
        let hidden = CopyrightOptions {
            display: false,
            ..Default::default()
        };
        assert!(!hidden.shown_on(0));
        assert_eq!(strip.text(&defaults), "Signal Hymn\n(c) 2020 Some Owner");
        let licensed = CopyrightOptions {
            license_info: "  CCLI License #\t11223344\n".into(),
            ..Default::default()
        };
        assert_eq!(
            strip.text(&licensed),
            "Signal Hymn\n(c) 2020 Some Owner\nCCLI License # 11223344"
        );
        s.song_number = "7654321".into();
        assert_eq!(
            CopyrightStrip::of(&s).unwrap().text(&licensed),
            "Signal Hymn\n(c) 2020 Some Owner\nCCLI Song # 7654321 \u{b7} CCLI License # 11223344"
        );
        let long = "é".repeat(200);
        let clean = CopyrightOptions::clean_license(&long);
        assert!(clean.len() <= MAX_LICENSE_INFO && clean.chars().all(|c| c == 'é'));
    }

    #[test]
    fn a_three_line_strip_is_drawn_taller_than_two_lines() {
        let slide = Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: "one\ntwo".into(),
            format: Default::default(),
            background: None,
        };
        let resolved = Resolved::bundled(&slide.format);
        let version = ContentVersion { id: 4, revision: 1 };
        let build = |strip: &str| {
            cue_with_footer(
                version,
                &slide,
                Some(&Footer::plain(strip)),
                &resolved,
                EXTENT,
                CAPS,
                None,
                black(),
            )
            .unwrap()
        };
        let two = build("Signal Hymn\n(c) 2020");
        let three = build("Signal Hymn\n(c) 2020\nCCLI License # 1");
        assert_eq!(three.footer().unwrap().content().lines().count(), 3);
        let height = |cue: &PreparedCue| {
            let f = cue.footer().unwrap();
            footer_height(f.content().lines().count(), f.font_size())
        };
        assert!(height(&three) > height(&two));
        // Four lines are refused like other strips that cannot be drawn.
        assert!(build("a\nb\nc\nd").footer().is_none());
    }

    #[test]
    fn a_long_license_line_is_cut_and_never_shrinks_the_copyright() {
        let slide = Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: "one\ntwo".into(),
            format: Default::default(),
            background: None,
        };
        let resolved = Resolved::bundled(&slide.format);
        let version = ContentVersion { id: 4, revision: 1 };
        let base = "Amazing Grace - John Newton\nPublic Domain";
        let license = CopyrightOptions::clean_license(&"CCLI License 1234567 ".repeat(13));
        assert!(license.len() > 250);
        for (width, height) in [(1920, 1080), (1280, 720), (854, 480)] {
            let extent = Extent { width, height };
            let build = |strip: &str| {
                cue_with_footer(
                    version,
                    &slide,
                    Some(&Footer::plain(strip)),
                    &resolved,
                    extent,
                    CAPS,
                    None,
                    black(),
                )
                .unwrap()
                .footer()
                .map(|f| (f.font_size(), f.content().to_owned()))
            };
            let (plain, _) = build(base).unwrap();
            let (size, text) = build(&format!("{base}\n{license}")).expect("still drawn");
            assert_eq!(
                size, plain,
                "{width}x{height}: the copyright keeps its size"
            );
            let third = text.lines().nth(2).expect("a cut licensing line");
            assert!(third.starts_with("CCLI License 1234567"), "{third}");
            assert!(
                third.ends_with('\u{2026}') || third.ends_with("..."),
                "{third}"
            );
            assert!(third.len() < license.len());
            // A licensing line that fits is drawn whole.
            let short = format!("{base}\nCCLI License # 1");
            assert_eq!(build(&short).unwrap().1, short);
        }
    }

    #[test]
    fn cue_with_footer_carries_the_strip_and_reserves_room_for_it() {
        let slide = Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: "one\ntwo\nthree\nfour\nfive\nsix".into(),
            format: Default::default(),
            background: None,
        };
        let resolved = Resolved::bundled(&slide.format);
        let version = ContentVersion { id: 4, revision: 1 };
        let strip = "Signal Hymn - A. Writer\n(c) 2020 Some Owner";
        let plain = cue(version, &slide, &resolved, EXTENT, CAPS, None, black()).unwrap();
        assert!(plain.footer().is_none());
        let with = cue_with_footer(
            version,
            &slide,
            Some(&Footer::plain(strip)),
            &resolved,
            EXTENT,
            CAPS,
            None,
            black(),
        )
        .unwrap();
        let footer = with.footer().unwrap();
        assert_eq!(footer.content(), strip);
        assert_eq!(footer.style().valign, VAlign::Bottom);
        assert!(footer.font_size() >= 8 && footer.font_size() < 60);
        assert!(with.text().unwrap().font_size() < plain.text().unwrap().font_size());
        // Too small an output draws no strip rather than failing the cue.
        let tiny = Extent {
            width: 320,
            height: 180,
        };
        let small = cue_with_footer(
            version,
            &slide,
            Some(&Footer::plain(strip)),
            &resolved,
            tiny,
            CAPS,
            None,
            black(),
        )
        .unwrap();
        assert!(small.footer().is_none());
    }

    #[test]
    fn a_copyright_font_is_laid_over_the_words_and_stays_small() {
        let mut slide = project(&song(&[("Verse 1", "one\ntwo")]), None)
            .slides
            .remove(0);
        slide.format.color = Some([200, 0, 0]);
        slide.format.italic = Some(true);
        let strip = |font: SlideFormat| {
            let footer = Footer {
                font,
                ..Footer::plain("Signal Hymn\n(c) 2020")
            };
            let version = ContentVersion { id: 4, revision: 1 };
            let words = Resolved::bundled(&slide.format);
            let cue = cue_with_footer(
                version,
                &slide,
                Some(&footer),
                &words,
                EXTENT,
                CAPS,
                None,
                black(),
            );
            let cue = cue.unwrap();
            let strip = cue.footer().unwrap();
            (strip.font_size(), strip.style(), strip.font_version())
        };
        let (size, style, face) = strip(SlideFormat::default());
        assert_eq!(style.color, [200, 0, 0], "as the words");
        assert!(!style.italic && !style.synth_italic, "upright as before");
        let (_, own, bold) = strip(SlideFormat {
            bold: Some(true),
            color: Some([0, 9, 0]),
            underline: Some(true),
            align: Some(Align::Left),
            valign: Some(VAlign::Top),
            ..SlideFormat::default()
        });
        assert_ne!(bold, face, "a face of its own");
        assert_eq!(
            (own.color, own.align, own.underline),
            ([0, 9, 0], Align::Left, true)
        );
        assert_eq!(own.valign, VAlign::Bottom, "always at the bottom");
        let sized = |points| {
            strip(SlideFormat {
                size: Some(Size::Fixed(points)),
                ..SlideFormat::default()
            })
            .0
        };
        assert!(sized(20) < size && size < sized(50));
        assert_eq!(
            sized(288),
            sized(MAX_FOOTER_SIZE),
            "the words keep their room"
        );
    }

    #[test]
    fn a_fixed_size_keeps_the_strip_only_when_it_fits_above_it() {
        let lines: Vec<String> = (1..=12).map(|n| format!("line {n}")).collect();
        let fixed = |size| Slide {
            elements: Default::default(),
            verse: None,
            label: String::new(),
            text: lines.join("\n"),
            format: SlideFormat {
                size: Some(Size::Fixed(size)),
                ..Default::default()
            },
            background: None,
        };
        let strip = "Signal Hymn - A. Writer\n(c) 2020 Some Owner";
        let build = |slide: &Slide, footer| {
            let resolved = Resolved::bundled(&slide.format);
            let version = ContentVersion { id: 4, revision: 1 };
            cue_with_footer(
                version,
                slide,
                footer,
                &resolved,
                EXTENT,
                CAPS,
                None,
                black(),
            )
        };
        // The 1016 px text area holds 12 lines up to 65 px; the 93 px strip
        // box leaves room for 59 px.
        let footer = Footer::plain(strip);
        let beside = build(&fixed(56), Some(&footer)).unwrap();
        assert_eq!(beside.text().unwrap().font_size(), 56);
        assert_eq!(beside.footer().map(|f| f.content()), Some(strip));
        let tall = build(&fixed(62), Some(&footer)).unwrap();
        assert_eq!(tall.text().unwrap().font_size(), 62, "Fixed keeps its size");
        assert!(tall.footer().is_none(), "the strip gives way to the lyrics");
        assert!(matches!(
            build(&fixed(66), Some(&footer)),
            Err(PrepareError::InvalidScene)
        ));
    }

    #[test]
    fn section_pages_paginate_the_normalized_text() {
        let lines: Vec<String> = (1..=16).map(|n| format!("Line {n}")).collect();
        let padded = |lines: &[String]| {
            format!(
                "\n \n{}  \n\n",
                lines
                    .iter()
                    .map(|l| format!("{l}  "))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        };
        let section = |lyrics: String| Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: "Verse".into(),
            lyrics,
            format: Default::default(),
            background: None,
        };
        let whole = section_pages(&section(format!("{}\n", lines.join("\n"))), None);
        assert_eq!(whole.len(), 1, "16 lines and Enter are one slide");
        assert_eq!(whole[0].text, lines.join("\n"));
        let one = section_pages(&section(padded(&lines)), None);
        assert_eq!(one.len(), 1, "blank edges and trailing spaces add no page");
        assert_eq!(one[0].text, lines.join("\n"));
        let twenty: Vec<String> = (1..=20).map(|n| format!("Line {n}")).collect();
        let two = section_pages(&section(padded(&twenty)), None);
        assert_eq!(
            two.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
            [twenty[..10].join("\n"), twenty[10..].join("\n")],
            "balanced pages of the trimmed lines"
        );
        assert!(two.iter().all(|s| s.label == "Verse"));
    }

    #[test]
    fn cue_carries_text_font_style_and_extent() {
        let slide = Slide {
            elements: Default::default(),
            verse: None,
            label: "Verse".into(),
            text: "Original test line\nSecond line".into(),
            format: Default::default(),
            background: None,
        };
        let version = ContentVersion { id: 9, revision: 1 };
        let resolved = Resolved::bundled(&slide.format);
        let basic = cue(version, &slide, &resolved, EXTENT, CAPS, None, black()).unwrap();
        assert_eq!(basic.extent(), EXTENT);
        assert_eq!(basic.version(), version);
        let text = basic.text().unwrap();
        assert_eq!(text.content(), slide.text);
        assert_eq!(text.font(), fonts::BUNDLED);
        assert_eq!(text.face_index(), 0);
        assert_eq!(text.style(), TextStyle::default());
        assert!(matches!(
            basic.background(),
            PreparedBackground::Color([0, 0, 0, 255])
        ));
        // The EW-like bold default resolves to the bundled Bold face.
        let bold = SlideFormat {
            bold: Some(true),
            ..Default::default()
        };
        let bold_slide = Slide {
            format: bold.clone(),
            ..slide.clone()
        };
        let bold_cue = cue(
            version,
            &bold_slide,
            &Resolved::bundled(&bold),
            EXTENT,
            CAPS,
            None,
            black(),
        )
        .unwrap();
        assert_eq!(bold_cue.text().unwrap().font(), fonts::BUNDLED_BOLD);
        // A fitted image passes through; any other size would be rescaled
        // by the renderer, so it is refused.
        let image = |extent: Extent| PreparedBackground::Image {
            version,
            extent,
            rgba: vec![7; extent.width as usize * extent.height as usize * 4].into(),
        };
        let over = cue(
            version,
            &slide,
            &resolved,
            EXTENT,
            CAPS,
            None,
            image(EXTENT),
        )
        .unwrap();
        assert!(matches!(
            over.background(),
            PreparedBackground::Image { extent, .. } if *extent == EXTENT
        ));
        let small = Extent {
            width: 960,
            height: 540,
        };
        assert_eq!(
            cue(version, &slide, &resolved, EXTENT, CAPS, None, image(small)).err(),
            Some(PrepareError::InvalidImage)
        );
        let blue = cue(
            version,
            &slide,
            &resolved,
            EXTENT,
            CAPS,
            None,
            color_background([0, 0, 255]),
        )
        .unwrap();
        assert!(matches!(
            blue.background(),
            PreparedBackground::Color([0, 0, 255, 255])
        ));
    }

    /// Only what a slide shows is looked for, and only where it is not the
    /// words' own face.
    #[test]
    fn verse_parts_follow_the_words_until_they_have_a_font() {
        let words = SlideFormat {
            font: Some("Words".into()),
            bold: Some(true),
            color: Some([9, 9, 9]),
            ..SlideFormat::default()
        };
        let mut slide = Slide {
            elements: Default::default(),
            label: String::new(),
            text: "1 a 2".into(),
            format: words.clone(),
            background: None,
            verse: Some(Verse {
                numbers: vec![0..1, 4..5],
                reference: Some(Reference {
                    text: "Ps 1:1".into(),
                    before: false,
                    side: Side::Right,
                    spaced: false,
                    only: false,
                    shown: true,
                }),
                number_font: VerseFont {
                    color: Some([1, 2, 3]),
                    ..VerseFont::default()
                },
                reference_font: VerseFont {
                    name: Some("Small".into()),
                    style: Some((false, true)),
                    ..VerseFont::default()
                },
            }),
        };
        let looked_for = |slide: &Slide| {
            let names = std::cell::RefCell::new(Vec::new());
            slide.faces(|format| {
                let style = (format.bold == Some(true), format.italic == Some(true));
                names
                    .borrow_mut()
                    .push((format.font.clone().unwrap(), style));
                Resolved::bundled(format)
            });
            names.into_inner()
        };
        let own = |name: &str, bold, italic| (name.to_owned(), (bold, italic));
        let both = [own("Words", true, false), own("Small", false, true)];
        assert_eq!(looked_for(&slide), both);
        let number = slide.part_format(Part::Number).unwrap();
        assert_eq!(number.color, Some([1, 2, 3]));
        let reference = slide.part_format(Part::Reference).unwrap();
        assert_eq!(reference.color, Some([9, 9, 9]));
        slide
            .verse
            .as_mut()
            .unwrap()
            .reference
            .as_mut()
            .unwrap()
            .shown = false;
        assert_eq!(looked_for(&slide), both[..1]);
        slide.verse.as_mut().unwrap().numbers.clear();
        assert_eq!(slide.part_format(Part::Number), None);
        // A font that cannot write the reference is not used for it.
        slide.format.font = None;
        let verse = slide.verse.as_mut().unwrap();
        verse.reference_font.name = None;
        let reference = verse.reference.as_mut().unwrap();
        reference.shown = true;
        let lacks = |slide: &Slide| {
            let faces = slide.faces(Resolved::bundled);
            Part::ALL.map(|part| faces.part(part).lacks_letters())
        };
        assert_eq!(lacks(&slide), [false; 3]);
        let verse = slide.verse.as_mut().unwrap();
        verse.reference.as_mut().unwrap().text = "Ps 1:1 \u{4e2d}".into();
        assert_eq!(lacks(&slide), [false, false, true]);
        // Nor is the words' own font.
        slide.verse.as_mut().unwrap().reference_font.style = None;
        assert_eq!(lacks(&slide), [false, false, true]);
    }

    /// Verses laid out in the box of `format`, as cues for `output`.
    fn verse_cues(
        list: &[(crate::scripture::VerseId, String)],
        options: &crate::scripture::passage::Options,
        format: &SlideFormat,
        output: Extent,
    ) -> Vec<PreparedCue> {
        use crate::scripture::passage::{self, Place, Source};
        let mut inventory = crate::scripture::Inventory::default();
        list.iter().for_each(|(id, _)| inventory.add(*id));
        let source = Source {
            inventory: &inventory,
            language: crate::i18n::Language::English,
            id: "TST",
        };
        let pages = passage::paginate(list, options, verse_room(format, output), source);
        let words = |text: &str| text.split_whitespace().collect::<String>();
        let all: String = pages.iter().map(|page| words(&page.text)).collect();
        let numbers: usize = pages.iter().flat_map(|p| &p.numbers).map(|n| n.len()).sum();
        let given: usize = list.iter().map(|(_, text)| words(text).len()).sum();
        assert_eq!(all.len(), given + numbers, "nothing lost or twice");
        let version = ContentVersion { id: 9, revision: 1 };
        let cues = pages.into_iter().map(|page| {
            let reference = page.reference.map(|text| Reference {
                text,
                before: options.place == Place::Before,
                side: if options.indent {
                    Side::Indented
                } else {
                    Side::Right
                },
                spaced: options.spaced,
                only: options.only,
                shown: true,
            });
            let slide = Slide {
                elements: Default::default(),
                label: String::new(),
                text: page.text,
                format: format.clone(),
                background: None,
                verse: Some(Verse {
                    numbers: page.numbers,
                    reference,
                    number_font: options.number_font.clone(),
                    reference_font: options.reference_font.clone(),
                }),
            };
            let resolved = slide.faces(Resolved::bundled);
            cue(version, &slide, &resolved, output, CAPS, None, black())
                .unwrap_or_else(|e| panic!("{e:?} {options:?} {format:?} {output:?} {slide:?}"))
        });
        cues.collect()
    }

    fn psalm(verse: u16, chapter: u16) -> crate::scripture::VerseId {
        let book = crate::scripture::Book::from_number(19).unwrap();
        crate::scripture::VerseId::new(book, chapter, verse).unwrap()
    }

    /// What the layout counts with is what the renderer fits: words are never
    /// smaller than the operator allowed, whatever stands beside them, in the
    /// theme's weight, slant and margins, on outputs of any size and shape.
    #[test]
    fn verses_are_never_smaller_than_the_smallest_size() {
        use crate::scripture::passage::{Options, Place};
        let words = "Tetapi barangsiapa mempertanggungjawabkannya di hadapan mereka";
        let list: Vec<_> = (1..=30)
            .map(|n| (psalm(n, 1), vec![words; 1 + usize::from(n) % 7].join(" ")))
            .collect();
        let sides = Margins {
            left: 300,
            right: 40,
            top: 200,
            bottom: 90,
        };
        let plain = SlideFormat::default();
        let formats = [
            plain.clone(),
            SlideFormat {
                bold: Some(true),
                ..plain.clone()
            },
            SlideFormat {
                bold: Some(true),
                italic: Some(true),
                margins: Some(sides),
                ..plain.clone()
            },
            SlideFormat {
                size: Some(Size::Fixed(90)),
                bold: Some(true),
                ..plain
            },
        ];
        let options = [
            Options::default(),
            Options {
                min_size: 96,
                spaced: true,
                ..Options::default()
            },
            // Fonts of their own, wider and larger than the words'.
            Options {
                min_size: 72,
                spaced: true,
                whole: true,
                place: Place::Before,
                number_font: VerseFont {
                    style: Some((true, false)),
                    percent: 100,
                    ..VerseFont::default()
                },
                reference_font: VerseFont {
                    style: Some((true, true)),
                    percent: 100,
                    ..VerseFont::default()
                },
                ..Options::default()
            },
        ];
        for (width, height) in [(1920, 1080), (1280, 720), (1024, 768), (1080, 1920)] {
            let output = Extent { width, height };
            for (format, options) in formats
                .iter()
                .flat_map(|f| options.iter().map(move |o| (f, o)))
            {
                let least = match format.size {
                    Some(Size::Fixed(size)) => size,
                    _ => options.min_size,
                };
                let least = u32::from(least) * height / REFERENCE_HEIGHT;
                for cue in verse_cues(&list, options, format, output) {
                    let text = cue.text().unwrap();
                    let size = u32::from(text.font_size());
                    // The renderer rounds down.
                    assert!(
                        size + 1 >= least,
                        "{size} for {least}: {format:?} {options:?} {output:?} {:?}",
                        text.content()
                    );
                }
            }
        }
    }

    /// Lines, bytes and numbers have limits in the renderer. No passage makes a
    /// slide that it refuses (`verse_cues` unwraps).
    #[test]
    fn verses_make_no_slide_that_the_renderer_refuses() {
        use crate::scripture::passage::Options;
        let one = Options {
            flow: false,
            ..Options::default()
        };
        let next = |text: &str| -> Vec<_> {
            (0..700u16)
                .map(|n| (psalm(1 + n % 70, 1 + n / 70), text.to_owned()))
                .collect()
        };
        let apart: Vec<_> = (0..700u16)
            .map(|n| (psalm(1 + 2 * (n % 70), 1 + n / 70), "a".to_owned()))
            .collect();
        let long = "word ".repeat(819);
        let output = EXTENT;
        let plain = SlideFormat::default();
        let count = |list: &[_], options: &Options| verse_cues(list, options, &plain, output).len();
        // Too many numbers, bytes or lines for one slide, though nothing else
        // makes another begin.
        assert!(count(&next("a"), &one) > 1);
        assert!(count(&next(&"word ".repeat(9)), &one) > 1);
        assert_eq!(count(&next("a")[..40], &one), 1);
        for whole in [false, true] {
            assert!(
                count(
                    &apart,
                    &Options {
                        whole,
                        ..one.clone()
                    }
                ) > 1
            );
            let spaced = Options {
                whole,
                spaced: true,
                min_size: 24,
                ..Options::default()
            };
            // The last verse of a chapter and the first of the next go together.
            assert_eq!(count(&apart, &spaced), apart.len() - 9);
        }
        for (text, options) in [(&long, &one), (&"w".repeat(4096), &one)] {
            count(&[(psalm(1, 1), text.clone())], options);
            count(&[(psalm(1, 1), text.clone())], &Options::default());
        }
        let tall = Extent {
            width: 1080,
            height: 1920,
        };
        let lines = verse_cues(&[(psalm(1, 1), long)], &one, &plain, tall);
        assert!(lines.len() > 1);
        // A reference of more lines than there may be, also beside a verse
        // without words.
        let large = SlideFormat {
            size: Some(Size::Fixed(288)),
            margins: Some(Margins {
                left: 400,
                right: 400,
                top: 400,
                bottom: 400,
            }),
            ..SlideFormat::default()
        };
        let mut blank = apart.clone();
        for (_, text) in &mut blank[3..6] {
            *text = " ".into();
        }
        for (numbers, spaced) in [(false, false), (false, true), (true, true)] {
            let whole = Options {
                numbers,
                spaced,
                whole: true,
                ..Options::default()
            };
            let small = Extent {
                width: 1024,
                height: 768,
            };
            // Margins so wide leave an upright output no box at all.
            let wide = SlideFormat {
                margins: None,
                ..large.clone()
            };
            for (format, output) in [(&large, small), (&wide, tall), (&large, EXTENT)] {
                let cues = verse_cues(&blank, &whole, format, output);
                assert_eq!(cues.len(), blank.len());
            }
        }
        // Where not even the reference has room, verses are still not one line
        // a slide.
        let narrow = SlideFormat {
            size: Some(Size::Fixed(120)),
            margins: Some(Margins {
                left: 700,
                right: 700,
                top: 300,
                bottom: 300,
            }),
            ..SlideFormat::default()
        };
        let whole = Options {
            whole: true,
            ..Options::default()
        };
        let mut far = apart.clone();
        far[0].1 = "one two three four".into();
        let cues = verse_cues(&far, &whole, &narrow, output);
        let first = cues[0].text().unwrap();
        let reference = first.marks().reference.clone().unwrap();
        assert!(first.content()[..reference.start].trim().contains('\n'));
    }

    #[test]
    fn styled_cue_resolves_the_whole_format() {
        let format = crate::format::tests::full();
        let slide = Slide {
            elements: Default::default(),
            verse: None,
            label: "Verse".into(),
            text: "Original refrain".into(),
            format: format.clone(),
            background: None,
        };
        let resolved = Resolved::bundled(&format);
        let version = ContentVersion { id: 9, revision: 4 };
        let styled = cue(version, &slide, &resolved, EXTENT, CAPS, None, black()).unwrap();
        let text = styled.text().unwrap();
        // The fixture asks for bold, and a real bundled Bold face exists.
        assert_eq!(text.font(), fonts::BUNDLED_BOLD);
        let style = text.style();
        assert_eq!(style.color, [255, 128, 0]);
        assert_eq!(style.align, Align::Right);
        assert_eq!(style.valign, VAlign::Bottom);
        assert!(style.underline && !style.italic && !style.synth_italic && !style.synth_bold);
        assert_eq!(
            style.outline,
            Some(OutlineStyle {
                color: [0, 0, 0],
                size: 7,
                opacity: 100,
                edge: Default::default(),
            })
        );
        assert_eq!(
            style.shadow,
            Some(ShadowStyle {
                color: [0, 0, 0],
                angle: 315,
                offset: 18,
                blur: 9,
                opacity: 90,
            })
        );
        // Fixed 78 on the reference canvas is 78 px at 1080 lines.
        assert_eq!(text.font_size(), 78);
        // A disabled shadow stays absent even when the format carries it.
        let off = SlideFormat {
            shadow: Some(Shadow {
                enabled: false,
                ..format.shadow.unwrap()
            }),
            ..format
        };
        let off_slide = Slide {
            format: off.clone(),
            ..slide.clone()
        };
        let cue = cue(
            version,
            &off_slide,
            &Resolved::bundled(&off),
            EXTENT,
            CAPS,
            None,
            black(),
        )
        .unwrap();
        assert_eq!(cue.text().unwrap().style().shadow, None);
    }

    #[test]
    fn fixed_size_scales_with_height_and_is_refused_when_unshowable() {
        let format = SlideFormat {
            size: Some(Size::Fixed(78)),
            ..Default::default()
        };
        let slide = Slide {
            elements: Default::default(),
            verse: None,
            label: "Verse".into(),
            text: "A much longer line of original lyrics\nand a second one".into(),
            format: format.clone(),
            background: None,
        };
        let resolved = Resolved::bundled(&format);
        let version = ContentVersion { id: 9, revision: 5 };
        // 78 px does not fit 48 wide letters at 1080 lines: refused.
        let unshowable = Slide {
            text: "W".repeat(48),
            ..slide.clone()
        };
        assert_eq!(
            cue(version, &unshowable, &resolved, EXTENT, CAPS, None, black()).err(),
            Some(PrepareError::InvalidScene)
        );
        // Shorter text fits, and the size scales with the output height.
        let fits = Slide {
            text: "Refrain".into(),
            ..slide.clone()
        };
        for (height, expected) in [(1080, 78), (720, 52), (1600, 116)] {
            let extent = Extent {
                width: 1920,
                height,
            };
            let cue = cue(version, &fits, &resolved, extent, CAPS, None, black()).unwrap();
            assert_eq!(cue.text().unwrap().font_size(), expected, "{height}");
        }
        // The Auto fit keeps using the resolved face and the cap.
        let auto = Slide {
            format: Default::default(),
            ..slide
        };
        let auto_resolved = Resolved::bundled(&auto.format);
        let cue = cue(
            version,
            &auto,
            &auto_resolved,
            EXTENT,
            CAPS,
            Some(60),
            black(),
        )
        .unwrap();
        assert_eq!(cue.text().unwrap().font_size(), 60);
    }

    #[test]
    fn fit_size_fits_lines_width_and_synthetic_styles() {
        let plain = Resolved::bundled(&SlideFormat::default());
        let small = fit_size("one line", &plain, EXTENT).unwrap();
        assert_eq!(small, ((1080. - 64.) / 6.) as u16);
        let large = Extent {
            width: 2560,
            height: 1600,
        };
        assert_eq!(fit_size("one line", &plain, large), Some(256));
        let uhd = Extent {
            width: 3840,
            height: 2160,
        };
        assert_eq!(fit_size("one line", &plain, uhd), Some(MAX_FONT_SIZE));
        let narrow = fit_size(&"i".repeat(60), &plain, EXTENT).unwrap();
        let wide = fit_size(&"W".repeat(60), &plain, EXTENT).unwrap();
        assert!(wide < narrow, "{wide} {narrow}");
        let many = vec!["line"; 32].join("\n");
        let fitted = fit_size(&many, &plain, EXTENT).unwrap();
        assert!(f32::from(fitted) * LINE_HEIGHT * 32. <= 1080. - 64.);
        assert_eq!(fit_size(&vec!["line"; 33].join("\n"), &plain, EXTENT), None);
        assert_eq!(fit_size(&"x".repeat(4097), &plain, EXTENT), None);
        assert_eq!(fit_size("\u{4e2d}", &plain, EXTENT), None, "no glyph");
        assert_eq!(
            fit_size(
                "x",
                &plain,
                Extent {
                    width: 4161,
                    height: 1080
                }
            ),
            None
        );
        assert_eq!(
            fit_size(
                "x",
                &plain,
                Extent {
                    width: 64,
                    height: 400
                }
            ),
            None
        );
        // Synthetic styles reserve margin, so a width-bound styled fit never
        // out-sizes the plain fit. Height-capped fits meet the same cap, and
        // `bold_face` below shows a real bold face fits at the plain size.
        let styled = Resolved::bundled(&SlideFormat {
            bold: Some(true),
            italic: Some(true),
            ..Default::default()
        });
        let text = "W".repeat(60);
        let plain_fit = fit_size(&text, &plain, EXTENT).unwrap();
        let styled_fit = fit_size(&text, &styled, EXTENT).unwrap();
        assert!(styled_fit < plain_fit, "{text}");
        assert!(styled_fit > 0);
        // So does the reference in a style of its own.
        let label = "W".repeat(20);
        let marks = Marks {
            reference: Some(0..label.len()),
            ..Marks::default()
        };
        let room = lyrics_box(EXTENT, None, 0).unwrap();
        let fit = |own| fit_in(&label, &marks, &plain.clone().with_parts(None, own), room);
        // The same letters, slanted.
        let slanted = Resolved::bundled(&SlideFormat {
            italic: Some(true),
            ..Default::default()
        });
        assert!(fit(Some(slanted)) < fit(None));
        // A bold face fits at the plain size: the margin is for synthesis.
        let bold_face = Resolved::bundled(&SlideFormat {
            bold: Some(true),
            ..Default::default()
        });
        assert_eq!(
            fit_size("Signal", &bold_face, EXTENT),
            fit_size("Signal", &plain, EXTENT)
        );
    }

    #[test]
    fn empty_slide_is_background_only_and_tiny_surface_is_rejected() {
        let blank = Slide {
            elements: Default::default(),
            verse: None,
            label: "Blank".into(),
            text: String::new(),
            format: Default::default(),
            background: None,
        };
        let version = ContentVersion { id: 9, revision: 2 };
        assert!(
            cue(
                version,
                &blank,
                &Resolved::bundled(&blank.format),
                EXTENT,
                CAPS,
                Some(40),
                black()
            )
            .unwrap()
            .text()
            .is_none()
        );
        let words = Slide {
            elements: Default::default(),
            verse: None,
            label: "Verse".into(),
            text: "words".into(),
            format: Default::default(),
            background: None,
        };
        let tiny = Extent {
            width: 60,
            height: 60,
        };
        assert_eq!(
            cue(
                version,
                &words,
                &Resolved::bundled(&words.format),
                tiny,
                CAPS,
                Some(40),
                black()
            )
            .err(),
            Some(PrepareError::InvalidScene)
        );
    }

    #[test]
    fn first_arrangement_orders_slides_and_falls_back_to_sections() {
        use crate::arrangement::{Occurrence, OccurrenceId, Variant, VariantId};
        let mut song = song(&[("Verse 1", "v1"), ("Chorus", "c"), ("Verse 2", "v2")]);
        assert_eq!(texts(&slides(&song)), ["v1", "c", "v2"]);
        let [v1, c, v2] = [0, 1, 2].map(|i| song.sections[i].id);
        let occurrence = |section| Occurrence {
            id: OccurrenceId(SectionId::allocate().0),
            section,
        };
        let variant = |name: &str, order: &[SectionId]| Variant {
            id: VariantId(SectionId::allocate().0),
            name: name.into(),
            occurrences: order.iter().copied().map(occurrence).collect(),
        };
        song.variants = vec![
            variant("Sunday", &[v1, c, v2, c, c]),
            variant("Short", &[v2]),
        ];
        let ordered = slides(&song);
        assert_eq!(texts(&ordered), ["v1", "c", "v2", "c", "c"]);
        assert_eq!(ordered[3].label, "Chorus");
        song.variants[0].occurrences.clear();
        assert_eq!(
            texts(&slides(&song)),
            ["v1", "c", "v2"],
            "empty arrangement"
        );
        song.variants[0] = variant("Broken", &[v2, SectionId::allocate()]);
        assert_eq!(
            texts(&slides(&song)),
            ["v1", "c", "v2"],
            "unresolved section"
        );
    }

    fn texts(slides: &[Slide]) -> Vec<&str> {
        slides.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn normalized_sizing_uses_the_smallest_auto_fitted_size() {
        let slides = slides(&song(&[
            ("Verse 1", "Short"),
            ("Blank", ""),
            (
                "Verse 2",
                "A much longer line of original lyrics\nand a second one",
            ),
        ]));
        let base_resolved = resolved(&slides);
        assert_eq!(
            size_cap(&slides, &base_resolved, EXTENT, Sizing::PerSlide),
            None
        );
        let cap = size_cap(&slides, &base_resolved, EXTENT, Sizing::Normalized).unwrap();
        let sizes: Vec<u16> = slides
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.text.is_empty())
            .map(|(i, s)| {
                let version = ContentVersion {
                    id: 9,
                    revision: i as u64,
                };
                let per_slide =
                    cue(version, s, &base_resolved[i], EXTENT, CAPS, None, black()).unwrap();
                let normalized = cue(
                    version,
                    s,
                    &base_resolved[i],
                    EXTENT,
                    CAPS,
                    Some(cap),
                    black(),
                )
                .unwrap();
                assert!(
                    normalized.text().unwrap().font_size() <= per_slide.text().unwrap().font_size()
                );
                normalized.text().unwrap().font_size()
            })
            .collect();
        assert_eq!(sizes, [cap, cap]);
        assert_eq!(
            cap,
            fit_size(&slides[2].text, &base_resolved[2], EXTENT).unwrap()
        );
        assert!(fit_size(&slides[0].text, &base_resolved[0], EXTENT).unwrap() > cap);
        // Slides the renderer would reject never shrink the others to nothing.
        let mut with_bad = slides.clone();
        with_bad.push(Slide {
            elements: Default::default(),
            verse: None,
            label: "Bad".into(),
            text: "\u{4e2d}".into(),
            format: Default::default(),
            background: None,
        });
        let bad_resolved = resolved(&with_bad);
        assert_eq!(
            size_cap(&with_bad, &bad_resolved, EXTENT, Sizing::Normalized),
            Some(cap)
        );
        assert_eq!(
            size_cap(
                &slides[1..2],
                &base_resolved[1..2],
                EXTENT,
                Sizing::Normalized
            ),
            None
        );
        // A Fixed-size slide is excluded from the cap but keeps its own size.
        let mut with_fixed = slides.clone();
        with_fixed[0].format.size = Some(Size::Fixed(20));
        let fixed_resolved = resolved(&with_fixed);
        assert_eq!(
            size_cap(&with_fixed, &fixed_resolved, EXTENT, Sizing::Normalized),
            Some(cap)
        );
        let version = ContentVersion { id: 9, revision: 1 };
        let fixed_cue = cue(
            version,
            &with_fixed[0],
            &fixed_resolved[0],
            EXTENT,
            CAPS,
            Some(cap.min(1)),
            black(),
        )
        .unwrap();
        assert_eq!(fixed_cue.text().unwrap().font_size(), 20);
    }

    fn numbered(count: usize) -> String {
        (1..=count)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn text_that_fits_is_one_page_and_overflow_splits_into_balanced_pages() {
        assert_eq!(PAGE_LINES, 16);
        assert_eq!(paginate(""), [""]);
        assert_eq!(paginate(&numbered(16)).len(), 1);
        let pages = paginate(&numbered(17));
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].lines().count(), 9);
        assert_eq!(pages[1].lines().count(), 8);
        let joined = pages.join("\n");
        assert_eq!(joined, numbered(17), "no line lost or reordered");
        assert_eq!(paginate(&numbered(33)).len(), 3);
    }

    #[test]
    fn pagination_is_deterministic_and_every_page_is_showable() {
        let text = numbered(40);
        assert_eq!(paginate(&text), paginate(&text));
        for page in paginate(&text) {
            assert!(page.lines().count() <= PAGE_LINES);
            assert!(page.len() <= MAX_TEXT_BYTES);
            assert!(page.lines().count() <= MAX_LINES);
        }
        let wide = vec!["x".repeat(600); 12].join("\n");
        let pages = paginate(&wide);
        assert!(pages.len() > 1, "byte budget forces a split");
        assert!(pages.iter().all(|p| p.len() <= PAGE_BYTES));
        assert_eq!(pages.join("\n"), wide);
    }

    #[test]
    fn a_long_line_is_cut_between_grapheme_clusters_not_inside_them() {
        let cluster = "e\u{301}\u{323}";
        let line = cluster.repeat(PAGE_BYTES);
        let pages = paginate(&line);
        assert!(pages.len() > 1);
        for page in &pages {
            assert!(page.len() <= PAGE_BYTES);
            assert!(!page.starts_with('\u{301}') && !page.starts_with('\u{323}'));
            assert_eq!(page.matches('e').count(), page.matches('\u{301}').count());
            assert_eq!(page.matches('e').count(), page.matches('\u{323}').count());
        }
        assert_eq!(pages.concat(), line);
        // CJK and emoji ZWJ sequences stay whole too.
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let pages = paginate(&family.repeat(PAGE_BYTES / 4));
        assert!(
            pages
                .iter()
                .all(|p| p.matches('\u{1f468}').count() * 2 == p.matches('\u{200d}').count())
        );
    }

    #[test]
    fn projection_follows_the_chosen_arrangement_and_marks_pages() {
        use crate::arrangement::{Occurrence, OccurrenceId, Variant, VariantId};
        let long = numbered(20);
        let mut song = song(&[
            ("Verse 1", "v1"),
            ("Chorus", long.as_str()),
            ("Verse 2", "v2"),
        ]);
        let [v1, c, v2] = [0, 1, 2].map(|i| song.sections[i].id);
        let variant = |name: &str, order: &[SectionId]| Variant {
            id: VariantId(SectionId::allocate().0),
            name: name.into(),
            occurrences: order
                .iter()
                .map(|section| Occurrence {
                    id: OccurrenceId(SectionId::allocate().0),
                    section: *section,
                })
                .collect(),
        };
        let full = variant("Full", &[v1, c, v2, c]);
        let short = variant("Short", &[v2, v1]);
        song.variants = vec![full.clone(), short.clone()];
        let default = project(&song, None);
        assert_eq!(default.slides.len(), default.pages.len());
        let labels: Vec<_> = default.slides.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Verse 1", "Chorus", "Chorus", "Verse 2", "Chorus", "Chorus"]
        );
        assert_eq!(default.pages[0], None);
        assert_eq!(default.pages[1], Some(Page { number: 1, of: 2 }));
        assert_eq!(default.pages[2], Some(Page { number: 2, of: 2 }));
        let chosen = project(&song, Some(short.id));
        assert_eq!(texts(&chosen.slides), ["v2", "v1"]);
        assert_eq!(chosen.pages, [None, None]);
        let unknown = project(&song, Some(VariantId(SectionId::allocate().0)));
        assert_eq!(unknown, default, "an unknown arrangement falls back");
        assert_eq!(slides(&song), default.slides);
    }

    fn wrapping(text: &str, size: Option<Size>) -> Slide {
        Slide {
            label: "Verse 1".into(),
            text: text.into(),
            format: SlideFormat {
                wrap: Some(true),
                size,
                ..SlideFormat::default()
            },
            background: None,
            verse: None,
            elements: Default::default(),
        }
    }

    fn built(slide: &Slide, resolved: &Resolved) -> Result<(String, u16), PrepareError> {
        let version = ContentVersion { id: 1, revision: 1 };
        let cue = cue(version, slide, resolved, EXTENT, CAPS, None, black())?;
        crate::text::layers(&cue).expect("the renderer draws it");
        let text = cue.text().unwrap();
        Ok((text.content().to_owned(), text.font_size()))
    }

    #[test]
    fn a_long_line_is_broken_between_words_and_gets_larger() {
        let words = "A long line of original words that goes on and on without an end in sight";
        let face = Resolved::bundled(&SlideFormat::default());
        let wrapped = wrapping(words, None);
        let mut whole = wrapped.clone();
        whole.format.wrap = None;
        let (text, small) = built(&whole, &face).unwrap();
        assert_eq!(text, words, "off unless it is chosen");
        whole.format.wrap = Some(false);
        assert_eq!(built(&whole, &face).unwrap(), (text, small));
        let (text, large) = built(&wrapped, &face).unwrap();
        assert!(large > 2 * small, "{large} {small}");
        assert!(text.lines().count() > 2);
        assert_eq!(text.replace('\n', " "), words, "between words");
        // One size larger, something does not fit.
        let room = lyrics_box(EXTENT, None, 0).unwrap();
        let next = broken(&wrapped, &face, room.width, large + 1).into_owned();
        assert!(fit_in(&next, &Marks::default(), &face, room).unwrap() <= large);
    }

    #[test]
    fn breaks_leave_short_lines_spaces_and_long_words_alone() {
        let face = Resolved::bundled(&SlideFormat::default());
        let at = |text: &str, width| {
            let slide = wrapping(text, None);
            broken(&slide, &face, width, 100).into_owned()
        };
        assert_eq!(at("one\n\n  two\n", 1000), "one\n\n  two\n");
        assert_eq!(at("one two", 250), "one\ntwo");
        // As wide as the two words, not as the space after them.
        let width = (270..500).find(|width| at("one two", *width) == "one two");
        assert_eq!(at("one two   ", width.unwrap()), "one two   ");
        assert_eq!(
            at("one  two ", 250),
            "one\ntwo ",
            "spaces are at neither end"
        );
        assert_eq!(at("   Wonderful", 250), "   Wonderful", "no empty line");
        assert_eq!(at("a Wonderful b", 250), "a\nWonderful\nb");
        assert_eq!(at("one-two", 250), "one-\ntwo");
        assert_eq!(at("one\u{a0}two", 250), "one\u{a0}two");
    }

    #[test]
    fn a_fixed_size_breaks_lines_instead_of_being_refused() {
        let face = Resolved::bundled(&SlideFormat::default());
        let words = "A long line of original words that goes on and on";
        let mut slide = wrapping(words, Some(Size::Fixed(120)));
        let (text, size) = built(&slide, &face).unwrap();
        assert_eq!(size, 120);
        assert!(text.lines().count() > 1);
        slide.format.wrap = None;
        assert_eq!(built(&slide, &face), Err(PrepareError::InvalidScene));
        // Slanted letters need room of their own beside the line.
        let mut slanted = wrapping("original words of it and more", None);
        slanted.format.italic = Some(true);
        let face = Resolved::bundled(&slanted.format);
        for size in 90..=150 {
            slanted.format.size = Some(Size::Fixed(size));
            assert_eq!(built(&slanted, &face).map(|(_, size)| size), Ok(size));
        }
        // More lines than there is room for are still refused.
        let many = wrapping(&words.repeat(4), Some(Size::Fixed(120)));
        assert_eq!(built(&many, &face), Err(PrepareError::InvalidScene));
    }

    #[test]
    fn capitals_that_need_more_lines_get_smaller_instead_of_being_refused() {
        let face = Resolved::bundled(&SlideFormat::default());
        let written = ["Amazing grace how sweet the sound"; 6].join("\n");
        let mut slide = wrapping(&written, Some(Size::Fixed(84)));
        assert_eq!(built(&slide, &face), Ok((written.clone(), 84)));
        slide.text = written.to_uppercase();
        slide.format.capitals = Some(crate::capitals::Capitals::Words);
        let (_, size) = built(&slide, &face).expect("shown as without word wrap");
        assert!((70..84).contains(&size), "{size}");
    }

    #[test]
    fn lines_that_fill_the_height_exactly_are_drawn() {
        let mut slide = wrapping(&["Ia"; 20].join("\n"), None);
        // 728 pixels: 20 lines of 28.
        slide.format.margins = Some(Margins {
            left: 48,
            top: 48,
            right: 48,
            bottom: 48,
        });
        let face = Resolved::bundled(&slide.format);
        let extent = Extent {
            width: 1280,
            height: 800,
        };
        let version = ContentVersion { id: 1, revision: 1 };
        let cue = cue(version, &slide, &face, extent, CAPS, None, black()).unwrap();
        assert_eq!(cue.text().unwrap().font_size(), 28);
        assert!(crate::text::layers(&cue).is_ok());
    }

    #[test]
    fn a_line_too_long_for_any_size_is_shown_broken() {
        let face = Resolved::bundled(&SlideFormat::default());
        let mut slide = wrapping("words of it ".repeat(333).trim_end(), None);
        assert!(built(&slide, &face).unwrap().1 > 20);
        slide.format.wrap = None;
        assert_eq!(built(&slide, &face), Err(PrepareError::InvalidScene));
    }

    #[test]
    fn a_wrapped_song_has_one_size_and_lines_that_fit_it() {
        let slides = [
            wrapping("Short", None),
            wrapping(&"Many original words ".repeat(20), None),
        ];
        let faces = [(); 2].map(|()| Resolved::bundled(&SlideFormat::default()));
        let cap = size_cap(&slides, &faces, EXTENT, Sizing::Normalized).unwrap();
        assert_eq!(cap, built(&slides[1], &faces[1]).unwrap().1);
        // One that no size can show does not make the others smaller.
        let lost = [slides[1].clone(), wrapping("\u{10fffd}", None)];
        let same = size_cap(&lost, &faces, EXTENT, Sizing::Normalized);
        assert_eq!(same, Some(cap));
        // A smaller size than its own has longer lines.
        let version = ContentVersion { id: 1, revision: 1 };
        let lines = |cap| {
            let built = cue(version, &slides[1], &faces[1], EXTENT, CAPS, cap, black());
            let built = built.unwrap();
            built.text().unwrap().content().lines().count()
        };
        assert!(lines(Some(cap / 2)) < lines(None));
    }

    #[test]
    fn verses_keep_their_lines_and_a_label_its_own() {
        let words = "A long line of original words that goes on and on without an end in sight";
        let face = Resolved::bundled(&SlideFormat::default());
        let mut slide = wrapping(words, None);
        let reference = Reference {
            text: "Verse 1".into(),
            before: true,
            side: Side::Words,
            spaced: false,
            only: false,
            shown: true,
        };
        slide.verse = Some(Verse {
            reference: Some(reference),
            ..Verse::default()
        });
        let (text, _) = built(&slide, &face).unwrap();
        let (label, rest) = text.split_once('\n').unwrap();
        assert_eq!(label, "Verse 1");
        assert!(rest.lines().count() > 1);
        slide.verse = Some(Verse::default());
        assert_eq!(built(&slide, &face).unwrap().0, words);
        slide.format.size = Some(Size::Fixed(120));
        let (text, size) = built(&slide, &face).unwrap();
        assert_eq!(text, words, "smaller instead");
        assert!(size < 120);
    }
}
