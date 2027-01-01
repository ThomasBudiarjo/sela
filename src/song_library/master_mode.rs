//! The Masters tab of the Presentation Editor (M4-01b, EW8-OBS-118): the Master
//! and one for each kind of slide, worked on like slides. The tab is the Layouts
//! tab of a song (`Library::layouts`) with more than a background.
use super::presentation_mode::kind_name;
use super::*;
use sela::{
    background::Background,
    element::{Masters, Role as Holds},
};

/// Editor button index of the tab.
pub(super) const MASTERS: usize = 39;
/// In the order of the tab. `None` is the Master.
const PAGES: [Option<SlideKind>; 6] = {
    let kinds = SlideKind::ALL;
    [
        None,
        Some(kinds[0]),
        Some(kinds[1]),
        Some(kinds[2]),
        Some(kinds[3]),
        Some(kinds[4]),
    ]
};

fn place(master: Option<SlideKind>) -> usize {
    PAGES.iter().position(|page| *page == master).unwrap_or(0)
}

/// Stands for the ID of a slide.
fn master_id(master: Option<SlideKind>) -> SectionId {
    let mut id = *b"sela-master-page";
    id[15] = place(master) as u8;
    SectionId(Id(id))
}

/// Whose ID it is, if it is that of a master.
pub(super) fn master_of(id: SectionId) -> Option<Option<SlideKind>> {
    PAGES.into_iter().find(|master| master_id(*master) == id)
}

pub(super) fn master_name(master: Option<SlideKind>) -> &'static str {
    master.map_or(t!(Msg::SongMaster), kind_name)
}

/// What stands in the boxes of a master to show their look.
fn sample(role: Holds) -> &'static str {
    t!(match role {
        Holds::Title => Msg::KindTitle,
        Holds::Subtitle => Msg::SampleSubtitle,
        Holds::Content => Msg::SampleContent,
        Holds::Scripture => Msg::SampleScripture,
    })
}

/// A master as a slide with samples in its boxes. `background` is that of the
/// Master.
pub(super) fn master_page(
    masters: &Masters,
    background: Option<&Background>,
    master: Option<SlideKind>,
) -> sela::slides::Slide {
    let mut elements = masters.elements(master).clone();
    for element in &mut elements.list {
        if let Some(role) = element.role {
            element.words = sample(role).into();
        }
    }
    if master.is_some() {
        elements = elements.over(&masters.standing(None));
    }
    let section = Section {
        elements,
        id: SectionId(Id([0; 16])),
        label: String::new(),
        lyrics: String::new(),
        format: Default::default(),
        background: master.and_then(|kind| masters.of(kind).background.clone()),
    };
    sela::slides::section_slide(&section, background)
}

impl Library {
    /// Whether a master of a presentation is shown.
    pub(super) fn on_masters(&self) -> bool {
        self.layouts && self.presentation
    }

    /// Whether the Background section is that of the Master, which has nothing
    /// to follow.
    pub(super) fn on_top(&self) -> bool {
        self.layouts && self.master.is_none()
    }

    /// The ID of the slide or master shown.
    pub(super) fn page_id(&self) -> Option<SectionId> {
        match self.on_masters() {
            true => Some(master_id(self.master)),
            false => Some(self.draft.sections.get(self.section)?.id),
        }
    }

    /// Changes the elements of the slide or master shown in `song`. Slides follow
    /// a master from what `before` had, where a drag began.
    pub(super) fn edit_page(
        &self,
        song: &mut Song,
        before: Option<&Song>,
        change: impl FnOnce(&mut Elements) -> Option<usize>,
    ) -> Option<usize> {
        if !self.on_masters() {
            return change(&mut song.sections.get_mut(self.section)?.elements);
        }
        let mut elements = song.masters().elements(self.master).clone();
        let chosen = change(&mut elements);
        let chosen = elements.boxes_in_front(chosen);
        if let Some(before) = before {
            song.sections.clone_from(&before.sections);
            song.masters.clone_from(&before.masters);
        }
        let masters = song.masters().with(self.master, elements);
        song.set_masters(masters);
        chosen
    }

    /// The box of a master is not to be removed or written in.
    pub(super) fn refuse_box(&mut self, cx: &mut Context<Self>) -> bool {
        let held = self.on_masters() && self.element().is_some_and(|e| e.role.is_some());
        if held {
            self.reject_status(t!(Msg::MasterBoxStays));
            cx.notify();
        }
        held
    }

    /// The background of the master shown, as the pane changes it.
    pub(super) fn change_master_background(
        &self,
        song: &mut Song,
        change: impl Fn(&mut Option<Background>),
    ) {
        let Some(kind) = self.master else {
            return change(&mut song.master);
        };
        let mut masters = song.masters().clone();
        change(&mut masters.of_mut(kind).background);
        song.set_masters(masters);
    }

    /// The master that the slide shown follows, or that of the master shown, and
    /// the background there.
    pub(super) fn followed(&self) -> (Option<SlideKind>, Option<&Background>) {
        let section = self.draft.sections.get(self.section);
        let kind = section.and_then(|section| section.elements.kind);
        let kind = kind.filter(|_| !self.layouts);
        let own = kind.and_then(|kind| self.draft.masters().of(kind).background.as_ref());
        match own {
            Some(own) => (kind, Some(own)),
            None => (None, self.draft.master.as_ref()),
        }
    }

    /// A master as a slide with samples in its boxes.
    pub(super) fn master_slide(&self, master: Option<SlideKind>) -> sela::slides::Slide {
        master_page(self.draft.masters(), self.draft.master.as_ref(), master)
    }

    /// The slides the tabs have thumbnails of, those to draw first in front.
    pub(super) fn pictured(&self) -> Vec<(SectionId, sela::slides::Slide)> {
        let slides = self.draft.sections.iter().map(|section| {
            let shown = self.draft.laid_section(section);
            let slide = sela::slides::section_slide(&shown, self.draft.master.as_ref());
            (section.id, slide)
        });
        let masters = PAGES.iter().filter(|_| self.presentation);
        let masters = masters.map(|master| (master_id(*master), self.master_slide(*master)));
        match self.layouts {
            true => masters.chain(slides).collect(),
            false => slides.chain(masters).collect(),
        }
    }

    /// The Masters tab, or Edit Slide Layouts for the kind of the slide shown.
    pub(super) fn show_master(
        &mut self,
        master: Option<SlideKind>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.locked() {
            return;
        }
        if !self.layouts {
            self.edit_layouts(true, window, cx);
        }
        self.choose_element(None, cx);
        self.master = master;
        self.scroll_to_master();
        self.pane.menu = None;
        self.section_focus[place(master)].focus(window, cx);
        cx.notify();
    }

    /// Shows the master that an undo changed. Whether there is one.
    pub(super) fn follow_master(&mut self, before: &Song) -> bool {
        let (was, new) = (before.masters(), self.draft.masters());
        let mut changed = PAGES.into_iter().filter(|page| match page {
            None => {
                before.master != self.draft.master
                    || was.elements(None) != new.elements(None)
                    || was.timing(None) != new.timing(None)
            }
            Some(kind) => was.of(*kind) != new.of(*kind),
        });
        let Some(master) = changed.next() else {
            return false;
        };
        self.master = master;
        self.scroll_to_master();
        true
    }

    /// The list is that of Words while the masters are shown. The first row is
    /// the note above the Master.
    fn scroll_to_master(&self) {
        let at = place(self.master);
        self.words_scroll.scroll_to_item(at + usize::from(at > 0));
    }

    pub(super) fn focus_master(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.section_focus[place(self.master)].focus(window, cx);
    }

    pub(super) fn master_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("master-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.words_scroll)
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex_shrink_0()
                    .px_1()
                    .pb_1()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(t!(Msg::MastersNote)),
            )
            .children(PAGES.map(|master| self.master_row(master, cx)))
    }

    fn master_row(&self, master: Option<SlideKind>, cx: &mut Context<Self>) -> Stateful<Div> {
        let at = place(master);
        let selected = self.master == master;
        let slide = self.master_slide(master);
        let thumbnail = self.thumbnail(master_id(master), &slide);
        let thumbnail = thumbnail.cloned().flatten();
        let name = master_name(master);
        div()
            .id(("master", at))
            .debug_selector(move || format!("master-{at}"))
            .role(Role::Button)
            .aria_label(name)
            .aria_selected(selected)
            .accessibility_id(format!("master-{at}"))
            .track_focus(&self.section_focus[at])
            .key_context("SelaControl")
            .flex_shrink_0()
            .w(px(THUMBNAIL_WIDTH + 14.))
            // The kinds are below the Master.
            .when(master.is_some(), |d| d.ml(px(16.)))
            .p_1()
            .border_2()
            .rounded(px(theme::RADIUS_PANEL))
            .border_color(rgb(match selected {
                true => theme::ACCENT,
                false => theme::SURFACE,
            }))
            .when(selected, |d| d.bg(rgb(theme::SELECTED_ROW)))
            .focus_visible(|d| d.border_color(rgb(theme::ACCENT)))
            .cursor_pointer()
            .on_action(cx.listener(move |s, _: &ActivateControl, w, cx| {
                w.prevent_default();
                s.show_master(master, w, cx);
            }))
            .on_click(cx.listener(move |s, event, w, cx| {
                if !matches!(event, ClickEvent::Keyboard(_)) {
                    s.show_master(master, w, cx);
                }
            }))
            .child(
                div()
                    .rounded(px(4.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .h(px(THUMBNAIL_WIDTH * 9. / 16.))
                            .bg(rgb(theme::BLACK))
                            .children(thumbnail.map(|t| img(t).size_full())),
                    )
                    .child(
                        div()
                            .h(px(24.))
                            .px_2()
                            .flex()
                            .items_center()
                            .text_size(px(12.))
                            .bg(rgb(theme::HOVER))
                            .text_color(rgb(match selected {
                                true => theme::FOCUS_TEXT,
                                false => theme::MUTED,
                            }))
                            .child(name),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::super::canvas::tests::{double_click, place_of, press};
    use super::super::presentation_mode::tests::{editor, keys, save, write};
    use super::super::tests::{action, caret, click};
    use super::*;
    use core::prelude::v1::test;
    use sela::element::{Element, Shape};
    use sela::storage::Repository;

    /// A place on the title of a Title slide, and on that of the Master.
    const TITLE: (f32, f32) = (400., 400.);
    const MASTER_TITLE: (f32, f32) = (400., 150.);

    fn boxed(cx: &VisualTestContext, view: &Entity<Library>, index: usize, role: Holds) -> Element {
        view.read_with(cx, |v, cx| {
            let song = v.current(cx);
            song.sections[index].elements.holding(role).unwrap().clone()
        })
    }

    fn style(cx: &mut VisualTestContext, view: &Entity<Library>, ctl: format_pane::Ctl) {
        view.update(cx, |v, cx| v.toggle_style(ctl, cx));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_change_on_a_master_is_on_its_slides_and_on_new_ones(cx: &mut TestAppContext) {
        let (_dir, path, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        action(&mut cx, &view, 7);
        write(&mut cx, "News");
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        view.read_with(&cx, |v, _| assert!(v.on_masters() && v.master.is_none()));
        click(&mut cx, "master-1");
        press(&mut cx, &view, TITLE, TITLE, false);
        style(&mut cx, &view, format_pane::Ctl::Bold);
        let bold = |cx: &VisualTestContext| {
            [0, 1].map(|slide| boxed(cx, &view, slide, Holds::Title).format.bold)
        };
        assert_eq!(bold(&cx), [Some(true), None], "only Title slides");
        keys(&mut cx, "ctrl-z");
        assert_eq!(bold(&cx), [None; 2]);
        keys(&mut cx, "ctrl-shift-z");
        assert_eq!(bold(&cx), [Some(true), None]);

        // The Master is that of all kinds.
        click(&mut cx, "master-0");
        press(&mut cx, &view, MASTER_TITLE, MASTER_TITLE, false);
        style(&mut cx, &view, format_pane::Ctl::Italic);
        for slide in [0, 1] {
            let title = boxed(&cx, &view, slide, Holds::Title);
            assert_eq!(title.format.italic, Some(true));
        }
        assert_eq!(boxed(&cx, &view, 0, Holds::Title).words, "Welcome");

        // One made later is as the master has it.
        action(&mut cx, &view, 14);
        cx.run_until_parked();
        view.read_with(&cx, |v, _| assert!(!v.layouts));
        action(&mut cx, &view, 7);
        write(&mut cx, "Later");
        let later = view.read_with(&cx, |v, _| v.section);
        let title = boxed(&cx, &view, later, Holds::Title);
        assert_eq!(title.format.italic, Some(true));

        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Notices", cx)).unwrap();
        });
        let version = save(&mut cx, &view);
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert!(stored.masters.is_some());
        assert_eq!(stored, view.read_with(&cx, |v, cx| v.current(cx)));
    }

    /// A box that the master only passes on its way does not come along.
    #[gpui::test]
    fn what_a_master_moves_past_stays_where_it_is(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "One");
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            let mut second = song.sections[0].clone();
            second.id = SectionId::allocate();
            let title = second.elements.holding_mut(Holds::Title).unwrap();
            title.frame.left += 30;
            song.sections.push(second);
            v.begin(song, None, cx);
        });
        cx.run_until_parked();
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        click(&mut cx, "master-1");
        press(&mut cx, &view, TITLE, TITLE, false);
        let lefts = |cx: &VisualTestContext| {
            [0, 1].map(|slide| boxed(cx, &view, slide, Holds::Title).frame.left)
        };
        assert_eq!(lefts(&cx), [96, 126]);
        let steps = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.history.undo.len());
        let count = steps(&cx);
        keys(&mut cx, "right right right right right");
        assert_eq!(lefts(&cx), [146, 126]);
        assert_eq!(steps(&cx), count + 1);
        keys(&mut cx, "ctrl-z");
        assert_eq!(lefts(&cx), [96, 126]);

        // The same with the pointer, over the exact place.
        let drag = |cx: &mut VisualTestContext, stops: &[f32]| {
            let from = place_of(cx, &view, TITLE);
            cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
            let mut lefts = Vec::new();
            for stop in stops {
                let to = place_of(cx, &view, (TITLE.0 + stop, TITLE.1));
                cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
                let elements = view.read_with(cx, |v, _| v.elements().unwrap().clone());
                lefts.push(elements.holding(Holds::Title).unwrap().frame.left);
            }
            let to = place_of(cx, &view, (TITLE.0 + stops[stops.len() - 1], TITLE.1));
            cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
            cx.run_until_parked();
            lefts
        };
        let tried = drag(&mut cx, &[200., 400.]);
        keys(&mut cx, "ctrl-z");
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            let second = &mut song.sections[1].elements;
            second.holding_mut(Holds::Title).unwrap().frame.left = tried[0];
            v.record(song);
            cx.notify();
        });
        assert_eq!(drag(&mut cx, &[200., 400.]), tried);
        assert_eq!(lefts(&cx), [tried[1], tried[0]]);
    }

    /// Two Title slides, the title of the second one changed by hand.
    fn two_titles(
        cx: &mut VisualTestContext,
        view: &Entity<Library>,
        change: impl Fn(&mut Element),
    ) {
        write(cx, "One");
        view.update(cx, |v, cx| {
            let mut song = v.current(cx);
            let mut second = song.sections[0].clone();
            second.id = SectionId::allocate();
            change(second.elements.holding_mut(Holds::Title).unwrap());
            song.sections.push(second);
            v.begin(song, None, cx);
        });
        cx.run_until_parked();
        action(cx, view, MASTERS);
        cx.run_until_parked();
        click(cx, "master-1");
        press(cx, view, TITLE, TITLE, false);
    }

    /// The same for a number that is stepped past what a slide has.
    #[gpui::test]
    fn steps_of_a_number_pass_the_slides_changed_by_hand(cx: &mut TestAppContext) {
        use sela::format::Size;
        let (_dir, _, mut cx, view) = editor(cx);
        two_titles(&mut cx, &view, |e| {
            e.format.size = Some(Size::Fixed(124));
            e.rotate = 3;
        });
        let count = view.read_with(&cx, |v, _| v.history.undo.len());
        for _ in 0..5 {
            view.update(&mut cx, |v, cx| v.step_size(true, cx));
            cx.run_until_parked();
        }
        let both = |cx: &VisualTestContext| [0, 1].map(|i| boxed(cx, &view, i, Holds::Title));
        let sizes = both(&cx).map(|e| e.format.size);
        assert_eq!(sizes, [130, 124].map(|size| Some(Size::Fixed(size))));
        for _ in 0..5 {
            view.update(&mut cx, |v, cx| {
                v.step_num(format_pane::Num::Rotate, true, cx)
            });
            cx.run_until_parked();
        }
        assert_eq!(both(&cx).map(|e| e.rotate), [5, 3]);
        // Each run is one undo step.
        let undo = view.read_with(&cx, |v, _| v.history.undo.len());
        assert_eq!(undo, count + 2);
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
        assert_eq!(both(&cx).map(|e| e.rotate), [0, 3]);
        assert_eq!(both(&cx).map(|e| e.format.size), sizes);
    }

    /// A step at the end of the range begins no run: the next one would go back to
    /// before the last change, whatever that was.
    #[gpui::test]
    fn a_step_that_changes_nothing_takes_no_other_change_back(cx: &mut TestAppContext) {
        use format_pane::Num;
        let (_dir, _, mut cx, view) = editor(cx);
        two_titles(&mut cx, &view, |_| {});
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            let frame = song.sections[1].elements.list[0].frame;
            song.sections[1]
                .elements
                .add(Element::shape(Shape::Sun, frame));
            v.record(song);
            cx.notify();
        });
        cx.run_until_parked();
        let before = view.read_with(&cx, |v, _| (v.draft.clone(), v.history.undo.len()));
        for up in [true, false] {
            view.update(&mut cx, |v, cx| v.step_num(Num::Opacity, up, cx));
            cx.run_until_parked();
        }
        view.read_with(&cx, |v, _| {
            assert_eq!(
                v.draft.sections[1].elements.list.len(),
                before.0.sections[1].elements.list.len()
            );
            assert_ne!(v.draft.masters, before.0.masters);
            assert_eq!(v.history.undo.len(), before.1 + 1);
        });
        cx.update(|w, cx| view.update(cx, |v, cx| v.history(false, w, cx)));
        assert_eq!(view.read_with(&cx, |v, _| v.draft.clone()), before.0);
    }

    #[gpui::test]
    fn a_picture_read_late_is_only_behind_the_master_it_was_chosen_for(cx: &mut TestAppContext) {
        let (dir, _, mut cx, view) = editor(cx);
        let folder = sela::images::images_dir(dir.path());
        std::fs::create_dir_all(&folder).unwrap();
        let red = image::RgbaImage::from_pixel(16, 9, image::Rgba([255, 0, 0, 255]));
        red.save(folder.join("A.png")).unwrap();
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        // Another master, the slides, and the same master.
        for leave in 0..3 {
            let blank = Some(SlideKind::Blank);
            cx.update(|w, cx| {
                view.update(cx, |v, cx| {
                    v.show_master(blank, w, cx);
                    v.open_menu(format_pane::Menu::Media, w, cx);
                })
            });
            cx.run_until_parked();
            view.update(&mut cx, |v, cx| {
                v.media_category(format_pane::MediaKind::Images, cx)
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                view.update(cx, |v, cx| {
                    v.choose(format_pane::Menu::Media, 0, w, cx);
                    match leave {
                        0 => v.show_master(None, w, cx),
                        1 => v.action(14, w, cx),
                        _ => {}
                    }
                })
            });
            cx.run_until_parked();
            view.read_with(&cx, |v, cx| {
                let song = v.current(cx);
                let refused = v.status == t!(Msg::PictureNotPlaced, name = "A.png");
                assert_eq!(refused, leave < 2, "{leave}: {}", v.status);
                assert_eq!(
                    song.masters().of(SlideKind::Blank).background.is_some(),
                    !refused
                );
                assert!(song.master.is_none() && song.sections[0].background.is_none());
            });
        }
    }

    /// An item of the Schedule that was made without kinds.
    #[gpui::test]
    fn slides_with_masters_open_as_a_presentation(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            song.sections[0].elements = Default::default();
            song.sections[0].lyrics = "Hello".into();
            let mut masters = song.masters().clone();
            masters.of_mut(SlideKind::Blank).background = Some(Background::color([9; 3]));
            song.set_masters(masters);
            v.master = Some(SlideKind::Blank);
            v.presentation = false;
            v.begin(song, None, cx);
            assert!(v.presentation && v.master.is_none());
        });
    }

    #[gpui::test]
    fn the_boxes_of_a_master_stay_and_shapes_stand_behind_them(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        press(&mut cx, &view, MASTER_TITLE, MASTER_TITLE, false);
        let before = view.read_with(&cx, |v, _| v.draft.clone());
        for key in ["delete", "ctrl-x", "enter"] {
            view.update(&mut cx, |v, _| v.set_status(""));
            keys(&mut cx, key);
            view.read_with(&cx, |v, _| {
                assert_eq!(v.status, t!(Msg::MasterBoxStays), "{key}");
                assert!(!v.canvas_writes());
                assert_eq!(v.draft, before);
            });
        }
        double_click(&mut cx, &view, MASTER_TITLE);
        assert!(!view.read_with(&cx, |v, _| v.canvas_writes()));
        // Beside them there are no words to go to.
        view.update(&mut cx, |v, _| v.slides = true);
        double_click(&mut cx, &view, (20., 1060.));
        assert!(view.read_with(&cx, |v, _| v.on_masters() && v.slides));
        view.update(&mut cx, |v, _| v.slides = false);

        // The shape is chosen, wherever it is in the list.
        cx.update(|w, cx| view.update(cx, |v, cx| v.add_shape(Shape::Ellipse, w, cx)));
        cx.run_until_parked();
        view.read_with(&cx, |v, cx| {
            assert_eq!(v.chosen(), Some(0));
            assert_eq!(v.element().unwrap().shape, Shape::Ellipse);
            assert!(
                v.draft.sections[0]
                    .elements
                    .list
                    .iter()
                    .all(|e| e.role.is_some())
            );
            // On the masters of the kinds too.
            let kind = v.master_slide(Some(SlideKind::Blank));
            assert_eq!(kind.elements.list.len(), 1);
            let shown = v.preview_slide(cx).unwrap();
            assert_eq!(shown.elements.list[1].words, t!(Msg::KindTitle));
        });
        action(&mut cx, &view, 14);
        cx.run_until_parked();
        view.read_with(&cx, |v, cx| {
            let shown = v.audience_pages(cx).remove(0).elements.list;
            assert_eq!(shown[0].shape, Shape::Ellipse);
            assert_eq!(shown[1].words, "Welcome");
        });
        // The size the pane shows is still that of the title.
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.set_chosen(Some(0));
                v.canvas_focus().focus(w, cx);
                cx.notify();
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| view.update(cx, |v, cx| v.ensure_preview(cx)));
        cx.run_until_parked();
        assert_eq!(view.read_with(&cx, |v, cx| v.fitted(cx)), Some(120));
        // It can be taken away again, with a click on it: the boxes in front of it
        // are larger.
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        press(&mut cx, &view, (960., 540.), (960., 540.), false);
        keys(&mut cx, "delete");
        view.read_with(&cx, |v, _| assert!(v.draft.masters.is_none()));
    }

    #[gpui::test]
    fn a_background_on_a_master_is_behind_its_slides(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        view.update(&mut cx, |v, cx| {
            v.format = true;
            cx.notify();
        });
        cx.run_until_parked();
        let rows = |cx: &VisualTestContext| {
            view.read_with(cx, |v, cx| {
                v.menu_rows(format_pane::Menu::Fill, cx).remove(0).0
            })
        };
        // To the master of the slide shown.
        view.update(&mut cx, |v, cx| v.choose_element(None, cx));
        view.update(&mut cx, |v, cx| {
            v.slides = true;
            v.pane.tab = format_pane::Tab::Slide;
            cx.notify();
        });
        cx.run_until_parked();
        click(&mut cx, "format-EditLayouts");
        view.read_with(&cx, |v, _| assert_eq!(v.master, Some(SlideKind::Title)));
        assert_eq!(rows(&cx), t!(Msg::SongMaster), "it can follow the Master");
        let [red, blue] = [[200, 0, 0], [0, 0, 200]].map(|rgb| Some(Background::color(rgb)));
        let paint = |cx: &mut VisualTestContext, with: &Option<Background>| {
            view.update(cx, |v, cx| v.apply_background(cx, |b| b.clone_from(with)));
            cx.run_until_parked();
        };
        paint(&mut cx, &red);
        click(&mut cx, "master-0");
        assert_eq!(rows(&cx), t!(Msg::FillNone), "nothing is above it");
        paint(&mut cx, &blue);
        view.read_with(&cx, |v, _| {
            assert_eq!(v.draft.master, blue);
            assert_eq!(v.pane_background(), format_pane::Shown::Own(blue.clone()));
            assert_eq!(v.master_slide(Some(SlideKind::Title)).background, red);
            assert_eq!(v.master_slide(Some(SlideKind::Blank)).background, blue);
        });
        // The master of a kind follows the Master, not itself.
        click(&mut cx, "master-1");
        view.read_with(&cx, |v, _| assert_eq!(v.followed(), (None, blue.as_ref())));
        action(&mut cx, &view, 17);
        cx.run_until_parked();
        view.read_with(&cx, |v, cx| {
            assert_eq!(v.preview_slide(cx).unwrap().background, red);
            assert_eq!(v.followed(), (Some(SlideKind::Title), red.as_ref()));
            assert_eq!(v.draft.sections[0].background, None);
        });
    }

    /// The Master changes them all: none is black until it is drawn again.
    #[gpui::test]
    fn a_thumbnail_stays_until_the_new_one_is_there(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        let picture = |v: &Library| {
            let blank = Some(SlideKind::Blank);
            let shown = v.thumbnail(master_id(blank), &v.master_slide(blank));
            shown.cloned().flatten()
        };
        let drawn = |v: &Library| {
            let mut slides = v.pictured().into_iter();
            slides.all(|(_, slide)| v.thumbnails.contains_key(&slide_key(&slide)))
        };
        let before = view.read_with(&cx, |v, _| picture(v).unwrap());
        view.update(&mut cx, |v, cx| {
            v.apply_background(cx, |b| *b = Some(Background::color([200, 0, 0])));
            v.ensure_thumbnails(cx);
            assert!(!drawn(v));
            assert!(Arc::ptr_eq(&picture(v).unwrap(), &before));
        });
        cx.run_until_parked();
        view.read_with(&cx, |v, _| {
            assert!(drawn(v));
            assert!(!Arc::ptr_eq(&picture(v).unwrap(), &before));
            // Those that nothing shows are gone.
            assert_eq!(v.thumbnails.len(), v.pictured().len());
        });
        // Nor is one kept of a slide that is gone.
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            song.sections.clear();
            v.record(song);
            v.ensure_thumbnails(cx);
            assert_eq!(v.pictures.len(), PAGES.len());
        });
    }

    #[gpui::test]
    fn an_undo_shows_the_master_it_changed(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        click(&mut cx, "master-1");
        press(&mut cx, &view, TITLE, TITLE, false);
        style(&mut cx, &view, format_pane::Ctl::Bold);
        cx.update(|w, cx| view.update(cx, |v, cx| v.show_master(Some(SlideKind::Blank), w, cx)));
        cx.run_until_parked();
        view.read_with(&cx, |v, _| assert_eq!(v.master, Some(SlideKind::Blank)));
        keys(&mut cx, "ctrl-z");
        view.read_with(&cx, |v, _| {
            assert_eq!(v.master, Some(SlideKind::Title));
            assert!(v.draft.masters.is_none());
        });
    }

    #[gpui::test]
    fn an_undo_on_a_slide_leaves_the_masters(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "One");
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        click(&mut cx, "master-1");
        press(&mut cx, &view, TITLE, TITLE, false);
        keys(&mut cx, "ctrl-z");
        assert_ne!(boxed(&cx, &view, 0, Holds::Title).words, "One");
        assert!(!view.read_with(&cx, |v, _| v.layouts));
        // The caret is in its words again.
        keys(&mut cx, "ctrl-shift-z");
        let word = boxed(&cx, &view, 0, Holds::Title).words;
        assert_eq!(word, "One");
        write(&mut cx, "s");
        assert_ne!(
            view.read_with(&cx, |v, cx| v.current(cx)).sections[0].said(),
            "One"
        );

        // Who pressed the button keeps it, and the next press is no letter.
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        cx.update(|w, cx| {
            let undo = view.read(cx).buttons[5].clone();
            undo.focus(w, cx);
            view.update(cx, |v, cx| v.history(false, w, cx));
        });
        cx.run_until_parked();
        assert!(!view.read_with(&cx, |v, _| v.layouts));
        assert!(cx.update(|w, cx| view.read(cx).buttons[5].is_focused(w)));
    }

    /// A number still typed is of the master it was typed for.
    #[gpui::test]
    fn a_typed_number_is_of_the_master_that_was_shown(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        two_titles(&mut cx, &view, |_| {});
        view.update(&mut cx, |v, cx| {
            v.format = true;
            v.pane.element_tab = format_pane::Tab::Arrange;
            cx.notify();
        });
        cx.run_until_parked();
        let width = format_pane::Num::Width as usize;
        let field = view.read_with(&cx, |v, _| v.pane.nums[width].clone());
        cx.update(|w, cx| {
            field.read(cx).focus_handle(cx).focus(w, cx);
            field.update(cx, |f, cx| f.select_all(cx));
        });
        cx.simulate_input("777");
        cx.update(|w, cx| view.update(cx, |v, cx| v.show_master(Some(SlideKind::Content), w, cx)));
        cx.run_until_parked();
        view.read_with(&cx, |v, _| {
            let masters = v.draft.masters();
            let title = masters.of(SlideKind::Title).elements.holding(Holds::Title);
            assert_eq!(title.unwrap().frame.width, 777);
            let own = sela::element::Masters::built_in();
            assert_eq!(masters.of(SlideKind::Content), own.of(SlideKind::Content));
        });
    }

    #[gpui::test]
    fn no_slide_comes_or_goes_while_the_masters_are_shown(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        action(&mut cx, &view, 7);
        write(&mut cx, "News");
        action(&mut cx, &view, MASTERS);
        cx.run_until_parked();
        for button in [7, 8] {
            action(&mut cx, &view, button);
        }
        keys(&mut cx, "ctrl-enter");
        view.read_with(&cx, |v, _| {
            assert!(v.on_masters());
            assert_eq!(v.draft.sections.len(), 2);
        });
        // Back to the slide that was shown.
        action(&mut cx, &view, 14);
        cx.run_until_parked();
        view.read_with(&cx, |v, _| assert_eq!(v.section, 1));
        caret(&mut cx, &view, 0, LABEL, 0);
        view.read_with(&cx, |v, _| assert_eq!(v.section, 0));
    }
}
