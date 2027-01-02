//! The font menus of Options › Main Output (M1-16a, EW8-OBS-056): Default Font,
//! Song Font, Label Font, Copyright Font, and Title, Subtitle and Content Font of
//! presentations (EW8-OBS-122). EasyWorship opens each as a small
//! window with tabs; here it opens under its row, so its lists stay in reach of a
//! small screen and of the Tab key.

use super::super::controls::{
    BUNDLED, DropDown, DropDownEvent, DropDowns, chosen_color, chosen_font, color_choice,
    color_face, color_list, drop_down, drop_down_row, font_choice, font_list, push_button,
};
use super::*;
use crate::ui::icons;
use sela::{
    capitals::{Capitals, Listed, MAX_LIST},
    format::{
        Align, Join, LineEdge, LinePlace, Margins, Outline, Script, Shadow, Size, SlideFormat,
        VAlign,
    },
    output_fonts::OutputFonts,
    slides::INSET,
};

/// Every menu has its button, five tabs and as many fields as the longest tab.
const STOPS: usize = 1 + Page::ALL.len() + 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Menu {
    Song,
    Label,
    Copyright,
    Default,
    Title,
    Subtitle,
    Content,
}

impl Menu {
    pub(super) const ALL: [Self; 7] = [
        Self::Song,
        Self::Label,
        Self::Copyright,
        Self::Default,
        Self::Title,
        Self::Subtitle,
        Self::Content,
    ];

    /// Its place in the Tab order of its page.
    fn stop(self) -> isize {
        match self {
            Self::Song | Self::Title => 790,
            Self::Label | Self::Subtitle => 803,
            Self::Copyright | Self::Content => 816,
            Self::Default => 830,
        }
    }

    fn names(self) -> (&'static str, Msg) {
        match self {
            Self::Song => ("options-song-font", Msg::OptionsSongFont),
            Self::Label => ("options-label-font", Msg::OptionsLabelFont),
            Self::Copyright => ("options-copyright-font", Msg::OptionsCopyrightFont),
            Self::Default => ("options-default-font", Msg::OptionsDefaultFont),
            Self::Title => ("options-title-font", Msg::OptionsTitleFont),
            Self::Subtitle => ("options-subtitle-font", Msg::OptionsSubtitleFont),
            Self::Content => ("options-content-font", Msg::OptionsContentFont),
        }
    }

    /// The label and the strip have the effects and the place of the words.
    fn pages(self) -> &'static [Page] {
        match self {
            Self::Song | Self::Default | Self::Title | Self::Subtitle | Self::Content => &Page::ALL,
            Self::Label | Self::Copyright => &[Page::Font],
        }
    }

    fn fields(self, page: Page) -> &'static [Field] {
        match (page, self) {
            (
                Page::Font,
                Self::Song | Self::Default | Self::Title | Self::Subtitle | Self::Content,
            ) => &[
                Field::Name,
                Field::Size,
                Field::Color,
                Field::Style,
                Field::Underline,
                Field::Script,
                Field::Opacity,
                Field::Align,
                Field::VAlign,
            ],
            (Page::Font, Self::Label) => &[
                Field::Name,
                Field::Size,
                Field::Color,
                Field::Style,
                Field::Underline,
            ],
            (Page::Font, Self::Copyright) => &[
                Field::Name,
                Field::Size,
                Field::Color,
                Field::Style,
                Field::Underline,
                Field::Opacity,
                Field::Align,
            ],
            (Page::Outline, _) => &[
                Field::Outline,
                Field::OutlineColor,
                Field::Join,
                Field::OutlineSize,
                Field::OutlineOpacity,
            ],
            (Page::Shadow, _) => &[
                Field::Shadow,
                Field::ShadowColor,
                Field::Angle,
                Field::Offset,
                Field::Blur,
                Field::ShadowOpacity,
            ],
            (Page::Margins, _) => &[Field::Left, Field::Top, Field::Right, Field::Bottom],
            (Page::Format, _) => &[Field::Wrap, Field::Capitals],
        }
    }

    /// What no font name is: under the Default Font is only Sela's own.
    fn unnamed(self) -> SharedString {
        match self {
            Self::Default => t!(Msg::BundledFont, name = BUNDLED).into(),
            _ => t!(Msg::TemplateAutomatic).into(),
        }
    }

    /// The sizes its list offers. Those of a label are percent of the words.
    fn sizes(self) -> &'static [u16] {
        match self {
            Self::Song | Self::Default | Self::Title | Self::Subtitle | Self::Content => {
                &[24, 30, 36, 42, 48, 54, 60, 66, 72, 84, 96, 120, 144]
            }
            Self::Label => &[30, 40, 50, 60, 70, 80, 90, 100],
            Self::Copyright => &[14, 18, 20, 24, 28, 32, 36, 42, 48, 60, 72],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Font,
    Outline,
    Shadow,
    Margins,
    Format,
}

impl Page {
    const ALL: [Self; 5] = [
        Self::Font,
        Self::Outline,
        Self::Shadow,
        Self::Margins,
        Self::Format,
    ];

    fn names(self) -> (&'static str, Msg) {
        match self {
            Self::Font => ("font", Msg::OptionsFontName),
            Self::Outline => ("outline", Msg::OptionsFontOutline),
            Self::Shadow => ("shadow", Msg::OptionsFontShadow),
            Self::Margins => ("margins", Msg::OptionsFontMargins),
            Self::Format => ("format", Msg::OptionsFontFormat),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    Size,
    Color,
    Style,
    Underline,
    Script,
    Opacity,
    Align,
    VAlign,
    Outline,
    OutlineColor,
    Join,
    OutlineSize,
    OutlineOpacity,
    Shadow,
    ShadowColor,
    Angle,
    Offset,
    Blur,
    ShadowOpacity,
    Left,
    Top,
    Right,
    Bottom,
    Wrap,
    Capitals,
}

const STYLES: [((bool, bool), Msg); 4] = [
    ((false, false), Msg::FontRegular),
    ((true, false), Msg::TemplateBold),
    ((false, true), Msg::TemplateItalic),
    ((true, true), Msg::FontBoldItalic),
];
const ALIGNS: [(Align, Msg); 3] = [
    (Align::Left, Msg::MarginLeft),
    (Align::Center, Msg::OutlineCenter),
    (Align::Right, Msg::MarginRight),
];
const VALIGNS: [(VAlign, Msg); 3] = [
    (VAlign::Top, Msg::MarginTop),
    (VAlign::Middle, Msg::OutlineCenter),
    (VAlign::Bottom, Msg::MarginBottom),
];
const CAPITALS: [(Capitals, Msg); 3] = [
    (Capitals::AsWritten, Msg::CapitalsAsWritten),
    (Capitals::Lines, Msg::CapitalsLines),
    (Capitals::Words, Msg::CapitalsAll),
];
const SCRIPTS: [(Script, Msg); 3] = [
    (Script::Normal, Msg::ScriptNormal),
    (Script::Super, Msg::ScriptSuper),
    (Script::Sub, Msg::ScriptSub),
];
const PLACES: [(LinePlace, Msg); 3] = [
    (LinePlace::Outer, Msg::OutlineOuter),
    (LinePlace::Center, Msg::OutlineCenter),
    (LinePlace::Inner, Msg::OutlineInner),
];
const JOINS: [(Join, Msg); 3] = [
    (Join::Round, Msg::JoinRound),
    (Join::Bevel, Msg::JoinBevel),
    (Join::Miter, Msg::JoinMiter),
];
const OPACITIES: [u16; 10] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];

/// The outline and the shadow in the pictures of EasyWorship's manual.
const OUTLINE: Outline = Outline {
    enabled: true,
    color: [0; 3],
    size: 6,
    opacity: 100,
    edge: LineEdge::OUTER,
};
const SHADOW: Shadow = Shadow {
    enabled: true,
    color: [0; 3],
    angle: 315,
    offset: 16,
    blur: 8,
    opacity: 90,
};

impl Field {
    fn names(self) -> (&'static str, Msg) {
        match self {
            Self::Name => ("font-name", Msg::OptionsFontName),
            Self::Size => ("font-size", Msg::NumSize),
            Self::Color => ("font-color", Msg::ColorLabel),
            Self::Style => ("font-style", Msg::OptionsFontStyle),
            Self::Underline => ("font-underline", Msg::TemplateUnderline),
            Self::Script => ("font-script", Msg::OptionsFontScript),
            Self::Opacity => ("font-opacity", Msg::OpacityLabel),
            Self::Align => ("font-align", Msg::OptionsFontAlign),
            Self::VAlign => ("font-valign", Msg::OptionsFontVAlign),
            Self::Outline => ("outline-style", Msg::OptionsFontStyle),
            Self::OutlineColor => ("outline-color", Msg::ColorLabel),
            Self::Join => ("outline-join", Msg::OptionsFontJoin),
            Self::OutlineSize => ("outline-size", Msg::NumSize),
            Self::OutlineOpacity => ("outline-opacity", Msg::OpacityLabel),
            Self::Shadow => ("shadow-style", Msg::OptionsFontStyle),
            Self::ShadowColor => ("shadow-color", Msg::ColorLabel),
            Self::Angle => ("shadow-angle", Msg::AngleLabel),
            Self::Offset => ("shadow-offset", Msg::OffsetLabel),
            Self::Blur => ("shadow-blur", Msg::BlurLabel),
            Self::ShadowOpacity => ("shadow-opacity", Msg::OpacityLabel),
            Self::Left => ("margin-left", Msg::MarginLeft),
            Self::Top => ("margin-top", Msg::MarginTop),
            Self::Right => ("margin-right", Msg::MarginRight),
            Self::Bottom => ("margin-bottom", Msg::MarginBottom),
            Self::Wrap => ("word-wrap", Msg::OptionsWrap),
            Self::Capitals => ("capitals", Msg::OptionsCapitals),
        }
    }

    /// The color of an effect is always said, that of the letters need not be.
    fn color(self, font: &SlideFormat) -> Option<[u8; 3]> {
        match self {
            Self::OutlineColor => Some(font.outline.unwrap_or(OUTLINE).color),
            Self::ShadowColor => Some(font.shadow.unwrap_or(SHADOW).color),
            _ => font.color,
        }
    }

    fn is_color(self) -> bool {
        matches!(self, Self::Color | Self::OutlineColor | Self::ShadowColor)
    }

    /// The fields of an effect do something while it is on. Inside of the letters
    /// an outline has no corners to choose (`text::erode`).
    fn enabled(self, font: &SlideFormat) -> bool {
        match self {
            Self::Join => font
                .outline
                .is_some_and(|outline| outline.enabled && outline.edge.place != LinePlace::Inner),
            Self::OutlineColor | Self::OutlineSize | Self::OutlineOpacity => {
                font.outline.is_some_and(|outline| outline.enabled)
            }
            Self::ShadowColor | Self::Angle | Self::Offset | Self::Blur | Self::ShadowOpacity => {
                font.shadow.is_some_and(|shadow| shadow.enabled)
            }
            _ => true,
        }
    }

    /// What a list of numbers offers, and the number there is now: `None` when the
    /// font says nothing.
    fn numbers(self, menu: Menu, draft: &Draft) -> Option<(&'static [u16], Option<u16>)> {
        let font = draft.font(menu);
        let outline = font.outline.unwrap_or(OUTLINE);
        let shadow = font.shadow.unwrap_or(SHADOW);
        let margins = font.margins;
        const MARGINS: &[u16] = &[0, 12, 24, 32, 48, 64, 96, 128, 160, 200, 300, 400];
        Some(match self {
            Self::Size if menu == Menu::Label => {
                (menu.sizes(), Some(u16::from(draft.fonts.label_percent)))
            }
            Self::Size => match font.size {
                Some(Size::Fixed(size)) => (menu.sizes(), Some(size)),
                _ => (menu.sizes(), None),
            },
            Self::OutlineSize => (
                &[1, 2, 3, 4, 6, 8, 10, 12, 16, 20, 30, 40, 50],
                Some(u16::from(outline.size)),
            ),
            Self::OutlineOpacity => (&OPACITIES, Some(u16::from(outline.opacity))),
            Self::Opacity => (&OPACITIES, font.opacity.map(u16::from)),
            Self::Angle => (&[0, 45, 90, 135, 180, 225, 270, 315], Some(shadow.angle)),
            Self::Offset => (
                &[0, 2, 4, 8, 12, 16, 20, 30, 40, 60, 80, 100],
                Some(u16::from(shadow.offset)),
            ),
            Self::Blur => (
                &[0, 2, 4, 8, 12, 16, 20, 30, 40, 50],
                Some(u16::from(shadow.blur)),
            ),
            Self::ShadowOpacity => (&OPACITIES, Some(u16::from(shadow.opacity))),
            Self::Left => (MARGINS, margins.map(|m| m.left)),
            Self::Top => (MARGINS, margins.map(|m| m.top)),
            Self::Right => (MARGINS, margins.map(|m| m.right)),
            Self::Bottom => (MARGINS, margins.map(|m| m.bottom)),
            _ => return None,
        })
    }

    /// The choices before the numbers: "Automatic", and for the size of words
    /// "Resize text to fit element".
    fn lead(self, menu: Menu) -> usize {
        match (self, menu) {
            (Self::Size, Menu::Label) => 0,
            (Self::Size, Menu::Copyright) | (Self::Opacity, _) => 1,
            (Self::Size, _) => 2,
            (Self::Left | Self::Top | Self::Right | Self::Bottom, _) => 1,
            _ => 0,
        }
    }

    /// How many choices its list has, and the current one.
    fn choice(self, menu: Menu, draft: &Draft) -> (usize, usize) {
        let font = draft.font(menu);
        if let Some((numbers, now)) = self.numbers(menu, draft) {
            let lead = self.lead(menu);
            let at = match now {
                Some(now) => lead + numbers.partition_point(|n| *n < now).min(numbers.len() - 1),
                None => usize::from(lead == 2 && font.size == Some(Size::Auto)),
            };
            return (lead + numbers.len(), at);
        }
        let listed = |count: usize, at: Option<usize>| (count + 1, at.map_or(0, |at| at + 1));
        match self {
            Self::Name => font_choice(font.font.as_deref()),
            Self::Style => {
                let own = (font.bold, font.italic);
                let now = (own.0 == Some(true), own.1 == Some(true));
                let at = STYLES.iter().position(|(style, _)| *style == now);
                listed(STYLES.len(), at.filter(|_| own != (None, None)))
            }
            Self::Underline => listed(2, font.underline.map(usize::from)),
            Self::Align => {
                let at = |own| ALIGNS.iter().position(|(align, _)| *align == own);
                listed(ALIGNS.len(), font.align.and_then(at))
            }
            Self::VAlign => {
                let at = |own| VALIGNS.iter().position(|(align, _)| *align == own);
                listed(VALIGNS.len(), font.valign.and_then(at))
            }
            Self::Capitals => {
                let at = |own| CAPITALS.iter().position(|(how, _)| *how == own);
                listed(CAPITALS.len(), font.capitals.and_then(at))
            }
            Self::Script => {
                let at = |own| SCRIPTS.iter().position(|(script, _)| *script == own);
                listed(SCRIPTS.len(), font.script.and_then(at))
            }
            Self::Wrap => listed(2, font.wrap.map(usize::from)),
            Self::Join => {
                let own = font.outline.unwrap_or(OUTLINE).edge.join;
                let at = JOINS.iter().position(|(join, _)| *join == own);
                (JOINS.len(), at.unwrap_or(0))
            }
            Self::Outline => {
                let place = |own| PLACES.iter().position(|(place, _)| *place == own);
                let at = font.outline.map(|outline| match outline.enabled {
                    true => 1 + place(outline.edge.place).unwrap_or(0),
                    false => 0,
                });
                listed(1 + PLACES.len(), at)
            }
            Self::Shadow => listed(2, font.shadow.map(|s| usize::from(s.enabled))),
            _ => color_choice(self.color(font)),
        }
    }

    fn label(self, menu: Menu, draft: &Draft, choice: usize) -> SharedString {
        let automatic = || SharedString::from(t!(Msg::TemplateAutomatic));
        if let Some((numbers, _)) = self.numbers(menu, draft) {
            let lead = self.lead(menu);
            let Some(at) = choice.checked_sub(lead) else {
                return match choice {
                    0 => automatic(),
                    _ => t!(Msg::OptionsFontFit).into(),
                };
            };
            let percent = matches!(
                self,
                Self::Opacity | Self::OutlineOpacity | Self::ShadowOpacity
            ) || self == Self::Size && menu == Menu::Label;
            let unit = match (percent, self) {
                (true, _) => "%",
                (_, Self::Angle) => "\u{b0}",
                _ => "",
            };
            return format!("{}{unit}", numbers[at]).into();
        }
        if self == Self::Join {
            return t!(JOINS[choice].1).into();
        }
        let Some(at) = choice.checked_sub(1) else {
            return automatic();
        };
        match self {
            Self::Script => t!(SCRIPTS[at].1).into(),
            Self::Wrap => t!([Msg::RepeatingOff, Msg::RepeatingOn][at]).into(),
            Self::Style => t!(STYLES[at].1).into(),
            Self::Underline => t!([Msg::RepeatingOff, Msg::RepeatingOn][at]).into(),
            Self::Align => t!(ALIGNS[at].1).into(),
            Self::VAlign => t!(VALIGNS[at].1).into(),
            Self::Capitals => t!(CAPITALS[at].1).into(),
            Self::Outline => match at.checked_sub(1) {
                Some(at) => t!(PLACES[at].1).into(),
                None => t!(Msg::FillNone).into(),
            },
            Self::Shadow => t!([Msg::FillNone, Msg::ShadowEnabled][at]).into(),
            _ => automatic(),
        }
    }

    /// What the button shows, also for a number between two of the list.
    fn value(self, menu: Menu, draft: &Draft) -> SharedString {
        let font = draft.font(menu);
        let (_, at) = self.choice(menu, draft);
        if let Some((numbers, Some(now))) = self.numbers(menu, draft) {
            let shown = self.label(menu, draft, at);
            let listed = numbers[at - self.lead(menu)].to_string();
            return shown.replacen(&listed, &now.to_string(), 1).into();
        }
        match (self, self.is_color().then(|| self.color(font)).flatten()) {
            (Self::Name, _) => match &font.font {
                Some(name) => name.clone().into(),
                None => menu.unnamed(),
            },
            (_, Some([r, g, b])) => format!("#{r:02X}{g:02X}{b:02X}").into(),
            _ => self.label(menu, draft, at),
        }
    }

    fn choose(self, menu: Menu, draft: &mut Draft, choice: usize) {
        if let Some((numbers, _)) = self.numbers(menu, draft) {
            let at = choice.checked_sub(self.lead(menu));
            self.set_number(menu, draft, at.map(|at| numbers[at]), choice == 0);
            return;
        }
        let own = choice.checked_sub(1);
        let font = draft.font_mut(menu);
        match self {
            Self::Name => font.font = chosen_font(choice),
            Self::Color => font.color = chosen_color(choice),
            Self::Style => {
                let style = own.map(|at| STYLES[at].0);
                (font.bold, font.italic) = (style.map(|s| s.0), style.map(|s| s.1));
            }
            Self::Underline => font.underline = own.map(|at| at == 1),
            Self::Align => font.align = own.map(|at| ALIGNS[at].0),
            Self::VAlign => font.valign = own.map(|at| VALIGNS[at].0),
            Self::Capitals => font.capitals = own.map(|at| CAPITALS[at].0),
            Self::Script => font.script = own.map(|at| SCRIPTS[at].0),
            Self::Wrap => font.wrap = own.map(|at| at == 1),
            // Turned off and on again, an effect is as it was.
            Self::Outline => {
                let was = font.outline.unwrap_or(OUTLINE);
                font.outline = own.map(|at| {
                    let place = at.checked_sub(1).map(|at| PLACES[at].0);
                    Outline {
                        enabled: place.is_some(),
                        edge: LineEdge {
                            place: place.unwrap_or(was.edge.place),
                            ..was.edge
                        },
                        ..was
                    }
                });
            }
            Self::Join => {
                if let Some(outline) = &mut font.outline {
                    outline.edge.join = JOINS[choice].0;
                }
            }
            Self::Shadow => {
                font.shadow = own.map(|at| Shadow {
                    enabled: at == 1,
                    ..font.shadow.unwrap_or(SHADOW)
                });
            }
            Self::OutlineColor => {
                if let Some(outline) = &mut font.outline {
                    outline.color = chosen_color(choice).unwrap_or(OUTLINE.color);
                }
            }
            Self::ShadowColor => {
                if let Some(shadow) = &mut font.shadow {
                    shadow.color = chosen_color(choice).unwrap_or(SHADOW.color);
                }
            }
            _ => {}
        }
    }

    /// `None` is a choice before the numbers, the `first` or the one after it.
    fn set_number(self, menu: Menu, draft: &mut Draft, number: Option<u16>, first: bool) {
        if self == Self::Size && menu == Menu::Label {
            draft.fonts.label_percent = number.map_or(100, |percent| percent as u8);
            return;
        }
        let font = draft.font_mut(menu);
        if self == Self::Size {
            font.size = match number {
                Some(size) => Some(Size::Fixed(size)),
                None => (!first).then_some(Size::Auto),
            };
            return;
        }
        if self == Self::Opacity {
            font.opacity = number.map(|percent| percent.min(100) as u8);
            return;
        }
        let Some(number) = number else {
            // The margins are of one box: all four, or none.
            font.margins = None;
            return;
        };
        // Every list of these ends at 100 or before.
        let small = number.min(100) as u8;
        match (self, &mut font.outline, &mut font.shadow) {
            (Self::OutlineSize, Some(outline), _) => outline.size = small,
            (Self::OutlineOpacity, Some(outline), _) => outline.opacity = small,
            (Self::Angle, _, Some(shadow)) => shadow.angle = number,
            (Self::Offset, _, Some(shadow)) => shadow.offset = small,
            (Self::Blur, _, Some(shadow)) => shadow.blur = small,
            (Self::ShadowOpacity, _, Some(shadow)) => shadow.opacity = small,
            (Self::Left | Self::Top | Self::Right | Self::Bottom, ..) => {
                let inset = INSET as u16;
                let margins = font.margins.get_or_insert(Margins {
                    left: inset,
                    right: inset,
                    top: inset,
                    bottom: inset,
                });
                *match self {
                    Self::Left => &mut margins.left,
                    Self::Top => &mut margins.top,
                    Self::Right => &mut margins.right,
                    _ => &mut margins.bottom,
                } = number;
            }
            _ => {}
        }
    }

    /// Down and Up on its button. From a number between two of the list, the
    /// next one is the larger.
    fn step(self, menu: Menu, draft: &mut Draft, down: bool) {
        let (count, at) = self.choice(menu, draft);
        let between = match self.numbers(menu, draft) {
            Some((numbers, Some(now))) => numbers[at - self.lead(menu)] > now,
            _ => false,
        };
        let to = match down {
            true if between => at,
            true => (at + 1).min(count - 1),
            false => at.saturating_sub(1),
        };
        self.choose(menu, draft, to);
    }
}

/// What the menus edit until OK.
#[derive(Clone, Debug, Default)]
pub(crate) struct Draft {
    pub(crate) fonts: OutputFonts,
    /// `CopyrightOptions::font`.
    pub(crate) copyright: SlideFormat,
}

impl Draft {
    fn font(&self, menu: Menu) -> &SlideFormat {
        match menu {
            Menu::Song => &self.fonts.song,
            Menu::Label => &self.fonts.label,
            Menu::Copyright => &self.copyright,
            Menu::Default => &self.fonts.default,
            Menu::Title => &self.fonts.title,
            Menu::Subtitle => &self.fonts.subtitle,
            Menu::Content => &self.fonts.content,
        }
    }

    fn font_mut(&mut self, menu: Menu) -> &mut SlideFormat {
        match menu {
            Menu::Song => &mut self.fonts.song,
            Menu::Label => &mut self.fonts.label,
            Menu::Copyright => &mut self.copyright,
            Menu::Default => &mut self.fonts.default,
            Menu::Title => &mut self.fonts.title,
            Menu::Subtitle => &mut self.fonts.subtitle,
            Menu::Content => &mut self.fonts.content,
        }
    }

    fn reset(&mut self, menu: Menu) {
        let was = Self::default();
        *self.font_mut(menu) = was.font(menu).clone();
        if menu == Menu::Label {
            self.fonts.label_percent = was.fonts.label_percent;
        }
        if menu == Menu::Song {
            self.fonts.listed = was.fonts.listed;
        }
    }
}

pub(crate) struct FontOptions {
    /// Choices being edited (`None` while Options is closed).
    pub(crate) draft: Option<Draft>,
    open: Option<Menu>,
    page: Page,
    stops: [[FocusHandle; STOPS]; Menu::ALL.len()],
    resets: [FocusHandle; Menu::ALL.len()],
    label_focus: FocusHandle,
    /// The listed words as they are typed, read on OK.
    words: Entity<TextInput>,
    names: gpui::UniformListScrollHandle,
    lists: DropDowns<Field>,
}

impl FontOptions {
    /// The button of Default Font.
    pub(super) fn default_focused(&self, window: &Window) -> bool {
        self.stops[Menu::Default as usize][0].is_focused(window)
    }

    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        // After the lists and the check box on the page Format of the Song Font.
        let words = cx.new(|cx| {
            TextInput::new("", false, MAX_LIST, Menu::Song.stop() + 9, cx)
                .expect("empty text is valid")
        });
        let stop = |at: isize| cx.focus_handle().tab_index(at).tab_stop(true);
        Self {
            draft: None,
            open: None,
            page: Page::default(),
            stops: Menu::ALL
                .map(|menu| std::array::from_fn(|at| stop(menu.stop() + at.min(11) as isize))),
            resets: Menu::ALL.map(|menu| stop(menu.stop() + 11)),
            label_focus: stop(Menu::Label.stop() - 1),
            words,
            names: gpui::UniformListScrollHandle::new(),
            lists: DropDowns::default(),
        }
    }
}

impl Operator {
    pub(super) fn begin_font_options(&mut self, cx: &mut Context<Self>) {
        let current = &self.settings.current;
        let words = current.fonts.listed.text();
        self.settings.fonts.draft = Some(Draft {
            fonts: current.fonts.clone(),
            copyright: current.copyright.font.clone(),
        });
        self.settings.fonts.open = None;
        self.settings.fonts.page = Page::default();
        self.settings.fonts.lists = DropDowns::default();
        self.type_listed(&words, cx);
    }

    fn type_listed(&self, words: &str, cx: &mut Context<Self>) {
        self.settings.fonts.words.update(cx, |input, cx| {
            let _ = input.set_text(words, cx);
        });
    }

    /// The fonts as edited, with the words in their field.
    pub(super) fn drafted_fonts(&mut self, cx: &App) -> Option<OutputFonts> {
        let mut fonts = self.settings.fonts.draft.take()?.fonts;
        fonts.listed.words = Listed::parse(self.settings.fonts.words.read(cx).text());
        Some(fonts)
    }

    pub(crate) fn close_font_list(&mut self) -> bool {
        self.settings.fonts.lists.open.take().is_some()
    }

    fn edit_fonts(&mut self, edit: impl FnOnce(&mut Draft)) {
        if self.settings.loaded
            && let Some(draft) = &mut self.settings.fonts.draft
        {
            edit(draft);
        }
    }

    fn toggle_font_menu(&mut self, menu: Menu) {
        let options = &mut self.settings.fonts;
        options.open = (options.open != Some(menu)).then_some(menu);
        options.page = Page::default();
        options.lists = DropDowns::default();
    }

    /// "Show Verse/Chorus Label" and its font.
    pub(super) fn label_option(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = &self.settings.fonts;
        let on = options.draft.as_ref().is_some_and(|d| d.fonts.show_label);
        let flip = |this: &mut Self| {
            this.edit_fonts(|draft| draft.fonts.show_label ^= true);
            let options = &mut this.settings.fonts;
            options.open.take_if(|menu| *menu == Menu::Label);
        };
        self.option_check(
            "options-label-show",
            t!(Msg::OptionsLabelShow),
            (on, true),
            &options.label_focus,
            flip,
            cx,
        )
    }

    /// The Presentations tab, as in the manual's picture (EW8-OBS-122).
    pub(super) fn presentation_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let rows = [
            (Menu::Title, Msg::KindTitle),
            (Menu::Subtitle, Msg::SampleSubtitle),
            (Menu::Content, Msg::SampleContent),
        ];
        let rows = rows.map(|(menu, name)| {
            let row = div().child(t!(name)).into_any_element();
            self.font_menu(menu, row, true, cx)
        });
        let hint = div().text_size(px(TEXT_SMALL)).text_color(rgb(MUTED));
        div()
            .debug_selector(|| "options-presentations-page".into())
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::OptionsPresentationLayout)),
            )
            .child(hint.child(t!(Msg::OptionsPresentationHint)))
            .children(rows)
            .into_any_element()
    }

    /// A row with the button of a menu at its end, and the menu while it is open.
    pub(super) fn font_menu(
        &self,
        menu: Menu,
        row: gpui::AnyElement,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let options = &self.settings.fonts;
        let (id, name) = menu.names();
        let open = options.open == Some(menu) && enabled;
        let face = |color| {
            [
                div().child(t!(name)).into_any_element(),
                icons::icon(icons::CHEVRON_DOWN, color).into_any_element(),
            ]
        };
        let button = if enabled {
            let focus = &options.stops[menu as usize][0];
            let press = move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                this.toggle_font_menu(menu);
            };
            let button = push_button(id, t!(name), focus, Some(open), press, cx);
            button.gap_1().children(face(MUTED)).into_any_element()
        } else {
            let button = div().id(id).debug_selector(move || id.into());
            mark_disabled(button)
                .flex_shrink_0()
                .h(px(CONTROL_H + 2.))
                .px_2()
                .flex()
                .items_center()
                .gap_1()
                .rounded(px(RADIUS))
                .border_1()
                .border_color(rgb(BORDER))
                .text_color(rgb(DISABLED))
                .children(face(DISABLED))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(row))
                    .child(button),
            )
            .children(open.then(|| self.font_panel(menu, cx)))
            .into_any_element()
    }

    fn font_panel(&self, menu: Menu, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = &self.settings.fonts;
        let stops = &options.stops[menu as usize];
        let (id, name) = menu.names();
        let pages = menu.pages();
        let tabs = pages.iter().enumerate().map(|(at, &page)| {
            let (slug, msg) = page.names();
            let choose = move |this: &mut Self| {
                this.settings.fonts.page = page;
                this.settings.fonts.lists = DropDowns::default();
            };
            self.page_tab(msg, slug, page == options.page, &stops[1 + at], choose, cx)
        });
        let tabs: Vec<_> = tabs.collect();
        let first = 1 + Page::ALL.len();
        let fields = menu.fields(options.page).iter().enumerate();
        let rows: Vec<_> = fields
            .map(|(at, &field)| self.font_field(menu, field, &stops[first + at], cx))
            .collect();
        let reset = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            this.edit_fonts(|draft| draft.reset(menu));
            this.settings.fonts.lists = DropDowns::default();
            if menu == Menu::Song {
                this.type_listed(&Listed::default().text(), cx);
            }
        };
        let listed = (menu, options.page) == (Menu::Song, Page::Format);
        let listed = listed.then(|| self.listed_words(&stops[first + 2], cx));
        div()
            .id((id, 1usize))
            .debug_selector(move || format!("{id}-panel"))
            .role(Role::Group)
            .aria_label(t!(name))
            .mt_1()
            .mb_2()
            .flex()
            .flex_col()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE))
            .when(pages.len() > 1, |d| {
                let strip = div().h(px(TAB_BAR_H)).px_1().flex().border_b_1();
                d.child(strip.border_color(rgb(BORDER)).children(tabs))
            })
            .child(
                div()
                    .p_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(rows)
                    .children(listed)
                    .child(
                        div().pt_1().flex().justify_end().child(
                            push_button(
                                "font-reset",
                                t!(Msg::PlaceReset),
                                &options.resets[menu as usize],
                                None,
                                reset,
                                cx,
                            )
                            .child(t!(Msg::PlaceReset)),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// "Automatically capitalize first character of these words".
    fn listed_words(&self, focus: &FocusHandle, cx: &mut Context<Self>) -> gpui::AnyElement {
        let options = &self.settings.fonts;
        let on = options.draft.as_ref().is_some_and(|d| d.fonts.listed.on);
        options.words.update(cx, |input, _| {
            input.set_accessible("options-listed-words", t!(Msg::OptionsListed));
        });
        let flip = |this: &mut Self| this.edit_fonts(|draft| draft.fonts.listed.on ^= true);
        let name = t!(Msg::OptionsListed);
        let check = self.option_check("options-listed", name, (on, true), focus, flip, cx);
        let hint = div().text_size(px(TEXT_SMALL)).text_color(rgb(MUTED));
        let words = div()
            .debug_selector(|| "options-listed-words".into())
            .child(options.words.clone());
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(check)
            .when(on, |d| {
                d.child(words).child(hint.child(t!(Msg::OptionsListedHint)))
            })
            .into_any_element()
    }

    fn font_field(
        &self,
        menu: Menu,
        field: Field,
        focus: &FocusHandle,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let options = &self.settings.fonts;
        let draft = options.draft.clone().unwrap_or_default();
        let font = draft.font(menu);
        let (id, name) = field.names();
        let enabled = self.settings.loaded && field.enabled(font);
        let (count, at) = field.choice(menu, &draft);
        let choose = move |this: &mut Self, choice: usize, _: &mut Context<Self>| {
            this.edit_fonts(|draft| field.choose(menu, draft, choice));
            this.settings.fonts.lists.open = None;
        };
        let open = options.lists.open == Some(field) && enabled;
        let list = open.then(|| match field {
            Field::Name => font_list(id, menu.unnamed(), (count, at), &options.names, choose, cx),
            _ if field.is_color() => color_list(id, t!(Msg::TemplateAutomatic), at, choose, cx),
            _ => {
                let rows = (0..count).map(|choice| {
                    let pick = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                        choose(this, choice, cx);
                    };
                    let label = field.label(menu, &draft, choice);
                    drop_down_row(format!("{id}-{choice}"), label, choice == at, pick, cx)
                });
                div().children(rows).into_any_element()
            }
        });
        let own = field.is_color().then(|| field.color(font)).flatten();
        let spec = DropDown {
            id: id.into(),
            name: t!(name),
            value: field.value(menu, &draft),
            face: own.map(color_face),
            width: 200.,
            enabled,
            focus,
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| match event {
            DropDownEvent::Step(down) => this.edit_fonts(|draft| field.step(menu, draft, down)),
            event => {
                let options = &mut this.settings.fonts;
                options.lists.handle(field, event);
                if field == Field::Name {
                    let center = gpui::ScrollStrategy::Center;
                    options.names.scroll_to_item(at, center);
                }
            }
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(if enabled { TEXT } else { DISABLED }))
                    .child(t!(name)),
            )
            .child(drop_down(spec, on, cx))
            .into_any_element()
    }
}
