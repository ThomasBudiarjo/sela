//! Edit Song Collection and Edit Folder (M1-04), laid out as in EasyWorship's
//! manual: a name, then Match All/Any and one row per rule with − and +.
use super::*;
use crate::ui::icons;
use crate::{
    operator::controls::{Look, check_box, dialog_surface, dialog_title},
    text_input,
};
use sela::arrangement::SectionId;
use sela::{
    collections::{
        Collection, Field, Kind, MAX_NAME_CHARS, MAX_RULE_BYTES, MAX_RULES, Matcher, Matching,
        Rule, Test,
    },
    storage::{Command, Id},
};
use std::sync::LazyLock;

/// Tab stops per rule row: field, test, text, − and +.
const RULE_STOPS: isize = 5;
const NAME_TAB: isize = DIALOG_TAB_INDEX - RULE_STOPS * MAX_RULES as isize - 3;
const RULES_TAB: isize = NAME_TAB + 3;

/// Accessibility ids of the rule texts; `TextInput` keeps a static one.
static RULE_IDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    (0..MAX_RULES)
        .map(|index| format!("collection-rule-text-{index}"))
        .collect()
});

/// A drop-down of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Matching,
    Field(usize),
    Test(usize),
}

struct RuleRow {
    field: Field,
    test: Test,
    text: Entity<TextInput>,
}

pub(crate) struct Editor {
    id: Id,
    parent: Option<Id>,
    new: bool,
    folder: bool,
    name: Entity<TextInput>,
    /// The Match box: rules fill the collection.
    on: bool,
    matching: Matching,
    /// Never empty.
    rules: Vec<RuleRow>,
    /// The buttons' focus, by distance from `NAME_TAB`.
    focus: Vec<FocusHandle>,
    open: Option<Pick>,
    /// The press that closed a drop-down must not open it again.
    closed_by: Option<(Pick, Point<Pixels>)>,
    scroll: ScrollHandle,
}

impl CollectionState {
    /// The library holds the edited collection now.
    pub(super) fn saved(&mut self, id: Id) {
        if self.editor.as_ref().is_some_and(|e| e.id == id) {
            self.done = Some(id);
        }
    }
}

fn field_label(field: Field) -> &'static str {
    t!(match field {
        Field::Title => Msg::MenuSortTitle,
        Field::Author => Msg::MenuSortAuthor,
        Field::Copyright => Msg::MenuSortCopyright,
        Field::Administrator => Msg::MenuSortAdministrator,
        Field::Words => Msg::RuleWords,
        Field::Any => Msg::RuleAnyField,
    })
}

fn test_label(test: Test) -> &'static str {
    t!(match test {
        Test::Contains => Msg::RuleContains,
        Test::Is => Msg::RuleIs,
    })
}

fn matching_label(matching: Matching) -> &'static str {
    t!(match matching {
        Matching::All => Msg::RulesAll,
        Matching::Any => Msg::RulesAny,
    })
}

fn rule_row(rule: Option<&Rule>, cx: &mut App) -> RuleRow {
    let text = rule.map_or("", |rule| rule.text.as_str());
    RuleRow {
        field: rule.map_or(Field::Any, |rule| rule.field),
        test: rule.map_or(Test::Contains, |rule| rule.test),
        text: cx.new(|cx| {
            TextInput::new(text, false, MAX_RULE_BYTES, RULES_TAB, cx)
                .or_else(|_| TextInput::new("", false, MAX_RULE_BYTES, RULES_TAB, cx))
                .expect("empty text is valid")
        }),
    }
}

impl Editor {
    fn open(collection: &Collection, new: bool, cx: &mut App) -> Self {
        let (matching, rules) = match &collection.kind {
            Kind::Folder => (None, &[][..]),
            Kind::Songs { matching, rules } => (*matching, &rules[..]),
        };
        let mut rows: Vec<_> = rules.iter().map(|rule| rule_row(Some(rule), cx)).collect();
        if rows.is_empty() {
            rows.push(rule_row(None, cx));
        }
        let name = cx.new(|cx| {
            // Room to type past the limit, so it can be named.
            let bytes = 2 * MAX_NAME_CHARS * char::MAX.len_utf8();
            let mut input = TextInput::new(&collection.name, false, bytes, NAME_TAB, cx)
                .expect("a stored name is one short line");
            input.set_accessible("collection-name", t!(Msg::CollectionName));
            input.select_all(cx);
            input
        });
        let mut editor = Self {
            id: collection.id,
            parent: collection.parent,
            new,
            folder: collection.is_folder(),
            name,
            on: matching.is_some(),
            matching: matching.unwrap_or(Matching::All),
            rules: rows,
            focus: (0..DIALOG_TAB_INDEX - NAME_TAB)
                .map(|at| cx.focus_handle().tab_index(NAME_TAB + at).tab_stop(true))
                .collect(),
            open: None,
            closed_by: None,
            scroll: ScrollHandle::new(),
        };
        editor.number_rules(cx);
        editor
    }

    /// Gives every rule text the tab place and name of its row.
    fn number_rules(&mut self, cx: &mut App) {
        for (index, rule) in self.rules.iter().enumerate() {
            rule.text.update(cx, |text, _| {
                text.set_tab_index(RULES_TAB + index as isize * RULE_STOPS + 2);
                text.set_accessible(&RULE_IDS[index], t!(Msg::RuleText));
            });
        }
    }

    fn stop(&self, rule: usize, place: isize) -> &FocusHandle {
        &self.focus[(RULES_TAB - NAME_TAB + rule as isize * RULE_STOPS + place) as usize]
    }

    fn focus_of(&self, pick: Pick) -> &FocusHandle {
        match pick {
            Pick::Matching => &self.focus[2],
            Pick::Field(rule) => self.stop(rule, 0),
            Pick::Test(rule) => self.stop(rule, 1),
        }
    }

    /// The choices of a drop-down and the place of the current one.
    fn choices(&self, pick: Pick) -> (Vec<&'static str>, usize) {
        match pick {
            Pick::Matching => (
                [Matching::All, Matching::Any].map(matching_label).to_vec(),
                usize::from(self.matching == Matching::Any),
            ),
            Pick::Field(rule) => (
                Field::ALL.map(field_label).to_vec(),
                self.rules[rule].field as usize,
            ),
            Pick::Test(rule) => (
                Test::ALL.map(test_label).to_vec(),
                self.rules[rule].test as usize,
            ),
        }
    }

    fn choose(&mut self, pick: Pick, choice: usize) {
        match pick {
            Pick::Matching => {
                self.matching = if choice == 0 {
                    Matching::All
                } else {
                    Matching::Any
                }
            }
            Pick::Field(rule) => self.rules[rule].field = Field::ALL[choice],
            Pick::Test(rule) => self.rules[rule].test = Test::ALL[choice],
        }
    }

    /// The edited collection. Rules without text are left out.
    fn collection(&self, cx: &App) -> Collection {
        let rules = self
            .rules
            .iter()
            .map(|rule| Rule {
                field: rule.field,
                test: rule.test,
                text: rule.text.read(cx).text().trim().to_owned(),
            })
            .filter(|rule| !rule.text.is_empty())
            .collect();
        Collection {
            id: self.id,
            parent: self.parent,
            name: self.name.read(cx).text().trim().to_owned(),
            kind: if self.folder {
                Kind::Folder
            } else {
                Kind::Songs {
                    matching: self.on.then_some(self.matching),
                    rules,
                }
            },
        }
    }
}

impl Operator {
    pub(crate) fn new_collection(
        &mut self,
        parent: Option<Id>,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let collection = Collection {
            id: SectionId::allocate().0,
            parent,
            name: t!(if folder {
                Msg::CollectionNewFolder
            } else {
                Msg::CollectionNew
            })
            .into(),
            kind: if folder {
                Kind::Folder
            } else {
                Kind::Songs {
                    matching: None,
                    rules: Vec::new(),
                }
            },
        };
        self.open_collection_editor(&collection, true, window, cx);
    }

    pub(crate) fn edit_collection(&mut self, id: Id, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(collection) = self.collections.get(id).cloned() {
            self.open_collection_editor(&collection, false, window, cx);
        }
    }

    fn open_collection_editor(
        &mut self,
        collection: &Collection,
        new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() || self.worker.is_none() {
            return;
        }
        self.open_dialog(Dialog::EditCollection, window, cx);
        let editor = Editor::open(collection, new, cx);
        editor.name.read(cx).focus_handle(cx).focus(window, cx);
        self.collections.editor = Some(editor);
    }

    /// OK, and Enter in a text field.
    pub(crate) fn confirm_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.collections.editor else {
            return;
        };
        if self.collections_busy() {
            return;
        }
        let collection = editor.collection(cx);
        let refusal = if collection.name.is_empty() {
            Some((t!(Msg::CollectionNameEmpty).to_string(), &editor.name))
        } else if collection.name.chars().count() > MAX_NAME_CHARS {
            Some((
                t!(Msg::ProfileNameTooLong, max = MAX_NAME_CHARS),
                &editor.name,
            ))
        } else if let Kind::Songs {
            matching: Some(matching),
            rules,
        } = &collection.kind
            && Matcher::new(*matching, rules).is_none()
        {
            Some((t!(Msg::CollectionNoRule).to_string(), &editor.rules[0].text))
        } else {
            None
        };
        if let Some((message, field)) = refusal {
            field.read(cx).focus_handle(cx).focus(window, cx);
            self.dialog_message = Some(message);
            return;
        }
        self.dialog_message = None;
        let id = collection.id;
        self.change_collections(
            Command::SaveCollection(collection),
            CollectionJob::Saved(id),
        );
        self.poll(cx);
    }

    /// Closes the dialog once its collection is in the library, and shows
    /// that collection. Called from `render`, which has the window.
    pub(crate) fn finish_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.collections.done.take() else {
            return;
        };
        if self.dialog == Some(Dialog::EditCollection) {
            self.close_dialog(window, cx);
        }
        self.select_collection(Some(id), cx);
        self.collections.focus.focus(window, cx);
    }

    /// Esc and Cancel: an open drop-down first, then the dialog.
    pub(crate) fn leave_collection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.collections.editor {
            Some(editor) if editor.open.is_some() => editor.open = None,
            _ => self.close_dialog(window, cx),
        }
    }

    fn toggle_pick(&mut self, pick: Pick) {
        if let Some(editor) = &mut self.collections.editor {
            editor.open = (editor.open != Some(pick)).then_some(pick);
        }
    }

    fn step_pick(&mut self, pick: Pick, forward: bool, cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.collections.editor {
            let (choices, at) = editor.choices(pick);
            let next = if forward {
                (at + 1).min(choices.len() - 1)
            } else {
                at.saturating_sub(1)
            };
            editor.choose(pick, next);
            cx.notify();
        }
    }

    /// − takes the row out, or empties the only one; + adds one below.
    fn change_rules(
        &mut self,
        index: usize,
        add: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = &mut self.collections.editor else {
            return;
        };
        let focus = if add {
            if editor.rules.len() >= MAX_RULES {
                self.dialog_message = Some(t!(Msg::CollectionRulesFull, max = MAX_RULES));
                cx.notify();
                return;
            }
            editor.rules.insert(index + 1, rule_row(None, cx));
            index + 1
        } else {
            editor.rules.remove(index);
            if editor.rules.is_empty() {
                editor.rules.push(rule_row(None, cx));
            }
            index.min(editor.rules.len() - 1)
        };
        editor.number_rules(cx);
        editor.scroll.scroll_to_item(focus);
        editor.rules[focus]
            .text
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        self.dialog_message = None;
        cx.notify();
    }

    /// A drop-down: Up and Down change it in place, as in a Windows form;
    /// a click or Enter opens its list.
    fn pick_button(
        &self,
        editor: &Editor,
        pick: Pick,
        id: String,
        name: Msg,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (choices, at) = editor.choices(pick);
        let focus = editor.focus_of(pick).clone();
        let click_focus = focus.clone();
        let selector = id.clone();
        let list = (editor.open == Some(pick)).then(|| {
            let rows = choices.iter().enumerate().map(|(choice, label)| {
                let row_id = format!("{id}-{choice}");
                let row_selector = row_id.clone();
                div()
                    .id(SharedString::from(row_id.clone()))
                    .debug_selector(move || row_selector)
                    .role(Role::MenuItem)
                    .aria_label(*label)
                    .accessibility_id(row_id)
                    .h(px(CONTROL_H))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .rounded(px(RADIUS))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(editor) = &mut this.collections.editor {
                            editor.choose(pick, choice);
                            editor.open = None;
                        }
                        cx.notify();
                    }))
                    .child(*label)
                    .when(choice == at, |d| d.child("\u{2713}"))
            });
            // zed a846890 crates/gpui/examples/popover.rs: deferred, so the
            // dialog does not clip it.
            div().absolute().top(gpui::relative(1.)).left_0().child(
                deferred(
                    anchored()
                        .offset(point(px(0.), px(4.)))
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            super::super::controls::menu_surface()
                                .occlude()
                                .min_w(px(width))
                                .on_mouse_down_out(cx.listener(
                                    move |this, event: &gpui::MouseDownEvent, _, cx| {
                                        if let Some(editor) = &mut this.collections.editor {
                                            editor.open = None;
                                            editor.closed_by = Some((pick, event.position));
                                        }
                                        cx.notify();
                                    },
                                ))
                                .children(rows),
                        ),
                )
                .with_priority(2),
            )
        });
        div()
            .relative()
            .flex_shrink_0()
            .child(
                div()
                    .id(SharedString::from(id.clone()))
                    .debug_selector(move || selector)
                    .role(Role::ComboBox)
                    .aria_label(t!(name))
                    .aria_value(choices[at])
                    .aria_expanded(list.is_some())
                    .accessibility_id(id)
                    .track_focus(&focus)
                    .key_context("SelaControl SelaPopupMenu")
                    .w(px(width))
                    .h(px(CONTROL_H + 2.))
                    .px_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgb(FIELD_BORDER))
                    .bg(rgb(FIELD))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(HOVER)))
                    .focus(|d| d.border_color(rgb(ACCENT)))
                    .on_action(cx.listener(move |this, _: &MenuNext, _, cx| {
                        this.step_pick(pick, true, cx);
                    }))
                    .on_action(cx.listener(move |this, _: &MenuPrevious, _, cx| {
                        this.step_pick(pick, false, cx);
                    }))
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        window.prevent_default();
                        this.toggle_pick(pick);
                        cx.notify();
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                return;
                            }
                            click_focus.focus(window, cx);
                            let same_press = this
                                .collections
                                .editor
                                .as_mut()
                                .and_then(|editor| editor.closed_by.take())
                                == Some((pick, event.position()));
                            if !same_press {
                                this.toggle_pick(pick);
                            }
                            cx.notify();
                        }),
                    )
                    .child(div().min_w_0().truncate().child(choices[at]))
                    .child(icons::icon(icons::CHEVRON_DOWN, MUTED)),
            )
            .children(list)
            .into_any_element()
    }

    /// − or + at the end of a rule row.
    fn rule_sign(
        &self,
        editor: &Editor,
        index: usize,
        add: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let id = format!(
            "collection-rule-{}-{index}",
            if add { "add" } else { "remove" }
        );
        let selector = id.clone();
        let label = t!(if add { Msg::RuleAdd } else { Msg::RuleRemove });
        let focus = editor.stop(index, if add { 4 } else { 3 }).clone();
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || selector)
            .role(Role::Button)
            .aria_label(label)
            .accessibility_id(id)
            .track_focus(&focus)
            .key_context("SelaControl")
            .flex_shrink_0()
            .size(px(CONTROL_H))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS))
            .text_size(px(TEXT_TITLE))
            .text_color(rgb(MUTED))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(HOVER)).text_color(rgb(TEXT)))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                window.prevent_default();
                this.change_rules(index, add, window, cx);
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        this.change_rules(index, add, window, cx);
                    }
                }),
            )
            .child(if add { "+" } else { "\u{2212}" })
            .into_any_element()
    }

    /// The Match box, All or Any, and the rules while the box is on.
    fn rules_group(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::AnyElement {
        let on = editor.on;
        let focus = &editor.focus[1];
        let toggle = |this: &mut Self| {
            if let Some(editor) = &mut this.collections.editor {
                editor.on = !editor.on;
            }
            this.dialog_message = None;
        };
        let click_focus = focus.clone();
        let check = div()
            .id("collection-match")
            .debug_selector(|| "collection-match".into())
            .role(Role::CheckBox)
            .aria_label(t!(Msg::RulesMatch))
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .accessibility_id("collection-match")
            .track_focus(focus)
            .key_context("SelaControl")
            .h(px(CONTROL_H))
            .px_2()
            .ml(px(-SPACE_S))
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(HOVER)))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                window.prevent_default();
                toggle(this);
                cx.notify();
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        click_focus.focus(window, cx);
                        toggle(this);
                        cx.notify();
                    }
                }),
            )
            .child(check_box(on, true))
            .child(t!(Msg::RulesMatch));
        let first = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child(check)
            .when(on, |d| {
                d.child(self.pick_button(
                    editor,
                    Pick::Matching,
                    "collection-matching".into(),
                    Msg::RulesMatch,
                    104.,
                    cx,
                ))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(MUTED))
                        .child(t!(Msg::RulesOfTheFollowing)),
                )
            });
        let rows = on.then(|| {
            div()
                .id("collection-rules")
                .debug_selector(|| "collection-rules".into())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&editor.scroll)
                .flex()
                .flex_col()
                .gap_2()
                .children(editor.rules.iter().enumerate().map(|(index, rule)| {
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_2()
                        .child(self.pick_button(
                            editor,
                            Pick::Field(index),
                            format!("collection-rule-field-{index}"),
                            Msg::RuleField,
                            132.,
                            cx,
                        ))
                        .child(self.pick_button(
                            editor,
                            Pick::Test(index),
                            format!("collection-rule-test-{index}"),
                            Msg::RuleTest,
                            116.,
                            cx,
                        ))
                        .child(div().flex_1().min_w_0().child(rule.text.clone()))
                        .child(self.rule_sign(editor, index, false, cx))
                        .child(self.rule_sign(editor, index, true, cx))
                }))
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(first)
            .when(!on, |d| {
                d.child(
                    div()
                        .text_size(px(TEXT_SMALL))
                        .text_color(rgb(MUTED))
                        .child(t!(Msg::RulesOffHint)),
                )
            })
            .children(rows)
            .into_any_element()
    }

    pub(crate) fn collection_overlay(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.dialog != Some(Dialog::EditCollection) {
            return None;
        }
        let editor = self.collections.editor.as_ref()?;
        let heading = t!(match (editor.folder, editor.new) {
            (true, true) => Msg::CollectionNewFolder,
            (true, false) => Msg::CollectionEditFolder,
            (false, true) => Msg::CollectionNew,
            (false, false) => Msg::CollectionEditHeading,
        });
        let panel = dialog_surface()
            .id("collection-dialog")
            .debug_selector(|| "collection-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading)
            .accessibility_id("collection-dialog")
            .w(px(if editor.folder { 420. } else { 620. }))
            .when(!editor.folder, |d| d.h(px(360.)))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            // The fields keep Enter to themselves; here it means OK.
            .capture_action(cx.listener(|this, _: &text_input::Enter, window, cx| {
                cx.stop_propagation();
                this.confirm_collection(window, cx);
            }))
            .child(dialog_title(heading))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(MUTED))
                            .child(t!(Msg::CollectionName)),
                    )
                    .child(editor.name.clone()),
            )
            .when(!editor.folder, |d| d.child(self.rules_group(editor, cx)))
            .children(self.dialog_message.clone().map(|message| {
                div()
                    .id("collection-message")
                    .debug_selector(|| "collection-message".into())
                    .role(Role::Label)
                    // AccessKit names a Label node by its value.
                    .aria_label(message.clone())
                    .aria_value(message.clone())
                    .accessibility_id("collection-message")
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
        Some(self.modal("collection-backdrop", panel, cx))
    }
}
