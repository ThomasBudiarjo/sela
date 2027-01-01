//! Presentation Editor (M4-01b, EW8-OBS-118): the Song Editor for the slides of
//! a presentation. Their words are in text boxes with a role, which Words shows
//! as a title and what is below it. A slide without a kind, such as one of an
//! imported PowerPoint file, stays as it is until it is given one.
use super::format_pane::Menu;
use super::*;
use sela::element::{CANVAS, Role as Holds};

/// Editor button index of the toolbar's Theme list.
pub(super) const KINDS: usize = 38;

/// Opens a window for the presentation at `version`, or for a new one.
pub fn open_presentation(
    path: PathBuf,
    version: Option<Version>,
    cx: &mut App,
) -> Result<(), String> {
    open_window(path, version, None, true, cx)
}

/// A presentation nobody has written yet starts with its title (EW8-OBS-118).
pub(crate) fn blank_presentation() -> Song {
    let mut song = blank();
    song.sections[0].elements = Elements::of_kind(SlideKind::Title);
    song
}

pub(super) fn kind_name(kind: SlideKind) -> &'static str {
    t!(match kind {
        SlideKind::Title => Msg::KindTitle,
        SlideKind::TitleContent => Msg::KindTitleContent,
        SlideKind::Content => Msg::KindContent,
        SlideKind::Blank => Msg::KindBlank,
        SlideKind::Scripture => Msg::KindScripture,
    })
}

/// What an empty cell in Words says it is for.
fn cell_name(role: Holds) -> &'static str {
    t!(match role {
        Holds::Title => Msg::WordsTitle,
        Holds::Subtitle => Msg::WordsSubtitle,
        Holds::Content => Msg::WordsContent,
        Holds::Scripture => Msg::WordsScripture,
    })
}

/// What an empty box on the slide says.
fn box_hint(role: Holds) -> &'static str {
    t!(match role {
        Holds::Title => Msg::HintTitle,
        Holds::Subtitle => Msg::HintSubtitle,
        Holds::Content => Msg::HintContent,
        Holds::Scripture => Msg::HintScripture,
    })
}

/// The words that a cell of a slide with a kind is for.
fn role_of(section: &Section, part: usize) -> Option<Holds> {
    let mut roles = section.elements.kind?.roles().iter().copied();
    roles.find(|role| (*role == Holds::Title) == (part == LABEL))
}

/// What a cell of Words holds.
pub(super) fn cell_text(section: &Section, part: usize) -> &str {
    if section.elements.kind.is_some() {
        let element = role_of(section, part).and_then(|role| section.elements.holding(role));
        element.map_or("", |element| &element.words)
    } else if part == LABEL {
        &section.label
    } else {
        &section.lyrics
    }
}

pub(super) fn set_cell_text(section: &mut Section, part: usize, text: &str) {
    if section.elements.kind.is_some() {
        let role = role_of(section, part);
        if let Some(element) = role.and_then(|role| section.elements.holding_mut(role)) {
            element.words = text.into();
        }
    } else if part == LABEL {
        section.label = text.into();
    } else {
        section.lyrics = text.into();
    }
}

impl Library {
    /// The place of the box whose words a cell has.
    pub(super) fn cell_element(&self, (index, part): (usize, usize)) -> Option<usize> {
        let section = self.draft.sections.get(index)?;
        let role = role_of(section, part)?;
        let mut list = section.elements.list.iter();
        list.position(|element| element.role == Some(role))
    }

    /// Whether Words shows this cell: one for each box, and the words of a slide
    /// without a kind.
    pub(super) fn cell_shown(&self, index: usize, part: usize) -> bool {
        let section = self.draft.sections.get(index);
        let plain = section.is_some_and(|section| section.elements.kind.is_none());
        (plain && part == LYRICS) || self.cell_element((index, part)).is_some()
    }

    /// Says in every empty cell what it is for.
    pub(super) fn name_cells(&self, cx: &mut Context<Self>) {
        for (section, cell) in self.draft.sections.iter().zip(&self.cells) {
            for (part, cell) in cell.iter().enumerate() {
                let name = role_of(section, part).map_or(t!(Msg::WordsContent), cell_name);
                cell.update(cx, |cell, _| cell.set_placeholder(name));
            }
        }
    }

    /// Up and Down through the cells that are shown. Two slides are not joined:
    /// each has its own title.
    pub(super) fn step_cell(
        &mut self,
        from: (usize, usize),
        nav: Nav,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let all = (0..self.cells.len()).flat_map(|index| [(index, LABEL), (index, LYRICS)]);
        let shown: Vec<_> = all.filter(|(i, part)| self.cell_shown(*i, *part)).collect();
        let at = shown.iter().position(|place| *place == from);
        let (to, byte) = match nav {
            Nav::Up => (at.and_then(|at| at.checked_sub(1)), usize::MAX),
            Nav::Down => (at.map(|at| at + 1), 0),
            Nav::Enter | Nav::Back => return,
        };
        if let Some((index, part)) = to.and_then(|to| shown.get(to).copied()) {
            self.focus_cell(index, part, byte, window, cx);
        }
    }

    /// Another kind for the slide shown, as one undo step.
    pub(super) fn change_kind(
        &mut self,
        kind: SlideKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut song = self.current(cx);
        let masters = song.masters().clone();
        let Some(section) = song.sections.get_mut(self.section) else {
            return;
        };
        if section.format.timing == masters.timing(section.elements.kind) {
            section.format.timing = masters.timing(Some(kind));
        }
        // The words of a slide that had no kind go where its content goes.
        let words = std::mem::take(&mut section.lyrics);
        if !words.trim().is_empty() {
            section.elements.turn_into(SlideKind::Content, &masters);
            if let Some(body) = section.elements.holding_mut(Holds::Content) {
                body.words = words;
            }
        }
        section.elements.turn_into(kind, &masters);
        if let Some(why) = refused(&song, Msg::SongWouldExceed) {
            self.reject_status(why);
            cx.notify();
            return;
        }
        self.clear_rejection();
        self.set_chosen(None);
        self.record(song);
        self.load_fields(cx);
        self.focus_cell(self.section, LABEL, usize::MAX, window, cx);
    }

    /// The empty Scripture box of the slide shown: verses go into it first.
    pub(super) fn scripture_space(&self) -> Option<(usize, sela::element::Frame)> {
        if self.layouts {
            return None;
        }
        let section = self.draft.sections.get(self.section)?;
        let mut list = section.elements.list.iter().enumerate();
        let empty = list.find(|(_, element)| {
            element.role == Some(Holds::Scripture)
                && element.words.trim().is_empty()
                && !element.locked
        });
        empty.map(|(at, element)| (at, element.frame))
    }

    /// The toolbar's Theme button with the kinds of slide.
    pub(super) fn kind_button(&self, cx: &mut Context<Self>) -> Div {
        let open = self.pane.menu.as_ref().map(|open| open.menu) == Some(Menu::Kinds);
        let enabled = !self.layouts && !self.draft.sections.is_empty();
        let button = self.control(KINDS, t!(Msg::EditorTheme), enabled, false, cx);
        div()
            .relative()
            .flex_shrink_0()
            .child(button)
            .when(open, |d| {
                let list = self.menu_list(Menu::Kinds, cx);
                d.child(self.popover(list, cx))
            })
    }

    /// What the empty boxes of the slide shown are for. The audience never sees it.
    pub(super) fn box_hints(&self, slide_width: f32) -> Vec<Div> {
        let section = self.draft.sections.get(self.section);
        let Some(section) = section.filter(|_| self.presentation && !self.layouts) else {
            return Vec::new();
        };
        let scale = slide_width / CANVAS.0 as f32;
        let empty = section.elements.list.iter().enumerate();
        let empty = empty.filter(|(at, element)| {
            let written = self.canvas_writes() && self.chosen() == Some(*at);
            element.words.is_empty() && !written
        });
        empty
            .filter_map(|(_, element)| {
                let (role, frame) = (element.role?, element.frame);
                Some(
                    div()
                        .absolute()
                        .left(px(frame.left as f32 * scale))
                        .top(px(frame.top as f32 * scale))
                        .w(px(frame.width as f32 * scale))
                        .h(px(frame.height as f32 * scale))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .text_size(px((52. * scale).max(11.)))
                        .text_color(rgb(theme::INACTIVE))
                        .child(div().truncate().child(box_hint(role))),
                )
            })
            .collect()
    }

    /// A slide in Words: its number and a cell for each of its boxes.
    pub(super) fn presentation_row(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let selected = index == self.section;
        let shown = [LABEL, LYRICS].map(|part| self.cell_shown(index, part));
        let nav = |part: usize, cx: &mut Context<Self>| {
            div()
                .on_action(cx.listener(move |s, _: &text_input::Up, w, cx| {
                    s.navigate(index, part, Nav::Up, w, cx)
                }))
                .on_action(cx.listener(move |s, _: &text_input::Down, w, cx| {
                    s.navigate(index, part, Nav::Down, w, cx)
                }))
        };
        let section = self.draft.sections.get(index);
        let kind = section.and_then(|section| section.elements.kind);
        div()
            .flex_shrink_0()
            .flex()
            .border_1()
            .rounded(px(4.))
            .overflow_hidden()
            .bg(rgb(theme::FIELD))
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .id(("slide-number", index))
                    .debug_selector(move || format!("slide-number-{index}"))
                    .track_focus(&self.section_focus[index])
                    .w(px(30.))
                    .flex_shrink_0()
                    .pt(px(4.))
                    .pr(px(6.))
                    .flex()
                    .justify_end()
                    .text_size(px(12.))
                    .text_color(rgb(if selected {
                        theme::FOCUS_TEXT
                    } else {
                        theme::MUTED
                    }))
                    .bg(rgb(if selected {
                        theme::SELECTED_ROW
                    } else {
                        theme::CHROME
                    }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, w, cx| s.select_section(index, w, cx)))
                    .child((index + 1).to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py(px(2.))
                    .flex()
                    .flex_col()
                    .when(shown[LABEL], |d| {
                        let cell = self.cells[index][LABEL].clone();
                        d.child(nav(LABEL, cx).px_1().child(cell))
                    })
                    .when(shown[LYRICS], |d| {
                        let cell = self.cells[index][LYRICS].clone();
                        d.child(nav(LYRICS, cx).px_1().child(cell))
                    })
                    .when(shown == [false; 2], |d| {
                        d.child(
                            div()
                                .px_1()
                                .py(px(2.))
                                .italic()
                                .text_color(rgb(theme::MUTED))
                                .child(kind.map_or(t!(Msg::KindBlank), kind_name)),
                        )
                    }),
            )
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{action, caret, fixture, focused, wait};
    use super::*;
    use core::prelude::v1::test;
    use sela::element::MAX_WORDS;
    use sela::storage::Repository;

    pub(crate) fn editor(
        cx: &mut TestAppContext,
    ) -> (
        tempfile::TempDir,
        PathBuf,
        VisualTestContext,
        Entity<Library>,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        cx.simulate_resize(size(px(1180.), px(740.)));
        view.update(&mut cx, |v, cx| v.begin(blank_presentation(), None, cx));
        cx.update(|w, _| w.activate_window());
        caret(&mut cx, &view, 0, LABEL, 0);
        (dir, path, cx, view)
    }

    fn slide(cx: &VisualTestContext, view: &Entity<Library>) -> Elements {
        view.read_with(cx, |v, cx| {
            v.current(cx).sections[v.section].elements.clone()
        })
    }

    /// The kind of each slide and what it says.
    fn slides(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<(SlideKind, String)> {
        view.read_with(cx, |v, cx| {
            let song = v.current(cx);
            let sections = song.sections.iter();
            sections
                .map(|s| (s.elements.kind.unwrap(), s.said().into_owned()))
                .collect()
        })
    }

    fn cells(cx: &VisualTestContext, view: &Entity<Library>, index: usize) -> [String; 2] {
        view.read_with(cx, |v, cx| {
            std::array::from_fn(|part| v.cells[index][part].read(cx).text().to_owned())
        })
    }

    fn pick(cx: &mut VisualTestContext, view: &Entity<Library>, kind: SlideKind) {
        action(cx, view, KINDS);
        cx.run_until_parked();
        let at = SlideKind::ALL.iter().position(|k| *k == kind).unwrap();
        cx.update(|w, cx| view.update(cx, |v, cx| v.choose(Menu::Kinds, at, w, cx)));
        cx.run_until_parked();
    }

    pub(crate) fn keys(cx: &mut VisualTestContext, keys: &str) {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
    }

    pub(crate) fn write(cx: &mut VisualTestContext, words: &str) {
        cx.simulate_input(words);
        cx.run_until_parked();
    }

    pub(crate) fn save(cx: &mut VisualTestContext, view: &Entity<Library>) -> Version {
        action(cx, view, 1);
        wait(cx, view);
        view.read_with(cx, |v, cx| {
            assert!(!v.dirty(cx), "{}", v.status);
            v.version.unwrap()
        })
    }

    #[gpui::test]
    fn a_presentation_is_written_in_words_and_stays_one(cx: &mut TestAppContext) {
        let (_dir, path, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        keys(&mut cx, "down");
        write(&mut cx, "Sunday");
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        // Format is for the box that is written.
        view.read_with(&cx, |v, _| {
            assert_eq!(v.element().unwrap().role, Some(Holds::Subtitle));
            assert!(v.canvas.quiet, "no handles over the words");
        });
        // The words are in their boxes and nowhere else on the slide.
        view.read_with(&cx, |v, cx| {
            let shown = v.audience_pages(cx).remove(0);
            assert_eq!((&*shown.text, &*shown.said()), ("", "Welcome\nSunday"));
        });
        action(&mut cx, &view, 7);
        cx.run_until_parked();
        assert_eq!(focused(&mut cx, &view), Some((1, LABEL)));
        write(&mut cx, "News");
        let written = [
            (SlideKind::Title, "Welcome\nSunday".to_owned()),
            (SlideKind::TitleContent, "News".to_owned()),
        ];
        assert_eq!(slides(&cx, &view), written);

        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Notices", cx)).unwrap();
        });
        let first = save(&mut cx, &view);
        keys(&mut cx, "down");
        write(&mut cx, "9 am");
        let second = save(&mut cx, &view);
        assert_eq!((second.id, second.revision), (first.id, 2));
        let repo = Repository::open(&path).unwrap();
        assert_eq!(
            repo.presentations().unwrap(),
            [(second, "Notices".to_owned())]
        );
        let stored = repo.song(second).unwrap();
        assert_eq!(stored.sections[1].said(), "News\n9 am");
        assert_eq!(stored, view.read_with(&cx, |v, cx| v.current(cx)));
    }

    #[gpui::test]
    fn a_new_slide_comes_after_the_one_shown(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "One");
        action(&mut cx, &view, 7);
        write(&mut cx, "Three");
        caret(&mut cx, &view, 0, LABEL, 0);
        // As Ctrl+Enter does in a song.
        keys(&mut cx, "ctrl-enter");
        write(&mut cx, "Two");
        let said: Vec<_> = slides(&cx, &view).into_iter().map(|s| s.1).collect();
        assert_eq!(said, ["One", "Two", "Three"]);
    }

    #[gpui::test]
    fn words_and_the_slide_are_the_same_words(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.set_chosen(Some(0));
                v.canvas_focus().focus(w, cx);
                cx.notify();
            })
        });
        cx.run_until_parked();
        keys(&mut cx, "enter");
        write(&mut cx, " all");
        keys(&mut cx, "shift-enter");
        assert_eq!(slides(&cx, &view)[0].1, cells(&cx, &view, 0)[LABEL].trim());
        assert!(cells(&cx, &view, 0)[LABEL].starts_with("Welcome all"));
        // Without its box there is nothing to write it in.
        keys(&mut cx, "escape");
        keys(&mut cx, "delete");
        view.read_with(&cx, |v, _| {
            assert!(!v.cell_shown(0, LABEL) && v.cell_shown(0, LYRICS));
        });
        assert_eq!(slides(&cx, &view)[0].1, "");
        keys(&mut cx, "ctrl-z");
        assert!(cells(&cx, &view, 0)[LABEL].starts_with("Welcome all"));
    }

    #[gpui::test]
    fn another_kind_from_the_list_is_one_undo_step(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        keys(&mut cx, "down");
        write(&mut cx, "Sunday");
        let before = slide(&cx, &view);
        pick(&mut cx, &view, SlideKind::Scripture);
        let after = slide(&cx, &view);
        assert_eq!(after.kind, Some(SlideKind::Scripture));
        // The title has no place there and stays as a text box.
        assert_eq!(after.spoken(), "Sunday");
        assert_eq!(cells(&cx, &view, 0), ["", "Sunday"]);
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        keys(&mut cx, "ctrl-z");
        assert_eq!(slide(&cx, &view), before);
        assert_eq!(cells(&cx, &view, 0), ["Welcome", "Sunday"]);
    }

    fn to_the_slide(cx: &mut VisualTestContext, view: &Entity<Library>, at: usize) {
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.set_chosen(Some(at));
                v.canvas_focus().focus(w, cx);
                cx.notify();
            })
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn select_all_takes_the_words_of_one_box(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        keys(&mut cx, "down");
        write(&mut cx, "Sunday");
        keys(&mut cx, "ctrl-a");
        write(&mut cx, "Today");
        assert_eq!(cells(&cx, &view, 0), ["Welcome", "Today"]);
    }

    #[gpui::test]
    fn a_title_that_was_removed_comes_back(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        to_the_slide(&mut cx, &view, 0);
        keys(&mut cx, "ctrl-x");
        assert_eq!(slides(&cx, &view)[0].1, "");
        keys(&mut cx, "ctrl-v");
        assert_eq!(slides(&cx, &view)[0].1, "Welcome");
        assert_eq!(cells(&cx, &view, 0)[LABEL], "Welcome");
        // There is one title: another is a text box.
        keys(&mut cx, "ctrl-v");
        let boxes = slide(&cx, &view).list;
        assert_eq!(boxes.iter().filter(|e| e.words == "Welcome").count(), 2);
        assert_eq!(
            boxes
                .iter()
                .filter(|e| e.role == Some(Holds::Title))
                .count(),
            1
        );
        assert_eq!(slides(&cx, &view)[0].1, "Welcome");

        // The same kind again has a place for it.
        let title = boxes.iter().position(|e| e.role == Some(Holds::Title));
        to_the_slide(&mut cx, &view, title.unwrap());
        keys(&mut cx, "delete");
        assert!(!view.read_with(&cx, |v, _| v.cell_shown(0, LABEL)));
        pick(&mut cx, &view, SlideKind::Title);
        write(&mut cx, "Again");
        assert_eq!(slides(&cx, &view)[0].1, "Again");
    }

    #[gpui::test]
    fn the_keys_leave_a_cell_whose_box_is_gone(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        to_the_slide(&mut cx, &view, 0);
        keys(&mut cx, "delete");
        keys(&mut cx, "ctrl-z");
        caret(&mut cx, &view, 0, LABEL, 0);
        keys(&mut cx, "ctrl-shift-z");
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        keys(&mut cx, "ctrl-z");
        assert!(view.read_with(&cx, |v, _| v.cell_shown(0, LABEL)));
    }

    #[gpui::test]
    fn a_title_is_a_text_box_on_the_slide_of_a_song(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        write(&mut cx, "Welcome");
        to_the_slide(&mut cx, &view, 0);
        keys(&mut cx, "ctrl-x");
        view.update(&mut cx, |v, cx| v.begin(blank(), None, cx));
        cx.run_until_parked();
        let focus = view.read_with(&cx, |v, _| v.canvas_focus().clone());
        cx.update(|w, cx| focus.focus(w, cx));
        cx.run_until_parked();
        keys(&mut cx, "ctrl-v");
        let pasted = slide(&cx, &view);
        assert_eq!((pasted.list.len(), &*pasted.list[0].words), (1, "Welcome"));
        assert!(!pasted.says_kind());
    }

    #[gpui::test]
    fn the_keys_work_without_a_slide(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        let none = Song {
            sections: Vec::new(),
            ..blank_presentation()
        };
        view.update(&mut cx, |v, cx| {
            v.begin(none, None, cx);
            cx.notify();
        });
        cx.run_until_parked();
        keys(&mut cx, "ctrl-enter");
        write(&mut cx, "Welcome");
        assert_eq!(slides(&cx, &view)[0].1, "Welcome");
    }

    /// Such as one that was made before the Presentation Editor.
    #[gpui::test]
    fn a_slide_without_a_kind_keeps_its_words_when_it_gets_one(cx: &mut TestAppContext) {
        for kind in SlideKind::ALL {
            let (_dir, _, mut cx, view) = editor(cx);
            let mut song = blank();
            song.sections[0].lyrics = "Sunday".into();
            view.update(&mut cx, |v, cx| v.begin(song, None, cx));
            cx.run_until_parked();
            pick(&mut cx, &view, kind);
            let after = view.read_with(&cx, |v, cx| v.current(cx).sections[0].clone());
            assert_eq!((after.elements.kind, &*after.lyrics), (Some(kind), ""));
            let mut words = after.elements.list.iter().filter(|e| e.words == "Sunday");
            let role = words.next().unwrap().role;
            assert_eq!(role, kind.roles().last().copied(), "{kind:?}");
            assert!(words.next().is_none());
        }
        let (_dir, _, mut cx, view) = editor(cx);
        let mut song = blank();
        song.sections[0].lyrics = "word ".repeat(MAX_WORDS / 5 + 1);
        view.update(&mut cx, |v, cx| v.begin(song.clone(), None, cx));
        cx.run_until_parked();
        pick(&mut cx, &view, SlideKind::Content);
        view.read_with(&cx, |v, cx| {
            assert_eq!(v.status, t!(Msg::ElementRefused));
            assert_eq!(v.current(cx), song);
        });
    }

    #[gpui::test]
    fn too_many_words_are_named_as_the_reason(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        keys(&mut cx, "down");
        write(&mut cx, &"line\n".repeat(sela::element::MAX_LINES + 1));
        let why = t!(Msg::ElementRefused);
        pick(&mut cx, &view, SlideKind::Content);
        assert_eq!(view.read_with(&cx, |v, _| v.status.clone()), why);
        view.update(&mut cx, |v, _| v.set_status(""));
        action(&mut cx, &view, 7);
        assert_eq!(view.read_with(&cx, |v, _| v.status.clone()), why);
        assert_eq!(slides(&cx, &view).len(), 1);
    }

    #[gpui::test]
    fn only_an_empty_box_says_what_it_is_for(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        let hints = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.box_hints(800.).len());
        assert_eq!(hints(&cx), 2);
        write(&mut cx, "Welcome");
        assert_eq!(hints(&cx), 1);
        pick(&mut cx, &view, SlideKind::Blank);
        assert_eq!(hints(&cx), 0);
    }

    #[gpui::test]
    fn arrows_pass_a_slide_without_words(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        for _ in 0..2 {
            action(&mut cx, &view, 7);
        }
        caret(&mut cx, &view, 1, LABEL, 0);
        pick(&mut cx, &view, SlideKind::Blank);
        assert_eq!(focused(&mut cx, &view), None);
        view.read_with(&cx, |v, _| assert_eq!(v.section, 1));
        caret(&mut cx, &view, 0, LYRICS, 0);
        keys(&mut cx, "down");
        assert_eq!(focused(&mut cx, &view), Some((2, LABEL)));
        keys(&mut cx, "up");
        assert_eq!(focused(&mut cx, &view), Some((0, LYRICS)));
        // Backspace in an empty title joins nothing.
        caret(&mut cx, &view, 2, LABEL, 0);
        keys(&mut cx, "backspace");
        assert_eq!(slides(&cx, &view).len(), 3);
    }

    #[gpui::test]
    fn words_too_long_for_a_box_are_not_stored(cx: &mut TestAppContext) {
        let (_dir, path, mut cx, view) = editor(cx);
        cx.update(|_, cx| {
            let title = view.read(cx).fields[0].clone();
            title.update(cx, |f, cx| f.set_text("Long", cx)).unwrap();
        });
        keys(&mut cx, "down");
        write(&mut cx, &"word ".repeat(MAX_WORDS / 5 + 1));
        action(&mut cx, &view, 1);
        view.read_with(&cx, |v, _| {
            assert_eq!(v.status, t!(Msg::ElementRefused));
            assert!(v.pending.is_none());
        });
        let repo = Repository::open(&path).unwrap();
        assert!(repo.presentations().unwrap().is_empty());
    }
}
