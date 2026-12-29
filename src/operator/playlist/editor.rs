//! Edit Presentation: the slides of an item made of images and videos, how
//! each gives way to the next, and Loop Presentation (EW8-OBS-105 and 106).
//! EasyWorship has these in the Inspector of its Presentation Editor; here
//! they are one dialog. Saving changes the item of the Schedule only.
use super::*;
use crate::{
    operator::controls::{
        DropDown, DropDownEvent, DropDowns, Look, check_button, dialog_surface, dialog_title,
        drop_down, drop_down_row, push_button,
    },
    text_input,
    ui::icons,
};
use sela::playback::{clock_text, place_text, read_place};

/// The title, the slides, then the settings, in the order they are drawn.
const TITLE_TAB: isize = DIALOG_TAB_INDEX - 200;
const ROW_TAB: isize = TITLE_TAB + 1;
const REST_TAB: isize = DIALOG_TAB_INDEX - 20;
const MAX_TITLE: usize = 1024;
const LIST_H: f32 = 268.;
const LIST_W: f32 = 300.;
const ROW_H: f32 = 40.;
const PICTURE: (f32, f32) = (57., 32.);
const LABEL_W: f32 = 72.;
const PICK_W: f32 = 168.;
const DELAY_W: f32 = 100.;
/// What an arrow adds to the delay, in milliseconds.
const STEP: u32 = 1000;
/// EW's example of a fixed duration.
const FIRST_DELAY: u32 = 5000;
/// On Click, then EW's order.
const ADVANCES: [Option<Advance>; 3] = [None, Some(Advance::Automatic), Some(Advance::Fixed)];

/// The focus handles after the slides, by place.
#[derive(Clone, Copy)]
enum Part {
    Up,
    Down,
    Remove,
    Advance,
    All,
    Loop,
}

pub(super) struct Editor {
    entry: EntryId,
    from: Version,
    before: Song,
    song: Song,
    selected: usize,
    title: Entity<TextInput>,
    delay: Entity<TextInput>,
    lists: DropDowns<()>,
    focus: [FocusHandle; 6],
    rows: Vec<FocusHandle>,
    scroll: ScrollHandle,
    saving: bool,
    /// Opened from `poll`, which has no window to focus in.
    fresh: bool,
    watching: Vec<Subscription>,
}

impl Editor {
    fn timing(&self) -> Option<Timing> {
        self.song.sections[self.selected].format.timing
    }

    fn set_timing(&mut self, timing: Option<Timing>) {
        self.song.sections[self.selected].format.timing = timing;
    }

    fn is_video(&self) -> bool {
        deck::is_video(&self.song.sections[self.selected])
    }

    /// On Click has no delay.
    fn advance(&self) -> usize {
        let now = self.timing().map(|t| t.advance);
        ADVANCES.iter().position(|a| *a == now).unwrap_or(0)
    }

    fn typed_delay(&self, cx: &App) -> Option<u32> {
        read_place(self.delay.read(cx).text()).filter(|delay| *delay <= Timing::LONGEST)
    }
}

/// How a slide gives way, beside its name.
fn timing_text(timing: Option<Timing>) -> String {
    let Some(Timing { advance, delay }) = timing else {
        return t!(Msg::AdvanceClick).into();
    };
    let time = match delay % 1000 {
        0 => clock_text(Duration::from_millis(delay.into())),
        _ => place_text(delay),
    };
    match advance {
        Advance::Fixed => time,
        Advance::Automatic if delay == 0 => t!(Msg::AdvanceAutomatic).into(),
        Advance::Automatic => format!("{} + {time}", t!(Msg::AdvanceAutomatic)),
    }
}

impl Operator {
    /// The slides were read: the dialog opens on the next draw.
    pub(super) fn open_playlist(
        &mut self,
        entry: EntryId,
        from: Version,
        song: Song,
        cx: &mut Context<Self>,
    ) {
        if !self.show_dialog_later(Dialog::Playlist) {
            return;
        }
        let field = |text: &str, max, tab, id, name, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut input = TextInput::new(text, false, max, tab, cx)
                    .or_else(|_| TextInput::new("", false, max, tab, cx))
                    .expect("empty text is valid");
                input.set_accessible(id, name);
                input
            })
        };
        let title = t!(Msg::MenuSortTitle);
        let title = field(
            &song.title,
            MAX_TITLE,
            TITLE_TAB,
            "playlist-title",
            title,
            cx,
        );
        let delay = song.sections[0].format.timing.map_or(0, |t| t.delay);
        let delay = field(
            &place_text(delay),
            32,
            REST_TAB + 4,
            "playlist-delay",
            t!(Msg::DelayLabel),
            cx,
        );
        self.playlists.done = false;
        self.playlists.editor = Some(Editor {
            entry,
            from,
            before: song.clone(),
            song,
            selected: 0,
            watching: vec![cx.observe(&delay, |this, _, cx| this.playlist_retimed(cx))],
            title,
            delay,
            lists: DropDowns::default(),
            focus: [0, 1, 2, 3, 5, 6].map(|at| {
                let focus = cx.focus_handle().tab_index(REST_TAB + at);
                focus.tab_stop(true)
            }),
            rows: Vec::new(),
            scroll: ScrollHandle::new(),
            saving: false,
            fresh: true,
        });
    }

    pub(crate) fn close_playlist(&mut self) {
        self.playlists.editor = None;
        self.playlists.done = false;
    }

    /// Called from `render`, which has the window: a dialog that opened gets
    /// its focus, and one that was saved closes.
    pub(crate) fn finish_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.playlists.done {
            self.close_dialog(window, cx);
        }
        let Some(editor) = &mut self.playlists.editor else {
            return;
        };
        if std::mem::take(&mut editor.fresh) {
            let left = editor.delay.read(cx).focus_handle(cx);
            let spell = cx.on_blur(&left, window, |this, _, cx| this.show_delay(cx));
            editor.watching.push(spell);
            let title = editor.title.clone();
            title.update(cx, |title, cx| title.select_all(cx));
            title.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    /// The delay of the selected slide, written out.
    fn show_delay(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &self.playlists.editor else {
            return;
        };
        let text = place_text(editor.timing().map_or(0, |t| t.delay));
        if editor.delay.read(cx).text() != text {
            let field = editor.delay.clone();
            field
                .update(cx, |field, cx| field.set_text(&text, cx))
                .expect("a time is valid text");
        }
    }

    fn playlist_retimed(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.playlists.editor else {
            return;
        };
        if let (Some(delay), Some(timing)) = (editor.typed_delay(cx), editor.timing())
            && delay != timing.delay
        {
            editor.set_timing(Some(Timing { delay, ..timing }));
            self.dialog_message = None;
            cx.notify();
        }
    }

    fn step_delay(&mut self, longer: bool, cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.playlists.editor
            && let Some(timing) = editor.timing()
        {
            let delay = match longer {
                true => (timing.delay + STEP).min(Timing::LONGEST),
                false => timing.delay.saturating_sub(STEP),
            };
            editor.set_timing(Some(Timing { delay, ..timing }));
            self.show_delay(cx);
        }
    }

    fn choose_advance(&mut self, choice: usize, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.playlists.editor else {
            return;
        };
        let before = editor.timing().map_or(0, |t| t.delay);
        editor.set_timing(ADVANCES[choice].map(|advance| Timing {
            advance,
            delay: match advance {
                Advance::Fixed if before == 0 => FIRST_DELAY,
                Advance::Automatic if editor.timing().is_none() && !editor.is_video() => {
                    FIRST_DELAY
                }
                _ => before,
            },
        }));
        self.dialog_message = None;
        self.show_delay(cx);
    }

    fn select_playlist_slide(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.playlists.editor else {
            return;
        };
        editor.selected = index.min(editor.song.sections.len() - 1);
        editor.lists.open = None;
        editor.scroll.scroll_to_item(editor.selected);
        if let Some(row) = editor.rows.get(editor.selected) {
            row.focus(window, cx);
        }
        self.dialog_message = None;
        self.show_delay(cx);
        cx.notify();
    }

    fn step_playlist_slide(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(at) = self.playlists.editor.as_ref().map(|e| e.selected) {
            let to = if down { at + 1 } else { at.saturating_sub(1) };
            self.select_playlist_slide(to, window, cx);
        }
    }

    /// The buttons under the slides.
    fn arrange_playlist(&mut self, part: Part, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.playlists.editor else {
            return;
        };
        let (at, last) = (editor.selected, editor.song.sections.len() - 1);
        match part {
            Part::Up if at > 0 => {
                editor.song.sections.swap(at, at - 1);
                editor.selected -= 1;
            }
            Part::Down if at < last => {
                editor.song.sections.swap(at, at + 1);
                editor.selected += 1;
            }
            Part::Remove if last > 0 => {
                editor.song.sections.remove(at);
                editor.selected = at.min(last - 1);
            }
            _ => return,
        }
        editor.scroll.scroll_to_item(editor.selected);
        self.show_delay(cx);
    }

    /// Images and videos rarely want the same, so each kind has its own.
    fn use_timing_for_all(&mut self) {
        if let Some(editor) = &mut self.playlists.editor {
            let (timing, video) = (editor.timing(), editor.is_video());
            for section in &mut editor.song.sections {
                if deck::is_video(section) == video {
                    section.format.timing = timing;
                }
            }
        }
    }

    /// OK, and Enter in a field.
    pub(crate) fn confirm_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.playlists.editor else {
            return;
        };
        if editor.saving {
            return;
        }
        if editor.timing().is_some() && editor.typed_delay(cx).is_none() {
            editor.delay.read(cx).focus_handle(cx).focus(window, cx);
            self.dialog_message = Some(t!(Msg::PlaceBad).into());
            return;
        }
        let title = editor.title.read(cx).text().trim();
        if !title.is_empty() {
            editor.song.title = title.to_owned();
        }
        if editor.song == editor.before {
            self.close_dialog(window, cx);
            return;
        }
        editor.saving = true;
        let store = Store {
            theme: None,
            into: editor.entry,
            from: editor.from,
            want: None,
            gone: Vec::new(),
            edit: false,
        };
        self.playlists.store = Some((editor.song.clone(), store));
        self.dialog_message = None;
        self.poll(cx);
    }

    pub(super) fn playlist_not_saved(&mut self, message: String) {
        if let Some(editor) = &mut self.playlists.editor {
            editor.saving = false;
        }
        self.dialog_message = Some(message);
    }

    /// Esc and Cancel: an open drop-down first, then the dialog.
    pub(crate) fn leave_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.playlists.editor {
            Some(editor) if editor.lists.open.is_some() => editor.lists.open = None,
            _ => self.close_dialog(window, cx),
        }
    }

    fn playlist_rows(&self, editor: &Editor, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let count = editor.song.sections.len();
        let master = editor.song.master.as_ref();
        let row = |(index, section): (usize, &storage::Section)| {
            let selected = index == editor.selected;
            let slide = slides::section_slide(section, master);
            let name = slide_name(index, &slide);
            let timing = timing_text(section.format.timing);
            div()
                .id(("playlist-slide", index))
                .debug_selector(move || format!("playlist-slide-{index}"))
                .role(Role::ListItem)
                .aria_label(format!("{name}, {timing}"))
                .aria_selected(selected)
                .aria_position_in_set(index)
                .aria_size_of_set(count)
                .accessibility_id(format!("playlist-slide-{index}"))
                .track_focus(&editor.rows[index].clone().tab_stop(selected))
                .key_context("SelaControl")
                .h(px(ROW_H))
                .px_1()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .rounded(px(RADIUS))
                .cursor_pointer()
                .when(selected, |d| d.bg(rgb(SELECTED_ROW)))
                .hover(|d| d.bg(rgb(HOVER)))
                .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            this.select_playlist_slide(index, window, cx);
                        }
                    }),
                )
                .child(
                    div()
                        .w(px(18.))
                        .flex_shrink_0()
                        .text_right()
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(MUTED))
                        .child(format!("{}", index + 1)),
                )
                .child(
                    div()
                        .w(px(PICTURE.0))
                        .h(px(PICTURE.1))
                        .flex_shrink_0()
                        .overflow_hidden()
                        .rounded(px(RADIUS_SMALL))
                        .bg(rgb(BLACK))
                        .children(
                            self.thumbnail(&slide)
                                .map(|image| gpui::img(image).size_full()),
                        ),
                )
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(
                    div()
                        .debug_selector(move || format!("playlist-timing-{index}"))
                        .flex_shrink_0()
                        .pr_1()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(timing),
                )
                .into_any_element()
        };
        let sections = editor.song.sections.iter().enumerate();
        sections.map(row).collect()
    }

    fn playlist_list(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::Div {
        let (at, last) = (editor.selected, editor.song.sections.len() - 1);
        let rows = self.playlist_rows(editor, cx);
        let button =
            |part: Part, id, label: &'static str, enabled: bool, cx: &mut Context<Self>| {
                let press = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    this.arrange_playlist(part, cx)
                };
                push_button(id, label, &editor.focus[part as usize], None, press, cx)
                    .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
                    .child(label)
            };
        let up = button(Part::Up, "playlist-up", t!(Msg::ButtonUp), at > 0, cx);
        let down = button(
            Part::Down,
            "playlist-down",
            t!(Msg::ButtonDown),
            at < last,
            cx,
        );
        let remove = button(
            Part::Remove,
            "playlist-remove",
            t!(Msg::ButtonRemove),
            last > 0,
            cx,
        );
        div()
            .w(px(LIST_W))
            .flex_shrink_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .id("playlist-slides")
                    .debug_selector(|| "playlist-slides".into())
                    .role(Role::List)
                    .aria_label(t!(Msg::PlaylistSlides))
                    .accessibility_id("playlist-slides")
                    .key_context("SelaPopupMenu")
                    .on_action(cx.listener(|this, _: &MenuNext, window, cx| {
                        this.step_playlist_slide(true, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &MenuPrevious, window, cx| {
                        this.step_playlist_slide(false, window, cx);
                    }))
                    .flex_1()
                    .min_h_0()
                    .p(px(SPACE_XS))
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&editor.scroll)
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgb(FIELD_BORDER))
                    .bg(rgb(FIELD))
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(up)
                    .child(down)
                    .child(div().flex_1())
                    .child(remove),
            )
    }

    fn advance_field(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::AnyElement {
        let names = [
            t!(Msg::AdvanceClick),
            t!(Msg::AdvanceAutomatic),
            t!(Msg::AdvanceFixed),
        ];
        let at = editor.advance();
        let list = editor.lists.open.map(|()| {
            let rows = names.into_iter().enumerate().map(|(choice, label)| {
                let choose = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    this.choose_advance(choice, cx);
                    if let Some(editor) = &mut this.playlists.editor {
                        editor.lists.open = None;
                    }
                };
                let id = format!("playlist-advance-{choice}");
                drop_down_row(id, label, choice == at, choose, cx)
            });
            div().children(rows).into_any_element()
        });
        let spec = DropDown {
            id: "playlist-advance".into(),
            name: t!(Msg::AdvanceLabel),
            value: names[at].into(),
            face: None,
            width: PICK_W,
            enabled: true,
            focus: &editor.focus[Part::Advance as usize],
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, cx: &mut Context<Self>| match event {
            DropDownEvent::Step(true) => this.choose_advance((at + 1).min(2), cx),
            DropDownEvent::Step(false) => this.choose_advance(at.saturating_sub(1), cx),
            event => {
                if let Some(editor) = &mut this.playlists.editor {
                    editor.lists.handle((), event);
                }
            }
        };
        drop_down(spec, on, cx)
    }

    fn delay_field(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::AnyElement {
        if editor.timing().is_none() {
            // Its place stays, so nothing moves when a time is chosen.
            return div()
                .debug_selector(|| "playlist-no-delay".into())
                .h(px(CONTROL_H + 2.))
                .flex()
                .items_center()
                .text_color(rgb(DISABLED))
                .child("\u{2013}")
                .into_any_element();
        }
        let arrow = |longer: bool, cx: &mut Context<Self>| {
            let (id, icon, label) = match longer {
                true => ("playlist-longer", icons::CHEVRON_UP, t!(Msg::DelayLonger)),
                false => (
                    "playlist-shorter",
                    icons::CHEVRON_DOWN,
                    t!(Msg::DelayShorter),
                ),
            };
            div()
                .id(id)
                .debug_selector(|| id.into())
                .role(Role::Button)
                .aria_label(label)
                .accessibility_id(id)
                .flex_1()
                .w(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(HOVER)))
                .active(|d| d.bg(rgb(PRESSED)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.step_delay(longer, cx);
                    cx.notify();
                }))
                .child(icons::icon(icon, MUTED).size(px(12.)))
        };
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .w(px(DELAY_W))
                    .flex_shrink_0()
                    .capture_action(cx.listener(|this, _: &text_input::Up, _, cx| {
                        cx.stop_propagation();
                        this.step_delay(true, cx);
                    }))
                    .capture_action(cx.listener(|this, _: &text_input::Down, _, cx| {
                        cx.stop_propagation();
                        this.step_delay(false, cx);
                    }))
                    .child(editor.delay.clone()),
            )
            .child(
                div()
                    .h(px(CONTROL_H + 2.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgb(FIELD_BORDER))
                    .bg(rgb(FIELD))
                    .child(arrow(true, cx))
                    .child(arrow(false, cx)),
            )
            .into_any_element()
    }

    fn playlist_settings(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::Div {
        let video = editor.is_video();
        let field = |name: Msg, field: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(px(LABEL_W))
                        .flex_shrink_0()
                        .text_color(rgb(MUTED))
                        .child(t!(name)),
                )
                .child(field)
        };
        let note = match editor.timing().map(|t| t.advance) {
            None => Msg::AdvanceClickNote,
            Some(Advance::Automatic) if video => Msg::AdvanceVideoNote,
            Some(Advance::Fixed) if video => Msg::AdvanceFixedNote,
            Some(_) => Msg::AdvanceImageNote,
        };
        let small = || div().text_size(px(TEXT_SMALL)).text_color(rgb(MUTED));
        let same = deck_kinds(&editor.song, video);
        let all = (same > 1).then(|| {
            let label = t!(if video {
                Msg::PlaylistAllVideos
            } else {
                Msg::PlaylistAllImages
            });
            let press =
                |this: &mut Self, _: &mut Window, _: &mut Context<Self>| this.use_timing_for_all();
            let focus = &editor.focus[Part::All as usize];
            div()
                .flex()
                .child(push_button("playlist-all", label, focus, None, press, cx).child(label))
        });
        let flip = |this: &mut Self| {
            if let Some(editor) = &mut this.playlists.editor {
                editor.song.looping = !editor.song.looping;
            }
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(field(Msg::AdvanceLabel, self.advance_field(editor, cx)))
            .child(field(Msg::DelayLabel, self.delay_field(editor, cx)))
            .child(small().child(t!(note)))
            .children(all)
            .child(div().flex_1())
            .child(div().flex().ml(px(-SPACE_S)).child(check_button(
                "playlist-loop",
                t!(Msg::PlaylistLoop),
                editor.song.looping,
                &editor.focus[Part::Loop as usize],
                flip,
                cx,
            )))
            .child(small().child(t!(Msg::PlaylistNote)))
    }

    pub(crate) fn playlist_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.dialog != Some(Dialog::Playlist) {
            return None;
        }
        let editor = self.playlists.editor.as_mut()?;
        while editor.rows.len() < editor.song.sections.len() {
            editor.rows.push(cx.focus_handle().tab_index(ROW_TAB));
        }
        let editor = self.playlists.editor.as_ref()?;
        let heading = t!(Msg::PlaylistHeading);
        let panel = dialog_surface()
            .id("playlist-dialog")
            .debug_selector(|| "playlist-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading)
            .aria_description(t!(Msg::PlaylistNote))
            .accessibility_id("playlist-dialog")
            .w(px(640.))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            // The fields keep Enter to themselves; here it means OK.
            .capture_action(cx.listener(|this, _: &text_input::Enter, window, cx| {
                cx.stop_propagation();
                this.confirm_playlist(window, cx);
                cx.notify();
            }))
            .child(dialog_title(heading))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(rgb(MUTED))
                            .child(t!(Msg::MenuSortTitle)),
                    )
                    .child(div().flex_1().min_w_0().child(editor.title.clone())),
            )
            .child(
                div()
                    .flex()
                    .min_h_0()
                    .h(px(LIST_H))
                    .gap(px(SPACE_L))
                    .child(self.playlist_list(editor, cx))
                    .child(self.playlist_settings(editor, cx)),
            )
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("playlist-message")
                    .debug_selector(|| "playlist-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("playlist-message")
                    .flex_shrink_0()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(ERROR))
                    .child(message)
            }))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .justify_end()
                    .gap_2()
                    .child(self.dialog_button(
                        Control::DialogConfirm,
                        "dialog-confirm",
                        t!(Msg::ButtonOk),
                        Look::Primary,
                        cx,
                    ))
                    .child(self.dialog_button(
                        Control::DialogCancel,
                        "dialog-cancel",
                        t!(Msg::ButtonCancel),
                        Look::Secondary,
                        cx,
                    )),
            )
            .into_any_element();
        Some(self.modal("playlist-backdrop", panel, cx))
    }
}

/// How many slides are videos, or are not.
fn deck_kinds(song: &Song, video: bool) -> usize {
    let sections = song.sections.iter();
    sections.filter(|s| deck::is_video(s) == video).count()
}
