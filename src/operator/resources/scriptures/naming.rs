//! Short Name… in the right-click menu of an imported translation: what stands
//! beside its verses, "Yohanes 3:16 (TB)". A file often calls itself otherwise.
use super::super::super::controls::{Look, dialog_surface, dialog_title, menu_surface};
use super::*;
use gpui::{Bounds, anchored, deferred};
use sela::scripture::model::{MAX_ID, valid_id};
use std::{cell::RefCell, rc::Rc};

/// The menu and the dialog.
#[derive(Default)]
pub(crate) struct Naming {
    /// The translation it is about, and where it is.
    pub(crate) menu: Option<(String, Point<Pixels>)>,
    field: Option<(String, Entity<TextInput>)>,
    /// The worker has a new name to give. What is asked of a translation
    /// meanwhile waits, as its old name has no answer afterwards.
    pub(super) running: bool,
    /// Where the rows were drawn, for a menu opened by key.
    pub(super) rows: Rc<RefCell<Vec<Bounds<Pixels>>>>,
}

impl Naming {
    pub(crate) fn close(&mut self) {
        self.field = None;
    }
}

impl ScriptureTab {
    /// The list, the shown translation and what waits follow the new name.
    fn rename(&mut self, from: &str, to: &str) {
        if self.current.as_deref() == Some(from) {
            self.current = Some(to.to_owned());
        }
        if let Some(pending) = self.pending.as_mut().filter(|p| p.translation == from) {
            to.clone_into(&mut pending.translation);
        }
        if let Some(Command::Passage { translation, .. } | Command::Search { translation, .. }) =
            &mut self.queued
            && translation == from
        {
            to.clone_into(translation);
        }
        let Some(at) = self.translations.iter().position(|e| e.info.id == from) else {
            return;
        };
        // The row moves to its place by name and keeps its focus.
        let mut entry = self.translations.remove(at);
        to.clone_into(&mut entry.info.id);
        let place = self
            .translations
            .iter()
            .position(|e| !e.info.bundled && e.info.id.as_str() > to)
            .unwrap_or(self.translations.len());
        self.translations.insert(place, entry);
        let focus = self.translation_focus.remove(at);
        self.translation_focus.insert(place, focus);
        self.translation_focus = std::mem::take(&mut self.translation_focus)
            .into_iter()
            .zip(TRANSLATION_TAB_INDEX..)
            .map(|(focus, index)| focus.tab_index(index))
            .collect();
    }
}

impl Operator {
    /// Those of Sela itself keep their names: they are built again by them.
    pub(super) fn open_translation_menu(
        &mut self,
        id: &str,
        position: Point<Pixels>,
        origin: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entry = self.scripture.translations.iter().find(|e| e.info.id == id);
        let own = |e: &Entry| !e.info.bundled && matches!(e.state, State::Ready { .. });
        if self.dialog.is_some() || !entry.is_some_and(own) {
            return;
        }
        self.dismiss_popup_menus(false, window, cx);
        self.bar_menu = None;
        self.scripture.naming.menu = Some((id.to_owned(), position));
        self.popup_origin = origin;
        self.controls[Control::BibleName].focus(window, cx);
        cx.notify();
    }

    pub(crate) fn translation_menu_popup(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if self.tab != 1 || self.collapsed {
            return None;
        }
        let (_, position) = self.scripture.naming.menu.as_ref()?;
        let label = t!(Msg::MenuBibleName);
        let surface = menu_surface()
            .id("translation-menu")
            .debug_selector(|| "translation-menu".into())
            .role(Role::Menu)
            .aria_label(t!(Msg::ScriptureTranslationsHeader))
            .accessibility_id("translation-menu")
            .min_w(px(180.))
            .child(self.menu_button(Control::BibleName, "translation-menu-name", label, cx))
            .key_context("SelaPopupMenu")
            // Its one item keeps the focus.
            .on_action(cx.listener(|_, _: &FocusNext, _, _| {}))
            .on_action(cx.listener(|_, _: &FocusPrevious, _, _| {}))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.dismiss_popup_menus(false, window, cx);
            }));
        let popup = anchored()
            .position(*position)
            .snap_to_window_with_margin(px(8.));
        Some(
            deferred(popup.child(surface))
                .with_priority(1)
                .into_any_element(),
        )
    }

    pub(crate) fn ask_bible_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.scripture.naming.menu.take() else {
            return;
        };
        self.dismiss_popup_menus(true, window, cx);
        let field = cx.new(|cx| {
            // Longer than a name may be, so that a long one can be corrected.
            let mut input = TextInput::new(&id, false, 4 * MAX_ID, DIALOG_TAB_INDEX, cx)
                .expect("an id is short");
            input.set_accessible("bible-name", t!(Msg::BibleNameHeading));
            input.select_all(cx);
            input
        });
        self.open_dialog(Dialog::BibleName, window, cx);
        field.read(cx).focus_handle(cx).focus(window, cx);
        self.scripture.naming.field = Some((id, field));
    }

    pub(crate) fn confirm_bible_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((from, field)) = self.scripture.naming.field.clone() else {
            return;
        };
        let to = field.read(cx).text().trim().to_owned();
        if to == from {
            self.close_dialog(window, cx);
            return;
        }
        let translations = &self.scripture.translations;
        let taken = translations
            .iter()
            .any(|e| e.info.id.eq_ignore_ascii_case(&to));
        let refused = if !valid_id(&to) {
            Some(t!(Msg::BibleNameInvalid, max = MAX_ID))
        } else if taken {
            Some(t!(Msg::BibleNameTaken, name = to))
        } else {
            let worker = self.scripture.worker.as_ref();
            let command = Command::Rename { from, to };
            let sent = !self.scripture.naming.running
                && worker.is_some_and(|worker| worker.submit(command).is_ok());
            self.scripture.naming.running |= sent;
            (!sent).then(|| t!(Msg::ScriptureBusy).into())
        };
        if refused.is_none() {
            self.close_dialog(window, cx);
        } else {
            self.dialog_message = refused;
            field.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    pub(super) fn bible_renamed(
        &mut self,
        from: String,
        result: Result<String, worker::Error>,
        cx: &mut Context<Self>,
    ) {
        self.scripture.naming.running = false;
        match result {
            Ok(to) => {
                self.scripture.rename(&from, &to);
                self.rename_preview(&from, &to, cx);
                self.scripture.message = Some((t!(Msg::BibleRenamed, from = from, to = to), false));
            }
            Err(error) => {
                let error = read_error(&error, &from);
                self.scripture.message =
                    Some((t!(Msg::BibleNameFailed, name = from, error = error), true));
            }
        }
        self.pump_scripture();
    }

    /// Verses of the tab in Preview get the new name at once. Those in the
    /// Schedule and in Live are what they were.
    fn rename_preview(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        let shown = self
            .preview
            .as_ref()
            .filter(|item| item.entry.is_none() && !item.foreign);
        let passage = shown.and_then(|item| item.passage.as_ref());
        let Some(passage) = passage.filter(|p| p.snapshot.translation == from) else {
            return;
        };
        let mut snapshot = (*passage.snapshot).clone();
        let before = snapshot.version();
        to.clone_into(&mut snapshot.translation);
        if let Some((version, _)) = &mut self.themes.composed
            && *version == before
        {
            *version = snapshot.version();
        }
        let verse = shown.and_then(|item| item.verses.get(self.preview_slide).copied());
        let item = self.verse_item(Arc::new(snapshot), None);
        self.preview_slide = item.slide_of(verse);
        self.preview = Some(item);
        self.resolve_fonts(cx);
    }

    pub(crate) fn bible_name_overlay(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let (_, field) = self.scripture.naming.field.clone()?;
        let heading = t!(Msg::BibleNameHeading);
        let dialog = dialog_surface()
            .id("bible-name-dialog")
            .debug_selector(|| "bible-name-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading)
            .aria_description(t!(Msg::BibleNameHint))
            .accessibility_id("bible-name-dialog")
            .capture_action(cx.listener(|this, _: &text_input::Enter, window, cx| {
                this.confirm_bible_name(window, cx);
                cx.stop_propagation();
                cx.notify();
            }))
            .w(px(420.))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            .child(dialog_title(heading))
            .child(field)
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::BibleNameHint)),
            )
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("bible-name-message")
                    .debug_selector(|| "bible-name-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("bible-name-message")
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
        Some(self.modal("bible-name-backdrop", dialog, cx))
    }
}
