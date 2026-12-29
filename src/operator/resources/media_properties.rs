//! Titles and settings of images and videos (M2-06, EW8-OBS-103): what the
//! library holds of them, and the Properties dialog, with the picture at the
//! left and the settings at the right, as in EasyWorship's manual. Its picture
//! stands still, so there is no Mark In and Mark Out (PP-MED-08): it shows where
//! the last changed end of the part is instead.
use super::*;
use crate::{
    operator::controls::{
        DropDown, DropDownEvent, DropDowns, Look, check_button, dialog_surface, dialog_title,
        drop_down, drop_down_row, push_button,
    },
    operator::{
        slider::{Slider, SliderEvent},
        video::moved,
    },
    song_library::MediaTitles,
    text_input,
    ui::icons,
};
use sela::{
    background::{Aspect, Fill},
    media::probe,
    playback::{Clip, place_text, read_place},
    storage::{Command, MAX_MEDIA_TITLE_CHARS, MediaBook, MediaProperties, Reply},
    videos,
};
use std::collections::VecDeque;

/// The fields in the order they are drawn; the volume has its own place
/// (`Control::MediaVolume`) between Aspect Ratio and Mute.
const TITLE_TAB: isize = DIALOG_TAB_INDEX - 8;
const PICTURE_W: f32 = 224.;
const PICTURE_H: f32 = 126.;
const LABEL_W: f32 = 104.;
const PLACE_W: f32 = 100.;
/// What an arrow adds to a position, in milliseconds.
const PLACE_STEP: u32 = 1000;
/// How far before the end of the part its last picture is looked for.
const LAST_PICTURE: u32 = 50;
const PICK_W: f32 = 200.;
/// Auto, then EW's order.
const ASPECTS: [Option<Aspect>; 4] = [
    None,
    Some(Aspect::Stretch),
    Some(Aspect::Maintain),
    Some(Aspect::Zoom),
];
const REPEATING: [Option<bool>; 3] = [None, Some(true), Some(false)];

/// What a storage request about the files was for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MediaJob {
    Load,
    Saved(MediaFile),
    Forgotten,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Repeating,
    Aspect,
}

struct Editor {
    file: MediaFile,
    title: Entity<TextInput>,
    /// The rest as chosen; its title is not used.
    chosen: MediaProperties,
    lists: DropDowns<Pick>,
    /// Repeating, Aspect Ratio, Reset and Mute.
    focus: [FocusHandle; 4],
    /// Start and End Position, of a video. An empty one is that end of it.
    places: Option<[Entity<TextInput>; 2]>,
    /// Of the file, in milliseconds, once it was looked up.
    length: Option<u32>,
    /// The place of the picture.
    moment: u32,
    volume_track: gpui::ScrollHandle,
    _watching: Vec<Subscription>,
    _measuring: Option<Task<()>>,
}

pub(crate) struct MediaDetails {
    /// `None` until the library has answered.
    book: Option<Arc<MediaBook>>,
    asked: bool,
    changes: VecDeque<(Command, MediaJob)>,
    editor: Option<Editor>,
    /// Saved; the dialog can close.
    done: Option<MediaFile>,
}

impl MediaDetails {
    pub(crate) fn new(cx: &mut App) -> Self {
        cx.set_global(MediaTitles::default());
        Self {
            book: None,
            asked: false,
            changes: VecDeque::new(),
            editor: None,
            done: None,
        }
    }

    pub(crate) fn book(&self) -> Option<&Arc<MediaBook>> {
        self.book.as_ref()
    }

    pub(crate) fn close(&mut self) {
        self.editor = None;
    }

    /// The file is gone, and what the library knew of it follows.
    pub(crate) fn forget(&mut self, file: &MediaFile) {
        let command = Command::ForgetMedia(file.clone());
        self.changes.push_back((command, MediaJob::Forgotten));
    }
}

impl Editor {
    /// The part as typed, or why it is none and which of its ends to blame.
    fn part(&self, cx: &App) -> Result<Clip, (Msg, usize)> {
        let mut clip = self.chosen.clip;
        let Some(places) = &self.places else {
            return Ok(clip);
        };
        let place = |at: usize| match places[at].read(cx).text().trim() {
            "" => Ok(None),
            text => read_place(text).map(Some).ok_or((Msg::PlaceBad, at)),
        };
        clip.start = place(0)?.unwrap_or(0);
        clip.end = place(1)?.filter(|end| self.length.is_none_or(|length| *end < length));
        let end = clip.end.or(self.length);
        if end.is_some_and(|end| end < clip.start.saturating_add(Clip::SHORTEST)) {
            return Err((Msg::PartTooShort, usize::from(clip.end.is_some())));
        }
        Ok(clip)
    }

    /// The choices of a drop-down and the place of the current one.
    fn choices(&self, pick: Pick) -> (Vec<SharedString>, usize) {
        let auto = |value: Msg| t!(Msg::PropertyAuto, value = t!(value)).into();
        let (choices, at) = match pick {
            Pick::Repeating => (
                REPEATING
                    .map(|choice| match choice {
                        None => auto(Msg::RepeatingOff),
                        Some(true) => t!(Msg::RepeatingOn).into(),
                        Some(false) => t!(Msg::RepeatingOff).into(),
                    })
                    .to_vec(),
                REPEATING.iter().position(|&r| r == self.chosen.repeating),
            ),
            Pick::Aspect => (
                ASPECTS
                    .map(|choice| match choice {
                        None => auto(Msg::AspectMaintain),
                        Some(Aspect::Stretch) => t!(Msg::AspectStretch).into(),
                        Some(Aspect::Maintain) => t!(Msg::AspectMaintain).into(),
                        Some(Aspect::Zoom) => t!(Msg::AspectZoom).into(),
                    })
                    .to_vec(),
                ASPECTS.iter().position(|&a| a == self.chosen.aspect),
            ),
        };
        (choices, at.unwrap_or(0))
    }

    fn choose(&mut self, pick: Pick, choice: usize) {
        match pick {
            Pick::Repeating => self.chosen.repeating = REPEATING[choice],
            Pick::Aspect => self.chosen.aspect = ASPECTS[choice],
        }
    }
}

impl Operator {
    /// What Sela calls a file.
    pub(crate) fn media_title<'a>(&'a self, file: &'a MediaFile) -> &'a str {
        match &self.media_details.book {
            Some(book) => book.title(file),
            None => file.title(),
        }
    }

    /// The next storage request: a change, else the first look.
    pub(crate) fn take_media_job(&mut self) -> Option<(Command, Request)> {
        let state = &mut self.media_details;
        let (command, job) = match state.changes.pop_front() {
            Some(change) => change,
            None if !std::mem::replace(&mut state.asked, true) => {
                (Command::MediaBook, MediaJob::Load)
            }
            None => return None,
        };
        Some((command, Request::MediaBook(job)))
    }

    pub(crate) fn media_book_replied(
        &mut self,
        job: MediaJob,
        reply: Result<Reply, storage::Error>,
        cx: &mut Context<Self>,
    ) {
        match (reply, &job) {
            (Ok(Reply::MediaBook(book)), _) => self.set_media_book(book, cx),
            (Ok(_), _) => return,
            (Err(error), MediaJob::Saved(_)) if self.media_details.editor.is_some() => {
                let error = storage_message(error);
                self.dialog_message = Some(t!(Msg::PropertiesFailed, error = error));
                return;
            }
            (Err(error), _) => {
                self.library_error = Some(storage_message(error));
                // Files without their titles are better than none.
                if job == MediaJob::Load {
                    self.set_media_book(MediaBook::default(), cx);
                }
            }
        }
        match job {
            MediaJob::Load => {}
            MediaJob::Saved(file) => self.media_details.done = Some(file),
            MediaJob::Forgotten => self.collections.media_changed(),
        }
    }

    fn set_media_book(&mut self, book: MediaBook, cx: &mut Context<Self>) {
        let book = Arc::new(book);
        cx.set_global(MediaTitles(book.clone()));
        self.media_details.book = Some(book);
        self.list_media();
        self.ask_media();
    }

    // -----------------------------------------------------------------------
    // The dialog

    /// Edit Video Properties… or Edit Image Properties… in a tile's menu.
    pub(crate) fn edit_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(file), Some(book)) = (self.selected_media(), &self.media_details.book) else {
            return;
        };
        if self.dialog.is_some() || self.worker.is_none() {
            return;
        }
        let chosen = book.get(&file);
        let title = cx.new(|cx| {
            // Room to type past the limit, so it can be named.
            let bytes = 2 * MAX_MEDIA_TITLE_CHARS * char::MAX.len_utf8();
            let mut input = TextInput::new(chosen.title_of(&file), false, bytes, TITLE_TAB, cx)
                .or_else(|_| TextInput::new("", false, bytes, TITLE_TAB, cx))
                .expect("empty text is valid");
            input.set_accessible("media-title", t!(Msg::MenuSortTitle));
            input.select_all(cx);
            input
        });
        self.open_dialog(Dialog::MediaProperties, window, cx);
        title.read(cx).focus_handle(cx).focus(window, cx);
        let places = matches!(file, MediaFile::Video(_)).then(|| {
            let end = chosen.clip.end.map(place_text).unwrap_or_default();
            [
                (
                    "media-start",
                    Msg::StartPosition,
                    place_text(chosen.clip.start),
                ),
                ("media-end", Msg::EndPosition, end),
            ]
            .map(|(id, name, text)| {
                cx.new(|cx| {
                    let tab = TITLE_TAB + if id == "media-start" { 1 } else { 2 };
                    let mut field =
                        TextInput::new(&text, false, 32, tab, cx).expect("a time is valid text");
                    field.set_accessible(id, t!(name));
                    field
                })
            })
        });
        self.media_details.editor = Some(Editor {
            title,
            lists: DropDowns::default(),
            focus: [4, 5, 3, 7].map(|at| {
                let focus = cx.focus_handle().tab_index(TITLE_TAB + at);
                focus.tab_stop(true)
            }),
            _watching: places
                .iter()
                .flat_map(|[start, end]| [(0, start), (1, end)])
                .flat_map(|(at, field)| {
                    let focus = field.read(cx).focus_handle(cx);
                    [
                        cx.observe(field, move |this, _, cx| this.media_retimed(at, cx)),
                        cx.on_blur(&focus, window, move |this, _, cx| this.spell_place(at, cx)),
                    ]
                })
                .collect(),
            _measuring: places.is_some().then(|| self.measure_media(&file, cx)),
            places,
            length: None,
            moment: chosen.clip.start,
            volume_track: gpui::ScrollHandle::new(),
            file,
            chosen,
        });
    }

    /// Asks how long the video is, for its End Position.
    fn measure_media(&self, file: &MediaFile, cx: &mut Context<Self>) -> Task<()> {
        let of = self.profile.as_ref().zip(self.media_tools());
        let of = of.map(|(profile, tools)| (tools.ffprobe, videos::path(profile, file.name())));
        let probed = cx.background_executor().spawn(async move {
            let (ffprobe, path) = of?;
            let info = probe::probe(&ffprobe, &path, videos::IMPORT_PROBE_TIMEOUT);
            info.ok()?.duration
        });
        cx.spawn(async move |this, cx| {
            let Some(length) = probed.await else { return };
            let _ = this.update(cx, |this, cx| {
                let Some(editor) = &mut this.media_details.editor else {
                    return;
                };
                // As exact as it can be written.
                let length = u32::try_from(length.as_millis()).unwrap_or(u32::MAX) / 10 * 10;
                editor.length = Some(length);
                if let Some([_, end]) = &editor.places
                    && end.read(cx).text().is_empty()
                {
                    end.update(cx, |end, cx| end.set_text(&place_text(length), cx))
                        .expect("a time is valid text");
                }
                cx.notify();
            });
        })
    }

    /// A position was typed: the picture goes there.
    fn media_retimed(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.media_details.editor else {
            return;
        };
        let Ok(clip) = editor.part(cx) else { return };
        if clip != editor.chosen.clip {
            editor.chosen.clip = clip;
            editor.moment = match clip.end {
                Some(end) if at == 1 => end - LAST_PICTURE,
                _ => clip.start,
            };
            self.dialog_message = None;
            cx.notify();
        }
    }

    /// A position that was left is written out: "5" becomes "00:00:05.00", and
    /// an empty one the end of the video it stands for.
    fn spell_place(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(Editor {
            places: Some(places),
            length,
            ..
        }) = &self.media_details.editor
        else {
            return;
        };
        let field = places[at].clone();
        let place = match field.read(cx).text().trim() {
            "" if at == 0 => Some(0),
            "" => *length,
            text => read_place(text),
        };
        if let Some(text) = place.map(place_text)
            && field.read(cx).text() != text
        {
            field
                .update(cx, |field, cx| field.set_text(&text, cx))
                .expect("a time is valid text");
        }
    }

    /// The arrows of a position, and Up and Down in it.
    fn step_place(&mut self, at: usize, later: bool, cx: &mut Context<Self>) {
        let Some(Editor {
            places: Some(places),
            length,
            ..
        }) = &self.media_details.editor
        else {
            return;
        };
        let read = |at: usize| read_place(places[at].read(cx).text());
        let (start, end) = (read(0).unwrap_or(0), read(1).or(*length));
        let now = if at == 0 { start } else { end.unwrap_or(start) };
        let to = if later {
            now.saturating_add(PLACE_STEP)
        } else {
            now.saturating_sub(PLACE_STEP)
        };
        let to = if at == 0 {
            let last = end.map(|end| end.saturating_sub(Clip::SHORTEST));
            to.min(last.unwrap_or(u32::MAX))
        } else {
            to.min(length.unwrap_or(u32::MAX))
                .max(start.saturating_add(Clip::SHORTEST))
        };
        places[at]
            .clone()
            .update(cx, |field, cx| field.set_text(&place_text(to), cx))
            .expect("a time is valid text");
    }

    fn reset_places(&mut self, cx: &mut Context<Self>) {
        let Some(Editor {
            places: Some([start, end]),
            length,
            ..
        }) = &self.media_details.editor
        else {
            return;
        };
        let (start, end) = (start.clone(), end.clone());
        let whole = length.map(place_text).unwrap_or_default();
        for (field, text) in [(end, whole), (start, place_text(0))] {
            field
                .update(cx, |field, cx| field.set_text(&text, cx))
                .expect("a time is valid text");
        }
    }

    fn change_media_volume(&mut self, event: SliderEvent, _: &mut Context<Self>) {
        if let Some(editor) = &mut self.media_details.editor
            && let Some(level) = moved(editor.chosen.clip.level, event)
        {
            editor.chosen.clip.level = level;
        }
    }

    /// OK, and Enter in the title.
    pub(crate) fn confirm_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.media_details.editor else {
            return;
        };
        let saving = matches!(&self.request, Some(Request::MediaBook(MediaJob::Saved(_))));
        if saving || !self.media_details.changes.is_empty() {
            return;
        }
        let title = editor.title.read(cx).text().trim().to_owned();
        if title.chars().count() > MAX_MEDIA_TITLE_CHARS {
            let max = MAX_MEDIA_TITLE_CHARS;
            editor.title.read(cx).focus_handle(cx).focus(window, cx);
            self.dialog_message = Some(t!(Msg::ProfileNameTooLong, max = max));
            return;
        }
        let clip = match editor.part(cx) {
            Ok(clip) => clip,
            Err((message, at)) => {
                if let Some(places) = &editor.places {
                    places[at].read(cx).focus_handle(cx).focus(window, cx);
                }
                self.dialog_message = Some(t!(message).into());
                return;
            }
        };
        let file = editor.file.clone();
        let to = MediaProperties {
            clip,
            // An empty one, or the file's own, follows the file.
            title: if title == file.title() {
                String::new()
            } else {
                title
            },
            ..editor.chosen.clone()
        };
        self.dialog_message = None;
        let change = (Command::SaveMedia(file.clone(), to), MediaJob::Saved(file));
        self.media_details.changes.push_back(change);
        self.poll(cx);
    }

    /// Closes the dialog once the library has the change. Preview shows the
    /// file as it is now; Live and the Schedule keep theirs. Called from
    /// `render`, which has the window.
    pub(crate) fn finish_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.media_details.done.take() else {
            return;
        };
        if self.dialog == Some(Dialog::MediaProperties) {
            self.close_dialog(window, cx);
        }
        if self.selected_media().as_ref() == Some(&file) {
            self.want_media(file, MediaUse::Preview);
            self.focus_selected_tile(window, cx);
        }
    }

    /// Esc and Cancel: an open drop-down first, then the dialog.
    pub(crate) fn leave_media(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.media_details.editor {
            Some(editor) if editor.lists.open.is_some() => editor.lists.open = None,
            _ => self.close_dialog(window, cx),
        }
    }

    /// The file of the dialog as it would be shown, once Preview has it.
    pub(crate) fn edited_media(&self) -> Option<Slide> {
        let editor = self.media_details.editor.as_ref()?;
        let mut slide = self.preview.as_ref()?.slides.first()?.clone();
        let background = slide.background.as_mut()?;
        let shown = match background::plan(Some(background)) {
            Plan::Image(image, _) => MediaFile::Image(image.name.clone()),
            Plan::Video(video, ..) => MediaFile::Video(video.name.clone()),
            Plan::Color(_) => return None,
        };
        background.aspect = editor.chosen.aspect.unwrap_or(Aspect::Maintain);
        if let Fill::Video { clip, .. } = &mut background.fill {
            clip.start = editor.moment;
        }
        (shown == editor.file).then_some(slide)
    }

    fn property(
        &self,
        editor: &Editor,
        pick: Pick,
        id: &'static str,
        name: Msg,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let (choices, at) = editor.choices(pick);
        let count = choices.len();
        let value = choices[at].clone();
        let list = (editor.lists.open == Some(pick)).then(|| {
            let rows = choices.into_iter().enumerate().map(|(choice, label)| {
                let choose = move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                    if let Some(editor) = &mut this.media_details.editor {
                        editor.choose(pick, choice);
                        editor.lists.open = None;
                    }
                };
                drop_down_row(format!("{id}-{choice}"), label, choice == at, choose, cx)
            });
            div().children(rows).into_any_element()
        });
        let spec = DropDown {
            id: id.into(),
            name: t!(name),
            value,
            face: None,
            width: PICK_W,
            enabled: true,
            focus: &editor.focus[pick as usize],
            list,
        };
        let on = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| {
            let Some(editor) = &mut this.media_details.editor else {
                return;
            };
            match event {
                DropDownEvent::Step(true) => editor.choose(pick, (at + 1).min(count - 1)),
                DropDownEvent::Step(false) => editor.choose(pick, at.saturating_sub(1)),
                event => editor.lists.handle(pick, event),
            }
        };
        property_row(name, drop_down(spec, on, cx))
    }

    /// A position with its arrows, which the keyboard has as Up and Down.
    fn place_row(
        &self,
        editor: &Editor,
        at: usize,
        name: Msg,
        ids: [&'static str; 2],
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let field = editor.places.as_ref()?[at].clone();
        let arrow = |later: bool, cx: &mut Context<Self>| {
            let id = ids[usize::from(!later)];
            let (icon, label) = match later {
                true => (icons::CHEVRON_UP, t!(Msg::PlaceLater)),
                false => (icons::CHEVRON_DOWN, t!(Msg::PlaceEarlier)),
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
                    this.step_place(at, later, cx);
                    cx.notify();
                }))
                .child(icons::icon(icon, MUTED).size(px(12.)))
        };
        let arrows = div()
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
            .child(arrow(false, cx));
        let reset = (at == 0).then(|| {
            let label = t!(Msg::PlaceReset);
            let press =
                |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| this.reset_places(cx);
            push_button("media-reset", label, &editor.focus[2], None, press, cx).child(label)
        });
        let row = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .w(px(PLACE_W))
                    .flex_shrink_0()
                    .capture_action(cx.listener(move |this, _: &text_input::Up, _, cx| {
                        cx.stop_propagation();
                        this.step_place(at, true, cx);
                    }))
                    .capture_action(cx.listener(move |this, _: &text_input::Down, _, cx| {
                        cx.stop_propagation();
                        this.step_place(at, false, cx);
                    }))
                    .child(field),
            )
            .child(arrows)
            .child(div().flex_1())
            .children(reset);
        Some(property_row(name, row.into_any_element()))
    }

    fn media_volume(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::Div {
        let level = editor.chosen.clip.level;
        let text = format!("{}%", level.percent);
        let slider = Slider {
            control: Control::MediaVolume,
            id: "media-volume",
            name: t!(Msg::OutputVolume),
            value: f32::from(level.percent) / 100.,
            text: text.clone(),
            fill: if level.muted { DISABLED } else { ACCENT },
            track: &editor.volume_track,
        };
        let flip = |this: &mut Self| {
            if let Some(editor) = &mut this.media_details.editor {
                let level = &mut editor.chosen.clip.level;
                level.muted = !level.muted;
            }
        };
        let label = t!(Msg::OutputMute);
        let row = div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                self.slider(slider, Self::change_media_volume, cx)
                    .flex_1()
                    .ml(px(-4.)),
            )
            .child(
                div()
                    .w(px(38.))
                    .flex_shrink_0()
                    .text_right()
                    .when(level.muted, |d| d.text_color(rgb(DISABLED)))
                    .child(text),
            )
            .child(check_button(
                "media-mute",
                label,
                level.muted,
                &editor.focus[3],
                flip,
                cx,
            ));
        property_row(Msg::OutputVolume, row.into_any_element())
    }

    pub(crate) fn media_overlay(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.dialog != Some(Dialog::MediaProperties) {
            return None;
        }
        let editor = self.media_details.editor.as_ref()?;
        let video = matches!(editor.file, MediaFile::Video(_));
        let heading = t!(if video {
            Msg::VideoProperties
        } else {
            Msg::ImageProperties
        });
        let picture = self.edited_media().and_then(|slide| self.thumbnail(&slide));
        let small = || div().text_size(px(TEXT_SMALL)).text_color(rgb(MUTED));
        let picture = div()
            .w(px(PICTURE_W))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "media-properties-picture".into())
                    .h(px(PICTURE_H))
                    .overflow_hidden()
                    .bg(rgb(BLACK))
                    .children(picture.map(|image| gpui::img(image).size_full())),
            )
            .child(small().truncate().child(editor.file.name().to_owned()));
        let settings = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(property_row(
                Msg::MenuSortTitle,
                editor.title.clone().into_any_element(),
            ))
            .children(self.place_row(
                editor,
                0,
                Msg::StartPosition,
                ["media-start-later", "media-start-earlier"],
                cx,
            ))
            .children(self.place_row(
                editor,
                1,
                Msg::EndPosition,
                ["media-end-later", "media-end-earlier"],
                cx,
            ))
            .when(video, |d| {
                let name = Msg::RepeatingLabel;
                d.child(self.property(editor, Pick::Repeating, "media-repeating", name, cx))
            })
            .child(self.property(
                editor,
                Pick::Aspect,
                "media-aspect",
                Msg::AspectRatioLabel,
                cx,
            ))
            .when(video, |d| d.child(self.media_volume(editor, cx)))
            .child(small().child(t!(Msg::PropertiesNote)));
        let panel = dialog_surface()
            .id("media-properties")
            .debug_selector(|| "media-properties".into())
            .role(Role::Dialog)
            .aria_label(heading)
            .aria_description(t!(Msg::PropertiesNote))
            .accessibility_id("media-properties")
            .w(px(620.))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            // The title keeps Enter to itself; here it means OK.
            .capture_action(cx.listener(|this, _: &text_input::Enter, window, cx| {
                cx.stop_propagation();
                this.confirm_media(window, cx);
                cx.notify();
            }))
            .child(dialog_title(heading))
            .child(
                div()
                    .id("media-properties-body")
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .gap(px(SPACE_L))
                    .child(picture)
                    .child(settings),
            )
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("media-properties-message")
                    .debug_selector(|| "media-properties-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("media-properties-message")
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
        Some(self.modal("media-properties-backdrop", panel, cx))
    }
}

fn property_row(name: Msg, field: gpui::AnyElement) -> gpui::Div {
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
        .child(div().flex_1().min_w_0().child(field))
}
