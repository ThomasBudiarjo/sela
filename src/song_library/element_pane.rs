//! The Format pane of a chosen element, Style and Arrange, and the toolbar's
//! list of shapes (M4-01a, EW8-OBS-116). Its Text tab is that of the slide's
//! words (`format_pane`).
use super::format_pane::{Ctl, MediaKind, Menu, Num, Pick, SHADOW, label, section};
use super::*;
use crate::operator::{StatusHint, check_box};
use crate::ui::theme::{self, ACCENT};
use sela::background::{Background, Fill};
use sela::element::{Align, Border, Element, Filling, Group, Order, Shape};
use sela::format::{MAX_OPACITY, Shadow, SlideFormat};
use sela::playback::Level;

/// What a shape and a new Color Fill have at first.
const FILL: [u8; 3] = [68, 114, 196];
const BORDER: Border = Border {
    color: [255; 3],
    size: 6,
    opacity: MAX_OPACITY,
};
/// Shapes in a row of the list.
const COLUMNS: usize = 6;
pub(super) const ROW: isize = COLUMNS as isize;
const CELL: f32 = 40.;

pub(super) fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Rectangle => t!(Msg::ShapeRectangle),
        Shape::Rounded => t!(Msg::ShapeRounded),
        Shape::SnipOne => t!(Msg::ShapeSnipOne),
        Shape::SnipTwo => t!(Msg::ShapeSnipTwo),
        Shape::SnipDiagonal => t!(Msg::ShapeSnipDiagonal),
        Shape::SnipRound => t!(Msg::ShapeSnipRound),
        Shape::RoundOne => t!(Msg::ShapeRoundOne),
        Shape::RoundTwo => t!(Msg::ShapeRoundTwo),
        Shape::RoundDiagonal => t!(Msg::ShapeRoundDiagonal),
        Shape::Ellipse => t!(Msg::ShapeEllipse),
        Shape::Triangle => t!(Msg::ShapeTriangle),
        Shape::RightTriangle => t!(Msg::ShapeRightTriangle),
        Shape::Parallelogram => t!(Msg::ShapeParallelogram),
        Shape::Trapezoid => t!(Msg::ShapeTrapezoid),
        Shape::Diamond => t!(Msg::ShapeDiamond),
        Shape::Pentagon => t!(Msg::ShapePentagon),
        Shape::Hexagon => t!(Msg::ShapeHexagon),
        Shape::Heptagon => t!(Msg::ShapeHeptagon),
        Shape::Octagon => t!(Msg::ShapeOctagon),
        Shape::Decagon => t!(Msg::ShapeDecagon),
        Shape::Dodecagon => t!(Msg::ShapeDodecagon),
        Shape::Pie => t!(Msg::ShapePie),
        Shape::Chord => t!(Msg::ShapeChord),
        Shape::Teardrop => t!(Msg::ShapeTeardrop),
        Shape::Frame => t!(Msg::ShapeFrame),
        Shape::HalfFrame => t!(Msg::ShapeHalfFrame),
        Shape::Corner => t!(Msg::ShapeCorner),
        Shape::Stripe => t!(Msg::ShapeStripe),
        Shape::Cross => t!(Msg::ShapeCross),
        Shape::Donut => t!(Msg::ShapeDonut),
        Shape::BlockArc => t!(Msg::ShapeBlockArc),
        Shape::Heart => t!(Msg::ShapeHeart),
        Shape::Lightning => t!(Msg::ShapeLightning),
        Shape::Moon => t!(Msg::ShapeMoon),
        Shape::Cloud => t!(Msg::ShapeCloud),
        Shape::Sun => t!(Msg::ShapeSun),
        Shape::ArrowRight => t!(Msg::ShapeArrowRight),
        Shape::ArrowLeft => t!(Msg::ShapeArrowLeft),
        Shape::ArrowUp => t!(Msg::ShapeArrowUp),
        Shape::ArrowDown => t!(Msg::ShapeArrowDown),
        Shape::ArrowBoth => t!(Msg::ShapeArrowBoth),
        Shape::ArrowUpDown => t!(Msg::ShapeArrowUpDown),
        Shape::ArrowFour => t!(Msg::ShapeArrowFour),
        Shape::ArrowNotched => t!(Msg::ShapeArrowNotched),
        Shape::ArrowPentagon => t!(Msg::ShapeArrowPentagon),
        Shape::Chevron => t!(Msg::ShapeChevron),
        Shape::Star4 => t!(Msg::ShapeStar4),
        Shape::Star5 => t!(Msg::ShapeStar5),
        Shape::Star6 => t!(Msg::ShapeStar6),
        Shape::Star8 => t!(Msg::ShapeStar8),
        Shape::Star12 => t!(Msg::ShapeStar12),
        Shape::Star16 => t!(Msg::ShapeStar16),
        Shape::Star24 => t!(Msg::ShapeStar24),
        Shape::Ribbon => t!(Msg::ShapeRibbon),
        Shape::Wave => t!(Msg::ShapeWave),
        Shape::CalloutRectangle => t!(Msg::ShapeCalloutRectangle),
        Shape::CalloutRounded => t!(Msg::ShapeCalloutRounded),
        Shape::CalloutEllipse => t!(Msg::ShapeCalloutEllipse),
    }
}

fn group_name(group: Group) -> &'static str {
    match group {
        Group::Rectangles => t!(Msg::ShapesRectangles),
        Group::Basic => t!(Msg::ShapesBasic),
        Group::Arrows => t!(Msg::ShapesArrows),
        Group::Stars => t!(Msg::ShapesStars),
        Group::Callouts => t!(Msg::ShapesCallouts),
    }
}

/// The shadow of an element with the settings of the words' one.
fn shadowed(element: &Element) -> SlideFormat {
    SlideFormat {
        shadow: element.shadow,
        ..SlideFormat::default()
    }
}

impl Num {
    /// The same setting of the words' shadow.
    fn of_shadow(self) -> Option<Self> {
        Some(match self {
            Num::DropAngle => Num::Angle,
            Num::DropOffset => Num::Offset,
            Num::DropBlur => Num::Blur,
            Num::DropOpacity => Num::ShadowOpacity,
            _ => return None,
        })
    }

    /// Its value for an element, or what the setting would turn on with.
    pub(super) fn of(self, element: &Element) -> i32 {
        if let Some(num) = self.of_shadow() {
            return num.get(&shadowed(element), 0);
        }
        let border = element.border.unwrap_or(BORDER);
        let mirror = element.reflection.unwrap_or_default();
        match self {
            Num::FillOpacity => element
                .fill
                .as_ref()
                .map_or(MAX_OPACITY, |fill| fill.opacity)
                .into(),
            Num::BorderSize => border.size.into(),
            Num::BorderOpacity => border.opacity.into(),
            Num::MirrorSize => mirror.size.into(),
            Num::MirrorDistance => mirror.distance.into(),
            Num::MirrorBlur => mirror.blur.into(),
            Num::MirrorOpacity => mirror.opacity.into(),
            Num::Left => element.frame.left,
            Num::Top => element.frame.top,
            Num::Width => element.frame.width as i32,
            Num::Height => element.frame.height as i32,
            Num::Rotate => element.rotate.into(),
            Num::Volume => match element.fill.as_ref().map(|fill| &fill.with.fill) {
                Some(Fill::Video { clip, .. }) if clip.level.muted => 0,
                Some(Fill::Video { clip, .. }) => clip.level.percent.into(),
                _ => 100,
            },
            _ => element.opacity.into(),
        }
    }

    /// Callers keep `value` inside `range`.
    pub(super) fn put(self, element: &mut Element, value: i32, keep: bool) {
        if let Some(num) = self.of_shadow() {
            let mut format = shadowed(element);
            num.set(&mut format, value);
            element.shadow = format.shadow;
            return;
        }
        let byte = value.clamp(0, u8::MAX.into()) as u8;
        match self {
            Num::FillOpacity => {
                if let Some(fill) = &mut element.fill {
                    fill.opacity = byte;
                }
            }
            Num::BorderSize | Num::BorderOpacity => {
                let border = element.border.get_or_insert(BORDER);
                match self {
                    Num::BorderSize => border.size = byte,
                    _ => border.opacity = byte,
                }
            }
            Num::MirrorSize | Num::MirrorDistance | Num::MirrorBlur | Num::MirrorOpacity => {
                let mirror = element.reflection.get_or_insert_default();
                match self {
                    Num::MirrorSize => mirror.size = byte,
                    Num::MirrorDistance => mirror.distance = byte,
                    Num::MirrorBlur => mirror.blur = byte,
                    _ => mirror.opacity = byte,
                }
            }
            Num::Left => element.frame.left = value,
            Num::Top => element.frame.top = value,
            Num::Width => element.frame = element.sized(Some(value as u32), None, keep),
            Num::Height => element.frame = element.sized(None, Some(value as u32), keep),
            Num::Rotate => element.rotate = value as u16,
            Num::Volume => {
                let fill = element.fill.as_mut().map(|fill| &mut fill.with.fill);
                if let Some(Fill::Video { clip, .. }) = fill {
                    clip.level = Level {
                        percent: byte,
                        muted: false,
                    };
                }
            }
            _ => element.opacity = byte,
        }
    }

    /// It does something: what it belongs to is on, and nothing is locked.
    pub(super) fn on(self, element: &Element) -> bool {
        !element.locked
            && match self {
                Num::FillOpacity => element.fill.is_some(),
                Num::BorderSize | Num::BorderOpacity => element.border.is_some(),
                Num::DropAngle | Num::DropOffset | Num::DropBlur | Num::DropOpacity => {
                    element.shadow.is_some_and(|shadow| shadow.enabled)
                }
                Num::MirrorSize | Num::MirrorDistance | Num::MirrorBlur | Num::MirrorOpacity => {
                    element.reflection.is_some()
                }
                _ => true,
            }
    }

    /// Between an angle and its place on the dial, both ways: a shadow goes
    /// counterclockwise, turning goes clockwise.
    pub(super) fn dialed(self, angle: u16) -> u16 {
        match self {
            Num::Rotate => (360 - angle % 360) % 360,
            _ => angle,
        }
    }
}

impl Pick {
    /// The color of an element, `None` for those of words.
    pub(super) fn of(self, element: &Element) -> Option<[u8; 3]> {
        match self {
            Pick::Fill => Some(match element.fill.as_ref().map(|fill| &fill.with.fill) {
                Some(Fill::Color(color)) => *color,
                _ => FILL,
            }),
            Pick::Border => Some(element.border.unwrap_or(BORDER).color),
            Pick::Drop => Some(element.shadow.unwrap_or(SHADOW).color),
            _ => None,
        }
    }

    pub(super) fn put(self, element: &mut Element, color: [u8; 3]) {
        match self {
            Pick::Fill => {
                let opacity = element.fill.as_ref().map_or(MAX_OPACITY, |f| f.opacity);
                element.fill = Some(Filling {
                    with: Background::color(color),
                    opacity,
                });
            }
            Pick::Border => element.border.get_or_insert(BORDER).color = color,
            Pick::Drop => element.shadow.get_or_insert(SHADOW).color = color,
            _ => {}
        }
    }

    pub(super) fn on(self, element: &Element) -> bool {
        !element.locked
            && match self {
                Pick::Fill => element.fill.is_some(),
                Pick::Border => element.border.is_some(),
                Pick::Drop => element.shadow.is_some_and(|shadow| shadow.enabled),
                _ => true,
            }
    }
}

type Act = Box<dyn Fn(&mut Library, &mut Context<Library>)>;

/// Two bars against a line, one of the six ways to align.
fn align_icon(align: Align) -> Div {
    let ink = || div().absolute().bg(rgb(theme::MUTED));
    let upright = matches!(align, Align::Left | Align::Center | Align::Right);
    let at = match align {
        Align::Left | Align::Top => 0.,
        Align::Center | Align::Middle => 6.,
        Align::Right | Align::Bottom => 12.,
    };
    let bar = |across: f32, long: f32| {
        let from = match align {
            Align::Left | Align::Top => 3.,
            Align::Center | Align::Middle => 7. - long / 2.,
            Align::Right | Align::Bottom => 11. - long,
        };
        match upright {
            true => ink().left(px(from)).top(px(across)).w(px(long)).h(px(3.)),
            false => ink().top(px(from)).left(px(across)).h(px(long)).w(px(3.)),
        }
    };
    let line = match upright {
        true => ink().left(px(at)).top_0().w(px(1.5)).h_full(),
        false => ink().top(px(at)).left_0().h(px(1.5)).w_full(),
    };
    div()
        .relative()
        .size(px(14.))
        .child(line)
        .child(bar(2., 8.))
        .child(bar(9., 5.))
}

/// Two triangles on both sides of a line.
fn flip_icon(across: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let turned = |(x, y): (f32, f32)| if across { (x, y) } else { (y, x) };
            let at = |place: (f32, f32)| {
                let (x, y) = turned(place);
                bounds.origin + point(px(x), px(y))
            };
            for points in [
                [(5., 2.), (5., 12.), (0., 7.)],
                [(9., 2.), (9., 12.), (14., 7.)],
            ] {
                let mut path = PathBuilder::fill();
                path.add_polygon(&points.map(at), true);
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(theme::MUTED));
                }
            }
            let mut line = PathBuilder::stroke(px(1.));
            line.add_polygon(&[at((7., 0.)), at((7., 14.))], false);
            if let Ok(line) = line.build() {
                window.paint_path(line, rgb(theme::MUTED));
            }
        },
    )
    .size(px(14.))
}

/// The outline of a shape as it is first put on a slide.
fn shape_icon(shape: Shape, color: theme::Color) -> impl IntoElement {
    const SIZE: f32 = 26.;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // A callout points out of its box.
            let height = match shape.group() {
                Group::Callouts => SIZE / 1.2,
                _ => SIZE,
            };
            let Some(outline) = shape.path(shape.adjust().unwrap_or(0), SIZE, height) else {
                return;
            };
            let at = |p: tiny_skia::Point| bounds.origin + point(px(p.x), px(p.y));
            let mut path = PathBuilder::fill();
            for segment in outline.segments() {
                use tiny_skia::PathSegment::*;
                match segment {
                    MoveTo(to) => path.move_to(at(to)),
                    LineTo(to) => path.line_to(at(to)),
                    QuadTo(by, to) => path.curve_to(at(to), at(by)),
                    CubicTo(a, b, to) => path.cubic_bezier_to(at(to), at(a), at(b)),
                    Close => path.close(),
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .size(px(SIZE))
}

impl Library {
    /// None or the one style there is, and for a fill those that are not built.
    pub(super) fn style_rows(&self, menu: Menu) -> Vec<(String, bool, bool)> {
        let Some(element) = self.element() else {
            return Vec::new();
        };
        let (on, name) = match menu {
            Menu::ElementFill => (element.fill.is_some(), t!(Msg::FillColor)),
            Menu::Border => (element.border.is_some(), t!(Msg::BorderLine)),
            Menu::Drop => (
                element.shadow.is_some_and(|shadow| shadow.enabled),
                t!(Msg::ShadowEnabled),
            ),
            _ => (element.reflection.is_some(), t!(Msg::ShadowEnabled)),
        };
        let mut rows = vec![
            (t!(Msg::FillNone).into(), true, !on),
            (name.into(), true, on),
        ];
        if menu == Menu::ElementFill {
            rows.push((t!(Msg::FillGradient).into(), false, false));
            rows.push((t!(Msg::FillMedia).into(), false, false));
        }
        rows
    }

    pub(super) fn choose_style(&mut self, menu: Menu, row: usize, cx: &mut Context<Self>) {
        let on = row > 0;
        self.change_element(cx, |element| match menu {
            Menu::ElementFill => {
                let color = Filling {
                    with: Background::color(FILL),
                    opacity: MAX_OPACITY,
                };
                element.fill = on.then(|| element.fill.take().unwrap_or(color));
            }
            Menu::Border => element.border = on.then(|| element.border.unwrap_or(BORDER)),
            Menu::Drop => {
                // Turned off it keeps its settings, as that of a slide's words.
                if on || element.shadow.is_some() {
                    let shadow = element.shadow.unwrap_or(SHADOW);
                    element.shadow = Some(Shadow {
                        enabled: on,
                        ..shadow
                    });
                }
            }
            _ => element.reflection = on.then(|| element.reflection.unwrap_or_default()),
        });
    }

    fn style_menu(&self, ctl: Ctl, menu: Menu, enabled: bool, cx: &mut Context<Self>) -> Div {
        let rows = self.style_rows(menu);
        let shown = rows.into_iter().find(|(_, _, checked)| *checked);
        let shown = shown.map(|(name, ..)| name).unwrap_or_default();
        self.dropdown(menu, self.trigger(ctl, menu, shown, enabled, cx), cx)
    }

    /// EasyWorship's order: Fill, Border, Shadow, Reflection, Element Opacity.
    pub(super) fn style_tab(&self, cx: &mut Context<Self>) -> Div {
        let Some(element) = self.element().cloned() else {
            return div();
        };
        let free = !element.locked;
        let slider = |num: Num, cx: &mut Context<Self>| self.slider_row(num, num.on(&element), cx);
        let color = |ctl, pick, cx: &mut Context<Self>| {
            div()
                .mt_1()
                .flex()
                .child(self.color_dropdown(ctl, pick, cx))
        };
        let file = element.file().is_some();
        // What is off shows only that it is off. A picture or a video is its own
        // fill: the Media tab changes it.
        div()
            .when(!file, |d| {
                d.child(section(t!(Msg::SectionFill)))
                    .child(self.style_menu(Ctl::ElementFill, Menu::ElementFill, free, cx))
            })
            .when(element.fill.is_some() && !file, |d| {
                d.child(color(Ctl::FillColor, Pick::Fill, cx))
                    .child(slider(Num::FillOpacity, cx))
            })
            .child(section(t!(Msg::SectionBorder)))
            .child(self.style_menu(Ctl::Border, Menu::Border, free, cx))
            .when(element.border.is_some(), |d| {
                d.child(color(Ctl::BorderColor, Pick::Border, cx))
                    .child(slider(Num::BorderSize, cx))
                    .child(slider(Num::BorderOpacity, cx))
            })
            .child(section(t!(Msg::SectionShadow)))
            .child(self.style_menu(Ctl::Drop, Menu::Drop, free, cx))
            .when(element.shadow.is_some_and(|s| s.enabled), |d| {
                d.child(color(Ctl::DropColor, Pick::Drop, cx))
                    .child(self.angle_row(t!(Msg::AngleLabel), Num::DropAngle, free, cx))
                    .child(slider(Num::DropOffset, cx))
                    .child(slider(Num::DropBlur, cx))
                    .child(slider(Num::DropOpacity, cx))
            })
            // A mirror image of a video is not built.
            .when(element.video().is_none(), |d| {
                d.child(section(t!(Msg::SectionReflection)))
                    .child(self.style_menu(Ctl::Mirror, Menu::Mirror, free, cx))
            })
            .when(element.reflection.is_some(), |d| {
                d.child(slider(Num::MirrorSize, cx))
                    .child(slider(Num::MirrorDistance, cx))
                    .child(slider(Num::MirrorBlur, cx))
                    .child(slider(Num::MirrorOpacity, cx))
            })
            .child(section(t!(Msg::SectionOpacity)))
            .child(slider(Num::Opacity, cx))
    }

    /// The file of a picture or a video, another one, and how it fills its
    /// frame; then how a video is played.
    pub(super) fn media_tab(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(element) = self.shown_media().cloned() else {
            return div();
        };
        let free = !element.locked;
        let kind = MediaKind::of(&element);
        let aspect = element.fill.as_ref().map(|fill| fill.with.aspect);
        let repeat = element.fill.as_ref().and_then(|fill| match fill.with.fill {
            Fill::Video { repeat, .. } => Some(repeat),
            _ => None,
        });
        self.list_kind(kind, cx);
        div()
            .mt_3()
            .child(self.media_shown(element.file(), kind, cx))
            .child(self.media_picker(t!(Msg::ReplaceMedia), free, cx))
            .child(self.aspect_row(aspect.unwrap_or_default(), free, cx))
            .when_some(repeat, |d, repeat| {
                d.child(self.repeat_row(repeat, free, cx))
                    .child(self.slider_row(Num::Volume, free, cx))
            })
    }

    fn angle_row(&self, name: &'static str, num: Num, on: bool, cx: &mut Context<Self>) -> Div {
        div()
            .mt_1()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(46.)).child(label(name)))
            .child(self.dial(num, on, cx))
            .child(self.number(num, on, cx))
    }

    pub(super) fn arrange_tab(&self, cx: &mut Context<Self>) -> Div {
        let Some(element) = self.element() else {
            return div();
        };
        let free = !element.locked;
        let words = |ctl: Ctl, name: &'static str, on: bool, cx: &mut Context<Self>, act: Act| {
            self.pane_button(ctl, name, false, on, cx, move |s, _, cx| act(s, cx))
                .flex_1()
        };
        let order = |ctl, name, order: Order, cx: &mut Context<Self>| {
            words(
                ctl,
                name,
                free,
                cx,
                Box::new(move |s, cx| s.order_element(order, cx)),
            )
        };
        let icon =
            |ctl, icon: AnyElement, name: &'static str, on, cx: &mut Context<Self>, act: Act| {
                self.pane_button(ctl, icon, on, free, cx, move |s, _, cx| act(s, cx))
                    .role(Role::Button)
                    .aria_label(name)
                    .tooltip(StatusHint::builder(name))
            };
        let align = |ctl, name, align: Align, cx: &mut Context<Self>| {
            icon(
                ctl,
                align_icon(align).into_any_element(),
                name,
                false,
                cx,
                Box::new(move |s, cx| {
                    s.change_element(cx, |element| element.frame = element.aligned(align));
                }),
            )
        };
        let side = |name, num: Num, cx: &mut Context<Self>| {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_between()
                .child(label(name))
                .child(self.number(num, free, cx).w(px(72.)))
        };
        let row = || div().mt_1().flex().items_center().gap_1();
        let keep = self.canvas.keep;
        div()
            .child(
                row()
                    .mt_3()
                    .child(order(Ctl::Back, t!(Msg::OrderBack), Order::Back, cx))
                    .child(order(Ctl::Front, t!(Msg::OrderFront), Order::Front, cx)),
            )
            .child(
                row()
                    .child(order(
                        Ctl::Backward,
                        t!(Msg::OrderBackward),
                        Order::Backward,
                        cx,
                    ))
                    .child(order(
                        Ctl::Forward,
                        t!(Msg::OrderForward),
                        Order::Forward,
                        cx,
                    )),
            )
            .child(
                row()
                    .mt_2()
                    .child(align(Ctl::AlignLeft, t!(Msg::AlignLeft), Align::Left, cx))
                    .child(align(
                        Ctl::AlignCenter,
                        t!(Msg::AlignCenter),
                        Align::Center,
                        cx,
                    ))
                    .child(align(
                        Ctl::AlignRight,
                        t!(Msg::AlignRight),
                        Align::Right,
                        cx,
                    ))
                    .child(div().w(px(10.)))
                    .child(align(Ctl::AlignTop, t!(Msg::AlignTop), Align::Top, cx))
                    .child(align(
                        Ctl::AlignMiddle,
                        t!(Msg::AlignMiddle),
                        Align::Middle,
                        cx,
                    ))
                    .child(align(
                        Ctl::AlignBottom,
                        t!(Msg::AlignBottom),
                        Align::Bottom,
                        cx,
                    )),
            )
            .child(section(t!(Msg::SectionDimensions)))
            .child(
                row()
                    .gap_3()
                    .child(side(t!(Msg::MarginLeft), Num::Left, cx))
                    .child(side(t!(Msg::ElementWidth), Num::Width, cx)),
            )
            .child(
                row()
                    .gap_3()
                    .child(side(t!(Msg::MarginTop), Num::Top, cx))
                    .child(side(t!(Msg::ElementHeight), Num::Height, cx)),
            )
            .child(
                row().mt_2().child(
                    self.pane_button(
                        Ctl::Keep,
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(check_box(keep, true))
                            .child(t!(Msg::KeepProportions)),
                        false,
                        true,
                        cx,
                        |s, _, cx| {
                            s.canvas.keep = !s.canvas.keep;
                            cx.notify();
                        },
                    )
                    .border_color(rgb(theme::SURFACE))
                    .bg(rgb(theme::SURFACE)),
                ),
            )
            .child(
                self.angle_row(t!(Msg::ElementRotate), Num::Rotate, free, cx)
                    .mt_2()
                    .child(icon(
                        Ctl::FlipAcross,
                        flip_icon(true).into_any_element(),
                        t!(Msg::FlipAcross),
                        element.flip.0,
                        cx,
                        Box::new(|s, cx| {
                            s.change_element(cx, |element| element.flip.0 ^= true);
                        }),
                    ))
                    .child(icon(
                        Ctl::FlipDown,
                        flip_icon(false).into_any_element(),
                        t!(Msg::FlipDown),
                        element.flip.1,
                        cx,
                        Box::new(|s, cx| {
                            s.change_element(cx, |element| element.flip.1 ^= true);
                        }),
                    )),
            )
            .child(
                row()
                    .mt_3()
                    .child(words(
                        Ctl::Lock,
                        t!(Msg::ElementLock),
                        free,
                        cx,
                        Box::new(|s, cx| s.lock_element(true, cx)),
                    ))
                    .child(words(
                        Ctl::Unlock,
                        t!(Msg::ElementUnlock),
                        !free,
                        cx,
                        Box::new(|s, cx| s.lock_element(false, cx)),
                    )),
            )
    }

    // -----------------------------------------------------------------------
    // The list of shapes

    /// The shapes whose name or group has the words looked for, by group.
    pub(super) fn found_shapes(&self, cx: &App) -> impl Iterator<Item = Shape> + use<> {
        let wanted = self.canvas.search.read(cx).text().trim().to_lowercase();
        Shape::ALL.iter().copied().filter(move |shape| {
            let has = |name: &str| name.to_lowercase().contains(&wanted);
            has(shape_name(*shape)) || has(group_name(shape.group()))
        })
    }

    /// The highlighted shape `by` places on, in view.
    pub(super) fn move_shape(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.found_shapes(cx).count().saturating_sub(1);
        if let Some(open) = &mut self.pane.menu {
            open.highlight = open.highlight.saturating_add_signed(by).min(last);
        }
        self.show_shape_group(cx);
        cx.notify();
    }

    fn show_shape_group(&self, cx: &App) {
        let shapes: Vec<Shape> = self.found_shapes(cx).collect();
        let at = self.pane.menu.as_ref().map_or(0, |open| open.highlight);
        let Some(group) = shapes.get(at).map(|shape| shape.group()) else {
            return;
        };
        let shown = Group::ALL
            .into_iter()
            .filter(|g| shapes.iter().any(|shape| shape.group() == *g));
        if let Some(at) = shown.into_iter().position(|g| g == group) {
            self.canvas.shapes.scroll_to_top_of_item(at);
        }
    }

    /// EasyWorship's: a field to search, the groups at the left, the shapes.
    pub(super) fn shape_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        let shapes: Vec<Shape> = self.found_shapes(cx).collect();
        // Typing can leave fewer than there were.
        let at = self.pane.menu.as_ref().map_or(0, |open| open.highlight);
        let at = at.min(shapes.len().saturating_sub(1));
        let current = shapes.get(at).map(|shape| shape.group());
        let groups: Vec<(Group, Vec<(usize, Shape)>)> = Group::ALL
            .into_iter()
            .map(|group| {
                let all = shapes.iter().copied().enumerate();
                (group, all.filter(|(_, s)| s.group() == group).collect())
            })
            .filter(|(_, shapes): &(_, Vec<_>)| !shapes.is_empty())
            .collect();
        let names = groups.iter().map(|(group, shapes)| {
            let (group, first) = (*group, shapes[0].0);
            div()
                .id(("shape-group", group as usize))
                .px_2()
                .py_1()
                .rounded(px(theme::RADIUS_SMALL))
                .cursor_pointer()
                .when(current == Some(group), |d| {
                    d.bg(rgb(theme::FOCUS_BG))
                        .text_color(rgb(theme::FOCUS_TEXT))
                })
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(open) = &mut s.pane.menu {
                        open.highlight = first;
                    }
                    s.show_shape_group(cx);
                    cx.notify();
                }))
                .child(group_name(group))
        });
        let names: Vec<_> = names.collect();
        let cells = groups.into_iter().map(|(group, shapes)| {
            let cells = shapes.into_iter().map(|(index, shape)| {
                let chosen = index == at;
                div()
                    .id(("shape", index))
                    .debug_selector(move || format!("shape-{shape:?}"))
                    .role(Role::MenuItem)
                    .aria_label(shape_name(shape))
                    .size(px(CELL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(theme::RADIUS_SMALL))
                    .cursor_pointer()
                    .when(chosen, |d| d.bg(rgb(theme::FOCUS_BG)))
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .tooltip(StatusHint::builder(shape_name(shape)))
                    .on_click(cx.listener(move |s, _, w, cx| s.choose(Menu::Shapes, index, w, cx)))
                    .child(shape_icon(shape, ACCENT))
            });
            div()
                .flex_shrink_0()
                .pb_2()
                .child(
                    div()
                        .px_1()
                        .pb_1()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(group_name(group)),
                )
                .child(div().flex().flex_wrap().children(cells))
        });
        let cells: Vec<_> = cells.collect();
        let none = cells.is_empty();
        div()
            .w(px(150. + COLUMNS as f32 * CELL + 24.))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .h(px(28.))
                    .px_1()
                    .flex()
                    .items_center()
                    .rounded(px(theme::RADIUS))
                    .border_1()
                    .border_color(rgb(theme::FIELD_BORDER))
                    .on_action(cx.listener(|s, _: &text_input::Enter, w, cx| {
                        let last = s.found_shapes(cx).count().saturating_sub(1);
                        let at = s.pane.menu.as_ref().map_or(0, |open| open.highlight);
                        s.choose(Menu::Shapes, at.min(last), w, cx)
                    }))
                    .on_action(cx.listener(|s, _: &text_input::Down, w, cx| {
                        s.pane.menu_focus.focus(w, cx);
                        s.move_shape(0, cx)
                    }))
                    .child(self.canvas.search.clone()),
            )
            .child(
                div()
                    .h(px(300.))
                    .flex()
                    .gap_1()
                    .child(div().w(px(150.)).flex_shrink_0().children(names))
                    .child(
                        div()
                            .id("shape-list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.canvas.shapes)
                            .flex()
                            .flex_col()
                            .children(cells)
                            .when(none, |d| {
                                let note = div().p_2().text_color(rgb(theme::MUTED));
                                d.child(note.child(t!(Msg::ShapeNone)))
                            }),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn each_number_changes_what_it_shows_and_nothing_else() {
        let nums = super::super::format_pane::NUMS;
        let of_shape = |num: &Num| num.of_element() && !matches!(num, Num::Volume);
        let nums = || nums.into_iter().filter(of_shape);
        let frame = sela::element::Frame {
            left: 0,
            top: 0,
            width: 400,
            height: 400,
        };
        let mut element = Element::shape(Shape::Rectangle, frame);
        element.border = Some(BORDER);
        element.shadow = Some(SHADOW);
        element.reflection = Some(Default::default());
        for num in nums() {
            let mut new = element.clone();
            let value = num.of(&element) - 1;
            let value = if value < num.range().0 {
                value + 2
            } else {
                value
            };
            num.put(&mut new, value, false);
            for other in nums() {
                let kept = other.of(&element);
                assert_eq!(other.of(&new), if other == num { value } else { kept });
            }
            assert!(new.is_valid());
        }
        // A shape has no volume; a video has one, and moving it turns Mute off.
        Num::Volume.put(&mut element, 40, false);
        assert_eq!(Num::Volume.of(&element), 100);
        let video = sela::background::VideoRef {
            name: "Waves.mp4".into(),
            bytes: 4,
            fingerprint: [7; 32],
        };
        let mut film = Element::film(video, frame);
        Num::Volume.put(&mut film, 40, false);
        assert_eq!(Num::Volume.of(&film), 40);
        if let Some(Fill::Video { clip, .. }) = film.fill.as_mut().map(|f| &mut f.with.fill) {
            clip.level.muted = true;
        }
        assert_eq!(Num::Volume.of(&film), 0);
        Num::Volume.put(&mut film, 30, false);
        assert_eq!(Num::Volume.of(&film), 30);
        // The dial of the rotation goes clockwise, that of a shadow does not.
        assert_eq!([0, 90, 359].map(|a| Num::Rotate.dialed(a)), [0, 270, 1]);
        assert_eq!(Num::DropAngle.dialed(90), 90);
    }
}
