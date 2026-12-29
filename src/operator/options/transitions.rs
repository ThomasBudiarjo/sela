//! Options › Main Output › Transitions (M0-07e, EW8-OBS-107): how the output
//! goes from slide to slide and to Black, Clear and the logo. EasyWorship
//! opens the controls of a row over the page; here the row is chosen and they
//! stand below it, with the preview it has in the corner of the dialog.
//!
//! The preview mixes two drawn pictures with `Transition::shares`, the rule
//! the renderer's shader follows, so it shows what the audience will see.

use super::super::ScrollHandle;
use super::super::controls::{
    DropDown, DropDownEvent, DropDowns, drop_down, drop_down_row, push_button,
};
use super::super::slider::{Slider, SliderEvent};
use super::*;
use crate::ui::icons;
use sela::transition::{Direction, Kind, Transition, Transitions};

const TRANSITIONS_TAB: isize = 790;
const LABEL_W: f32 = 118.;
const PICK_W: f32 = 150.;
const PICTURE: [u32; 2] = [176, 99];
/// Half a tenth of a second, for the slider and its keys.
const DURATION_STEP: u16 = 50;
const EASE_STEP: u8 = 5;
/// A slider this close to the middle means the middle.
const EVEN: std::ops::RangeInclusive<u8> = 47..=53;
/// The new picture stands this long before the old one is back.
const HOLD: Duration = Duration::from_millis(700);
const TICK: Duration = Duration::from_millis(16);

const ROWS: [(Msg, &str); 4] = [
    (Msg::TransitionSlide, "options-transition-slide"),
    (Msg::TransitionBlack, "options-transition-black"),
    (Msg::TransitionClear, "options-transition-clear"),
    (Msg::TransitionLogo, "options-transition-logo"),
];

/// Tab stops behind the rows, by distance from the first of them. The sliders
/// are at 2 and 3 (`Control::tab_position`).
const KIND: usize = 0;
const PLAY: usize = 1;
const DIRECTION: usize = 4;
const FADE_IN: usize = 5;
const FADE_OUT: usize = 6;
const LOCK: usize = 7;
pub(crate) const DURATION_TAB: isize = TRANSITIONS_TAB + 6;
pub(crate) const EASE_TAB: isize = TRANSITIONS_TAB + 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Kind,
    Direction,
}

/// A preview under way.
struct Play {
    since: Instant,
    _frames: Task<()>,
}

pub(crate) struct TransitionOptions {
    /// Choices being edited (`None` while Options is closed).
    pub(crate) draft: Option<Transitions>,
    /// The row whose controls are shown.
    row: usize,
    rows: [FocusHandle; 4],
    focus: [FocusHandle; 8],
    lists: DropDowns<Pick>,
    duration: ScrollHandle,
    ease: ScrollHandle,
    /// The pointer moved a slider; its release plays the result.
    held: bool,
    play: Option<Play>,
    /// What was drawn last, and of what.
    picture: Option<(Frame, Arc<gpui::RenderImage>)>,
}

/// All a drawn picture depends on.
#[derive(Clone, Copy, PartialEq)]
struct Frame {
    row: usize,
    transition: Transition,
    progress: f32,
}

impl TransitionOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let mut stop = |at: usize| {
            cx.focus_handle()
                .tab_index(TRANSITIONS_TAB + at as isize)
                .tab_stop(true)
        };
        Self {
            draft: None,
            row: 0,
            rows: std::array::from_fn(&mut stop),
            focus: std::array::from_fn(|at| stop(at + ROWS.len())),
            lists: DropDowns::default(),
            duration: ScrollHandle::new(),
            ease: ScrollHandle::new(),
            held: false,
            play: None,
            picture: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn playing(&self) -> bool {
        self.play.is_some()
    }
}

fn kind_name(kind: Kind) -> &'static str {
    t!(match kind {
        Kind::None => Msg::TransitionNone,
        Kind::Blend => Msg::TransitionBlend,
        Kind::Cover => Msg::TransitionCover,
        Kind::Iris => Msg::TransitionIris,
        Kind::Push => Msg::TransitionPush,
        Kind::Reveal => Msg::TransitionReveal,
        Kind::Wipe => Msg::TransitionWipe,
    })
}

fn direction_name(direction: Direction) -> &'static str {
    t!(match direction {
        Direction::Left => Msg::DirectionLeft,
        Direction::LeftUp => Msg::DirectionLeftUp,
        Direction::Up => Msg::DirectionUp,
        Direction::RightUp => Msg::DirectionRightUp,
        Direction::Right => Msg::DirectionRight,
        Direction::RightDown => Msg::DirectionRightDown,
        Direction::Down => Msg::DirectionDown,
        Direction::LeftDown => Msg::DirectionLeftDown,
        Direction::Out => Msg::DirectionOut,
        Direction::In => Msg::DirectionIn,
    })
}

fn seconds(duration: u16) -> String {
    let secs = format!("{}.{:02}", duration / 1000, duration % 1000 / 10);
    t!(Msg::TransitionSeconds, secs = secs)
}

/// The colors of a drawn slide: top, bottom.
type Shades = [[f32; 3]; 2];
const BLUE: Shades = [[0.012, 0.042, 0.18], [0.05, 0.16, 0.42]];
const GREEN: Shades = [[0.01, 0.09, 0.06], [0.06, 0.30, 0.17]];
const WARM: Shades = [[0.30, 0.10, 0.02], [0.55, 0.24, 0.05]];

/// One picture of the preview, in linear light.
#[derive(Clone, Copy)]
struct Sample {
    shades: Option<Shades>,
    /// Bars in place of lines of text: top, bottom and half their width.
    bars: &'static [[f32; 3]],
    /// A disc in place of a logo.
    disc: bool,
}

const OLD: Sample = Sample {
    shades: Some(BLUE),
    bars: &[[0.34, 0.42, 0.34], [0.52, 0.60, 0.26]],
    disc: false,
};
const NEW: Sample = Sample {
    shades: Some(GREEN),
    bars: &[[0.25, 0.33, 0.24], [0.43, 0.51, 0.36], [0.61, 0.69, 0.30]],
    disc: false,
};

impl Sample {
    fn background(&self, [_, y]: [f32; 2]) -> [f32; 3] {
        let Some([top, bottom]) = self.shades else {
            return [0.; 3];
        };
        std::array::from_fn(|c| top[c] + (bottom[c] - top[c]) * y)
    }

    /// How much of white covers the background.
    fn ink(&self, [x, y]: [f32; 2]) -> f32 {
        let across = (x - 0.5).abs();
        let bar = |[top, bottom, half]: &[f32; 3]| (*top..*bottom).contains(&y) && across < *half;
        let round = self.disc && (across * 16.).hypot((y - 0.5) * 9.) < 2.2;
        f32::from(round || self.bars.iter().any(bar)) * 0.92
    }
}

/// The two pictures of a row. With "Lock background" both have the same one,
/// because that is the only time it does anything.
fn samples(row: usize, transition: &Transition) -> [Sample; 2] {
    let new = match row {
        0 if transition.lock => Sample {
            shades: OLD.shades,
            ..NEW
        },
        0 => NEW,
        1 => Sample {
            shades: None,
            bars: &[],
            disc: false,
        },
        2 => Sample { bars: &[], ..OLD },
        _ => Sample {
            shades: Some(WARM),
            bars: &[],
            disc: true,
        },
    };
    [OLD, new]
}

/// BGRA pixels of the preview.
fn draw(frame: Frame, [width, height]: [u32; 2]) -> Vec<u8> {
    let Frame {
        row,
        transition,
        progress,
    } = frame;
    let [old, new] = samples(row, &transition);
    let lock = transition.lock && matches!(row, 0 | 2);
    let size = [width as f32, height as f32];
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let place = [(x as f32 + 0.5) / size[0], (y as f32 + 0.5) / size[1]];
            let shares = transition.shares(progress, place, size);
            let mut rgb = if lock { new.background(place) } else { [0.; 3] };
            // Both parts are measured before either covers what is below.
            let mut part = [0f32; 4];
            for (sample, (at, share)) in [(old, shares.from), (new, shares.to)] {
                if share <= 0. {
                    continue;
                }
                let ink = sample.ink(at);
                let below = if lock { [0.; 3] } else { sample.background(at) };
                for (part, below) in part.iter_mut().zip(below) {
                    *part += (below * (1. - ink) + ink) * share;
                }
                part[3] += share * if lock { ink } else { 1. };
            }
            for (rgb, part_rgb) in rgb.iter_mut().zip(part) {
                *rgb = *rgb * (1. - part[3]) + part_rgb;
            }
            // Close enough to sRGB for a small picture, and fast.
            let [r, g, b] = rgb.map(|light| (light.clamp(0., 1.).sqrt() * 255.) as u8);
            pixels.extend([b, g, r, 255]);
        }
    }
    pixels
}

impl Operator {
    pub(super) fn begin_transitions(&mut self) {
        let current = self.settings.current.transitions;
        let options = &mut self.settings.transitions;
        options.draft = Some(current);
        options.row = 0;
        options.lists = DropDowns::default();
        options.play = None;
    }

    /// The renderer follows the settings; one that starts has the defaults.
    pub(crate) fn send_transitions(&mut self) {
        let rows = self.settings.current.transitions;
        if let Some(output) = &mut self.output {
            // Without a connection it goes out with the next one.
            let _ = output.set_transitions(rows, Instant::now());
        }
    }

    /// Esc and Cancel close an open list first. True when they did.
    pub(crate) fn close_transition_list(&mut self) -> bool {
        self.settings.transitions.lists.open.take().is_some()
    }

    /// The page is on screen, so its preview can be seen.
    pub(crate) fn transitions_shown(&self) -> bool {
        self.dialog == Some(Dialog::Options)
            && self.stage.section == OptionsSection::MainOutput
            && self.settings.song.tab == OptionsTab::Transitions
    }

    fn edited_transition(&self) -> Transition {
        let options = &self.settings.transitions;
        options.draft.unwrap_or_default().rows()[options.row]
    }

    fn edit_transition(&mut self, edit: impl FnOnce(&mut Transition)) {
        let options = &mut self.settings.transitions;
        if self.settings.loaded
            && let Some(draft) = &mut options.draft
        {
            edit(draft.row_mut(options.row));
        }
    }

    fn choose_transition(&mut self, pick: Pick, choice: usize, cx: &mut Context<Self>) {
        let before = self.edited_transition();
        self.edit_transition(|transition| match pick {
            Pick::Kind => *transition = transition.with_kind(Kind::ALL[choice]),
            Pick::Direction => {
                if let Some(direction) = transition.kind.directions().get(choice) {
                    transition.direction = *direction;
                }
            }
        });
        if self.edited_transition() != before {
            self.play_transition(cx);
        }
    }

    fn change_duration(&mut self, event: SliderEvent, cx: &mut Context<Self>) {
        let steps = Transition::LONGEST / DURATION_STEP;
        self.edit_transition(|transition| {
            let at = transition.duration / DURATION_STEP;
            let steps = match event {
                SliderEvent::Hold(share) => (share * f32::from(steps)).round() as u16,
                SliderEvent::Release => return,
                SliderEvent::Step(true) => (at + 1).min(steps),
                SliderEvent::Step(false) => at.saturating_sub(1),
                SliderEvent::Edge(end) => u16::from(end) * steps,
            };
            transition.duration = steps * DURATION_STEP;
        });
        self.play_after(event, cx);
    }

    fn change_ease(&mut self, event: SliderEvent, cx: &mut Context<Self>) {
        self.edit_transition(|transition| {
            let at = transition.ease;
            transition.ease = match event {
                SliderEvent::Hold(share) => {
                    let ease = (share * 100.).round() as u8;
                    if EVEN.contains(&ease) { 50 } else { ease }
                }
                SliderEvent::Release => return,
                SliderEvent::Step(true) => (at + EASE_STEP).min(100),
                SliderEvent::Step(false) => at.saturating_sub(EASE_STEP),
                SliderEvent::Edge(end) => u8::from(end) * 100,
            };
        });
        self.play_after(event, cx);
    }

    /// Once the pointer has chosen. A slider also hears of releases that have
    /// nothing to do with it.
    fn play_after(&mut self, event: SliderEvent, cx: &mut Context<Self>) {
        let held = std::mem::replace(
            &mut self.settings.transitions.held,
            matches!(event, SliderEvent::Hold(_)),
        );
        match event {
            SliderEvent::Hold(_) => {}
            SliderEvent::Release if !held => {}
            _ => self.play_transition(cx),
        }
    }

    fn play_transition(&mut self, cx: &mut Context<Self>) {
        let since = cx.background_executor().now();
        let length = self.edited_transition().length() + HOLD;
        let frames = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, |this, cx| {
                    let over = cx.background_executor().now() - since >= length;
                    let going = !over && this.transitions_shown();
                    if !going {
                        this.settings.transitions.play = None;
                    }
                    cx.notify();
                    going
                });
                if !going.unwrap_or(false) {
                    break;
                }
            }
        });
        self.settings.transitions.play = Some(Play {
            since,
            _frames: frames,
        });
    }

    /// The picture as it is now, drawn again only when it changed.
    fn transition_picture(&mut self, cx: &mut Context<Self>) -> Arc<gpui::RenderImage> {
        let transition = self.edited_transition();
        let options = &mut self.settings.transitions;
        let progress = options.play.as_ref().map_or(0., |play| {
            let elapsed = cx.background_executor().now() - play.since;
            transition.progress(elapsed).unwrap_or(1.)
        });
        let frame = Frame {
            row: options.row,
            transition,
            progress,
        };
        if let Some((drawn, image)) = &options.picture
            && *drawn == frame
        {
            return image.clone();
        }
        let [width, height] = PICTURE;
        let pixels = image::RgbaImage::from_raw(width, height, draw(frame, PICTURE))
            .expect("four bytes for every pixel");
        let image = Arc::new(gpui::RenderImage::new([image::Frame::new(pixels)]));
        if let Some((_, old)) = options.picture.replace((frame, image.clone())) {
            // Released once this frame no longer paints it.
            cx.defer(move |cx| cx.drop_image(old, None));
        }
        image
    }

    fn transition_pick(
        &self,
        pick: Pick,
        id: &'static str,
        name: Msg,
        choices: Vec<&'static str>,
        at: usize,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let options = &self.settings.transitions;
        let (count, value) = (choices.len(), choices[at]);
        let list = (options.lists.open == Some(pick)).then(|| {
            let rows = choices.into_iter().enumerate().map(|(choice, label)| {
                let choose = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    this.choose_transition(pick, choice, cx);
                    this.settings.transitions.lists.open = None;
                };
                drop_down_row(format!("{id}-{choice}"), label, choice == at, choose, cx)
            });
            div().children(rows).into_any_element()
        });
        let focus = match pick {
            Pick::Kind => KIND,
            Pick::Direction => DIRECTION,
        };
        let spec = DropDown {
            id: id.into(),
            name: t!(name),
            value: value.into(),
            face: None,
            width: PICK_W,
            enabled: self.settings.loaded,
            focus: &options.focus[focus],
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, cx: &mut Context<Self>| match event {
            DropDownEvent::Step(true) => {
                this.choose_transition(pick, (at + 1).min(count - 1), cx);
            }
            DropDownEvent::Step(false) => this.choose_transition(pick, at.saturating_sub(1), cx),
            event => this.settings.transitions.lists.handle(pick, event),
        };
        drop_down(spec, on, cx)
    }

    fn transition_check(
        &self,
        id: &'static str,
        name: Msg,
        on: bool,
        focus: usize,
        flip: fn(&mut Transition),
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        self.option_check(
            id,
            t!(name),
            (on, true),
            &self.settings.transitions.focus[focus],
            move |this| this.edit_transition(flip),
            cx,
        )
    }

    /// The four rows, the chosen one lit.
    fn transition_rows(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let options = &self.settings.transitions;
        let rows = options.draft.unwrap_or_default().rows();
        let choose = |this: &mut Self, at: usize| {
            let options = &mut this.settings.transitions;
            options.row = at;
            options.play = None;
        };
        ROWS.iter()
            .zip(rows)
            .enumerate()
            .map(|(at, (&(name, id), row))| {
                let chosen = options.row == at;
                let summary = match row.kind {
                    Kind::None => kind_name(row.kind).to_owned(),
                    kind => format!("{} · {}", kind_name(kind), seconds(row.duration)),
                };
                let click = options.rows[at].clone();
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .role(Role::RadioButton)
                    .aria_label(format!("{}, {summary}", t!(name)))
                    .aria_toggled(if chosen {
                        Toggled::True
                    } else {
                        Toggled::False
                    })
                    .accessibility_id(id)
                    .track_focus(&options.rows[at])
                    .key_context("SelaControl")
                    .h(px(CONTROL_H + 4.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .when(chosen, |d| {
                        d.bg(rgb(SELECTED_ROW)).font_weight(FontWeight::MEDIUM)
                    })
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        window.prevent_default();
                        choose(this, at);
                        cx.notify();
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                click.focus(window, cx);
                                choose(this, at);
                                cx.notify();
                            }
                        }),
                    )
                    .child(div().flex_shrink_0().child(t!(name)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(rgb(MUTED))
                            .child(summary),
                    )
                    .into_any_element()
            })
            .collect()
    }

    /// The sliders of a transition that takes time.
    fn transition_sliders(&self, row: &Transition, cx: &mut Context<Self>) -> [gpui::Div; 2] {
        let options = &self.settings.transitions;
        let duration = Slider {
            control: Control::TransitionDuration,
            id: "options-transition-duration",
            name: t!(Msg::TransitionDuration),
            value: f32::from(row.duration) / f32::from(Transition::LONGEST),
            text: seconds(row.duration),
            fill: ACCENT,
            track: &options.duration,
        };
        let ease = Slider {
            control: Control::TransitionEase,
            id: "options-transition-ease",
            name: t!(Msg::TransitionEase),
            value: f32::from(row.ease) / 100.,
            text: row.ease.to_string(),
            fill: ACCENT,
            track: &options.ease,
        };
        let end = |text: String| {
            div()
                .flex_shrink_0()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(text)
        };
        let field = || div().w(px(280.)).flex().items_center().gap_2();
        [
            field()
                .child(self.slider(duration, Self::change_duration, cx).flex_1())
                .child(end(seconds(row.duration)).w(px(48.)).text_right()),
            field()
                .child(end(t!(Msg::TransitionEaseIn).into()))
                .child(self.slider(ease, Self::change_ease, cx).flex_1())
                .child(end(t!(Msg::TransitionEaseOut).into())),
        ]
    }

    pub(super) fn transitions_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let row = self.edited_transition();
        let at = self.settings.transitions.row;
        let picture = self.transition_picture(cx);
        let kinds = Kind::ALL.map(kind_name).to_vec();
        let kind = Kind::ALL.iter().position(|k| *k == row.kind);
        let kind = self.transition_pick(
            Pick::Kind,
            "options-transition-kind",
            Msg::TransitionKind,
            kinds,
            kind.unwrap_or_default(),
            cx,
        );
        let directions = row.kind.directions();
        let direction = (!directions.is_empty()).then(|| {
            let at = directions.iter().position(|d| *d == row.direction);
            self.transition_pick(
                Pick::Direction,
                "options-transition-direction",
                Msg::TransitionDirection,
                directions.iter().map(|d| direction_name(*d)).collect(),
                at.unwrap_or_default(),
                cx,
            )
        });
        let sliders = (row.kind != Kind::None).then(|| self.transition_sliders(&row, cx));
        let play = push_button(
            "options-transition-play",
            t!(Msg::TransitionPlay),
            &self.settings.transitions.focus[PLAY],
            None,
            |this, _, cx| this.play_transition(cx),
            cx,
        )
        .gap_1()
        .child(icons::icon(icons::PLAY, TEXT).size(px(14.)))
        .child(t!(Msg::TransitionPlay));
        let labeled = |name: Msg, field: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .pl_2()
                .min_h(px(CONTROL_H + 4.))
                .child(
                    div()
                        .w(px(LABEL_W))
                        .flex_shrink_0()
                        .text_color(rgb(MUTED))
                        .child(t!(name)),
                )
                .child(field)
        };
        let names = [Msg::TransitionDuration, Msg::TransitionEase];
        div()
            .debug_selector(|| "options-transitions-page".into())
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .children(self.transition_rows(cx)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .debug_selector(|| "options-transition-picture".into())
                                    .w(px(PICTURE[0] as f32))
                                    .h(px(PICTURE[1] as f32))
                                    .overflow_hidden()
                                    .rounded(px(RADIUS_SMALL))
                                    .bg(rgb(BLACK))
                                    .child(gpui::img(picture).size_full()),
                            )
                            .child(play),
                    ),
            )
            .child(div().my_1().h(px(1.)).flex_shrink_0().bg(rgb(BORDER)))
            .child(labeled(Msg::TransitionKind, kind))
            .children(
                sliders
                    .into_iter()
                    .flat_map(|sliders| names.into_iter().zip(sliders))
                    .map(|(name, slider)| labeled(name, slider.into_any_element())),
            )
            .children(direction.map(|field| labeled(Msg::TransitionDirection, field)))
            .when(row.kind.fades(), |d| {
                d.child(self.transition_check(
                    "options-transition-fade-in",
                    Msg::TransitionFadeIn,
                    row.fade_in,
                    FADE_IN,
                    |t| t.fade_in = !t.fade_in,
                    cx,
                ))
                .child(self.transition_check(
                    "options-transition-fade-out",
                    Msg::TransitionFadeOut,
                    row.fade_out,
                    FADE_OUT,
                    |t| t.fade_out = !t.fade_out,
                    cx,
                ))
            })
            // Black and the logo never share a background with a slide.
            .when(matches!(at, 0 | 2) && row.kind != Kind::None, |d| {
                d.child(self.transition_check(
                    "options-transition-lock",
                    Msg::TransitionLock,
                    row.lock,
                    LOCK,
                    |t| t.lock = !t.lock,
                    cx,
                ))
            })
            .into_any_element()
    }
}
