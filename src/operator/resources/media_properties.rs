//! Titles and settings of images and videos (M2-06, EW8-OBS-103): what the
//! library holds of them, and the Properties dialog, with the picture at the
//! left and the settings at the right, as in EasyWorship's manual.
use super::*;
use crate::{
    operator::controls::{
        DropDown, DropDownEvent, DropDowns, Look, dialog_surface, dialog_title, drop_down,
        drop_down_row,
    },
    song_library::MediaTitles,
    text_input,
};
use sela::{
    background::Aspect,
    storage::{Command, MAX_MEDIA_TITLE_CHARS, MediaBook, MediaProperties, Reply},
};
use std::collections::VecDeque;

const TITLE_TAB: isize = DIALOG_TAB_INDEX - 3;
const PICTURE_W: f32 = 224.;
const PICTURE_H: f32 = 126.;
const LABEL_W: f32 = 96.;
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
    /// Repeating and Aspect Ratio.
    focus: [FocusHandle; 2],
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
        self.media_details.editor = Some(Editor {
            file,
            title,
            chosen,
            lists: DropDowns::default(),
            focus: [1, 2].map(|at| cx.focus_handle().tab_index(TITLE_TAB + at).tab_stop(true)),
        });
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
        let file = editor.file.clone();
        let to = MediaProperties {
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
            .child(div().flex().gap(px(SPACE_L)).child(picture).child(settings))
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
