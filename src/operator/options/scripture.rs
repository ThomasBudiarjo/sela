//! Options › Main Output › Scripture (M4-04a, EW8-OBS-056). The fonts of the
//! words, their numbers and the reference follow the scripture theme here;
//! "Enable Scripture Support" is not built (M4-04b).

use super::super::controls::{DropDown, DropDownEvent, DropDowns, drop_down, drop_down_row};
use super::*;
use sela::scripture::passage::{Options, Place};

const SCRIPTURE_TAB: isize = 790;
const LABEL_W: f32 = 268.;
const PICK_W: f32 = 160.;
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

pub(crate) struct ScriptureOptions {
    /// Choices being edited (`None` while Options is closed).
    pub(crate) draft: Option<Options>,
    focus: [FocusHandle; Knob::ALL.len()],
    lists: DropDowns<Knob>,
}

impl ScriptureOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        Self {
            draft: None,
            focus: std::array::from_fn(|at| {
                cx.focus_handle()
                    .tab_index(SCRIPTURE_TAB + at as isize)
                    .tab_stop(true)
            }),
            lists: DropDowns::default(),
        }
    }
}

impl Operator {
    pub(super) fn begin_scripture_options(&mut self) {
        self.settings.scripture.draft = Some(self.settings.current.scripture);
        self.settings.scripture.lists = DropDowns::default();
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
        let draft = options.draft.unwrap_or_default();
        let (id, name) = knob.names();
        let enabled = self.settings.loaded && knob.enabled(&draft);
        let (count, at) = knob.choice(&draft);
        let list = (options.lists.open == Some(knob)).then(|| {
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
            event => this.settings.scripture.lists.handle(knob, event),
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

    pub(super) fn scripture_options_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut draft = self.settings.scripture.draft.unwrap_or_default();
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
        let numbers = row(Knob::Numbers);
        let reference = Knob::ALL[1..8].iter().map(|knob| row(*knob));
        let reference: Vec<_> = reference.collect();
        let flow: Vec<_> = Knob::ALL[8..].iter().map(|knob| row(*knob)).collect();
        div()
            .debug_selector(|| "options-scripture-page".into())
            .flex()
            .flex_col()
            .child(heading(Msg::OptionsVerseWords))
            .child(numbers)
            .child(heading(Msg::OptionsVerseReferences).mt_1())
            .children(reference)
            .child(heading(Msg::OptionsVerseSlides).mt_1())
            .children(flow)
            .into_any_element()
    }
}
