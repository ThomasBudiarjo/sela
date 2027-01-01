//! The Animate and Presentation panes beside Format (M4-01b, EW8-OBS-105): when a
//! slide gives way to the next by itself, Loop Slide and Loop Presentation. A
//! master of a presentation passes its time on to its slides like its look.
use super::format_pane::{Ctl, Menu, label, section};
use super::*;
use crate::operator::{
    check_box,
    playlist::{ADVANCES, timing_note},
};
use sela::{
    background::Fill,
    playback::{place_text, read_place},
    timing::{Advance, Timing},
};

/// Editor button indices of the toolbar.
pub(super) const ANIMATE: usize = 40;
pub(super) const PRESENTATION: usize = 41;

/// What the pane at the right shows. EW calls all of them the Inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Format,
    Animate,
    Presentation,
}

impl Page {
    pub(super) fn of(button: usize) -> Self {
        match button {
            ANIMATE => Self::Animate,
            PRESENTATION => Self::Presentation,
            _ => Self::Format,
        }
    }
}

/// The slide or master whose time is meant, and whether it is all slides.
type Timed = (SectionId, bool);

pub(super) struct Times {
    pub(super) delay: Entity<TextInput>,
    /// What the field was last filled with, and for which slide: what is typed
    /// stays for that one when another is shown.
    shown: Option<(Timed, String)>,
    /// The arrows that are one undo step, by what was recorded before them.
    run: Option<(u64, Timed)>,
    left: Option<Subscription>,
}

/// The delay that `text` says, up to the longest.
fn typed_time(text: &str) -> Option<u32> {
    read_place(text.trim()).filter(|delay| *delay <= Timing::LONGEST)
}

impl Times {
    pub(super) fn new(delay: Entity<TextInput>) -> Self {
        Self {
            delay,
            shown: None,
            run: None,
            left: None,
        }
    }

    /// Another document or an earlier state: nothing typed or stepped before goes
    /// on. Masters keep their IDs and the history counts from the start.
    pub(super) fn forget(&mut self) {
        self.shown = None;
        self.run = None;
    }
}

impl Library {
    /// The toolbar button of a pane, underlined while that is open.
    pub(super) fn page_button(
        &self,
        index: usize,
        name: Msg,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.format && self.pane.page == Page::of(index);
        div()
            .flex_shrink_0()
            .border_b_2()
            .border_color(rgb(match open {
                true => theme::ACCENT,
                false => theme::CHROME,
            }))
            .child(self.control(index, t!(name), enabled, false, cx))
    }

    pub(super) fn toggle_page(&mut self, page: Page) {
        self.format = !self.format || self.pane.page != page;
        self.pane.page = page;
        self.pane.menu = None;
    }

    fn timed(&self) -> Option<Timed> {
        Some((self.page_id()?, self.all))
    }

    /// `None` when all slides are meant and they differ, or it is gone.
    fn timing_of(&self, (id, all): Timed) -> Option<Option<Timing>> {
        if let Some(master) = master_mode::master_of(id) {
            return Some(self.draft.masters().timing(master));
        }
        let mut slides = self.draft.sections.iter().filter(|s| all || s.id == id);
        let first = slides.next()?.format.timing;
        slides.all(|s| s.format.timing == first).then_some(first)
    }

    /// Whether the slide shown has a video whose end it can wait for.
    fn ends_by_video(&self) -> bool {
        let Some(slide) = self.draft.sections.get(self.section) else {
            return false;
        };
        let slide = self.draft.laid_section(slide);
        let behind = slide.background.as_ref().or(self.draft.master.as_ref());
        let mut beside = slide.elements.fills();
        !self.layouts
            && (behind.is_some_and(|fill| matches!(fill.fill, Fill::Video { .. }))
                || beside.any(|fill| matches!(fill.fill, Fill::Video { repeat: false, .. })))
    }

    /// One undo step; with `step` a run of arrows is, and slides follow a master
    /// from where the run began.
    fn set_timing(
        &mut self,
        (id, all): Timed,
        timing: Option<Timing>,
        step: bool,
        cx: &mut Context<Self>,
    ) {
        if self.locked() {
            return;
        }
        self.drag_end(cx);
        let last = Some((self.history.records, (id, all)));
        let goes_on = step && self.pane.times.run == last;
        let mut song = self.current(cx);
        if let Some(master) = master_mode::master_of(id) {
            let masters = song.masters().with_timing(master, timing);
            if let Some(before) = self.history.undo.last().filter(|_| goes_on) {
                song.sections.clone_from(&before.song.sections);
                song.masters.clone_from(&before.song.masters);
            }
            song.set_masters(masters);
        } else {
            for slide in song.sections.iter_mut().filter(|s| all || s.id == id) {
                slide.format.timing = timing;
            }
        }
        cx.notify();
        if !valid_draft(&song) {
            return self.reject_status(t!(Msg::SongWouldExceed));
        }
        self.clear_rejection();
        if goes_on {
            self.draft = song;
            return;
        }
        let records = self.history.records;
        self.record(song);
        if step && self.history.records != records {
            self.pane.times.run = Some((self.history.records, (id, all)));
        }
    }

    pub(super) fn choose_advance(&mut self, choice: usize, cx: &mut Context<Self>) {
        self.commit_delay(cx);
        if let Some(timed) = self.timed() {
            let timing = self.timing_of(timed).flatten();
            let to = ADVANCES[choice].0;
            let timing = Timing::advancing(timing, to, self.ends_by_video());
            self.set_timing(timed, timing, false, cx);
        }
    }

    pub(super) fn advance_rows(&self) -> Vec<(String, bool, bool)> {
        let timing = self.timed().and_then(|timed| self.timing_of(timed));
        let has = timing.map(|timing| Timing::parts(timing).0);
        let rows = ADVANCES.iter();
        rows.map(|(advance, name)| (t!(*name).into(), true, has == Some(*advance)))
            .collect()
    }

    /// Stores what is typed as the delay, for the slide it was typed for. False
    /// when it is no time.
    pub(super) fn commit_delay(&mut self, cx: &mut Context<Self>) -> bool {
        let typed = self.pane.times.delay.read(cx).text().trim();
        let Some((timed, shown)) = &self.pane.times.shown else {
            return true;
        };
        if typed == shown {
            return true;
        }
        let (timed, delay) = (*timed, typed_time(typed));
        self.pane.times.shown = None;
        let timing = self.timing_of(timed).flatten();
        let Some(timing) = timing.filter(|t| t.advance != Advance::Click) else {
            return true;
        };
        match delay {
            Some(delay) => self.set_timing(timed, Some(Timing { delay, ..timing }), false, cx),
            None => {
                self.reject_status(t!(Msg::PlaceBad));
                cx.notify();
            }
        }
        delay.is_some()
    }

    fn step_delay(&mut self, longer: bool, cx: &mut Context<Self>) {
        self.commit_delay(cx);
        if let Some(timed) = self.timed()
            && let Some(Some(timing)) = self.timing_of(timed)
            && timing.advance != Advance::Click
        {
            self.set_timing(timed, Some(timing.stepped(longer)), true, cx);
        }
    }

    fn toggle_loop_slide(&mut self, cx: &mut Context<Self>) {
        self.commit_delay(cx);
        if let Some(timed) = self.timed() {
            let timing = self.timing_of(timed).flatten();
            let (advance, delay, looped) = Timing::parts(timing);
            self.set_timing(timed, Timing::new(advance, delay, !looped), false, cx);
        }
    }

    fn toggle_loop_presentation(&mut self, cx: &mut Context<Self>) {
        if self.locked() {
            return;
        }
        let mut song = self.current(cx);
        song.looping = !song.looping;
        self.clear_rejection();
        self.record(song);
        cx.notify();
    }

    /// Fills the delay for the slide shown.
    fn sync_times(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.pane.times.delay.clone();
        if self.pane.times.left.is_none() {
            let focus = field.read(cx).focus_handle(cx);
            let left = cx.on_focus_out(&focus, window, |s, _, _, cx| {
                // What is no time stays in the field: a click on Save takes the
                // focus first, and has to find it there.
                if typed_time(s.pane.times.delay.read(cx).text()).is_some() {
                    s.commit_delay(cx);
                } else {
                    s.reject_status(t!(Msg::PlaceBad));
                    cx.notify();
                }
            });
            self.pane.times.left = Some(left);
        }
        let Some(timed) = self.timed() else {
            return;
        };
        let other = self.pane.times.shown.as_ref();
        if other.is_some_and(|(shown, _)| *shown != timed) {
            self.commit_delay(cx);
        }
        let timing = self.timing_of(timed).flatten();
        let text = place_text(Timing::parts(timing).1);
        let shown = Some((timed, text.clone()));
        if self.pane.times.shown != shown {
            field
                .update(cx, |field, cx| field.set_text(&text, cx))
                .expect("a time is valid text");
            self.pane.times.shown = shown;
        }
        let locked = self.locked();
        field.update(cx, |field, _| field.set_read_only(locked));
    }

    fn check_row(
        &self,
        ctl: Ctl,
        name: Msg,
        on: bool,
        cx: &mut Context<Self>,
        flip: impl Fn(&mut Library, &mut Context<Library>) + 'static,
    ) -> Div {
        let content = div()
            .flex()
            .items_center()
            .gap_2()
            .child(check_box(on, true))
            .child(t!(name));
        let button = self.pane_button(ctl, content, false, true, cx, move |s, _, cx| flip(s, cx));
        div().mt_2().flex().child(
            button
                .role(Role::CheckBox)
                .aria_label(t!(name))
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .border_color(rgb(theme::SURFACE))
                .bg(rgb(theme::SURFACE)),
        )
    }

    fn delay_field(&self, cx: &mut Context<Self>) -> Div {
        let arrow = |longer: bool, cx: &mut Context<Self>| {
            let (id, name) = match longer {
                true => ("delay-longer", t!(Msg::DelayLonger)),
                false => ("delay-shorter", t!(Msg::DelayShorter)),
            };
            div()
                .id(id)
                .debug_selector(|| id.into())
                .role(Role::Button)
                .aria_label(name)
                .accessibility_id(id)
                .h(px(12.))
                .w(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(8.))
                .text_color(rgb(theme::MUTED))
                .cursor_pointer()
                .hover(|d| d.text_color(rgb(theme::ACCENT)))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
                .on_click(cx.listener(move |s, _, _, cx| s.step_delay(longer, cx)))
                .child(if longer { "▲" } else { "▼" })
        };
        div()
            .w(px(112.))
            .h(px(26.))
            .pl_1()
            .flex()
            .flex_shrink_0()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .bg(rgb(theme::FIELD))
            .on_action(cx.listener(|s, _: &text_input::Enter, _, cx| {
                s.commit_delay(cx);
            }))
            .on_action(cx.listener(|s, _: &text_input::Up, _, cx| s.step_delay(true, cx)))
            .on_action(cx.listener(|s, _: &text_input::Down, _, cx| s.step_delay(false, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.pane.times.delay.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(arrow(true, cx))
                    .child(arrow(false, cx)),
            )
    }

    fn animate_page(&self, cx: &mut Context<Self>) -> Div {
        let Some(timed) = self.timed() else {
            return div();
        };
        let known = self.timing_of(timed);
        let timing = known.flatten();
        let (advance, _, looped) = Timing::parts(timing);
        let name = match known {
            Some(_) => t!(ADVANCES[advance as usize].1),
            None => t!(Msg::TimingMixed),
        };
        let row = |name: Msg, field: AnyElement| {
            div()
                .mt_1()
                .flex()
                .items_center()
                .gap_1()
                .child(div().w(px(80.)).flex_shrink_0().child(label(t!(name))))
                .child(field)
        };
        let trigger = self.trigger(Ctl::Advance, Menu::Advance, name, true, cx);
        let list = self.dropdown(Menu::Advance, trigger, cx);
        let delay = match advance {
            // Its place stays, so nothing moves when a time is chosen.
            Advance::Click => div()
                .debug_selector(|| "no-delay".into())
                .h(px(26.))
                .flex()
                .items_center()
                .text_color(rgb(theme::FAINT))
                .child("\u{2013}"),
            _ => self.delay_field(cx),
        };
        let note = |text: &'static str| {
            div()
                .mt_2()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        // The slides, unless they all have this already.
        let differs = |s: &Section| s.format.timing != timing;
        let others = !self.layouts && !looped && self.draft.sections.iter().any(differs);
        div()
            .child(section(t!(Msg::SectionSlideTiming)))
            .child(row(Msg::AdvanceLabel, list.into_any_element()))
            .child(row(Msg::DelayLabel, delay.into_any_element()))
            // Only one slide can: the others would never come.
            .when(!self.layouts && !self.all, |d| {
                let flip = |s: &mut Library, cx: &mut Context<Library>| s.toggle_loop_slide(cx);
                d.child(self.check_row(Ctl::LoopSlide, Msg::LoopSlide, looped, cx, flip))
            })
            .when(known.is_some(), |d| {
                d.child(note(timing_note(timing, self.ends_by_video())))
            })
            .when(self.layouts, |d| d.child(note(t!(Msg::TimingOfMaster))))
            .when(others && !self.all, |d| {
                let name = t!(Msg::TimingForAll);
                let button = self.pane_button(Ctl::TimeAll, name, false, true, cx, |s, _, cx| {
                    s.commit_delay(cx);
                    if let Some((id, _)) = s.timed() {
                        let timing = s.timing_of((id, false)).flatten();
                        s.set_timing((id, true), timing, false, cx);
                    }
                });
                d.child(div().mt_3().flex().child(button))
            })
    }

    fn presentation_page(&self, cx: &mut Context<Self>) -> Div {
        let looping = self.draft.looping;
        div()
            .child(section(t!(Msg::EditorPresentation)))
            .child(self.check_row(
                Ctl::LoopPresentation,
                Msg::PlaylistLoop,
                looping,
                cx,
                |s, cx| s.toggle_loop_presentation(cx),
            ))
            .child(
                div()
                    .mt_2()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(t!(Msg::LoopPresentationNote)),
            )
    }

    /// The pane at the right of the slide.
    pub(super) fn open_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let page = match self.pane.page {
            Page::Format => return self.format_pane(window, cx),
            Page::Animate => {
                self.sync_times(window, cx);
                self.animate_page(cx)
            }
            Page::Presentation => self.presentation_page(cx),
        };
        div()
            .id("times-pane")
            .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default())
            .w(px(format_pane::WIDTH))
            .flex_shrink_0()
            .min_h_0()
            .overflow_y_scroll()
            .px_3()
            .pb_3()
            .bg(rgb(theme::SURFACE))
            .border_l_1()
            .border_color(rgb(theme::BORDER))
            .child(page)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::super::master_mode::MASTERS;
    use super::super::presentation_mode::tests::{editor, keys, save, write};
    use super::super::tests::{action, click};
    use super::*;
    use core::prelude::v1::test;
    use sela::storage::Repository;

    /// The time of each slide: its delay, or 0 On Click.
    fn times(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<u32> {
        view.read_with(cx, |v, _| {
            let slides = v.draft.sections.iter();
            slides.map(|s| Timing::parts(s.format.timing).1).collect()
        })
    }

    fn steps(cx: &VisualTestContext, view: &Entity<Library>) -> usize {
        view.read_with(cx, |v, _| v.history.undo.len())
    }

    /// A row of the Advance list.
    fn advance(cx: &mut VisualTestContext, row: usize) {
        click(cx, "format-Advance");
        cx.run_until_parked();
        click(cx, ["format-menu-0", "format-menu-1", "format-menu-2"][row]);
        cx.run_until_parked();
    }

    fn type_delay(cx: &mut VisualTestContext, view: &Entity<Library>, text: &str) {
        cx.update(|w, cx| {
            let field = view.read(cx).pane.times.delay.clone();
            field.read(cx).focus_handle(cx).focus(w, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-a");
        write(cx, text);
    }

    /// Three slides, the first one shown, and Animate open.
    fn three(cx: &mut VisualTestContext, view: &Entity<Library>) {
        write(cx, "One");
        for words in ["Two", "Three"] {
            action(cx, view, 7);
            cx.run_until_parked();
            write(cx, words);
        }
        action(cx, view, 17);
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(0, w, cx)));
        action(cx, view, ANIMATE);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_time_of_a_slide_is_chosen_typed_and_stepped(cx: &mut TestAppContext) {
        let (_dir, path, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        assert!(cx.debug_bounds("no-delay").is_some());
        advance(&mut cx, 2);
        assert_eq!(times(&cx, &view), [5000, 0, 0]);
        assert!(cx.debug_bounds("slide-time-0").is_some());
        assert!(cx.debug_bounds("slide-time-1").is_none());
        type_delay(&mut cx, &view, "1:10");
        keys(&mut cx, "enter");
        assert_eq!(times(&cx, &view), [70_000, 0, 0]);
        // The arrows are one undo step, whatever was typed before them.
        let count = steps(&cx, &view);
        for _ in 0..3 {
            click(&mut cx, "delay-longer");
            cx.run_until_parked();
        }
        click(&mut cx, "delay-shorter");
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [72_000, 0, 0]);
        assert_eq!(steps(&cx, &view), count + 1);
        action(&mut cx, &view, 5);
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [70_000, 0, 0]);
        // What is no time is refused and the field shows the time again.
        type_delay(&mut cx, &view, "soon");
        keys(&mut cx, "enter");
        view.read_with(&cx, |v, cx| {
            assert!(v.status_is_rejection);
            assert_eq!(v.pane.times.delay.read(cx).text(), "00:01:10.00");
        });
        assert_eq!(times(&cx, &view), [70_000, 0, 0]);

        click(&mut cx, "format-TimeAll");
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [70_000; 3]);
        assert!(cx.debug_bounds("format-TimeAll").is_none(), "all have it");
        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Notices", cx)).unwrap();
        });
        action(&mut cx, &view, PRESENTATION);
        cx.run_until_parked();
        click(&mut cx, "format-LoopPresentation");
        cx.run_until_parked();
        // Saved while the field has the focus: what is typed is in it.
        action(&mut cx, &view, ANIMATE);
        cx.run_until_parked();
        type_delay(&mut cx, &view, "8");
        let version = save(&mut cx, &view);
        assert_eq!(times(&cx, &view), [8000, 70_000, 70_000]);
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert!(stored.looping);
        assert_eq!(stored, view.read_with(&cx, |v, cx| v.current(cx)));
    }

    #[gpui::test]
    fn a_typed_time_is_for_the_slide_it_was_typed_for(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        advance(&mut cx, 2);
        click(&mut cx, "format-TimeAll");
        cx.run_until_parked();
        type_delay(&mut cx, &view, "9");
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(1, w, cx)));
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [9000, 5000, 5000]);
        view.read_with(&cx, |v, cx| {
            assert_eq!(v.pane.times.delay.read(cx).text(), "00:00:05.00");
        });
        // Undo goes to the slide it changes.
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [5000; 3]);
        assert_eq!(view.read_with(&cx, |v, _| v.section), 0);
        // Into the words of the same slide, which chooses its title.
        action(&mut cx, &view, 14);
        cx.run_until_parked();
        type_delay(&mut cx, &view, "7");
        cx.update(|w, cx| view.update(cx, |v, cx| v.focus_cell(0, LABEL, 0, w, cx)));
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [7000, 5000, 5000]);
        // Into those of another slide: the time is still for the first.
        type_delay(&mut cx, &view, "6");
        cx.update(|w, cx| {
            let words = view.read(cx).cells[1][LABEL].clone();
            words.read(cx).focus_handle(cx).focus(w, cx);
        });
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [6000, 5000, 5000]);
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
        assert_eq!(view.read_with(&cx, |v, _| v.section), 0);
    }

    #[gpui::test]
    fn a_slide_that_loops_keeps_its_time(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        let timing =
            |cx: &VisualTestContext| view.read_with(cx, |v, _| v.draft.sections[0].format.timing);
        click(&mut cx, "format-LoopSlide");
        cx.run_until_parked();
        assert_eq!(timing(&cx), Timing::new(Advance::Click, 0, true));
        advance(&mut cx, 2);
        assert_eq!(timing(&cx), Timing::new(Advance::Fixed, 5000, true));
        assert!(cx.debug_bounds("format-TimeAll").is_none());
        click(&mut cx, "format-LoopSlide");
        cx.run_until_parked();
        assert_eq!(timing(&cx), Timing::new(Advance::Fixed, 5000, false));
        advance(&mut cx, 0);
        assert_eq!(timing(&cx), None);
    }

    #[gpui::test]
    fn the_time_of_a_master_is_on_its_slides(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        // The second slide has its own.
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_section(1, w, cx)));
        cx.run_until_parked();
        advance(&mut cx, 2);
        for _ in 0..2 {
            click(&mut cx, "delay-longer");
            cx.run_until_parked();
        }
        assert_eq!(times(&cx, &view), [0, 7000, 0]);
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        assert!(cx.debug_bounds("format-Advance").is_some(), "still open");
        assert!(cx.debug_bounds("format-LoopSlide").is_none());
        advance(&mut cx, 2);
        assert_eq!(times(&cx, &view), [5000, 7000, 5000]);
        // Stepped past what that slide has.
        let count = steps(&cx, &view);
        for _ in 0..4 {
            click(&mut cx, "delay-longer");
            cx.run_until_parked();
        }
        assert_eq!(times(&cx, &view), [9000, 7000, 9000]);
        assert_eq!(steps(&cx, &view), count + 1);

        click(&mut cx, "master-1");
        cx.run_until_parked();
        type_delay(&mut cx, &view, "3");
        // Typed for that master, though another one is chosen next.
        click(&mut cx, "master-0");
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [3000, 7000, 9000]);
        // Undo shows the master it changes.
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [9000, 7000, 9000]);
        view.read_with(&cx, |v, _| assert_eq!(v.master, Some(SlideKind::Title)));
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(true, w, cx)));

        // A new slide has it, and one that becomes of another kind.
        action(&mut cx, &view, 14);
        cx.run_until_parked();
        action(&mut cx, &view, 7);
        cx.run_until_parked();
        let new = view.read_with(&cx, |v, _| v.section);
        assert_eq!(times(&cx, &view)[new], 9000);
        cx.update(|w, cx| view.update(cx, |v, cx| v.change_kind(SlideKind::Title, w, cx)));
        cx.run_until_parked();
        assert_eq!(times(&cx, &view)[new], 3000);
    }

    #[gpui::test]
    fn what_is_no_time_is_not_saved_past(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        advance(&mut cx, 2);
        let title = view.read_with(&cx, |v, _| v.fields[0].clone());
        cx.update(|_, cx| title.update(cx, |f, cx| f.set_text("Notices", cx)).unwrap());
        for (button, typed) in [(1, "soon"), (15, "99:00:00")] {
            type_delay(&mut cx, &view, typed);
            action(&mut cx, &view, button);
            view.read_with(&cx, |v, _| {
                assert!(v.pending.is_none() && v.status_is_rejection);
                assert_eq!(v.status, t!(Msg::PlaceBad));
            });
            cx.run_until_parked();
        }
        // The mouse takes the focus from the field before it presses Save.
        type_delay(&mut cx, &view, "soon");
        let save = view.read_with(&cx, |v, _| v.buttons[1].clone());
        cx.update(|w, cx| save.focus(w, cx));
        cx.run_until_parked();
        action(&mut cx, &view, 1);
        assert!(view.read_with(&cx, |v, _| v.pending.is_none()));
        // Nor closed past, once it is said.
        type_delay(&mut cx, &view, "soon");
        for asks in [false, true] {
            assert!(!cx.update(|w, cx| view.update(cx, |v, cx| v.may_close_in(w, cx))));
            cx.run_until_parked();
            assert_eq!(view.read_with(&cx, |v, _| v.confirm_close), asks);
        }
        cx.update(|w, cx| view.update(cx, |v, cx| v.cancel_prompt(w, cx)));
        cx.run_until_parked();
        // A step goes on from what is typed.
        type_delay(&mut cx, &view, "8");
        click(&mut cx, "delay-longer");
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [9000, 0, 0]);
    }

    /// The next step would take back what was changed before the first one.
    #[gpui::test]
    fn a_step_below_zero_begins_no_run(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        advance(&mut cx, 2);
        type_delay(&mut cx, &view, "0");
        keys(&mut cx, "enter");
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            song.sections[1].format.timing = Timing::new(Advance::Fixed, 9000, false);
            v.record(song);
            cx.notify();
        });
        cx.run_until_parked();
        for step in ["delay-shorter", "delay-longer"] {
            click(&mut cx, step);
            cx.run_until_parked();
        }
        assert_eq!(times(&cx, &view), [1000, 9000, 1000]);
        // Undo of a time that only the Master has shows the Master.
        click(&mut cx, "master-1");
        cx.run_until_parked();
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
        assert_eq!(view.read_with(&cx, |v, _| v.master), None);
    }

    #[gpui::test]
    fn a_video_that_ends_needs_no_delay(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        let film = sela::element::Element::film(
            sela::background::VideoRef {
                name: "motion.mp4".into(),
                bytes: 1,
                fingerprint: [1; 32],
            },
            sela::element::Frame {
                left: 0,
                top: 0,
                width: 640,
                height: 360,
            },
        );
        for (repeats, delay) in [(false, 0), (true, Timing::FIRST)] {
            let mut film = film.clone();
            if let Some(Fill::Video { repeat, .. }) = film.fill.as_mut().map(|f| &mut f.with.fill) {
                *repeat = repeats;
            }
            view.update(&mut cx, |v, cx| {
                let mut song = v.current(cx);
                song.sections[0].format.timing = None;
                song.sections[0]
                    .elements
                    .list
                    .retain(|e| e.video().is_none());
                song.sections[0].elements.list.push(film);
                v.record(song);
                cx.notify();
            });
            cx.run_until_parked();
            advance(&mut cx, 1);
            assert_eq!(times(&cx, &view), [delay, 0, 0]);
        }
        // Another kind leaves a time of its own as it is.
        advance(&mut cx, 2);
        cx.update(|w, cx| view.update(cx, |v, cx| v.change_kind(SlideKind::Blank, w, cx)));
        cx.run_until_parked();
        assert_eq!(times(&cx, &view)[0], Timing::FIRST);
    }

    /// Ctrl+A in a song: one time for all, also where they had different ones.
    #[gpui::test]
    fn all_slides_of_a_song_get_one_time(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        view.update(&mut cx, |v, cx| {
            v.presentation = false;
            let mut song = blank();
            song.sections[0].lyrics = "One".into();
            let mut second = song.sections[0].clone();
            second.id = SectionId::allocate();
            second.format.timing = Timing::new(Advance::Fixed, 2000, false);
            song.sections.push(second);
            v.begin(song, None, cx);
        });
        cx.run_until_parked();
        action(&mut cx, &view, ANIMATE);
        cx.run_until_parked();
        cx.update(|w, cx| view.update(cx, |v, cx| v.select_all_slides(w, cx)));
        cx.run_until_parked();
        let marked = view.read_with(&cx, |v, _| {
            v.advance_rows().iter().any(|(_, _, checked)| *checked)
        });
        assert!(!marked, "they differ");
        assert!(cx.debug_bounds("format-LoopSlide").is_none());
        advance(&mut cx, 2);
        assert_eq!(times(&cx, &view), [5000; 2]);
    }

    /// Discard and another presentation count their undo steps from the start.
    #[gpui::test]
    fn the_arrows_begin_anew_with_another_document(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        action(&mut cx, &view, ANIMATE);
        for round in 0..2 {
            action(&mut cx, &view, MASTERS);
            cx.run_until_parked();
            advance(&mut cx, 2);
            if round == 0 {
                click(&mut cx, "delay-longer");
                cx.run_until_parked();
                action(&mut cx, &view, 4);
            }
        }
        action(&mut cx, &view, 14);
        action(&mut cx, &view, 7);
        cx.run_until_parked();
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        click(&mut cx, "delay-longer");
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [6000; 2], "the new slide is still there");
        assert_eq!(steps(&cx, &view), 3);
    }

    #[gpui::test]
    fn a_typed_time_is_not_lost_by_undo_or_closing(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        three(&mut cx, &view);
        advance(&mut cx, 2);
        let title = view.read_with(&cx, |v, _| v.fields[0].clone());
        cx.update(|_, cx| title.update(cx, |f, cx| f.set_text("Notices", cx)).unwrap());
        save(&mut cx, &view);
        type_delay(&mut cx, &view, "9");
        assert!(!cx.update(|w, cx| view.update(cx, |v, cx| v.may_close_in(w, cx))));
        cx.update(|w, cx| view.update(cx, |v, cx| v.cancel_prompt(w, cx)));
        cx.run_until_parked();
        assert_eq!(times(&cx, &view), [9000, 0, 0]);
        // Undo leaves something to redo, whatever is in the field.
        type_delay(&mut cx, &view, "4");
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
        cx.run_until_parked();
        action(&mut cx, &view, 17);
        assert_eq!(times(&cx, &view), [5000, 0, 0]);
        view.read_with(&cx, |v, _| assert_eq!(v.history.redo.len(), 1));
        // A step after an undo is a new one, not more of the one taken back.
        let before = steps(&cx, &view);
        for _ in 0..2 {
            assert_eq!(steps(&cx, &view), before);
            click(&mut cx, "delay-longer");
            cx.run_until_parked();
            assert_eq!(steps(&cx, &view), before + 1);
            cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
            cx.run_until_parked();
        }
        assert_eq!(times(&cx, &view), [5000, 0, 0]);
    }
}
