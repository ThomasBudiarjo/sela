//! Options › Main Output › Scripture (M4-04a, M4-04b, EW8-OBS-056).
//! EasyWorship's three font menus are rows of lists here.

use super::super::controls::{
    BUNDLED, DropDown, DropDownEvent, DropDowns, chosen_color, chosen_font, color_choice,
    color_face, color_list, drop_down, drop_down_row, font_choice, font_list,
};
use super::*;
use sela::{
    scene::Part,
    scripture::passage::{Options, Place},
    slides::VerseFont,
};

const SCRIPTURE_TAB: isize = 790;
const LABEL_W: f32 = 268.;
const PICK_W: f32 = 160.;
const SIZE_W: f32 = 74.;
const SIZES: [u16; 12] = [24, 30, 36, 42, 48, 54, 60, 66, 72, 84, 96, 120];

/// The controls in Tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Knob {
    Numbers,
    Reference,
    Place,
    Whole,
    Indent,
    Abbreviate,
    Spaced,
    Only,
    Apart,
    Flow,
    Size,
}

impl Knob {
    const ALL: [Self; 11] = [
        Self::Numbers,
        Self::Reference,
        Self::Place,
        Self::Whole,
        Self::Indent,
        Self::Abbreviate,
        Self::Spaced,
        Self::Only,
        Self::Apart,
        Self::Flow,
        Self::Size,
    ];

    fn names(self) -> (&'static str, Msg) {
        match self {
            Self::Numbers => ("options-verse-numbers", Msg::OptionsVerseNumbers),
            Self::Reference => ("options-verse-reference", Msg::OptionsVerseReference),
            Self::Place => ("options-verse-place", Msg::OptionsVersePlace),
            Self::Whole => ("options-verse-whole", Msg::OptionsVerseWhole),
            Self::Indent => ("options-verse-indent", Msg::OptionsVerseIndent),
            Self::Abbreviate => ("options-verse-abbreviate", Msg::OptionsVerseAbbreviate),
            Self::Spaced => ("options-verse-spaced", Msg::OptionsVerseSpaced),
            Self::Only => ("options-verse-only", Msg::OptionsVerseOnly),
            Self::Apart => ("options-verse-apart", Msg::OptionsVerseApart),
            Self::Flow => ("options-verse-flow", Msg::OptionsVerseFlow),
            Self::Size => ("options-verse-size", Msg::OptionsVerseSize),
        }
    }

    /// What it stands for does something with the other choices.
    fn enabled(self, options: &Options) -> bool {
        match self {
            Self::Numbers => !(options.reference && options.only),
            Self::Reference | Self::Apart | Self::Flow => true,
            Self::Size => options.flow,
            Self::Place | Self::Spaced => options.reference && !options.only,
            _ => options.reference,
        }
    }

    /// The check box; `None` for the two lists.
    fn check(self, options: &mut Options) -> Option<&mut bool> {
        Some(match self {
            Self::Numbers => &mut options.numbers,
            Self::Reference => &mut options.reference,
            Self::Whole => &mut options.whole,
            Self::Indent => &mut options.indent,
            Self::Abbreviate => &mut options.abbreviated,
            Self::Spaced => &mut options.spaced,
            Self::Only => &mut options.only,
            Self::Apart => &mut options.apart,
            Self::Flow => &mut options.flow,
            Self::Place | Self::Size => return None,
        })
    }

    /// How many choices its list has, and the current one.
    fn choice(self, options: &Options) -> (usize, usize) {
        match self {
            Self::Place => (Place::ALL.len(), options.place as usize),
            _ => {
                let at = SIZES.partition_point(|size| *size < options.min_size);
                (SIZES.len(), at.min(SIZES.len() - 1))
            }
        }
    }

    fn label(self, choice: usize) -> SharedString {
        match self {
            Self::Place => t!(match Place::ALL[choice] {
                Place::Before => Msg::VersePlaceBefore,
                Place::After => Msg::VersePlaceAfter,
                Place::Passage => Msg::VersePlacePassage,
            })
            .into(),
            _ => SIZES[choice].to_string().into(),
        }
    }
}

/// What the row of a font chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trait {
    Name,
    Style,
    Color,
    Size,
}

impl Trait {
    const ALL: [Self; 4] = [Self::Name, Self::Style, Self::Color, Self::Size];

    fn name(self) -> Msg {
        match self {
            Self::Name => Msg::OptionsFontName,
            Self::Style => Msg::OptionsFontStyle,
            Self::Color => Msg::OptionsFontColor,
            Self::Size => Msg::OptionsFontSize,
        }
    }
}

/// Bold and italic, after no style of its own.
const STYLES: [((bool, bool), Msg); 4] = [
    ((false, false), Msg::FontRegular),
    ((true, false), Msg::TemplateBold),
    ((false, true), Msg::TemplateItalic),
    ((true, true), Msg::FontBoldItalic),
];
/// In percent of the words.
const PART_SIZES: [u8; 8] = [30, 40, 50, 60, 70, 80, 90, 100];

/// The row of a font: its name, and the ids of its lists.
fn font_row(part: Part) -> (Msg, [&'static str; 4]) {
    match part {
        Part::Words => (
            Msg::OptionsVerseWordsFont,
            ["verse-font", "verse-font-style", "verse-font-color", ""],
        ),
        Part::Number => (
            Msg::OptionsVerseNumberFont,
            [
                "verse-number-font",
                "verse-number-style",
                "verse-number-color",
                "verse-number-size",
            ],
        ),
        Part::Reference => (
            Msg::OptionsVerseReferenceFont,
            [
                "verse-reference-font",
                "verse-reference-style",
                "verse-reference-color",
                "verse-reference-size",
            ],
        ),
    }
}

fn font_of(options: &mut Options, part: Part) -> &mut VerseFont {
    match part {
        Part::Words => &mut options.words_font,
        Part::Number => &mut options.number_font,
        Part::Reference => &mut options.reference_font,
    }
}

/// Whether the slides show `part` with these choices.
fn shows(options: &Options, part: Part) -> bool {
    let words = !(options.reference && options.only);
    match part {
        Part::Words => words,
        Part::Number => words && options.numbers,
        Part::Reference => options.reference,
    }
}

/// How many choices a list has, and the current one.
fn trait_choice(font: &VerseFont, of: Trait) -> (usize, usize) {
    match of {
        Trait::Name => font_choice(font.name.as_deref()),
        Trait::Style => {
            let at = STYLES
                .iter()
                .position(|(style, _)| Some(*style) == font.style);
            (STYLES.len() + 1, at.map_or(0, |at| at + 1))
        }
        Trait::Color => color_choice(font.color),
        Trait::Size => {
            let at = PART_SIZES.partition_point(|size| *size < font.percent);
            (PART_SIZES.len(), at.min(PART_SIZES.len() - 1))
        }
    }
}

fn choose_trait(font: &mut VerseFont, of: Trait, choice: usize) {
    match of {
        Trait::Name => font.name = chosen_font(choice),
        Trait::Style => font.style = choice.checked_sub(1).map(|at| STYLES[at].0),
        Trait::Color => font.color = chosen_color(choice),
        Trait::Size => font.percent = PART_SIZES[choice],
    }
}

/// Which list of the page is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Knob(Knob),
    Font(Part, Trait),
}

pub(crate) struct ScriptureOptions {
    /// Choices being edited (`None` while Options is closed).
    pub(crate) draft: Option<Options>,
    /// The Scriptures tab is turned off.
    pub(super) off_draft: Option<bool>,
    off_focus: FocusHandle,
    focus: [FocusHandle; Knob::ALL.len()],
    /// By `Part` and `Trait`.
    font_focus: [[FocusHandle; 4]; 3],
    fonts: gpui::UniformListScrollHandle,
    lists: DropDowns<List>,
}

impl ScriptureOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let stop = |at: isize| {
            cx.focus_handle()
                .tab_index(SCRIPTURE_TAB + at)
                .tab_stop(true)
        };
        // As drawn: the font of the words, the numbers and their font, the
        // reference and its font, and the rest.
        let focus = std::array::from_fn(|at| {
            stop(match at {
                0 => 4,
                1 => 9,
                at => at as isize + 12,
            })
        });
        Self {
            draft: None,
            off_draft: None,
            off_focus: stop(-1),
            focus,
            font_focus: [0, 5, 10].map(|row| std::array::from_fn(|at| stop(row + at as isize))),
            fonts: gpui::UniformListScrollHandle::new(),
            lists: DropDowns::default(),
        }
    }
}

impl Operator {
    pub(super) fn begin_scripture_options(&mut self) {
        self.settings.scripture.draft = Some(self.settings.current.scripture.clone());
        self.settings.scripture.off_draft = Some(self.settings.current.no_scripture_tab);
        self.settings.scripture.lists = DropDowns::default();
    }

    /// The Scriptures tab is not there while Options turns it off: Songs is
    /// shown instead, and has the focus that Options would give back to it.
    pub(crate) fn leave_scriptures(&mut self, cx: &App) {
        if !self.settings.current.no_scripture_tab {
            return;
        }
        if !self.tab_available(self.tab) {
            self.tab = 0;
        }
        let tab = &self.controls[Control::TabScriptures];
        let gone = |origin: &FocusHandle| origin == tab || self.scripture.owns(origin, cx);
        if self.dialog_return.as_ref().is_some_and(gone) {
            self.dialog_return = Some(self.controls[Control::TabSongs].clone());
        }
    }

    fn toggle_scripture_support(&mut self) {
        if self.settings.loaded
            && let Some(off) = &mut self.settings.scripture.off_draft
        {
            *off = !*off;
        }
    }

    pub(crate) fn close_scripture_list(&mut self) -> bool {
        self.settings.scripture.lists.open.take().is_some()
    }

    fn edit_scripture(&mut self, knob: Knob, edit: impl FnOnce(&mut Options)) {
        if self.settings.loaded
            && let Some(draft) = &mut self.settings.scripture.draft
            && knob.enabled(draft)
        {
            edit(draft);
        }
    }

    fn choose_scripture(&mut self, knob: Knob, choice: usize) {
        self.edit_scripture(knob, |draft| match knob {
            Knob::Place => draft.place = Place::ALL[choice],
            _ => draft.min_size = SIZES[choice],
        });
    }

    fn scripture_pick(&self, knob: Knob, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = &self.settings.scripture;
        let draft = options.draft.clone().unwrap_or_default();
        let (id, name) = knob.names();
        let enabled = self.settings.loaded && knob.enabled(&draft);
        let (count, at) = knob.choice(&draft);
        let list = (options.lists.open == Some(List::Knob(knob))).then(|| {
            let rows = (0..count).map(|choice| {
                let choose = move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                    this.choose_scripture(knob, choice);
                    this.settings.scripture.lists.open = None;
                };
                let label = knob.label(choice);
                drop_down_row(format!("{id}-{choice}"), label, choice == at, choose, cx)
            });
            div().children(rows).into_any_element()
        });
        let spec = DropDown {
            id: id.into(),
            name: t!(name),
            value: knob.label(at),
            face: None,
            width: PICK_W,
            enabled,
            focus: &options.focus[knob as usize],
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| match event {
            DropDownEvent::Step(true) => this.choose_scripture(knob, (at + 1).min(count - 1)),
            DropDownEvent::Step(false) => this.choose_scripture(knob, at.saturating_sub(1)),
            event => this
                .settings
                .scripture
                .lists
                .handle(List::Knob(knob), event),
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl_2()
            .child(
                div()
                    .w(px(LABEL_W))
                    .min_w_0()
                    .text_color(rgb(if enabled { TEXT } else { DISABLED }))
                    .child(t!(name)),
            )
            .child(div().flex_shrink_0().child(drop_down(spec, on, cx)))
            .into_any_element()
    }

    fn font_trait_event(&mut self, part: Part, of: Trait, event: DropDownEvent) {
        let options = &mut self.settings.scripture;
        let Some(draft) = options.draft.as_mut().filter(|draft| shows(draft, part)) else {
            return;
        };
        let font = font_of(draft, part);
        let (count, at) = trait_choice(font, of);
        // From a size between two of the list, the next one is the larger.
        let between = of == Trait::Size && PART_SIZES[at] > font.percent;
        match event {
            DropDownEvent::Step(true) if between => choose_trait(font, of, at),
            DropDownEvent::Step(true) => choose_trait(font, of, (at + 1).min(count - 1)),
            DropDownEvent::Step(false) => choose_trait(font, of, at.saturating_sub(1)),
            event => {
                options.lists.handle(List::Font(part, of), event);
                if of == Trait::Name {
                    let center = gpui::ScrollStrategy::Center;
                    options.fonts.scroll_to_item(at, center);
                }
            }
        }
    }

    /// Name, style, color and size of one of the three fonts.
    fn scripture_font_row(&self, part: Part, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = &self.settings.scripture;
        let mut draft = options.draft.clone().unwrap_or_default();
        let enabled = self.settings.loaded && shows(&draft, part);
        let words = draft.words_font.color.unwrap_or([255; 3]);
        let font = font_of(&mut draft, part).clone();
        let (heading, ids) = font_row(part);
        // What the first choice of a list means.
        let own = t!(match part {
            Part::Words => Msg::TemplateAutomatic,
            _ => Msg::OptionsFontAsWords,
        });
        let lists = Trait::ALL
            .into_iter()
            .zip(ids)
            .filter(|(_, id)| !id.is_empty());
        let lists = lists.map(|(of, id)| {
            let (count, at) = trait_choice(&font, of);
            let label = |choice: usize| -> SharedString {
                match (of, choice.checked_sub(1)) {
                    (Trait::Size, _) => format!("{}%", PART_SIZES[choice]).into(),
                    (Trait::Style, Some(at)) => t!(STYLES[at].1).into(),
                    _ => own.into(),
                }
            };
            let choose = move |this: &mut Self, choice, _: &mut Context<Self>| {
                let options = &mut this.settings.scripture;
                if let Some(draft) = &mut options.draft {
                    choose_trait(font_of(draft, part), of, choice);
                }
                options.lists.open = None;
            };
            let list = (options.lists.open == Some(List::Font(part, of))).then(|| match of {
                Trait::Name => {
                    let first = match part {
                        Part::Words => t!(Msg::BundledFont, name = BUNDLED).into(),
                        _ => own.into(),
                    };
                    font_list(id, first, (count, at), &options.fonts, choose, cx)
                }
                Trait::Color => color_list(id, own, at, choose, cx),
                Trait::Style | Trait::Size => {
                    let rows = (0..count).map(|choice| {
                        let pick =
                            move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                                choose(this, choice, cx);
                            };
                        let id = format!("{id}-{choice}");
                        drop_down_row(id, label(choice), choice == at, pick, cx)
                    });
                    div().children(rows).into_any_element()
                }
            });
            let value = match (of, &font.name, font.color) {
                (Trait::Name, Some(name), _) => name.clone().into(),
                (Trait::Name, None, _) if part == Part::Words => BUNDLED.into(),
                // A settings file may have a size between those of the list.
                (Trait::Size, ..) => format!("{}%", font.percent).into(),
                (Trait::Color, _, Some([r, g, b])) => format!("#{r:02X}{g:02X}{b:02X}").into(),
                _ => label(at),
            };
            let spec = DropDown {
                id: id.into(),
                name: t!(of.name()),
                value,
                face: (of == Trait::Color).then(|| color_face(font.color.unwrap_or(words))),
                width: match of {
                    Trait::Name => 126.,
                    Trait::Style => 108.,
                    Trait::Color => 56.,
                    Trait::Size => SIZE_W,
                },
                enabled,
                focus: &options.font_focus[part as usize][of as usize],
                list,
            };
            let on = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| {
                this.font_trait_event(part, of, event);
            };
            drop_down(spec, on, cx)
        });
        let lists: Vec<_> = lists.collect();
        div()
            .id(("verse-font-row", part as usize))
            .role(Role::Group)
            .aria_label(t!(heading))
            .flex()
            .items_center()
            .gap_1()
            .pl_2()
            .py(px(2.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(if enabled { TEXT } else { DISABLED }))
                    // Whose font it is, the line above says.
                    .child(t!(Msg::OptionsFontName)),
            )
            .children(lists)
            // The words have no size; their lists stay in line with the others.
            .when(part == Part::Words, |d| {
                d.child(div().flex_shrink_0().w(px(SIZE_W)))
            })
            .into_any_element()
    }

    pub(super) fn scripture_options_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut draft = self.settings.scripture.draft.clone().unwrap_or_default();
        let mut row = |knob: Knob| {
            let enabled = self.settings.loaded && knob.enabled(&draft);
            let Some(on) = knob.check(&mut draft).map(|on| *on) else {
                return self.scripture_pick(knob, cx);
            };
            let (id, name) = knob.names();
            let flip = move |this: &mut Self| {
                this.edit_scripture(knob, |draft| {
                    if let Some(on) = knob.check(draft) {
                        *on = !*on;
                    }
                });
            };
            let focus = &self.settings.scripture.focus[knob as usize];
            self.option_check(id, t!(name), (on, enabled), focus, flip, cx)
        };
        let heading = |msg: Msg| div().font_weight(FontWeight::MEDIUM).child(t!(msg));
        let hint = |msg: Msg| {
            div()
                .pl_2()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(t!(msg))
        };
        let off = self.settings.scripture.off_draft.unwrap_or_default();
        let numbers = row(Knob::Numbers);
        let reference = row(Knob::Reference);
        let placing: Vec<_> = Knob::ALL[2..8].iter().map(|knob| row(*knob)).collect();
        let flow: Vec<_> = Knob::ALL[8..].iter().map(|knob| row(*knob)).collect();
        div()
            .debug_selector(|| "options-scripture-page".into())
            .flex()
            .flex_col()
            .child(self.option_check(
                "options-scripture-support",
                t!(Msg::OptionsScriptureSupport),
                (!off, self.settings.loaded),
                &self.settings.scripture.off_focus,
                Self::toggle_scripture_support,
                cx,
            ))
            .child(hint(Msg::OptionsScriptureSupportHint))
            .child(heading(Msg::OptionsVerseWords).mt_1())
            .child(self.scripture_font_row(Part::Words, cx))
            .child(hint(Msg::OptionsVerseFontHint))
            .child(numbers)
            .child(self.scripture_font_row(Part::Number, cx))
            .child(heading(Msg::OptionsVerseReferences).mt_1())
            .child(reference)
            .child(self.scripture_font_row(Part::Reference, cx))
            .children(placing)
            .child(heading(Msg::OptionsVerseSlides).mt_1())
            .children(flow)
            .into_any_element()
    }
}
