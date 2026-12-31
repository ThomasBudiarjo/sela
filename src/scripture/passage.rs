//! Selected verses as audience slides and reference labels (M4-04, M4-04a).
//!
//! Verses always go out in canonical order whatever order they were picked
//! in. Text is word-wrapped into lines here (the renderer fits lines, it does
//! not wrap them) and split into slides by `Options`.
use super::books::Book;
use super::model::{Inventory, VerseId};
use super::reference::{Reference, Span};
use crate::element;
use crate::i18n::Language;
use crate::scene::MAX_MARKED_NUMBERS;
use crate::slides::{self, VerseFont};
use std::{borrow::Cow, ops::Range};

/// Where a reference lands in one translation: the whole chapters it
/// touches (what the verse list shows) and the referenced verses inside
/// them (what gets selected).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Located {
    pub chapters: (VerseId, VerseId),
    pub selected: (VerseId, VerseId),
}

/// Why a parsed reference does not exist in a translation (VAL-BIBLE-009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The translation lacks the whole book (a New Testament only text).
    Book(Book),
    /// The translation lacks the chapter (another versification).
    Chapter(Book, u16),
    /// The chapter has only `count` verses here.
    Verse {
        book: Book,
        chapter: u16,
        count: u16,
    },
}

/// The whole chapters a reference touches in a translation, checking only
/// that the book and those chapters exist there (a translation switch keeps
/// the selected verses and reports the ones the new translation lacks).
pub fn chapters(
    reference: &Reference,
    inventory: &Inventory,
) -> Result<(VerseId, VerseId), Missing> {
    let book = reference.book();
    if !inventory.has_book(book) {
        return Err(Missing::Book(book));
    }
    let (first, last) = match reference.span() {
        Span::Chapters { first, last } => (first, last),
        Span::Verses { start, end } => (start.chapter, end.chapter),
    };
    for chapter in [first, last] {
        inventory
            .last_verse(book, chapter)
            .ok_or(Missing::Chapter(book, chapter))?;
    }
    let final_count = inventory.last_verse(book, last).unwrap_or(1);
    VerseId::new(book, first, 1)
        .zip(VerseId::new(book, last, final_count))
        .ok_or(Missing::Chapter(book, first))
}

/// Checks a reference against a translation's own verse inventory.
pub fn locate(reference: &Reference, inventory: &Inventory) -> Result<Located, Missing> {
    let book = reference.book();
    if !inventory.has_book(book) {
        return Err(Missing::Book(book));
    }
    let last = |chapter: u16| {
        inventory
            .last_verse(book, chapter)
            .ok_or(Missing::Chapter(book, chapter))
    };
    let at =
        |chapter, verse| VerseId::new(book, chapter, verse).ok_or(Missing::Chapter(book, chapter));
    let (first, final_chapter, start, end) = match reference.span() {
        Span::Chapters { first, last: end } => (first, end, (first, 1), (end, last(end)?)),
        Span::Verses { start, end } => (
            start.chapter,
            end.chapter,
            (start.chapter, start.verse),
            (end.chapter, end.verse),
        ),
    };
    let first_count = last(first)?;
    let final_count = last(final_chapter)?;
    for (chapter, verse, count) in [(start.0, start.1, first_count), (end.0, end.1, final_count)] {
        if verse > count {
            return Err(Missing::Verse {
                book,
                chapter,
                count,
            });
        }
    }
    Ok(Located {
        chapters: (at(first, 1)?, at(final_chapter, final_count)?),
        selected: (at(start.0, start.1)?, at(end.0, end.1)?),
    })
}

/// Where the reference goes (Reference Location).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    Before,
    #[default]
    After,
    /// On the last slide of verses that follow each other.
    Passage,
}

impl Place {
    pub const ALL: [Self; 3] = [Self::Before, Self::After, Self::Passage];
}

/// Options › Main Output › Scripture, with the defaults of EW8-OBS-056.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// Scripture Font, Verse Font and Reference Font.
    pub words_font: VerseFont,
    pub number_font: VerseFont,
    pub reference_font: VerseFont,
    pub numbers: bool,
    pub reference: bool,
    pub place: Place,
    /// Show Complete Passage: every slide has the reference of them all.
    pub whole: bool,
    pub indent: bool,
    pub abbreviated: bool,
    /// Additional Line Spacing: an empty line between words and reference.
    pub spaced: bool,
    /// Show Reference Only.
    pub only: bool,
    /// Break on new verse.
    pub apart: bool,
    /// Automatically Flow on Multiple Slides.
    pub flow: bool,
    /// Smallest words, at 1080 lines, before another slide begins.
    pub min_size: u16,
}

pub const MIN_SIZES: std::ops::RangeInclusive<u16> = 24..=120;
/// Sizes of a number and of the reference in percent of the words'.
pub const PART_SIZES: std::ops::RangeInclusive<u8> = 30..=100;

impl Default for Options {
    fn default() -> Self {
        Self {
            words_font: VerseFont::default(),
            number_font: VerseFont::default(),
            reference_font: VerseFont::default(),
            numbers: true,
            reference: true,
            place: Place::default(),
            whole: false,
            indent: true,
            abbreviated: false,
            spaced: false,
            only: false,
            apart: false,
            flow: true,
            min_size: 48,
        }
    }
}

/// The text box of a slide at 1080 lines (`slides::verse_room`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub width: u32,
    pub height: u32,
    /// The theme's own size of the words.
    pub fixed: Option<u16>,
    pub bold: bool,
    pub italic: bool,
}

/// The translation, as far as its references need it.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub inventory: &'a Inventory,
    pub language: Language,
    pub id: &'a str,
}

impl Source<'_> {
    /// "John 3:16-18 (KJV)".
    pub fn reference(&self, ids: &[VerseId], abbreviated: bool) -> String {
        let name = |book: Book| match abbreviated {
            true => book.abbreviation(self.language),
            false => book.name(self.language),
        };
        format!("{} ({})", labelled(ids, self.inventory, name), self.id)
    }
}

/// One audience slide of a passage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageSlide {
    /// Word-wrapped lines joined by `\n`.
    pub text: String,
    /// The verse numbers in `text`.
    pub numbers: Vec<Range<usize>>,
    /// The verses whose text is on this slide, in order.
    pub verses: Vec<VerseId>,
    /// The reference it shows, wrapped like the text.
    pub reference: Option<String>,
}

/// Without flow words may get this small, so that all are on one slide.
const LEAST_SIZE: u16 = 8;
/// A longer run without Latin letters is a script without spaces: it breaks
/// anywhere, as a word does that is wider than the line.
const LONG_WORD: usize = 24;
/// A reference of many passages ends in "..." after so many bytes. It is on a
/// slide beside the words and in titles.
const LONG_LABEL: usize = 200;

#[derive(Clone)]
struct Word {
    text: String,
    /// How much of its beginning is a verse number.
    number: usize,
    /// In ems of the words' size.
    width: f32,
    /// It follows the word before it without a space.
    glued: bool,
}

/// Widths of the bundled face stand in for the theme's, which is still being
/// looked for when verses are laid out. The renderer fits the lines to the box
/// with the real face, so another face changes the size, never what is shown.
struct Ruler<'a> {
    face: ttf_parser::Face<'a>,
    ascii: [f32; 128],
}

impl Ruler<'_> {
    fn new(bold: bool) -> Self {
        let font = match bold {
            true => crate::fonts::BUNDLED_BOLD,
            false => crate::fonts::BUNDLED,
        };
        let face = ttf_parser::Face::parse(font, 0).expect("bundled font");
        let mut ruler = Self {
            face,
            ascii: [0.; 128],
        };
        ruler.ascii = std::array::from_fn(|c| ruler.advance(char::from(c as u8)));
        ruler
    }

    fn advance(&self, c: char) -> f32 {
        let em = f32::from(self.face.units_per_em());
        let glyph = self.face.glyph_index(c);
        let advance = glyph.and_then(|glyph| self.face.glyph_hor_advance(glyph));
        advance.map_or(1., |advance| f32::from(advance) / em)
    }

    fn letter(&self, c: char) -> f32 {
        let known = self.ascii.get(c as usize).copied();
        known.unwrap_or_else(|| self.advance(c))
    }

    fn width(&self, text: &str) -> f32 {
        text.chars().map(|c| self.letter(c)).sum()
    }

    /// `line` is the longest line there can be, in ems.
    fn words(&self, (number, scale): (&str, f32), text: &str, line: f32) -> Vec<Word> {
        let mut words: Vec<Word> = Vec::new();
        let mut add = |text: &str, width, glued| {
            words.push(Word {
                text: text.to_owned(),
                number: 0,
                width,
                glued,
            });
        };
        for word in text.split_whitespace() {
            let width = self.width(word);
            let latin = |c: char| c.is_ascii_alphabetic();
            let unspaced = word.chars().count() > LONG_WORD && !word.contains(latin);
            if width <= line && !unspaced {
                add(word, width, false);
                continue;
            }
            for (at, c) in word.char_indices() {
                add(c.encode_utf8(&mut [0; 4]), self.letter(c), at > 0);
            }
        }
        if number.is_empty() {
            return words;
        }
        // The number stays with the word after it.
        let width = self.width(number) * scale;
        match words.first_mut() {
            Some(first) => {
                first.text = format!("{number} {}", first.text);
                first.number = number.len();
                first.width += width + self.ascii[usize::from(b' ')];
            }
            None => words.push(Word {
                text: number.to_owned(),
                number: number.len(),
                width,
                glued: false,
            }),
        }
        words
    }

    /// Greedy lines at most `width` ems long, and whether all are. A word that
    /// is longer has a line of its own.
    fn wrap(&self, words: &[Word], width: f32) -> (Vec<Range<usize>>, bool) {
        let space = self.ascii[usize::from(b' ')];
        let mut lines: Vec<Range<usize>> = Vec::new();
        let (mut length, mut all) = (0., true);
        for (at, word) in words.iter().enumerate() {
            let gap = if word.glued { 0. } else { space };
            match lines.last_mut() {
                Some(line) if length + gap + word.width <= width => {
                    line.end = at + 1;
                    length += gap + word.width;
                }
                _ => {
                    lines.push(at..at + 1);
                    length = word.width;
                    all &= length <= width;
                }
            }
        }
        (lines, all)
    }
}

/// Joins wrapped words, and says where the numbers are.
fn joined(words: &[Word], lines: &[Range<usize>]) -> (String, Vec<Range<usize>>) {
    let (mut text, mut numbers) = (String::new(), Vec::new());
    for line in lines {
        for at in line.clone() {
            let word = &words[at];
            if at == line.start {
                text.push_str(if text.is_empty() { "" } else { "\n" });
            } else if !word.glued {
                text.push(' ');
            }
            if word.number > 0 {
                numbers.push(text.len()..text.len() + word.number);
            }
            text.push_str(&word.text);
        }
    }
    (text, numbers)
}

/// Lays verses out on slides of one size.
struct Setter<'a> {
    ruler: Ruler<'a>,
    /// Of the reference.
    small: Ruler<'a>,
    options: &'a Options,
    room: Room,
}

struct Set {
    lines: Vec<Range<usize>>,
    reference: Vec<Range<usize>>,
    /// The box has room for the lines.
    holds: bool,
    /// And none is wider than it.
    fits: bool,
}

impl Setter<'_> {
    /// Lengths of a line of words and of one of the reference, in ems.
    fn widths(&self, size: u16) -> (f32, f32) {
        let room = self.room.width as f32;
        let style = self.options.reference_font.style;
        let italic = style.map_or(self.room.italic, |(_, italic)| italic);
        // The renderer's own margin for shaping (`slides::fit_in`).
        let of = |size: f32, italic| {
            let slant = if italic { slides::SYNTH_ITALIC_EM } else { 0. };
            ((room / size - slant) / 1.05).max(0.)
        };
        let size = f32::from(size);
        let indent = match self.options.indent {
            true => slides::reference_indent(self.room.width) as f32,
            false => 0.,
        };
        let small = of(size * self.reference_scale(), italic);
        (of(size, self.room.italic), small * (1. - indent / room))
    }

    fn reference_scale(&self) -> f32 {
        f32::from(self.options.reference_font.percent) / 100.
    }

    /// Words and their reference at this size.
    fn set(&self, words: &[Word], label: &[Word], size: u16) -> Set {
        let (width, small_width) = self.widths(size);
        let (lines, all) = self.ruler.wrap(words, width);
        let (reference, _) = self.small.wrap(label, small_width);
        let small = match reference.len() {
            0 => 0,
            lines => lines + usize::from(self.options.spaced),
        };
        // With the breaks between them, also the empty line.
        let bytes: usize = words.iter().chain(label).map(|w| w.text.len() + 1).sum();
        let numbers = words.iter().filter(|word| word.number > 0).count();
        let height = lines.len() as f32 + small as f32 * self.reference_scale();
        let holds = height * f32::from(size) * slides::LINE_HEIGHT <= self.room.height as f32
            && lines.len() + small <= slides::MAX_LINES
            && bytes < slides::MAX_TEXT_BYTES
            && numbers <= MAX_MARKED_NUMBERS;
        Set {
            lines,
            reference,
            holds,
            fits: holds && all,
        }
    }

    fn least(&self) -> u16 {
        match (self.room.fixed, self.options.flow) {
            (_, false) => LEAST_SIZE,
            (Some(size), _) => size.max(1),
            (None, _) => self.options.min_size,
        }
    }

    /// The largest size at which they fit. At the least one they need not.
    fn largest(&self, words: &[Word], reference: &[Word]) -> Set {
        let least = self.least();
        let most = match self.room.fixed {
            Some(size) => size,
            None => (self.room.height / 6) as u16,
        };
        let (mut low, mut high) = (least, most.max(least));
        while low < high {
            let size = high - (high - low) / 2;
            if self.set(words, reference, size).fits {
                low = size;
            } else {
                high = size - 1;
            }
        }
        self.set(words, reference, low)
    }
}

/// Splits verses into slides, wrapped to the lines their box has room for. A
/// slide takes verses as long as its words stay `min_size` or larger. It breaks
/// between verses, unless one alone needs more than a slide: that one is shared
/// out evenly, so its last slide is not a line of two words. Verses that do not
/// follow each other have slides of their own (EasyWorship's manual). A verse in
/// another chapter than the one before it gets `chapter:verse`.
pub fn paginate(
    verses: &[(VerseId, String)],
    options: &Options,
    room: Room,
    source: Source,
) -> Vec<PassageSlide> {
    let setter = Setter {
        ruler: Ruler::new(room.bold),
        small: Ruler::new(
            options
                .reference_font
                .style
                .map_or(room.bold, |(bold, _)| bold),
        ),
        options,
        room,
    };
    let ruler = &setter.ruler;
    let number_scale = f32::from(options.number_font.percent) / 100.;
    let mut sorted: Vec<&(VerseId, String)> = verses.iter().collect();
    sorted.sort_by_key(|(id, _)| *id);
    sorted.dedup_by_key(|(id, _)| *id);
    let all: Vec<VerseId> = sorted.iter().map(|(id, _)| *id).collect();
    let least = setter.least();
    let (line, small_line) = setter.widths(least);
    let refer = |ids: &[VerseId]| match options.reference {
        true => {
            let text = source.reference(ids, options.abbreviated);
            setter.small.words(("", 0.), &text, small_line)
        }
        false => Vec::new(),
    };
    let whole = options.whole.then(|| refer(&all));
    let reference = |ids: &[VerseId]| match &whole {
        Some(whole) => Cow::Borrowed(whole.as_slice()),
        None => Cow::Owned(refer(ids)),
    };
    let mut slides: Vec<PassageSlide> = Vec::new();
    let mut push = |ids: &[VerseId], words: &[Word]| {
        let reference = reference(ids);
        let mut set = setter.largest(words, &reference);
        // One that is too much for the box may be too much for the renderer.
        let taken = set.lines.len() + usize::from(options.spaced);
        let left = slides::MAX_LINES.saturating_sub(taken);
        set.reference.truncate(left);
        let (text, numbers) = joined(words, &set.lines);
        slides.push(PassageSlide {
            text,
            numbers,
            verses: ids.to_vec(),
            reference: Some(joined(&reference, &set.reference).0).filter(|r| !r.is_empty()),
        });
    };
    let mut ids: Vec<VerseId> = Vec::new();
    let mut words: Vec<Word> = Vec::new();
    let mut previous: Option<VerseId> = None;
    for (id, text) in sorted {
        let number = match previous {
            _ if !options.numbers => String::new(),
            Some(p) if (p.book, p.chapter) != (id.book, id.chapter) => {
                format!("{}:{}", id.chapter, id.verse)
            }
            _ => id.verse.to_string(),
        };
        let on = previous.is_some_and(|p| follows(p, *id, source.inventory)) || !options.flow;
        previous = Some(*id);
        if (options.apart || !on) && !ids.is_empty() {
            push(&ids, &words);
            ids.clear();
            words.clear();
        }
        let before = words.len();
        words.extend(ruler.words((&number, number_scale), text, line));
        ids.push(*id);
        if setter.set(&words, &reference(&ids), least).fits {
            continue;
        }
        let own = words.split_off(before);
        ids.pop();
        if !ids.is_empty() {
            push(&ids, &words);
            ids.clear();
        }
        ids.push(*id);
        words = own;
        let mut label = reference(&ids);
        let Set { lines, fits, .. } = setter.set(&words, &label, least);
        // A schedule file may have a verse without words.
        if fits || lines.is_empty() {
            continue;
        }
        let part = |lines: &[Range<usize>]| lines[0].start..lines[lines.len() - 1].end;
        let holds = |lines: &[Range<usize>], label: &[Word]| {
            setter.set(&words[part(lines)], label, least).holds
        };
        // Where the reference alone is too much, all of it gets smaller.
        if !lines.chunks(1).all(|line| holds(line, &label)) {
            label = Cow::Owned(Vec::new());
        }
        // As few slides as it takes, with as many lines on each.
        let (mut count, mut most) = (1, lines.len());
        while count < most {
            let middle = (count + most) / 2;
            let mut parts = lines.chunks(lines.len().div_ceil(middle));
            if parts.all(|lines| holds(lines, &label)) {
                most = middle;
            } else {
                count = middle + 1;
            }
        }
        for lines in lines.chunks(lines.len().div_ceil(count)) {
            push(&ids, &words[part(lines)]);
        }
        ids.clear();
        words.clear();
    }
    if !ids.is_empty() {
        push(&ids, &words);
    }
    if options.place == Place::Passage && !options.only {
        let ends: Vec<_> = slides
            .iter()
            .map(|s| (s.verses[0], s.verses[s.verses.len() - 1]))
            .collect();
        for (slide, pair) in slides.iter_mut().zip(ends.windows(2)) {
            let (last, next) = (pair[0].1, pair[1].0);
            if last == next || follows(last, next, source.inventory) {
                slide.reference = None;
            }
        }
    }
    slides
}

/// Verses as the words of a text box: all in one, with small raised numbers and
/// the reference on lines of its own, where `options` has them. `None` when they
/// are too many for one.
pub fn boxed(
    verses: &[(VerseId, String)],
    options: &Options,
    room: Room,
    source: Source,
) -> Option<String> {
    // All words of a box have one size.
    let mut one = Options {
        flow: false,
        apart: false,
        indent: false,
        ..options.clone()
    };
    one.number_font.percent = 100;
    one.reference_font.percent = 100;
    let mut slides = paginate(verses, &one, room, source).into_iter();
    let (Some(slide), None) = (slides.next(), slides.next()) else {
        return None;
    };
    let mut text = slide.text;
    for at in slide.numbers.into_iter().rev() {
        // There is no small colon. The reference has the chapters.
        let verse = raised(text[at.clone()].rsplit(':').next().unwrap_or_default());
        text.replace_range(at, &verse);
    }
    let gap = if options.spaced { "\n\n" } else { "\n" };
    let text = match (slide.reference, options.place) {
        (None, _) => text,
        (Some(reference), Place::Before) => format!("{reference}{gap}{text}"),
        (Some(reference), _) => format!("{text}{gap}{reference}"),
    };
    let fits = text.len() <= element::MAX_WORDS && text.split('\n').count() <= element::MAX_LINES;
    fits.then_some(text)
}

const RAISED: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

fn raised(number: &str) -> String {
    let digits = number.bytes().filter(u8::is_ascii_digit);
    digits.map(|d| RAISED[usize::from(d - b'0')]).collect()
}

/// The digit a small raised one stands for, for a face without those.
pub fn lowered(c: char) -> Option<char> {
    let digit = RAISED.iter().position(|raised| *raised == c)?;
    char::from_digit(digit as u32, 10)
}

/// `b` is the next verse after `a`, also across the end of a chapter.
fn follows(a: VerseId, b: VerseId, inventory: &Inventory) -> bool {
    a.book == b.book
        && ((a.chapter == b.chapter && a.verse + 1 == b.verse)
            || (a.chapter + 1 == b.chapter
                && b.verse == 1
                && inventory.last_verse(a.book, a.chapter) == Some(a.verse)))
}

/// The reference for a set of verses, in canonical order: consecutive
/// verses join into ranges (across a chapter end when `inventory` shows the
/// chapter ended), other verses of the same chapter follow after a comma,
/// another chapter or book after a semicolon. `John 3:16-18`,
/// `John 3:16, 18`, `John 3:36-4:2`, `John 3:16; Romans 5:8`. A long one is cut
/// (`LONG_LABEL`).
pub fn label(ids: &[VerseId], inventory: &Inventory, language: Language) -> String {
    labelled(ids, inventory, |book| book.name(language))
}

fn labelled(ids: &[VerseId], inventory: &Inventory, name: impl Fn(Book) -> &'static str) -> String {
    let mut ids = ids.to_vec();
    ids.sort();
    ids.dedup();
    let mut runs: Vec<(VerseId, VerseId)> = Vec::new();
    for id in ids {
        match runs.last_mut() {
            Some((_, end)) if follows(*end, id, inventory) => *end = id,
            _ => runs.push((id, id)),
        }
    }
    let mut out = String::new();
    let mut last: Option<VerseId> = None;
    for (start, end) in runs {
        if out.len() >= LONG_LABEL {
            out.push_str(", ...");
            break;
        }
        let range = if end == start {
            None
        } else if end.chapter == start.chapter {
            Some(end.verse.to_string())
        } else {
            Some(format!("{}:{}", end.chapter, end.verse))
        };
        match last {
            Some(previous) if previous.book == start.book && previous.chapter == start.chapter => {
                out.push_str(&format!(", {}", start.verse));
            }
            Some(previous) if previous.book == start.book => {
                out.push_str(&format!("; {}:{}", start.chapter, start.verse));
            }
            Some(_) => out.push_str(&format!(
                "; {} {}:{}",
                name(start.book),
                start.chapter,
                start.verse
            )),
            None => out.push_str(&format!(
                "{} {}:{}",
                name(start.book),
                start.chapter,
                start.verse
            )),
        }
        if let Some(range) = range {
            out.push('-');
            out.push_str(&range);
        }
        last = Some(end);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripture::Book;

    fn v(book: u8, chapter: u16, verse: u16) -> VerseId {
        VerseId::new(Book::from_number(book).unwrap(), chapter, verse).unwrap()
    }

    fn inventory() -> Inventory {
        let mut inventory = Inventory::default();
        for verse in 1..=36 {
            inventory.add(v(43, 3, verse));
        }
        for verse in 1..=54 {
            inventory.add(v(43, 4, verse));
        }
        inventory
    }

    #[test]
    fn labels_join_runs_and_cross_chapter_ranges() {
        let inv = inventory();
        let en = Language::English;
        assert_eq!(label(&[v(43, 3, 16)], &inv, en), "John 3:16");
        assert_eq!(
            label(&[v(43, 3, 18), v(43, 3, 16), v(43, 3, 17)], &inv, en),
            "John 3:16-18"
        );
        assert_eq!(
            label(&[v(43, 3, 16), v(43, 3, 18)], &inv, en),
            "John 3:16, 18"
        );
        assert_eq!(
            label(
                &[v(43, 3, 35), v(43, 3, 36), v(43, 4, 1), v(43, 4, 2)],
                &inv,
                en
            ),
            "John 3:35-4:2"
        );
        // Without knowing chapter 3 ends at 36, 3:35 and 4:1 do not join.
        assert_eq!(
            label(&[v(43, 3, 35), v(43, 4, 1)], &inv, en),
            "John 3:35; 4:1"
        );
        assert_eq!(
            label(&[v(43, 3, 16), v(45, 5, 8)], &inv, en),
            "John 3:16; Romans 5:8"
        );
        assert_eq!(
            label(&[v(43, 3, 16), v(43, 3, 17)], &inv, Language::Indonesian),
            "Yohanes 3:16-17"
        );
        assert_eq!(label(&[], &inv, en), "");
    }

    #[test]
    fn references_are_located_in_the_translations_own_versification() {
        let inv = inventory();
        let reference = |text| crate::scripture::parse(text).unwrap();
        assert_eq!(
            locate(&reference("John 3:16-18"), &inv),
            Ok(Located {
                chapters: (v(43, 3, 1), v(43, 3, 36)),
                selected: (v(43, 3, 16), v(43, 3, 18)),
            })
        );
        assert_eq!(
            locate(&reference("John 3:36-4:2"), &inv),
            Ok(Located {
                chapters: (v(43, 3, 1), v(43, 4, 54)),
                selected: (v(43, 3, 36), v(43, 4, 2)),
            })
        );
        assert_eq!(
            locate(&reference("John 4"), &inv),
            Ok(Located {
                chapters: (v(43, 4, 1), v(43, 4, 54)),
                selected: (v(43, 4, 1), v(43, 4, 54)),
            })
        );
        let john = Book::from_number(43).unwrap();
        assert_eq!(
            locate(&reference("John 3:37"), &inv),
            Err(Missing::Verse {
                book: john,
                chapter: 3,
                count: 36
            })
        );
        assert_eq!(
            locate(&reference("John 3:1-4:60"), &inv),
            Err(Missing::Verse {
                book: john,
                chapter: 4,
                count: 54
            })
        );
        assert_eq!(
            locate(&reference("John 5:1"), &inv),
            Err(Missing::Chapter(john, 5))
        );
        assert_eq!(
            locate(&reference("John 2-3"), &inv),
            Err(Missing::Chapter(john, 2))
        );
        assert_eq!(
            locate(&reference("Gen 1:1"), &inv),
            Err(Missing::Book(Book::from_number(1).unwrap()))
        );
        // A switch only needs the chapters: John 3:30-4:60 still lists both.
        assert_eq!(
            chapters(&reference("John 3:30-4:60"), &inv),
            Ok((v(43, 3, 1), v(43, 4, 54)))
        );
        assert_eq!(
            chapters(&reference("John 5"), &inv),
            Err(Missing::Chapter(john, 5))
        );
        assert_eq!(
            chapters(&reference("Gen 1"), &inv),
            Err(Missing::Book(Book::from_number(1).unwrap()))
        );
    }

    fn verses(list: &[(VerseId, &str)]) -> Vec<(VerseId, String)> {
        list.iter().map(|(id, t)| (*id, t.to_string())).collect()
    }

    fn flat(slide: &PassageSlide) -> String {
        slide.text.replace('\n', " ")
    }

    /// 1920x1080 inside the default inset.
    const ROOM: Room = Room {
        width: 1856,
        height: 1016,
        fixed: None,
        bold: false,
        italic: false,
    };

    fn laid(list: &[(VerseId, String)], options: Options) -> Vec<PassageSlide> {
        laid_in(list, options, ROOM)
    }

    fn laid_in(list: &[(VerseId, String)], options: Options, room: Room) -> Vec<PassageSlide> {
        let inventory = inventory();
        let source = Source {
            inventory: &inventory,
            language: Language::Indonesian,
            id: "TST",
        };
        paginate(list, &options, room, source)
    }

    /// The passage of John 3, each verse `words` words long.
    fn passage(range: std::ops::RangeInclusive<u16>, words: usize) -> Vec<(VerseId, String)> {
        range
            .map(|n| (v(43, 3, n), vec!["perkataan"; words].join(" ")))
            .collect()
    }

    fn references(slides: &[PassageSlide]) -> Vec<Option<&str>> {
        slides.iter().map(|s| s.reference.as_deref()).collect()
    }

    #[test]
    fn a_short_passage_is_one_slide_with_marked_numbers_and_its_reference() {
        let list = verses(&[
            (v(43, 4, 1), "Next chapter."),
            (v(43, 3, 36), "Last."),
            (v(43, 3, 35), "First."),
        ]);
        let slides = laid(&list, Options::default());
        assert_eq!(slides.len(), 1);
        let slide = &slides[0];
        assert_eq!(flat(slide), "35 First. 36 Last. 4:1 Next chapter.");
        let numbers = slide.numbers.iter().map(|n| &slide.text[n.clone()]);
        assert_eq!(numbers.collect::<Vec<_>>(), ["35", "36", "4:1"]);
        assert_eq!(slide.verses, [v(43, 3, 35), v(43, 3, 36), v(43, 4, 1)]);
        assert_eq!(slide.reference.as_deref(), Some("Yohanes 3:35-4:1 (TST)"));
        let plain = Options {
            numbers: false,
            reference: false,
            ..Options::default()
        };
        let slides = laid(&list, plain);
        assert_eq!(flat(&slides[0]), "First. Last. Next chapter.");
        assert_eq!((slides[0].numbers.len(), &slides[0].reference), (0, &None));
    }

    #[test]
    fn verses_in_a_text_box_are_one_text_with_raised_numbers() {
        let room = Room {
            width: 1536,
            height: 636,
            ..ROOM
        };
        let inventory = inventory();
        let source = Source {
            inventory: &inventory,
            language: Language::Indonesian,
            id: "TST",
        };
        let put =
            |list: &[(VerseId, String)], options: &Options| boxed(list, options, room, source);
        let flat = |text: &str| text.replace('\n', " ");
        // Also verses that do not follow each other, and of two chapters.
        let list = verses(&[
            (v(43, 4, 1), "Next."),
            (v(43, 3, 16), "First."),
            (v(43, 3, 28), "Second."),
        ]);
        let default = Options::default();
        let (words, reference) = ("¹⁶ First. ²⁸ Second. ¹ Next.", "3:16, 28; 4:1 (TST)");
        let text = put(&list, &default).unwrap();
        let (before, after) = text.split_once("\nYohanes ").unwrap();
        assert_eq!([flat(before), flat(after)], [words, reference]);
        let other = Options {
            place: Place::Before,
            spaced: true,
            numbers: false,
            abbreviated: true,
            apart: true,
            only: true,
            ..Options::default()
        };
        let text = put(&list, &other).unwrap();
        let (before, after) = text.split_once("\n\n").unwrap();
        let shown = ["Yoh 3:16, 28; 4:1 (TST)", "First. Second. Next."];
        assert_eq!([flat(before), flat(after)], shown);
        // Long lines are broken, and what a box cannot hold is refused.
        let long = put(&passage(1..=4, 30), &default).unwrap();
        assert!(long.lines().count() > 6, "{long}");
        assert_eq!(put(&passage(1..=8, 30), &default), None);
        // Sizes of the parts and the indent are not of a box: its lines are those
        // of one size.
        let mut parts = Options {
            indent: false,
            ..default.clone()
        };
        assert_eq!(put(&passage(1..=4, 30), &parts), Some(long.clone()));
        parts.number_font.percent = 30;
        assert_eq!(put(&passage(1..=4, 30), &parts), Some(long.clone()));
        parts.reference_font.percent = 30;
        assert_eq!(put(&passage(1..=4, 30), &parts), Some(long));
        assert_eq!(put(&[], &default), None);
        assert_eq!(lowered('⁷'), Some('7'));
        assert_eq!(lowered('7'), None);
    }

    #[test]
    fn verses_apart_from_each_other_have_slides_of_their_own() {
        let list = verses(&[
            (v(43, 3, 16), "a"),
            (v(43, 3, 17), "b"),
            (v(43, 3, 19), "c"),
        ]);
        let texts = |options| laid(&list, options).iter().map(flat).collect::<Vec<_>>();
        assert_eq!(texts(Options::default()), ["16 a 17 b", "19 c"]);
        let apart = Options {
            apart: true,
            ..Options::default()
        };
        assert_eq!(texts(apart), ["16 a", "17 b", "19 c"]);
        let together = Options {
            flow: false,
            ..Options::default()
        };
        assert_eq!(texts(together), ["16 a 17 b 19 c"]);
    }

    #[test]
    fn a_larger_smallest_size_makes_more_slides_and_no_flow_makes_one() {
        let list = passage(1..=12, 20);
        let count = |min_size, flow| {
            let options = Options {
                min_size,
                flow,
                ..Options::default()
            };
            let slides = laid(&list, options);
            let words: Vec<String> = slides.iter().map(flat).collect();
            let all: Vec<String> = list
                .iter()
                .map(|(id, text)| format!("{} {text}", id.verse))
                .collect();
            assert_eq!(words.join(" "), all.join(" "), "nothing lost");
            slides.len()
        };
        let (small, large) = (count(48, true), count(96, true));
        assert!(1 < small && small < large, "{small} {large}");
        assert_eq!(count(96, false), 1);
        // A size of the theme's own counts in place of the smallest.
        let fixed = Room {
            fixed: Some(96),
            ..ROOM
        };
        assert_eq!(laid_in(&list, Options::default(), fixed).len(), large);
    }

    #[test]
    fn a_long_verse_is_shared_out_evenly() {
        for words in [120, 131, 150, 200, 333] {
            let slides = laid(&passage(9..=9, words), Options::default());
            assert!(slides.len() > 1, "{words}");
            let count = |s: &PassageSlide| s.text.split_whitespace().count();
            let (first, last) = (count(&slides[0]), count(&slides[slides.len() - 1]));
            assert!(last * 2 > first, "{words}: {first} {last}");
            assert!(slides[0].text.starts_with("9 "));
            assert!(slides[1].numbers.is_empty());
            assert_eq!(slides.iter().map(count).sum::<usize>(), words + 1);
        }
    }

    #[test]
    fn the_reference_goes_where_the_options_say() {
        let list = passage(16..=18, 6);
        let at = |change: fn(&mut Options)| {
            let mut options = Options {
                apart: true,
                abbreviated: true,
                ..Options::default()
            };
            change(&mut options);
            laid(&list, options)
        };
        let own = ["Yoh 3:16 (TST)", "Yoh 3:17 (TST)", "Yoh 3:18 (TST)"];
        assert_eq!(references(&at(|_| {})), own.map(Some));
        let all = Some("Yoh 3:16-18 (TST)");
        assert_eq!(references(&at(|o| o.whole = true)), [all; 3]);
        let last = at(|o| o.place = Place::Passage);
        assert_eq!(references(&last), [None, None, Some(own[2])]);
        // Each passage has one of its own, also in the middle of a selection.
        let mut two = passage(16..=17, 6);
        two.extend(passage(19..=20, 6));
        let options = Options {
            apart: true,
            place: Place::Passage,
            ..Options::default()
        };
        let [first, last] = ["Yohanes 3:17 (TST)", "Yohanes 3:20 (TST)"];
        assert_eq!(
            references(&laid(&two, options)),
            [None, Some(first), None, Some(last)]
        );
        // Alone it is on every slide, or some would be empty.
        let only = at(|o| (o.place, o.only) = (Place::Passage, true));
        assert_eq!(references(&only), own.map(Some));
    }

    #[test]
    fn a_long_word_stays_whole_unless_no_line_has_room_for_it() {
        let word = "mempertanggungjawabkannya";
        assert!(word.len() > LONG_WORD);
        let text = vec![word; 40].join(" ");
        let list = verses(&[(v(43, 3, 16), &text)]);
        let count = |slides: &[PassageSlide]| -> usize {
            let words = |s: &PassageSlide| s.text.split_whitespace().filter(|w| *w == word).count();
            slides.iter().map(words).sum()
        };
        let slides = laid(&list, Options::default());
        assert_eq!(count(&slides), 40);
        // In a box narrower than the word it is broken, and the lines still
        // share their slides.
        let narrow = Room { width: 500, ..ROOM };
        let slides = laid_in(&list, Options::default(), narrow);
        assert_eq!(count(&slides), 0);
        assert!(slides.iter().all(|s| s.text.lines().count() > 3));
        // Only its number makes the first line too long: still one slide.
        let number = laid_in(
            &verses(&[(v(43, 3, 16), "perkataan lain di sini")]),
            Options::default(),
            Room { width: 300, ..ROOM },
        );
        assert_eq!(number.len(), 1, "{number:?}");
        assert!(number[0].text.starts_with("16 perkataan\n"));
    }

    #[test]
    fn the_reference_of_many_passages_is_cut() {
        let ids: Vec<_> = (1..=500)
            .map(|n| v(19, 1 + n / 50, 1 + 2 * (n % 50)))
            .collect();
        let label = label(&ids, &inventory(), Language::English);
        assert!(label.starts_with("Psalms 1:3, 5, 7"), "{label}");
        assert!(label.ends_with(", ...") && label.len() < 250, "{label}");
    }

    #[test]
    fn a_script_without_spaces_breaks_anywhere_and_a_number_stays_with_its_word() {
        let long = "\u{5929}".repeat(400);
        let slides = laid(&verses(&[(v(43, 3, 16), &long)]), Options::default());
        assert!(slides.iter().all(|s| s.text.contains('\n')));
        let all: String = slides.iter().map(|s| s.text.replace('\n', "")).collect();
        assert_eq!(all, format!("16 {long}"));
        for words in 1..60 {
            for slide in laid(&passage(1..=9, words), Options::default()) {
                for number in &slide.numbers {
                    assert_eq!(slide.text.as_bytes()[number.end], b' ');
                }
            }
        }
        assert!(laid(&[], Options::default()).is_empty());
    }
}
