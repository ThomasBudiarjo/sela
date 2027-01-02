//! The masters of a presentation (M4-01b, EW8-OBS-118): how the slides of each
//! kind look, and the Master, whose changes reach all kinds. How a change
//! reaches slides that were changed themselves is a best guess (PP-ED-10). A
//! timing on a master reaches them the same way.
use super::{Element, Elements, Role, SlideKind};
use crate::{
    background::Background,
    format::{Align, Margins, SlideFormat},
    theme::{MAX_NAME, Theme, ThemeId, name_ok},
    timing::Timing,
};
use std::sync::LazyLock;

/// Encoded size of all masters, checked before decoding.
pub const MAX_ENCODED: usize = 200_000;
const CODEC: u8 = 1;
/// With timings behind the rest.
const TIMED: u8 = 2;
/// With the theme they came from behind the timings.
const THEMED: u8 = 3;
/// The boxes of the Master: one for titles, one for all other words.
const BOXES: [Role; 2] = [Role::Title, Role::Content];

/// The master of one kind of slide.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Layout {
    /// `None` follows the Master.
    pub background: Option<Background>,
    /// `None` is On Click.
    timing: Option<Timing>,
    /// Its empty boxes in front of what stands on every slide of the kind.
    pub elements: Elements,
}

/// The theme that a presentation has in it, as it was when it was chosen.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    pub id: ThemeId,
    pub name: String,
    pub show_copyright: bool,
    /// How words that are not in a box stand (`SlideFormat::placement`).
    pub placement: SlideFormat,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Masters {
    /// No theme of the library or of an item shows on a presentation with one.
    theme: Option<Origin>,
    /// Of the Master. Its background is that of the song, `Song::master`.
    all: Elements,
    timing: Option<Timing>,
    /// As in `SlideKind::ALL`.
    kinds: [Layout; 5],
}

static BUILT_IN: LazyLock<Masters> = LazyLock::new(|| Masters {
    theme: None,
    all: Elements {
        kind: None,
        ..Elements::of_kind(SlideKind::TitleContent)
    },
    timing: None,
    kinds: SlideKind::ALL.map(|kind| Layout {
        background: None,
        timing: None,
        elements: Elements::of_kind(kind),
    }),
});

impl Masters {
    /// Those of a presentation that has none of its own.
    pub fn built_in() -> &'static Self {
        &BUILT_IN
    }

    pub fn of(&self, kind: SlideKind) -> &Layout {
        &self.kinds[kind as usize - 1]
    }

    pub fn of_mut(&mut self, kind: SlideKind) -> &mut Layout {
        &mut self.kinds[kind as usize - 1]
    }

    /// Of the master of `kind`, or of the Master.
    pub fn elements(&self, kind: Option<SlideKind>) -> &Elements {
        kind.map_or(&self.all, |kind| &self.of(kind).elements)
    }

    /// How slides of `kind`, or without one, give way to the next.
    pub fn timing(&self, kind: Option<SlideKind>) -> Option<Timing> {
        kind.map_or(self.timing, |kind| self.of(kind).timing)
    }

    /// With another timing on one master. That of the Master is for all kinds.
    pub fn with_timing(&self, kind: Option<SlideKind>, timing: Option<Timing>) -> Self {
        let mut new = self.clone();
        match kind {
            Some(kind) => new.of_mut(kind).timing = timing,
            None => {
                new.timing = timing;
                new.kinds.iter_mut().for_each(|l| l.timing = timing);
            }
        }
        new
    }

    pub fn theme(&self) -> Option<&Origin> {
        self.theme.as_ref()
    }

    /// As those of a presentation that `theme` was chosen for.
    pub(crate) fn of_theme(theme: &Theme) -> Self {
        let (id, name) = (theme.id, theme.name.clone());
        Self {
            theme: Some(Origin {
                id,
                name,
                show_copyright: theme.show_copyright,
                placement: theme.format.placement(),
            }),
            ..theme.masters()
        }
    }

    pub(crate) fn without_theme(self) -> Self {
        Self {
            theme: None,
            ..self
        }
    }

    /// With the timings of `other`, which a theme says nothing of.
    pub(crate) fn timed_as(mut self, other: &Self) -> Self {
        self.timing = other.timing;
        for (to, from) in self.kinds.iter_mut().zip(&other.kinds) {
            to.timing = from.timing;
        }
        self
    }

    /// Sela's own with the look of `format` in every box, and `standing` on the
    /// Master. Sizes and places are those of the boxes.
    pub(crate) fn in_look(format: &SlideFormat, standing: &Elements) -> Self {
        let own = Self::built_in();
        let mut all = own.all.clone();
        for element in &mut all.list {
            element.format = format.text_look().over(&element.format);
        }
        all.list.splice(0..0, standing.list.iter().cloned());
        own.with(None, all)
    }

    /// The look of words that are not in a box: that of the Master's content.
    pub(crate) fn look(&self) -> SlideFormat {
        let content = self.all.holding(Role::Content);
        let look = content.map(|content| content.format.text_look());
        let look = look.unwrap_or_default();
        SlideFormat {
            // Which they have anyway.
            align: look.align.filter(|align| *align != Align::Center),
            ..look
        }
    }

    /// How words that are not in a box look under the theme in the presentation.
    pub(crate) fn loose(&self) -> Option<SlideFormat> {
        Some(self.theme()?.placement.over(&self.look()))
    }

    /// The empty box a new slide of `kind` has for `role`.
    pub(crate) fn space(&self, kind: SlideKind, role: Role) -> Element {
        let space = self.of(kind).elements.holding(role).cloned();
        let space = space.unwrap_or_else(|| kind.space(role));
        Element {
            locked: false,
            ..space
        }
    }

    /// The elements of a new slide of `kind`.
    pub fn slide(&self, kind: SlideKind) -> Elements {
        let roles = kind.roles().iter();
        Elements {
            list: roles.map(|role| self.space(kind, *role)).collect(),
            kind: Some(kind),
            ..Elements::default()
        }
    }

    /// What a master puts on its slides besides their boxes.
    pub fn standing(&self, kind: Option<SlideKind>) -> Elements {
        let mut standing = self.elements(kind).clone();
        standing.retain(|e| e.role.is_none());
        standing.kind = None;
        standing
    }

    /// All that stands behind a slide of `kind`, or one without a kind.
    pub(crate) fn backdrop(&self, kind: Option<SlideKind>) -> Elements {
        let all = self.standing(None);
        kind.map_or_else(|| all.clone(), |_| self.standing(kind).over(&all))
    }

    /// These over those of a theme: what still is as Sela has it is as the theme
    /// has it.
    pub(crate) fn over(&self, theme: &Self) -> Self {
        let mut new = self.clone();
        for kind in SlideKind::ALL {
            for role in kind.roles() {
                let boxes = [Self::built_in(), theme].map(|m| m.of(kind).elements.holding(*role));
                let to = new.of_mut(kind).elements.holding_mut(*role);
                if let ([Some(own), Some(theme)], Some(to)) = (boxes, to) {
                    pass_on(own, theme, to, false);
                }
            }
        }
        new
    }

    /// Gives the boxes of a slide the place and look they have here.
    pub(crate) fn renew(&self, slide: &mut Elements) {
        let Some(kind) = slide.kind else {
            return;
        };
        for element in slide.list.iter_mut().filter(|e| !e.locked) {
            if let Some(role) = element.role {
                let words = std::mem::take(&mut element.words);
                *element = Element {
                    words,
                    ..self.space(kind, role)
                };
            }
        }
    }

    /// With other elements on one master. What changed on the Master changes on
    /// the masters of all kinds.
    pub fn with(&self, kind: Option<SlideKind>, elements: Elements) -> Self {
        let mut new = self.clone();
        if let Some(kind) = kind {
            new.of_mut(kind).elements = elements;
            return new;
        }
        for role in Role::ALL {
            let from = match role {
                Role::Title => Role::Title,
                _ => Role::Content,
            };
            let Some((before, after)) = self.all.holding(from).zip(elements.holding(from)) else {
                continue;
            };
            for layout in &mut new.kinds {
                if let Some(to) = layout.elements.holding_mut(role) {
                    let size = to.format.size;
                    pass_on(before, after, to, true);
                    if role == Role::Scripture {
                        // Verses fill their box, however many they are.
                        to.format.size = size;
                    }
                }
            }
        }
        new.all = elements;
        new
    }

    /// Passes on to a slide what changed since `before` in the boxes of its kind.
    pub fn reach(&self, before: &Self, slide: &mut Elements) {
        let Some(kind) = slide.kind else {
            return;
        };
        for role in kind.roles() {
            let boxes = [before, self].map(|m| m.of(kind).elements.holding(*role));
            if let ([Some(before), Some(after)], Some(to)) = (boxes, slide.holding_mut(*role)) {
                pass_on(before, after, to, false);
            }
        }
    }

    pub fn is_valid(&self) -> bool {
        let sound = |elements: &Elements, roles: &[Role]| {
            let (boxes, standing): (Vec<_>, Vec<_>) =
                elements.list.iter().partition(|e| e.role.is_some());
            let empty = boxes.iter().all(|e| e.words.is_empty());
            let last = elements.list[standing.len()..].iter();
            elements.is_valid()
                && !elements.says_theme()
                && elements.behind == 0
                && boxes.len() == roles.len()
                && roles.iter().all(|role| elements.holding(*role).is_some())
                && empty
                && last.clone().all(|e| e.role.is_some())
        };
        let kinds = SlideKind::ALL.iter().zip(&self.kinds);
        self.timings().all(|t| t.is_none_or(|t| t.is_valid()))
            && self.theme.as_ref().is_none_or(|from| {
                let placement = &from.placement;
                name_ok(&from.name) && placement.is_valid() && *placement == placement.placement()
            })
            && self.all.kind.is_none()
            && sound(&self.all, &BOXES)
            && kinds.into_iter().all(|(kind, layout)| {
                layout.elements.kind == Some(*kind)
                    && sound(&layout.elements, kind.roles())
                    && layout.background.as_ref().is_none_or(Background::is_valid)
            })
    }

    /// What fills them, for whoever looks after the files.
    pub fn fills(&self) -> impl Iterator<Item = &Background> {
        let kinds = self.kinds.iter();
        let kinds = kinds.flat_map(|l| l.background.iter().chain(l.elements.fills()));
        self.all.fills().chain(kinds)
    }

    pub fn fills_mut(&mut self) -> impl Iterator<Item = &mut Background> {
        let kinds = self.kinds.iter_mut();
        let kinds = kinds.flat_map(|l| l.background.iter_mut().chain(l.elements.fills_mut()));
        self.all.fills_mut().chain(kinds)
    }

    /// How the words that stand on them are written.
    pub fn formats(&self) -> impl Iterator<Item = &SlideFormat> {
        let kinds = self.kinds.iter().flat_map(|l| l.elements.formats());
        self.all.formats().chain(kinds)
    }

    /// That of the Master, then those of the kinds.
    fn timings(&self) -> impl Iterator<Item = Option<Timing>> {
        std::iter::once(self.timing).chain(self.kinds.iter().map(|l| l.timing))
    }

    /// Whether they say something an older Sela does not know.
    pub fn is_timed(&self) -> bool {
        self.timings().any(|timing| timing.is_some())
    }

    /// About what they take in memory.
    pub fn bytes(&self) -> usize {
        let kinds = self.kinds.iter().map(|layout| layout.elements.bytes());
        std::mem::size_of_val(self) + self.all.bytes() + kinds.sum::<usize>()
    }

    /// Canonical bytes: the codec, the elements of the Master, then the
    /// background and the elements of each kind. What is Sela's own is empty. If
    /// any has a timing, those follow: a zero, or a one and the timing. Of a theme,
    /// its ID, its name, whether it shows the copyright and its placement, empty
    /// for none, follow the timings.
    pub fn encode(&self) -> Vec<u8> {
        let codec = match self.theme {
            Some(_) => THEMED,
            None if self.is_timed() => TIMED,
            None => CODEC,
        };
        let mut out = vec![codec];
        let mut blob = |bytes: Vec<u8>| {
            out.extend((bytes.len() as u16).to_le_bytes());
            out.extend(bytes);
        };
        let changed = |elements: &Elements, own: &Elements| match elements == own {
            true => Vec::new(),
            false => elements.encode(),
        };
        let own = Self::built_in();
        blob(changed(&self.all, &own.all));
        for (layout, own) in self.kinds.iter().zip(&own.kinds) {
            let background = layout.background.as_ref();
            blob(background.map(Background::encode).unwrap_or_default());
            blob(changed(&layout.elements, &own.elements));
        }
        for timing in self.timings().filter(|_| codec != CODEC) {
            out.push(u8::from(timing.is_some()));
            out.extend(timing.iter().flat_map(|timing| timing.to_bytes()));
        }
        if let Some(theme) = &self.theme {
            out.extend(theme.id.0);
            out.extend((theme.name.len() as u16).to_le_bytes());
            out.extend(theme.name.as_bytes());
            out.push(u8::from(theme.show_copyright));
            let placement = match theme.placement.is_default() {
                true => Vec::new(),
                false => theme.placement.encode(),
            };
            out.extend((placement.len() as u16).to_le_bytes());
            out.extend(placement);
        }
        out
    }

    /// Strict inverse of `encode`. Sela's own masters are not stored.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_ENCODED {
            return None;
        }
        let mut r = super::Reader(bytes);
        let codec = r.u8()?;
        if !(CODEC..=THEMED).contains(&codec) {
            return None;
        }
        fn elements(bytes: &[u8], to: &mut Elements) -> Option<()> {
            if !bytes.is_empty() {
                let new = Elements::decode(bytes)?;
                (new != *to).then_some(())?;
                *to = new;
            }
            Some(())
        }
        let mut masters = Self::built_in().clone();
        elements(r.blob()?, &mut masters.all)?;
        for layout in &mut masters.kinds {
            layout.background = match r.blob()? {
                [] => None,
                bytes => Some(Background::decode(bytes)?),
            };
            elements(r.blob()?, &mut layout.elements)?;
        }
        if codec != CODEC {
            let kinds = masters.kinds.iter_mut().map(|l| &mut l.timing);
            for timing in std::iter::once(&mut masters.timing).chain(kinds) {
                *timing = match r.u8()? {
                    0 => None,
                    1 => Some(Timing::from_bytes(r.take(Timing::BYTES)?.try_into().ok()?)?),
                    _ => return None,
                };
            }
            (codec != TIMED || masters.is_timed()).then_some(())?;
        }
        if codec == THEMED {
            let id = ThemeId(r.take(16)?.try_into().ok()?);
            let name = r.blob()?;
            (name.len() <= MAX_NAME).then_some(())?;
            let name = std::str::from_utf8(name).ok()?.to_owned();
            let show_copyright = match r.u8()? {
                byte @ 0..=1 => byte == 1,
                _ => return None,
            };
            masters.theme = Some(Origin {
                id,
                name,
                show_copyright,
                placement: match r.blob()? {
                    [] => SlideFormat::default(),
                    bytes => SlideFormat::decode(bytes).filter(|p| !p.is_default())?,
                },
            });
        }
        let own = masters == *Self::built_in();
        (r.0.is_empty() && !own && masters.is_valid()).then_some(masters)
    }
}

impl Elements {
    /// Writes the words of its boxes as the `font` of each says, where the boxes are
    /// as Sela has them. What a slide, its master or its theme changed stays.
    pub(crate) fn write_in(&mut self, font: impl Fn(Role) -> SlideFormat) {
        let Some(kind) = self.kind else {
            return;
        };
        for element in &mut self.list {
            let Some(role) = element.role else {
                continue;
            };
            let own = kind.space(role);
            let mut format = font(role).over(&own.format);
            format.margins = format.margins.map(|m| within(m, element));
            let new = Element {
                format,
                ..own.clone()
            };
            pass_on(&own, &new, element, false);
        }
    }

    /// Puts the boxes of a master in front of what stands there, as on its
    /// slides. Where the one at `at` is afterwards.
    pub fn boxes_in_front(&mut self, at: Option<usize>) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.list.len()).collect();
        order.sort_by_key(|at| self.list[*at].role.is_some());
        self.behind = 0;
        let list = order.iter().map(|at| self.list[*at].clone());
        self.list = list.collect();
        at.and_then(|at| order.iter().position(|was| *was == at))
    }
}

/// So much smaller that half of the room in its shape is left for its words.
fn within(margins: Margins, element: &Element) -> Margins {
    let (frame, [x0, y0, x1, y1]) = (element.frame, element.shape.room());
    let fit = |a: u16, b: u16, side: u32, room: f32| {
        let (both, most) = (
            u32::from(a) + u32::from(b),
            (side as f32 * room / 2.) as u32,
        );
        let less = |one: u16| (u32::from(one) * most / both) as u16;
        match both > most {
            true => (less(a), less(b)),
            false => (a, b),
        }
    };
    let (left, right) = fit(margins.left, margins.right, frame.width, 1. - x0 - x1);
    let (top, bottom) = fit(margins.top, margins.bottom, frame.height, 1. - y0 - y1);
    Margins {
        left,
        top,
        right,
        bottom,
    }
}

/// Makes the changes from `before` to `after` in `to`. `all` says whether the
/// look changes also where it was another; the place never does. A locked box
/// stays as it is.
fn pass_on(before: &Element, after: &Element, to: &mut Element, all: bool) {
    if to.locked {
        return;
    }
    fn pass<T: PartialEq + Clone>(before: &T, after: &T, to: &mut T, all: bool) {
        if before != after && (all || to == before) {
            *to = after.clone();
        }
    }
    let (was, new, old) = (before, after, &mut *to);
    pass(&was.frame, &new.frame, &mut old.frame, false);
    pass(&was.rotate, &new.rotate, &mut old.rotate, false);
    pass(&was.shape, &new.shape, &mut old.shape, false);
    pass(&was.adjust, &new.adjust, &mut old.adjust, false);
    pass(&was.flip, &new.flip, &mut old.flip, all);
    pass(&was.fill, &new.fill, &mut old.fill, all);
    pass(&was.border, &new.border, &mut old.border, all);
    pass(&was.shadow, &new.shadow, &mut old.shadow, all);
    pass(&was.reflection, &new.reflection, &mut old.reflection, all);
    pass(&was.opacity, &new.opacity, &mut old.opacity, all);
    let (was, new, old) = (&was.format, &new.format, &mut old.format);
    pass(&was.valign, &new.valign, &mut old.valign, false);
    pass(&was.font, &new.font, &mut old.font, all);
    pass(&was.bold, &new.bold, &mut old.bold, all);
    pass(&was.italic, &new.italic, &mut old.italic, all);
    pass(&was.underline, &new.underline, &mut old.underline, all);
    pass(&was.color, &new.color, &mut old.color, all);
    pass(&was.align, &new.align, &mut old.align, all);
    pass(&was.outline, &new.outline, &mut old.outline, all);
    pass(&was.shadow, &new.shadow, &mut old.shadow, all);
    pass(&was.margins, &new.margins, &mut old.margins, all);
    pass(&was.size, &new.size, &mut old.size, all);
    pass(&was.capitals, &new.capitals, &mut old.capitals, all);
    pass(&was.script, &new.script, &mut old.script, all);
    pass(&was.opacity, &new.opacity, &mut old.opacity, all);
    pass(&was.wrap, &new.wrap, &mut old.wrap, all);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::{Frame, Shape};
    use crate::format::{Align, Size, VAlign};
    use crate::timing::Advance;

    const RED: [u8; 3] = [200, 0, 0];

    fn changed(
        masters: &Masters,
        kind: Option<SlideKind>,
        role: Role,
        change: impl FnOnce(&mut Element),
    ) -> Masters {
        let mut elements = masters.elements(kind).clone();
        change(elements.holding_mut(role).unwrap());
        masters.with(kind, elements)
    }

    fn format(masters: &Masters, kind: SlideKind, role: Role) -> &SlideFormat {
        &masters.of(kind).elements.holding(role).unwrap().format
    }

    fn shape(frame: Frame) -> Element {
        Element::shape(Shape::Rectangle, frame)
    }

    #[test]
    fn the_look_of_the_master_reaches_all_kinds_and_the_place_only_the_same() {
        let own = Masters::built_in();
        assert!(own.is_valid());
        let to = Frame {
            left: 10,
            top: 20,
            width: 700,
            height: 90,
        };
        let new = changed(own, None, Role::Title, |e| {
            e.format.color = Some(RED);
            e.format.size = Some(Size::Fixed(50));
            e.frame = to;
        });
        assert!(new.is_valid());
        for (kind, moved) in [(SlideKind::Title, false), (SlideKind::TitleContent, true)] {
            let title = new.of(kind).elements.holding(Role::Title).unwrap();
            assert_eq!(title.format.color, Some(RED));
            assert_eq!(title.format.size, Some(Size::Fixed(50)));
            assert_eq!(title.frame == to, moved, "{kind:?}");
        }
        // The other words are of the other box.
        assert_eq!(new.of(SlideKind::Content), own.of(SlideKind::Content));
        let new = changed(own, None, Role::Content, |e| {
            e.format.align = Some(Align::Left);
            e.format.size = Some(Size::Fixed(50));
        });
        for (kind, role, size) in [
            (SlideKind::Title, Role::Subtitle, Some(Size::Fixed(50))),
            (
                SlideKind::TitleContent,
                Role::Content,
                Some(Size::Fixed(50)),
            ),
            (SlideKind::Content, Role::Content, Some(Size::Fixed(50))),
            // Verses keep filling their box.
            (SlideKind::Scripture, Role::Scripture, None),
        ] {
            let format = format(&new, kind, role);
            assert_eq!((format.align, format.size), (Some(Align::Left), size));
        }
        let title = format(&new, SlideKind::Title, Role::Title);
        assert_eq!(title, format(own, SlideKind::Title, Role::Title));
        // Also when the master of verses says so itself.
        let auto = |e: &mut Element| e.format.size = Some(Size::Auto);
        let new = changed(own, Some(SlideKind::Scripture), Role::Scripture, auto);
        let new = changed(&new, None, Role::Content, auto);
        let new = changed(&new, None, Role::Content, |e| {
            e.format.size = Some(Size::Fixed(60));
        });
        let verses = format(&new, SlideKind::Scripture, Role::Scripture);
        assert_eq!(verses.size, Some(Size::Auto));
        // Where words stand in their box is of the place.
        let new = changed(own, None, Role::Title, |e| {
            e.format.valign = Some(VAlign::Top);
        });
        for (kind, same) in [(SlideKind::Title, true), (SlideKind::TitleContent, false)] {
            let [was, is] = [own, &new].map(|m| format(m, kind, Role::Title).valign);
            assert_eq!(was == is, same, "{kind:?}");
        }
    }

    #[test]
    fn slides_follow_where_they_were_not_changed() {
        let own = Masters::built_in();
        let kind = Some(SlideKind::Title);
        let new = changed(own, kind, Role::Title, |e| {
            e.format.color = Some(RED);
            e.format.bold = Some(true);
            e.frame.left = 300;
        });
        let mut slide = own.slide(SlideKind::Title);
        let title = slide.holding_mut(Role::Title).unwrap();
        title.words = "Welcome".into();
        title.format.color = Some([0, 0, 200]);
        let mut expected = title.clone();
        expected.format.bold = Some(true);
        expected.frame.left = 300;
        let subtitle = slide.holding(Role::Subtitle).cloned();
        new.reach(own, &mut slide);
        assert_eq!(slide.holding(Role::Title), Some(&expected));
        assert_eq!(slide.holding(Role::Subtitle), subtitle.as_ref());
        let mut locked = own.slide(SlideKind::Title);
        locked.list[0].locked = true;
        let before = locked.clone();
        new.reach(own, &mut locked);
        assert_eq!(locked, before);
        // Slides of other kinds, and of none, have nothing of it.
        for elements in [own.slide(SlideKind::TitleContent), Elements::default()] {
            let mut slide = elements.clone();
            new.reach(own, &mut slide);
            assert_eq!(slide, elements);
        }
        assert_eq!(new.slide(SlideKind::Title).list[0].frame.left, 300);
        // Back again is as it was.
        let mut slide = new.slide(SlideKind::Title);
        own.reach(&new, &mut slide);
        assert_eq!(slide, own.slide(SlideKind::Title));
    }

    #[test]
    fn the_time_of_the_master_is_that_of_all_kinds() {
        let timing = |delay| Timing::new(Advance::Fixed, delay, false);
        let title = Some(SlideKind::Title);
        let own = Masters::built_in().with_timing(title, timing(3000));
        assert_eq!(own.timing(title), timing(3000));
        assert_eq!(
            (own.timing(None), own.timing(Some(SlideKind::Blank))),
            (None, None)
        );
        let new = own.with_timing(None, timing(7000));
        assert!(new.timings().all(|t| t == timing(7000)));
    }

    #[test]
    fn a_slide_that_becomes_another_kind_is_as_its_master() {
        let own = Masters::built_in();
        let mut masters = own.clone();
        for (kind, left) in [(SlideKind::Title, 300), (SlideKind::TitleContent, 400)] {
            masters = changed(&masters, Some(kind), Role::Title, |e| e.frame.left = left);
        }
        let mut slide = masters.slide(SlideKind::Title);
        slide.turn_into(SlideKind::TitleContent, &masters);
        assert_eq!(slide, masters.slide(SlideKind::TitleContent));
        // One that was moved stays where it is.
        slide.holding_mut(Role::Title).unwrap().frame.left = 96;
        slide.turn_into(SlideKind::Title, &masters);
        assert_eq!(slide.holding(Role::Title).unwrap().frame.left, 96);
    }

    #[test]
    fn a_new_slide_has_the_boxes_of_its_master_and_nothing_else_of_it() {
        let own = Masters::built_in();
        let mut elements = own.elements(Some(SlideKind::Content)).clone();
        let frame = elements.list[0].frame;
        elements.list[0].locked = true;
        elements.add(shape(frame));
        assert_eq!(elements.boxes_in_front(Some(1)), Some(0));
        let new = own.with(Some(SlideKind::Content), elements);
        assert!(new.is_valid());
        assert_eq!(new.slide(SlideKind::Content), own.slide(SlideKind::Content));
        let standing = new.standing(Some(SlideKind::Content));
        assert_eq!(standing.list, [shape(frame)]);
        assert!(!standing.says_kind());
        assert!(own.standing(None).is_empty());
    }

    #[test]
    fn masters_are_stored_as_they_are_and_only_when_changed() {
        let own = Masters::built_in();
        assert_eq!(Masters::decode(&own.encode()), None);
        let mut new = changed(own, None, Role::Title, |e| e.format.color = Some(RED));
        new.of_mut(SlideKind::Blank).background = Some(Background::color(RED));
        let bytes = new.encode();
        assert_eq!(Masters::decode(&bytes), Some(new.clone()));
        for len in 0..bytes.len() {
            assert_eq!(Masters::decode(&bytes[..len]), None, "{len}");
        }
        assert_eq!(Masters::decode(&[&bytes[..], &[0]].concat()), None);
        let mut other = bytes.clone();
        for codec in [2, 3] {
            other[0] = codec;
            assert_eq!(Masters::decode(&other), None);
        }
        // An older Sela reads those without a timing.
        assert_eq!(bytes[0], 1);
        let timing = Timing::new(Advance::Fixed, 5000, true);
        let timed = new.with_timing(Some(SlideKind::Blank), timing);
        let bytes = timed.encode();
        assert_eq!(bytes[0], 2);
        assert_eq!(Masters::decode(&bytes), Some(timed.clone()));
        for len in 0..bytes.len() {
            assert_eq!(Masters::decode(&bytes[..len]), None, "{len}");
        }
        let none = [&bytes[..bytes.len() - 11], &[0; 6]].concat();
        assert_eq!(Masters::decode(&none), None, "codec 2 for nothing");
        // With a theme in them, also one that is as Sela's own.
        let size_40 = || SlideFormat {
            size: Some(Size::Fixed(40)),
            ..Default::default()
        };
        let named = |masters: &Masters| Masters {
            theme: Some(Origin {
                id: ThemeId([6; 16]),
                name: "Ünï".into(),
                show_copyright: false,
                placement: size_40(),
            }),
            ..masters.clone()
        };
        for masters in [named(&new), named(own), named(&timed)] {
            let bytes = masters.encode();
            assert_eq!(bytes[0], 3);
            assert_eq!(Masters::decode(&bytes), Some(masters));
            for len in 0..bytes.len() {
                assert_eq!(Masters::decode(&bytes[..len]), None, "{len}");
            }
            assert_eq!(Masters::decode(&[&bytes[..], &[0]].concat()), None);
            // The copyright is shown or not.
            let mut odd = bytes.clone();
            let placement = size_40().encode().len() + 2;
            odd[bytes.len() - placement - 1] = 2;
            assert_eq!(Masters::decode(&odd), None);
        }

        let refused = |change: &dyn Fn(&mut Masters)| {
            let mut bad = new.clone();
            change(&mut bad);
            assert!(!bad.is_valid());
            assert_eq!(Masters::decode(&bad.encode()), None);
        };
        refused(&|m| m.all.list[0].words = "Words".into());
        refused(&|m| {
            let (id, name) = (ThemeId([6; 16]), "a\tb".into());
            m.theme = Some(Origin {
                id,
                name,
                show_copyright: true,
                placement: Default::default(),
            });
        });
        for format in [
            SlideFormat {
                bold: Some(true),
                ..Default::default()
            },
            SlideFormat {
                size: Some(Size::Fixed(u16::MAX)),
                ..Default::default()
            },
        ] {
            refused(&|m| {
                m.theme = Some(Origin {
                    id: ThemeId([6; 16]),
                    name: "N".into(),
                    show_copyright: true,
                    placement: format.clone(),
                });
            });
        }
        refused(&|m| m.all.kind = Some(SlideKind::TitleContent));
        refused(&|m| m.all.alone = true);
        refused(&|m| m.kinds[0].elements.list.truncate(1));
        refused(&|m| m.kinds[0].elements.kind = Some(SlideKind::Blank));
        refused(&|m| m.kinds[0].elements.behind = 1);
        refused(&|m| {
            // In front of the boxes.
            let shape = shape(m.all.list[0].frame);
            m.all.list.push(shape);
        });
    }
}
