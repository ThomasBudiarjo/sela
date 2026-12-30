//! Edit Item… for Bible verses (M1-09d): their words, for one item of the
//! Schedule. EasyWorship opens its Schedule Editor on the slides. Here each
//! verse is changed on its own, so the numbers, the reference and the division
//! into slides stay right.
use super::controls::{Look, dialog_surface, dialog_title};
use super::*;
use gpui::{UniformListScrollHandle, uniform_list};
use sela::scripture::{Snapshot, model::MAX_SNAPSHOT_VERSE_BYTES, passage};
use std::ops::Range;

const LIST_TAB: isize = DIALOG_TAB_INDEX - 2;
const LIST_W: f32 = 220.;
const AREA_H: f32 = 236.;
const VERSE_H: f32 = 26.;
/// Letters on a line of the field, which does not wrap by itself.
const FIELD_CHARS: usize = 54;

pub(crate) struct VerseEditor {
    entry: EntryId,
    before: Arc<Snapshot>,
    /// The words as they are now, without line ends.
    texts: Vec<String>,
    selected: usize,
    field: Entity<TextInput>,
    list: FocusHandle,
    scroll: UniformListScrollHandle,
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Broken into lines for the field. The slides break by themselves.
fn for_field(text: &str) -> String {
    let (mut out, mut length) = (String::new(), 0);
    for word in text.split_whitespace() {
        let letters = word.chars().count();
        if length > 0 && length + 1 + letters > FIELD_CHARS {
            out.push('\n');
            length = 0;
        } else if length > 0 {
            out.push(' ');
            length += 1;
        }
        out.push_str(word);
        length += letters;
    }
    out
}

impl VerseEditor {
    /// Takes over what was typed.
    fn keep_typed(&mut self, cx: &App) {
        self.texts[self.selected] = one_line(self.field.read(cx).text());
    }

    /// The verses with their new words; `None` when nothing changed. A verse
    /// that did not keeps its text to the letter.
    fn changed(&self) -> Option<Snapshot> {
        let mut after = (*self.before).clone();
        for ((_, text), new) in after.verses.iter_mut().zip(&self.texts) {
            if one_line(text) != *new {
                text.clone_from(new);
            }
        }
        (after != *self.before).then_some(after)
    }
}

impl Operator {
    pub(crate) fn open_verses(&mut self, id: EntryId, window: &mut Window, cx: &mut Context<Self>) {
        let verses = self.schedule.get(id).and_then(|e| e.scripture.clone());
        let Some(before) = verses else {
            return;
        };
        let field = cx.new(|cx| {
            let mut input = TextInput::new("", true, MAX_SNAPSHOT_VERSE_BYTES, LIST_TAB + 1, cx)
                .expect("empty text is valid");
            input.set_accessible("item-verse-text", t!(Msg::ItemVerseText));
            input
        });
        self.open_dialog(Dialog::EditVerses, window, cx);
        self.item_edits.verses = Some(VerseEditor {
            entry: id,
            texts: before.verses.iter().map(|(_, t)| one_line(t)).collect(),
            before,
            selected: 0,
            list: cx.focus_handle().tab_index(LIST_TAB).tab_stop(true),
            scroll: UniformListScrollHandle::new(),
            field: field.clone(),
        });
        self.show_verse(0, cx);
        field.read(cx).focus_handle(cx).focus(window, cx);
    }

    fn show_verse(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.item_edits.verses else {
            return;
        };
        editor.selected = index.min(editor.texts.len() - 1);
        let at = editor.selected;
        editor
            .scroll
            .scroll_to_item(at, gpui::ScrollStrategy::Nearest);
        let text = for_field(&editor.texts[at]);
        editor.field.update(cx, |field, cx| {
            // It was in a snapshot, so it is not too long.
            let _ = field.set_text(&text, cx);
        });
        cx.notify();
    }

    fn select_verse(&mut self, index: usize, cx: &mut Context<Self>) {
        self.dialog_message = None;
        if let Some(editor) = &mut self.item_edits.verses {
            editor.keep_typed(cx);
            self.show_verse(index, cx);
        }
    }

    fn step_verse(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(at) = self.item_edits.verses.as_ref().map(|e| e.selected) {
            self.select_verse(if down { at + 1 } else { at.saturating_sub(1) }, cx);
        }
    }

    /// OK. Live keeps what it has until the next Go Live.
    pub(crate) fn confirm_verses(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.item_edits.verses else {
            return;
        };
        editor.keep_typed(cx);
        if let Some(empty) = editor.texts.iter().position(String::is_empty) {
            let field = editor.field.read(cx).focus_handle(cx);
            self.show_verse(empty, cx);
            field.focus(window, cx);
            self.dialog_message = Some(t!(Msg::ItemVerseEmpty).into());
            return;
        }
        let (id, after) = (editor.entry, editor.changed());
        self.close_dialog(window, cx);
        if let Some(after) = after {
            self.verses_edited(id, after);
        }
    }

    fn verses_edited(&mut self, id: EntryId, after: Snapshot) {
        let info = after.info();
        let installed = self.scripture.inventory_of(&after.translation);
        let inventory = installed.unwrap_or_else(|| Arc::new(after.inventory()));
        let ids: Vec<_> = after.verses.iter().map(|(id, _)| *id).collect();
        let reference = passage::label(&ids, &inventory, info.book_language());
        // They are not the translation's own words any more, and the operator
        // can see that. The audience has the reference alone, as in EW.
        let title = t!(Msg::ItemVersesTitle, reference = reference, id = info.id);
        let after = Arc::new(after);
        if !self.schedule.set_scripture(id, after.clone(), title) {
            return;
        }
        self.reread_verses(id);
        if self.selected_entry == Some(id) {
            let shown = self.preview.as_ref().filter(|item| item.entry == Some(id));
            let at = shown.and_then(|item| item.verses.get(self.preview_slide).copied());
            self.preview_snapshot(id, after);
            self.preview_slide = self.preview.as_ref().map_or(0, |item| item.slide_of(at));
        }
    }

    fn verse_rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let Some(editor) = &self.item_edits.verses else {
            return Vec::new();
        };
        let row = |index: usize| {
            let (verse, _) = editor.before.verses[index];
            let selected = index == editor.selected;
            let number = format!("{}:{}", verse.chapter, verse.verse);
            let text = editor.texts[index].clone();
            div()
                .id(("item-verse", index))
                .debug_selector(move || format!("item-verse-{index}"))
                .role(Role::ListItem)
                .aria_label(format!("{number} {text}"))
                .aria_selected(selected)
                .aria_position_in_set(index)
                .aria_size_of_set(editor.texts.len())
                .accessibility_id(format!("item-verse-{index}"))
                .h(px(VERSE_H))
                .w_full()
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(HOVER)))
                .when(selected, |d| d.bg(rgb(SELECTED_ROW)))
                // A click means to change it; the arrow keys stay in the list.
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_verse(index, cx);
                    if let Some(editor) = &this.item_edits.verses {
                        editor.field.read(cx).focus_handle(cx).focus(window, cx);
                    }
                }))
                .child(
                    div()
                        .flex_shrink_0()
                        .min_w(px(40.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(number),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(MUTED))
                        .child(text),
                )
                .into_any_element()
        };
        range.map(row).collect()
    }

    pub(crate) fn verses_overlay(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let editor = self.item_edits.verses.as_ref()?;
        let heading = t!(Msg::ItemVersesHeading);
        let list = div()
            .id("item-verses")
            .debug_selector(|| "item-verses".into())
            .role(Role::List)
            .aria_label(t!(Msg::OptionsVerseWords))
            .accessibility_id("item-verses")
            .track_focus(&editor.list)
            .key_context("SelaPopupMenu")
            .on_action(cx.listener(|this, _: &MenuNext, _, cx| this.step_verse(true, cx)))
            .on_action(cx.listener(|this, _: &MenuPrevious, _, cx| this.step_verse(false, cx)))
            .w(px(LIST_W))
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(rgb(FIELD_BORDER))
            .focus_visible(|d| d.border_color(rgb(ACCENT)))
            .bg(rgb(FIELD))
            .child(
                uniform_list(
                    "item-verse-rows",
                    editor.texts.len(),
                    cx.processor(|this, range: Range<usize>, _, cx| this.verse_rows(range, cx)),
                )
                .size_full()
                .track_scroll(&editor.scroll),
            );
        let dialog = dialog_surface()
            .id("item-verses-dialog")
            .debug_selector(|| "item-verses-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading)
            .aria_description(t!(Msg::ItemVersesHint))
            .accessibility_id("item-verses-dialog")
            .w(px(680.))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            .child(dialog_title(heading))
            .child(
                div()
                    .h(px(AREA_H))
                    .min_h_0()
                    .flex()
                    .gap(px(SPACE_M))
                    .child(list)
                    .child(div().flex_1().min_w_0().child(editor.field.clone())),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::ItemVersesHint)),
            )
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("item-verses-message")
                    .debug_selector(|| "item-verses-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("item-verses-message")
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
        Some(self.modal("item-verses-backdrop", dialog, cx))
    }
}
