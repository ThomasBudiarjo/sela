//! The toolbar's Scripture list (M4-01a, EW8-OBS-116): Bible verses are looked up
//! by reference or by words, and added to the slide as a text box with Enter, a
//! double-click or a drag. The box is a text box like any other from then on.
//!
//! The list has a scripture worker of its own while it is open, so that it holds
//! no translation file longer: Windows renames none that is open.
use super::canvas::VERSES;
use super::format_pane::Menu;
use super::*;
use crate::operator::{
    DragLabel, StatusHint, mark_verses, missing_note, parse_note, read_error, translation_label,
};
use crate::ui::theme;
use sela::element::{CANVAS, Element, INSET, Place};
use sela::scripture::{
    self, Inventory, ParseError, VerseId,
    bundled::{self, Bundle},
    passage::{self, Options, Room, Source},
    worker::{self, Entry, State},
};
use std::collections::BTreeSet;

/// The new text box, in canvas pixels.
const BOX: (u32, u32) = (1600, 700);
const BIBLES_W: f32 = 150.;
const LIST_W: f32 = 400.;
const LIST_H: f32 = 270.;
/// A keyword search begins with as many letters, as in the Scriptures tab.
const LEAST_LETTERS: usize = 2;

/// What the operator's window says about scripture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptureUse {
    /// Options › Main Output › Scripture; `None` without Enable Scripture Support.
    pub options: Option<Options>,
    /// The translation of the Scriptures tab.
    pub translation: Option<String>,
}

impl Global for ScriptureUse {}

/// The translation last chosen in an editor.
struct LastBible(String);

impl Global for LastBible {}

pub(super) fn scripture_options(cx: &App) -> Option<Options> {
    match cx.try_global::<ScriptureUse>() {
        Some(used) => used.options.clone(),
        None => Some(Options::default()),
    }
}

/// The selected verses on their way to the slide.
pub(super) struct VerseDrag;

pub(super) struct Lookup {
    /// Installed on first use; tests have their own.
    pub(super) bundles: Vec<Bundle>,
    pub(super) field: Entity<TextInput>,
    worker: Option<worker::Worker>,
    bibles: Vec<Entry>,
    current: Option<String>,
    /// What was typed when the field was read last.
    typed: String,
    /// The worker has a command. It gets one at a time.
    busy: bool,
    /// It is for rows, not for the translations.
    asked: bool,
    wait: Wait,
    /// The rows are not those of what is typed.
    due: bool,
    /// Enter was pressed before they were there, or during a save.
    entered: bool,
    /// The rows are of what was typed before, and of no use to Enter.
    old: bool,
    /// Of a reference that is being read.
    wanted: Option<(VerseId, VerseId)>,
    /// Chosen before another translation was.
    kept: BTreeSet<VerseId>,
    pub(super) rows: Arc<Vec<(VerseId, String)>>,
    /// They are of a search, from anywhere, and there are more.
    hits: bool,
    more: bool,
    pub(super) selection: BTreeSet<VerseId>,
    anchor: Option<usize>,
    /// The verse of the last single click.
    clicked: Option<VerseId>,
    cursor: Option<usize>,
    /// Text, and whether it is an error.
    pub(super) note: Option<(String, bool)>,
    list: ListState,
    _subscriptions: [Subscription; 2],
}

impl Lookup {
    pub(super) fn new(cx: &mut Context<Library>) -> Self {
        let field = cx.new(|cx| {
            let most = sela::search::MAX_QUERY_BYTES;
            let mut input = TextInput::new("", false, most, 36, cx).expect("empty text is valid");
            input.set_flow(false);
            input.set_placeholder(t!(Msg::VersesSearch));
            input.set_accessible("verse-search", t!(Msg::VersesSearch));
            input.use_document_history(|_, _| {});
            input
        });
        Self {
            _subscriptions: [
                cx.observe(&field, |this, _, cx| this.verses_typed(cx)),
                cx.observe_global::<ScriptureUse>(|_, cx| cx.notify()),
            ],
            bundles: bundled::shipped(),
            field,
            worker: None,
            bibles: Vec::new(),
            current: None,
            typed: String::new(),
            busy: false,
            asked: false,
            wait: Wait::default(),
            due: false,
            entered: false,
            old: false,
            wanted: None,
            kept: BTreeSet::new(),
            rows: Arc::default(),
            hits: false,
            more: false,
            selection: BTreeSet::new(),
            anchor: None,
            clicked: None,
            cursor: None,
            note: None,
            list: ListState::new(0, ListAlignment::Top, px(200.)),
        }
    }

    /// The translation shown, when it can be read.
    fn bible(&self) -> Option<(&Entry, &Arc<Inventory>)> {
        let id = self.current.as_deref()?;
        let entry = self.bibles.iter().find(|entry| entry.info.id == id)?;
        match &entry.state {
            State::Ready { inventory, .. } => Some((entry, inventory)),
            State::Damaged(_) => None,
        }
    }

    fn show(&mut self, rows: Vec<(VerseId, String)>, hits: bool) {
        let kept = std::mem::take(&mut self.kept);
        let wanted = self.wanted.take();
        let ids = || rows.iter().map(|(id, _)| *id);
        self.selection = ids().filter(|id| kept.contains(id)).collect();
        if self.selection.is_empty()
            && let Some((from, to)) = wanted
        {
            self.selection = ids().filter(|id| (from..=to).contains(id)).collect();
        }
        let first = ids().position(|id| self.selection.contains(&id));
        self.list.reset(rows.len());
        if let Some(first) = first {
            self.list.scroll_to(ListOffset {
                item_ix: first.saturating_sub(1),
                offset_in_item: px(0.),
            });
        }
        (self.anchor, self.cursor) = (first, first);
        self.rows = Arc::new(rows);
        self.hits = hits;
        self.more = false;
    }

    /// Asks for the rows of what is typed.
    fn look_up(&mut self) {
        let Some((entry, inventory)) = self.bible() else {
            return;
        };
        let (translation, inventory) = (entry.info.id.clone(), inventory.clone());
        let words = self.typed.trim().to_owned();
        let search = || worker::Command::Search {
            generation: 0,
            translation: translation.clone(),
            query: words.clone(),
        };
        self.note = None;
        let mut wanted = None;
        let command = match scripture::parse(&words) {
            Ok(reference) => match passage::locate(&reference, &inventory) {
                Ok(found) => {
                    wanted = Some(found.selected);
                    let (from, to) = found.chapters;
                    Some(worker::Command::Passage {
                        generation: 0,
                        translation: translation.clone(),
                        from,
                        to,
                    })
                }
                Err(missing) => {
                    let note = missing_note(missing, &translation);
                    self.note = Some((note.text, note.error));
                    None
                }
            },
            Err(ParseError::Empty) => {
                self.show(Vec::new(), false);
                None
            }
            Err(error) => {
                // The name of a book may be a word that is looked for.
                let book = matches!(error, ParseError::MissingChapter(_));
                let digits = words.contains(|c: char| c.is_ascii_digit());
                let unknown = matches!(error, ParseError::UnknownBook(_));
                let sought = words.chars().count() >= LEAST_LETTERS;
                let searched = book || unknown || !digits;
                if book || !searched {
                    let note = parse_note(&error);
                    self.note = note.map(|note| (note.text, note.error));
                } else if !sought {
                    self.note = Some((t!(Msg::ScriptureSearchShort).into(), false));
                }
                (searched && sought).then(search)
            }
        };
        self.wanted = wanted;
        self.due = false;
        self.old = command.is_none();
        if self.old {
            // The rows stay while a reference is typed on, but Enter must not
            // add what was found before.
            self.selection.clear();
            (self.anchor, self.cursor) = (None, None);
        }
        if let (Some(command), Some(worker)) = (command, &self.worker) {
            self.busy = worker.submit(command).is_ok();
            self.asked = self.busy;
            self.due = !self.busy;
        }
    }

    /// Those of one translation must not go under the name of another.
    fn no_rows(&mut self) {
        self.rows = Arc::default();
        self.list.reset(0);
        (self.anchor, self.cursor) = (None, None);
    }

    /// Forgets an Enter that waits.
    pub(super) fn no_enter(&mut self) {
        self.entered = false;
    }

    fn failed(&mut self, why: String) {
        self.show(Vec::new(), false);
        self.note = Some((why, true));
    }
}

impl Library {
    pub(super) fn open_lookup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lookup = &mut self.lookup;
        lookup.entered = false;
        // A refusal was for the slide and the moment then.
        if !lookup.selection.is_empty() {
            lookup.note = None;
        }
        // The reply was lost when the list closed.
        lookup.due |= std::mem::take(&mut lookup.asked);
        lookup.busy = false;
        match &self.backdrops.profile {
            None => lookup.note = Some((t!(Msg::ScriptureNoProfile).into(), true)),
            Some(profile) => {
                let folder = profile.join("Scripture");
                match worker::Worker::start(folder, lookup.bundles.clone()) {
                    Ok(worker) => {
                        lookup.busy = worker.submit(worker::Command::Catalog).is_ok();
                        lookup.worker = Some(worker);
                    }
                    Err(error) => {
                        let error = error.to_string();
                        lookup.failed(t!(Msg::ScriptureUnavailable, error = error));
                    }
                }
            }
        }
        let field = lookup.field.clone();
        field.update(cx, |field, cx| field.select_all(cx));
        field.read(cx).focus_handle(cx).focus(window, cx);
    }

    pub(super) fn poll_lookup(&mut self, cx: &mut Context<Self>) {
        let open = self.pane.menu.as_ref().map(|open| open.menu) == Some(Menu::Verses);
        let lookup = &mut self.lookup;
        if !open {
            lookup.worker = None;
            return;
        }
        let Some(worker) = &lookup.worker else {
            return;
        };
        if let Some(reply) = worker.poll() {
            (lookup.busy, lookup.asked) = (false, false);
            self.verses_landed(reply, cx);
            cx.notify();
        } else if worker.stopped() {
            lookup.worker = None;
            lookup.busy = false;
            let error = t!(Msg::ScriptureWhyStopped);
            lookup.failed(t!(Msg::ScriptureUnavailable, error = error));
            cx.notify();
        }
        let lookup = &mut self.lookup;
        if lookup.wait.follow(lookup.busy, Instant::now()) {
            cx.notify();
        }
        if !lookup.busy && std::mem::take(&mut lookup.entered) {
            self.add_verses(cx);
        }
    }

    fn verses_landed(&mut self, reply: worker::Reply, cx: &mut Context<Self>) {
        let lookup = &mut self.lookup;
        match reply {
            worker::Reply::Catalog { entries, .. } => {
                let before = lookup.current.take();
                lookup.bibles = entries;
                let last = cx.try_global::<LastBible>().map(|last| last.0.clone());
                let used = cx.try_global::<ScriptureUse>();
                let used = used.and_then(|used| used.translation.clone());
                let first = lookup.bibles.iter().map(|entry| entry.info.id.clone());
                let wishes = before.iter().cloned().chain(last).chain(used).chain(first);
                for id in wishes.collect::<Vec<_>>() {
                    lookup.current = Some(id);
                    if lookup.bible().is_some() {
                        break;
                    }
                }
                if lookup.bible().is_none() {
                    lookup.failed(t!(Msg::ScriptureNoTranslations).into());
                }
                if lookup.current != before {
                    lookup.no_rows();
                    lookup.due = true;
                }
            }
            // What was typed meanwhile is asked for next.
            _ if lookup.due => {}
            worker::Reply::Passage {
                result: Ok(rows), ..
            } => {
                lookup.show(rows, false);
                if lookup.selection.is_empty() {
                    lookup.note = Some((t!(Msg::ScriptureNoResults).into(), true));
                }
            }
            worker::Reply::Search {
                result: Ok((rows, more)),
                ..
            } => {
                lookup.show(rows, true);
                lookup.more = more;
            }
            worker::Reply::Passage {
                result: Err(error),
                translation,
                ..
            }
            | worker::Reply::Search {
                result: Err(error),
                translation,
                ..
            } => {
                lookup.failed(read_error(&error, &translation));
            }
            worker::Reply::Imported(_) | worker::Reply::Renamed { .. } => {}
        }
        if lookup.due {
            lookup.look_up();
        }
    }

    fn verses_typed(&mut self, cx: &mut Context<Self>) {
        let lookup = &mut self.lookup;
        let text = lookup.field.read(cx).text();
        if text == lookup.typed {
            return;
        }
        lookup.typed = text.to_owned();
        lookup.kept.clear();
        lookup.selection.clear();
        self.verses_due(cx);
    }

    fn verses_due(&mut self, cx: &mut Context<Self>) {
        let lookup = &mut self.lookup;
        lookup.entered = false;
        lookup.due = true;
        if !lookup.busy {
            lookup.look_up();
        }
        cx.notify();
    }

    fn choose_bible(&mut self, id: String, cx: &mut Context<Self>) {
        let lookup = &mut self.lookup;
        let before = lookup.current.replace(id.clone());
        if before.as_ref() == Some(&id) {
            return;
        }
        if lookup.bible().is_none() {
            lookup.current = before;
            return;
        }
        // Of two quick changes the first has it.
        if !lookup.selection.is_empty() {
            lookup.kept = std::mem::take(&mut lookup.selection);
        }
        lookup.no_rows();
        cx.set_global(LastBible(id));
        self.verses_due(cx);
    }

    /// Left and Right in the list.
    pub(super) fn step_bible(&mut self, down: bool, cx: &mut Context<Self>) {
        let lookup = &self.lookup;
        let usable = |entry: &&Entry| matches!(entry.state, State::Ready { .. });
        let usable = lookup.bibles.iter().filter(usable);
        let ids: Vec<_> = usable.map(|entry| entry.info.id.clone()).collect();
        let at = ids
            .iter()
            .position(|id| Some(id) == lookup.current.as_ref());
        let to = at.and_then(|at| at.checked_add_signed(if down { 1 } else { -1 }));
        if let Some(id) = to.and_then(|to| ids.get(to)) {
            self.choose_bible(id.clone(), cx);
        }
    }

    fn mark_verse(&mut self, at: usize, modifiers: Modifiers, cx: &mut Context<Self>) {
        let lookup = &mut self.lookup;
        // A click can be of rows that were painted before a reply.
        if at >= lookup.rows.len() {
            return;
        }
        let (selection, anchor) = (&mut lookup.selection, &mut lookup.anchor);
        mark_verses(&lookup.rows, selection, anchor, at, modifiers);
        // It was about the verses chosen before.
        lookup.note = None;
        lookup.cursor = Some(at);
        lookup.list.scroll_to_reveal_item(at);
        cx.notify();
    }

    /// Up and Down in the list, with Shift for more than one verse.
    pub(super) fn step_verse(&mut self, down: bool, shift: bool, cx: &mut Context<Self>) {
        let lookup = &self.lookup;
        let Some(last) = lookup.rows.len().checked_sub(1) else {
            return;
        };
        let to = match lookup.cursor {
            None => 0,
            Some(at) if down => (at + 1).min(last),
            Some(at) => at.saturating_sub(1),
        };
        let modifiers = Modifiers {
            shift,
            ..Modifiers::default()
        };
        self.mark_verse(to, modifiers, cx);
    }

    /// Enter and the double-click: the selected verses go on the slide and the
    /// list closes. Without one the first is selected.
    pub(super) fn add_verses(&mut self, cx: &mut Context<Self>) {
        if self.lookup.busy || self.locked() {
            self.lookup.entered = true;
        } else if self.lookup.selection.is_empty() {
            let refused = self.lookup.note.as_ref().is_some_and(|(_, error)| *error);
            if !refused && !self.lookup.old {
                self.step_verse(true, false, cx);
            }
        } else if self.put_verses(None, cx) {
            self.close_lookup();
        }
    }

    /// The slide has the keys next.
    fn close_lookup(&mut self) {
        self.pane.menu = None;
        self.canvas.refocus = true;
    }

    /// A drag of the verse at `at`, with the others when it is one of them. The
    /// list would be in the way.
    fn drag_verses(&mut self, at: usize, cx: &mut Context<Self>) -> String {
        let of = self.lookup.rows.get(at).map(|(id, _)| *id);
        if of.is_some_and(|id| !self.lookup.selection.contains(&id)) {
            self.mark_verse(at, Modifiers::default(), cx);
        }
        self.close_lookup();
        cx.notify();
        let lookup = &self.lookup;
        let ids: Vec<VerseId> = lookup.selection.iter().copied().collect();
        let bible = lookup.bible();
        bible.map_or_else(String::new, |(entry, inventory)| {
            passage::label(&ids, inventory, entry.info.book_language())
        })
    }

    /// The selected verses as a text box, around `at` or in the middle of the slide.
    pub(super) fn put_verses(&mut self, at: Option<Place>, cx: &mut Context<Self>) -> bool {
        let lookup = &self.lookup;
        let Some((entry, inventory)) = lookup.bible() else {
            return false;
        };
        let options = scripture_options(cx).unwrap_or_default();
        let format = options.words_font.format();
        let space = self.scripture_space();
        let side = |side: u32| side.saturating_sub(2 * u32::from(INSET)).max(1);
        let (width, height) = space.map_or(BOX, |(_, frame)| (frame.width, frame.height));
        let room = Room {
            width: side(width),
            height: side(height),
            fixed: None,
            bold: format.bold == Some(true),
            italic: format.italic == Some(true),
        };
        let source = Source {
            inventory,
            language: entry.info.book_language(),
            id: &entry.info.id,
        };
        let chosen = lookup.rows.iter();
        let chosen = chosen.filter(|(id, _)| lookup.selection.contains(id));
        let verses: Vec<_> = chosen.cloned().collect();
        let Some(words) = passage::boxed(&verses, &options, room, source) else {
            return self.refuse_verses(t!(Msg::VersesTooMany).into(), cx);
        };
        if self.locked() {
            return self.refuse_verses(t!(Msg::CollectionBusy).into(), cx);
        }
        if let Some((at, _)) = space {
            let filled = self.change_elements(cx, |elements| {
                let element = &mut elements.list[at];
                element.words = words;
                element.format = format.over(&element.format);
                Some(at)
            });
            return filled || self.refuse_verses(self.status.clone(), cx);
        }
        let mut frame = canvas::middle(BOX.0, BOX.1);
        if let Some((x, y)) = at {
            // All of it on the slide.
            let start = |middle: f32, side: u32, whole: u32| {
                let start = middle.round() as i32 - (side / 2) as i32;
                start.clamp(0, (whole - side) as i32)
            };
            frame.left = start(x, BOX.0, CANVAS.0);
            frame.top = start(y, BOX.1, CANVAS.1);
        }
        let mut element = Element::text(frame);
        element.words = words;
        element.format = format;
        // The status line has the reason, such as a slide that is full.
        self.place_element(element, cx) || self.refuse_verses(self.status.clone(), cx)
    }

    /// Says why in the list, or in the status line once that is closed.
    pub(super) fn refuse_verses(&mut self, why: String, cx: &mut Context<Self>) -> bool {
        self.lookup.no_enter();
        match self.pane.menu {
            Some(_) => self.lookup.note = Some((why, true)),
            None => self.reject_status(why),
        }
        cx.notify();
        false
    }

    /// The toolbar's Scripture button with its list.
    pub(super) fn verse_button(&self, enabled: bool, cx: &mut Context<Self>) -> Div {
        let open = self.pane.menu.as_ref().map(|open| open.menu) == Some(Menu::Verses);
        let enabled = enabled && scripture_options(cx).is_some();
        let button = self.control(VERSES, t!(Msg::EditorScripture), enabled, false, cx);
        div()
            .relative()
            .flex_shrink_0()
            .child(button)
            .when(open, |d| {
                let list = self.verse_popover(cx);
                d.child(self.popover(list, cx))
            })
    }

    fn verse_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        let lookup = &self.lookup;
        let bibles = lookup.bibles.iter().map(|entry| {
            let id = entry.info.id.clone();
            let chosen = lookup.current.as_ref() == Some(&id);
            let usable = matches!(entry.state, State::Ready { .. });
            let (name, aid) = (translation_label(entry), format!("verse-bible-{id}"));
            div()
                .id(SharedString::from(aid.clone()))
                .debug_selector(|| aid.clone())
                .role(Role::ListItem)
                .aria_label(name.clone())
                .aria_selected(chosen)
                .accessibility_id(aid.clone())
                .px_2()
                .py_1()
                .rounded(px(theme::RADIUS_SMALL))
                .truncate()
                .tooltip(StatusHint::builder(name.clone()))
                .text_color(rgb(if usable { theme::TEXT } else { theme::FAINT }))
                .when(chosen, |d| {
                    d.bg(rgb(theme::FOCUS_BG))
                        .text_color(rgb(theme::FOCUS_TEXT))
                })
                .when(usable, |d| {
                    d.cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |s, _, _, cx| s.choose_bible(id.clone(), cx)))
                })
                .child(name)
        });
        let bibles: Vec<_> = bibles.collect();
        let more = lookup
            .more
            .then(|| t!(Msg::ScriptureMoreResults, count = worker::MAX_HITS));
        let (line, error) = match &lookup.note {
            Some((note, error)) => (note.clone(), *error),
            None => (more.unwrap_or_else(|| t!(Msg::VersesHint).into()), false),
        };
        div()
            .w(px(BIBLES_W + LIST_W + 4.))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .h(px(28.))
                    .px_1()
                    .flex()
                    .items_center()
                    .rounded(px(theme::RADIUS))
                    .border_1()
                    .border_color(rgb(theme::FIELD_BORDER))
                    .on_action(cx.listener(|s, _: &text_input::Enter, _, cx| s.add_verses(cx)))
                    .on_action(cx.listener(|s, _: &text_input::Down, w, cx| {
                        s.pane.menu_focus.focus(w, cx);
                        if s.lookup.cursor.is_none() {
                            s.step_verse(true, false, cx);
                        }
                    }))
                    .child(lookup.field.clone()),
            )
            .child(
                div()
                    .h(px(LIST_H))
                    .flex()
                    .gap_1()
                    .child(
                        div()
                            .id("verse-bibles")
                            .role(Role::List)
                            .aria_label(t!(Msg::ScriptureTranslationsHeader))
                            .w(px(BIBLES_W))
                            .flex_shrink_0()
                            .overflow_y_scroll()
                            .children(bibles),
                    )
                    .child(self.verse_rows(cx)),
            )
            .child(
                div()
                    .id("verse-note")
                    .debug_selector(|| "verse-note".into())
                    .role(Role::Status)
                    .aria_label(line.clone())
                    .accessibility_id("verse-note")
                    .px_2()
                    .py_1()
                    .text_size(px(11.))
                    .text_color(rgb(if error { theme::ERROR } else { theme::MUTED }))
                    .child(line),
            )
            .into_any_element()
    }

    fn verse_rows(&self, cx: &mut Context<Self>) -> AnyElement {
        let lookup = &self.lookup;
        let frame = div()
            .id("verse-list")
            .debug_selector(|| "verse-list".into())
            .role(Role::List)
            .aria_label(t!(Msg::ScriptureVerseList))
            .w(px(LIST_W))
            .h_full()
            .flex_shrink_0();
        let Some((entry, inventory)) = lookup.bible().filter(|_| !lookup.rows.is_empty()) else {
            let sought = lookup.hits && !lookup.busy && !lookup.due;
            let text = match (lookup.wait.slow(), sought) {
                (true, _) => t!(Msg::ScriptureLoading),
                (_, true) => t!(Msg::ScriptureNoResults),
                _ => "",
            };
            let note = div().p_2().text_color(rgb(theme::MUTED)).child(text);
            return frame.child(note).into_any_element();
        };
        let (language, inventory) = (entry.info.book_language(), inventory.clone());
        let (rows, hits) = (lookup.rows.clone(), lookup.hits);
        let selection = lookup.selection.clone();
        let library = cx.weak_entity();
        let list = list(lookup.list.clone(), move |at, _, _| {
            let Some((id, text)) = rows.get(at).cloned() else {
                return Empty.into_any_element();
            };
            let selected = selection.contains(&id);
            let number = match hits {
                true => passage::label(&[id], &inventory, language),
                false => format!("{}:{}", id.chapter, id.verse),
            };
            let (clicked, dragged) = (library.clone(), library.clone());
            div()
                .id(("lookup-verse", at))
                .debug_selector(move || format!("lookup-verse-{at}"))
                .role(Role::ListItem)
                .aria_label(format!("{number} {text}"))
                .aria_selected(selected)
                .accessibility_id(format!("lookup-verse-{at}"))
                .w_full()
                .px_2()
                .py_1()
                .flex()
                .gap_2()
                .rounded(px(theme::RADIUS_SMALL))
                .cursor_pointer()
                .when(selected, |d| {
                    d.bg(rgb(theme::FOCUS_BG))
                        .text_color(rgb(theme::FOCUS_TEXT))
                })
                .when(!selected, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .on_click(move |event, window, cx| {
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        return;
                    }
                    let (modifiers, count) = (event.modifiers(), event.click_count());
                    let _ = clicked.update(cx, |s, cx| {
                        s.pane.menu_focus.focus(window, cx);
                        match count {
                            0 | 1 => {
                                s.lookup.clicked = Some(id);
                                s.mark_verse(at, modifiers, cx);
                            }
                            // A reply can have put another verse under the pointer.
                            _ if s.lookup.clicked != Some(id)
                                || !s.lookup.selection.contains(&id) => {}
                            // These, not those of a reply that is under way.
                            _ => {
                                if s.put_verses(None, cx) {
                                    s.close_lookup();
                                }
                            }
                        }
                    });
                })
                .on_drag(VerseDrag, move |_, grabbed, _, cx| {
                    let label = dragged.update(cx, |s, cx| s.drag_verses(at, cx));
                    let text = label.unwrap_or_default().into();
                    cx.new(|_| DragLabel { text, grabbed })
                })
                .child(
                    div()
                        .w(px(if hits { 110. } else { 40. }))
                        .flex_shrink_0()
                        .when(!selected, |d| d.text_color(rgb(theme::MUTED)))
                        .child(number),
                )
                .child(div().flex_1().min_w_0().child(text))
                .into_any_element()
        });
        frame.child(list.size_full()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{action, caret, fixture};
    use super::*;
    use core::prelude::v1::test;
    use sela::scripture::{Book, TranslationInfo};

    fn v(chapter: u16, verse: u16) -> VerseId {
        VerseId::new(Book::from_number(43).unwrap(), chapter, verse).unwrap()
    }

    /// John 3:15-18 and 4:1-40 in `SYA`, John 3:16-17 in `SYB`.
    fn bundles() -> Vec<Bundle> {
        let info = |id: &str| TranslationInfo {
            id: id.into(),
            name: format!("Synthetic {id}"),
            language: "en".into(),
            rights: "Synthetic test text".into(),
            source: "test".into(),
            redistributable: true,
            bundled: true,
        };
        let long = "a steady synthetic cadence for the reader to follow";
        let a: Vec<_> = (15..=18)
            .map(|n| {
                (
                    v(3, n),
                    format!("Alpha {n} light{}", if n == 15 { " acts" } else { "" }),
                )
            })
            .chain((1..=40).map(|n| (v(4, n), format!("{long} {n}"))))
            .collect();
        let b = [16, 17].map(|n| (v(3, n), format!("Beta {n} lamp")));
        vec![
            bundled::synthetic("SYA", &info("SYA"), &a),
            bundled::synthetic("SYB", &info("SYB"), &b),
        ]
    }

    type Fixture = (tempfile::TempDir, VisualTestContext, Entity<Library>);

    fn editor(cx: &mut TestAppContext) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let (mut cx, view) = fixture(cx, dir.path().join("library.sqlite"));
        cx.simulate_resize(size(px(1180.), px(740.)));
        cx.update(|window, _| window.activate_window());
        view.update(&mut cx, |v, _| v.lookup.bundles = bundles());
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.simulate_input("Amazing grace");
        cx.run_until_parked();
        (dir, cx, view)
    }

    fn until(
        cx: &mut VisualTestContext,
        view: &Entity<Library>,
        what: &str,
        done: impl Fn(&Library) -> bool,
    ) {
        let end = Instant::now() + Duration::from_secs(10);
        while !view.read_with(cx, |v, _| done(v)) {
            assert!(Instant::now() < end, "{what}");
            view.update(cx, |v, cx| v.poll(cx));
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(2));
        }
        cx.run_until_parked();
    }

    fn open(cx: &mut VisualTestContext, view: &Entity<Library>) {
        action(cx, view, VERSES);
        cx.run_until_parked();
    }

    /// The verses found for what is typed now.
    fn found(cx: &mut VisualTestContext, view: &Entity<Library>, text: &str) {
        cx.simulate_input(text);
        cx.run_until_parked();
        until(cx, view, text, |v| !v.lookup.busy && !v.lookup.due);
    }

    fn is_open(cx: &VisualTestContext, view: &Entity<Library>) -> bool {
        view.read_with(cx, |v, _| v.pane.menu.is_some())
    }

    fn boxes(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<Element> {
        view.read_with(cx, |v, _| v.draft.sections[0].elements.list.clone())
    }

    fn selected(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<(u16, u16)> {
        view.read_with(cx, |v, _| {
            let ids = v.lookup.selection.iter();
            ids.map(|id| (id.chapter, id.verse)).collect()
        })
    }

    fn click(cx: &mut VisualTestContext, id: &'static str, count: usize, modifiers: Modifiers) {
        let position = cx.debug_bounds(id).expect(id).center();
        for click_count in 1..=count {
            cx.simulate_event(MouseDownEvent {
                position,
                modifiers,
                click_count,
                button: MouseButton::Left,
                ..Default::default()
            });
            cx.simulate_event(MouseUpEvent {
                position,
                modifiers,
                click_count,
                button: MouseButton::Left,
            });
        }
        cx.run_until_parked();
    }

    /// From the list to the middle of the slide.
    fn drag(cx: &mut VisualTestContext, id: &'static str) {
        let none = Modifiers::default();
        let from = cx.debug_bounds(id).expect(id).center();
        let to = cx.debug_bounds("slide-canvas").unwrap().center();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.simulate_mouse_move(from + point(px(9.), px(9.)), MouseButton::Left, none);
        cx.simulate_mouse_move(to, MouseButton::Left, none);
        cx.simulate_mouse_up(to, MouseButton::Left, none);
        cx.run_until_parked();
    }

    fn settled(cx: &mut VisualTestContext, view: &Entity<Library>) {
        until(cx, view, "the rows", |v| !v.lookup.busy && !v.lookup.due);
    }

    fn rows(cx: &VisualTestContext, view: &Entity<Library>) -> usize {
        view.read_with(cx, |v, _| v.lookup.rows.len())
    }

    #[gpui::test]
    fn verses_go_into_the_empty_box_of_a_scripture_slide(cx: &mut TestAppContext) {
        use sela::element::{Elements, Role as Holds, SlideKind};
        let (_dir, mut cx, view) = editor(cx);
        let mut song = super::super::blank_presentation();
        song.sections[0].elements = Elements::of_kind(SlideKind::Scripture);
        view.update(&mut cx, |v, cx| {
            v.begin(song, None, cx);
            v.set_chosen(Some(0));
        });
        // As a double click on the box does.
        cx.update(|w, cx| {
            let focus = view.read(cx).canvas_focus().clone();
            focus.focus(w, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(is_open(&cx, &view), "the lookup opens");
        settled(&mut cx, &view);
        found(&mut cx, &view, "John 3:16");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let filled = boxes(&cx, &view);
        assert_eq!(filled.len(), 1);
        assert_eq!(filled[0].role, Some(Holds::Scripture));
        assert!(filled[0].words.contains("Alpha 16 light"));
        let cell = view.read_with(&cx, |v, cx| v.cells[0][LYRICS].read(cx).text().to_owned());
        assert_eq!(cell, filled[0].words);
        // The box is taken: more verses are a text box beside it.
        open(&mut cx, &view);
        settled(&mut cx, &view);
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 3:17");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let both = boxes(&cx, &view);
        assert_eq!(both.len(), 2);
        assert_eq!((&both[0], both[1].role), (&filled[0], None));
    }

    #[gpui::test]
    fn verses_leave_a_locked_box_empty(cx: &mut TestAppContext) {
        use sela::element::{Elements, SlideKind};
        let (_dir, mut cx, view) = editor(cx);
        let mut song = super::super::blank_presentation();
        song.sections[0].elements = Elements::of_kind(SlideKind::Scripture);
        song.sections[0].elements.list[0].locked = true;
        view.update(&mut cx, |v, cx| v.begin(song, None, cx));
        cx.run_until_parked();
        open(&mut cx, &view);
        settled(&mut cx, &view);
        found(&mut cx, &view, "John 3:16");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let both = boxes(&cx, &view);
        assert_eq!((both.len(), &*both[0].words), (2, ""));
        assert!(both[1].words.contains("Alpha 16 light"));
    }

    #[gpui::test]
    fn rows_are_never_those_of_another_bible(cx: &mut TestAppContext) {
        let (dir, mut cx, view) = editor(cx);
        // A file that is no Bible is listed first, and cannot be chosen.
        let folder = view.read_with(&cx, |v, _| v.backdrops.profile.clone().unwrap());
        let folder = folder.join("Scripture");
        std::fs::create_dir_all(&folder).unwrap();
        let broken = format!("AAA.{}", sela::scripture::store::EXTENSION);
        std::fs::write(folder.join(broken), "no Bible").unwrap();
        open(&mut cx, &view);
        found(&mut cx, &view, "John 4:7");
        let current = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.lookup.current.clone());
        assert_eq!(view.read_with(&cx, |v, _| v.lookup.bibles.len()), 3);
        assert_eq!(current(&cx).as_deref(), Some("SYA"));
        click(&mut cx, "verse-bible-AAA", 1, Modifiers::default());
        cx.simulate_keystrokes("left");
        assert_eq!(
            (current(&cx).as_deref(), rows(&cx, &view)),
            (Some("SYA"), 40)
        );
        // SYB has no such chapter.
        click(&mut cx, "verse-bible-SYB", 1, Modifiers::default());
        assert_eq!(
            (current(&cx).as_deref(), rows(&cx, &view)),
            (Some("SYB"), 0)
        );
        settled(&mut cx, &view);
        assert_eq!(rows(&cx, &view), 0);
        // Of two quick changes the second keeps what was chosen before the first.
        cx.simulate_keystrokes("left");
        settled(&mut cx, &view);
        cx.update(|w, cx| {
            let field = view.read(cx).lookup.field.read(cx).focus_handle(cx);
            field.focus(w, cx);
        });
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 3:16");
        click(&mut cx, "lookup-verse-2", 1, Modifiers::default());
        cx.simulate_keystrokes("right left");
        settled(&mut cx, &view);
        assert_eq!(current(&cx).as_deref(), Some("SYA"));
        assert_eq!(selected(&cx, &view), [(3, 17)]);
        // Another editor's choice is not this one's.
        cx.simulate_keystrokes("escape");
        cx.update(|_, cx| cx.set_global(LastBible("SYB".into())));
        open(&mut cx, &view);
        settled(&mut cx, &view);
        assert_eq!(current(&cx).as_deref(), Some("SYA"));
        // One that is gone when the list opens again.
        cx.simulate_keystrokes("escape");
        view.update(&mut cx, |v, cx| {
            v.poll(cx);
            v.lookup.bundles.remove(0);
        });
        for file in std::fs::read_dir(&folder).unwrap() {
            let path = file.unwrap().path();
            if path.to_string_lossy().contains("SYA") {
                std::fs::remove_file(path).unwrap();
            }
        }
        open(&mut cx, &view);
        settled(&mut cx, &view);
        assert_eq!(current(&cx).as_deref(), Some("SYB"));
        let first = view.read_with(&cx, |v, _| v.lookup.rows[0].1.clone());
        assert_eq!((first.as_str(), rows(&cx, &view)), ("Beta 16 lamp", 2));
        drop(dir);
    }

    #[gpui::test]
    fn what_is_added_is_what_was_asked_for(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        open(&mut cx, &view);
        found(&mut cx, &view, "John 3:16");
        // Enter is of what was typed then, not of what is typed after it.
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("John 3:17");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("-18");
        settled(&mut cx, &view);
        assert_eq!(selected(&cx, &view), [(3, 17), (3, 18)]);
        assert_eq!(boxes(&cx, &view), []);
        // The list closes before the reply, and has it when it opens again.
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 4:1");
        cx.simulate_input("7");
        assert!(view.read_with(&cx, |v, _| v.lookup.busy && !v.lookup.due));
        cx.simulate_keystrokes("enter escape");
        view.update(&mut cx, |v, cx| v.poll(cx));
        open(&mut cx, &view);
        settled(&mut cx, &view);
        assert_eq!(selected(&cx, &view), [(4, 17)]);
        assert_eq!(boxes(&cx, &view), []);
        // A double-click adds the verse under it, also while others are looked up.
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 3:16");
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("John 4:7");
        cx.run_until_parked();
        assert!(view.read_with(&cx, |v, _| v.lookup.busy));
        click(&mut cx, "lookup-verse-2", 2, Modifiers::default());
        let words = boxes(&cx, &view).remove(0).words;
        assert!(words.ends_with("\nJohn 3:17 (SYA)"), "{words}");
        // A click on a row that a reply took away does nothing.
        open(&mut cx, &view);
        settled(&mut cx, &view);
        view.update(&mut cx, |v, cx| v.mark_verse(40, Modifiers::default(), cx));
        assert_eq!(selected(&cx, &view), [(4, 7)]);
        // The list closes when the keys go elsewhere.
        caret(&mut cx, &view, 0, LYRICS, 0);
        assert!(!is_open(&cx, &view));
    }

    #[gpui::test]
    fn a_late_reply_changes_no_choice(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        let none = Modifiers::default();
        open(&mut cx, &view);
        found(&mut cx, &view, "John 3:16");
        click(&mut cx, "lookup-verse-2", 1, none);
        // Closed and opened again before the translations are read.
        for _ in 0..2 {
            cx.simulate_keystrokes("escape");
            view.update(&mut cx, |v, cx| v.poll(cx));
            open(&mut cx, &view);
        }
        settled(&mut cx, &view);
        assert_eq!(selected(&cx, &view), [(3, 17)]);
        // The rows change between the clicks, and with them what is selected.
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input("John 4:7");
        cx.run_until_parked();
        let position = cx.debug_bounds("lookup-verse-2").unwrap().center();
        for click_count in [1, 2] {
            cx.simulate_event(MouseDownEvent {
                position,
                click_count,
                button: MouseButton::Left,
                ..Default::default()
            });
            cx.simulate_event(MouseUpEvent {
                position,
                click_count,
                button: MouseButton::Left,
                ..Default::default()
            });
            settled(&mut cx, &view);
        }
        assert_eq!(selected(&cx, &view), [(4, 7)]);
        assert_eq!(boxes(&cx, &view), []);
        // Ctrl takes the only one away with the first click.
        cx.update(|w, cx| {
            let field = view.read(cx).lookup.field.read(cx).focus_handle(cx);
            field.focus(w, cx);
        });
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 3:16");
        click(&mut cx, "lookup-verse-1", 2, Modifiers::secondary_key());
        assert_eq!(selected(&cx, &view), []);
        assert_eq!(view.read_with(&cx, |v, _| v.lookup.note.clone()), None);
        click(&mut cx, "lookup-verse-1", 1, none);
        // Pasted, then another translation at once: it is the pasted verse.
        cx.update(|w, cx| {
            let field = view.read(cx).lookup.field.read(cx).focus_handle(cx);
            field.focus(w, cx);
        });
        cx.write_to_clipboard(ClipboardItem::new_string("John 3:17".into()));
        cx.simulate_keystrokes("ctrl-a ctrl-v");
        click(&mut cx, "verse-bible-SYB", 1, none);
        cx.simulate_keystrokes("enter");
        until(&mut cx, &view, "the text box", |v| v.element().is_some());
        let words = boxes(&cx, &view).remove(0).words;
        assert!(words.ends_with("\nJohn 3:17 (SYB)"), "{words}");
    }

    #[gpui::test]
    fn an_undo_takes_no_verses_to_another_slide(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            let mut second = song.sections[0].clone();
            second.id = SectionId::allocate();
            song.sections.push(second);
            v.begin(song, None, cx);
        });
        cx.run_until_parked();
        caret(&mut cx, &view, 0, LYRICS, 0);
        cx.simulate_input("Oh ");
        caret(&mut cx, &view, 1, LYRICS, 0);
        open(&mut cx, &view);
        cx.simulate_input("John 3:16");
        cx.simulate_keystrokes("enter ctrl-z");
        cx.run_until_parked();
        assert_eq!(view.read_with(&cx, |v, _| v.section), 0);
        settled(&mut cx, &view);
        let empty = |v: &Library| v.draft.sections.iter().all(|s| s.elements.is_empty());
        assert!(view.read_with(&cx, |v, _| empty(v)));
    }

    #[gpui::test]
    fn verses_wait_for_a_save_and_a_full_slide_is_said(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        let hold = |cx: &mut VisualTestContext, pending| {
            view.update(cx, |v, cx| {
                v.pending = pending;
                v.poll(cx);
            });
            cx.run_until_parked();
        };
        open(&mut cx, &view);
        found(&mut cx, &view, "John 3:16");
        // The Enter is not for a song that is opened meanwhile.
        hold(&mut cx, Some(Pending::Catalog));
        cx.simulate_keystrokes("enter");
        view.update(&mut cx, |v, cx| v.begin(blank(), None, cx));
        hold(&mut cx, None);
        assert!(is_open(&cx, &view));
        assert_eq!(boxes(&cx, &view), []);
        hold(&mut cx, Some(Pending::Catalog));
        cx.simulate_keystrokes("enter");
        hold(&mut cx, Some(Pending::Catalog));
        assert_eq!(boxes(&cx, &view), []);
        hold(&mut cx, None);
        assert_eq!(boxes(&cx, &view).len(), 1);
        open(&mut cx, &view);
        settled(&mut cx, &view);
        // Others are told to try again.
        let busy = t!(Msg::CollectionBusy);
        let said = |cx: &VisualTestContext| {
            let note = view.read_with(cx, |v, _| v.lookup.note.clone());
            note.map(|(text, _)| text)
        };
        hold(&mut cx, Some(Pending::Catalog));
        cx.simulate_keystrokes("enter");
        click(&mut cx, "lookup-verse-1", 2, Modifiers::default());
        assert_eq!(said(&cx).as_deref(), Some(busy));
        // The Enter before it is refused with it.
        hold(&mut cx, None);
        assert_eq!(boxes(&cx, &view).len(), 1);
        cx.simulate_keystrokes("escape");
        open(&mut cx, &view);
        settled(&mut cx, &view);
        assert_eq!(said(&cx), None, "the save is over");
        // The reason for a drop outlasts the save.
        view.update(&mut cx, |v, cx| v.refresh(cx));
        cx.run_until_parked();
        drag(&mut cx, "lookup-verse-2");
        let status = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.status.clone());
        assert_eq!(status(&cx), busy);
        until(&mut cx, &view, "the library", |v| v.pending.is_none());
        assert_eq!(status(&cx), busy);
        // As a save does when it is over.
        view.update(&mut cx, |v, cx| v.refresh(cx));
        until(&mut cx, &view, "the library", |v| v.pending.is_none());
        assert_eq!(status(&cx), busy);
        assert_eq!(boxes(&cx, &view).len(), 1);
        // Also when it ends before the next frame.
        open(&mut cx, &view);
        settled(&mut cx, &view);
        hold(&mut cx, Some(Pending::Catalog));
        let none = Modifiers::default();
        let from = cx.debug_bounds("lookup-verse-1").unwrap().center();
        let to = cx.debug_bounds("slide-canvas").unwrap().origin + point(px(12.), px(12.));
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.simulate_mouse_move(from + point(px(9.), px(9.)), MouseButton::Left, none);
        cx.simulate_mouse_move(to, MouseButton::Left, none);
        cx.run_until_parked();
        view.update(&mut cx, |v, _| v.pending = None);
        cx.simulate_mouse_up(to, MouseButton::Left, none);
        cx.run_until_parked();
        assert_eq!(boxes(&cx, &view).len(), 1);
        let most = sela::element::MAX_ELEMENTS;
        view.update(&mut cx, |v, cx| {
            for _ in 0..most {
                v.place_element(Element::text(canvas::middle(300, 200)), cx);
            }
        });
        cx.run_until_parked();
        open(&mut cx, &view);
        settled(&mut cx, &view);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(said(&cx), Some(t!(Msg::ElementsFull, max = most)));
        assert!(is_open(&cx, &view));
    }

    #[gpui::test]
    fn a_typed_reference_and_enter_add_a_text_box(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        open(&mut cx, &view);
        // Before any Bible was read.
        cx.simulate_input("John 3:16-17");
        cx.simulate_keystrokes("enter");
        assert_eq!(boxes(&cx, &view), []);
        until(&mut cx, &view, "the text box", |v| v.element().is_some());
        let added = boxes(&cx, &view).remove(0);
        let words = added.words.replace('\n', " ");
        assert_eq!(
            words,
            "\u{b9}\u{2076} Alpha 16 light \u{b9}\u{2077} Alpha 17 light John 3:16-17 (SYA)"
        );
        assert!(added.words.ends_with("\nJohn 3:16-17 (SYA)"));
        assert_eq!((added.frame.left, added.frame.top), (160, 190));
        // It is drawn as it is, the list is closed, and the slide has the keys.
        view.read_with(&cx, |v, _| {
            let preview = v.preview.as_ref().unwrap();
            assert!(preview.image.is_some() && preview.warning.is_none());
        });
        assert!(!is_open(&cx, &view));
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        assert_eq!(boxes(&cx, &view)[0].frame.left, 170);
        cx.simulate_keystrokes("ctrl-z ctrl-z");
        cx.run_until_parked();
        assert_eq!(boxes(&cx, &view), []);
        // The worker lets go of the files with the list.
        view.update(&mut cx, |v, cx| v.poll(cx));
        assert!(view.read_with(&cx, |v, _| v.lookup.worker.is_none()));
    }

    #[gpui::test]
    fn words_find_verses_and_several_are_chosen(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        open(&mut cx, &view);
        found(&mut cx, &view, "light");
        let rows = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.lookup.rows.len());
        assert_eq!((rows(&cx), selected(&cx, &view)), (4, vec![]));
        // Enter without a choice takes the first one and adds nothing yet.
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(selected(&cx, &view), [(3, 15)]);
        assert_eq!(boxes(&cx, &view), []);
        cx.simulate_keystrokes("down down shift-down shift-down");
        assert_eq!(selected(&cx, &view), [(3, 16), (3, 17), (3, 18)]);
        click(&mut cx, "lookup-verse-0", 1, Modifiers::default());
        click(&mut cx, "lookup-verse-2", 1, Modifiers::secondary_key());
        assert_eq!(selected(&cx, &view), [(3, 15), (3, 17)]);
        assert_eq!(boxes(&cx, &view), []);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let words = boxes(&cx, &view).remove(0).words;
        assert!(words.ends_with("\nJohn 3:15, 17 (SYA)"), "{words}");
        // The list is as it was, and a double-click adds the verse under it.
        open(&mut cx, &view);
        until(&mut cx, &view, "the Bibles", |v| !v.lookup.busy);
        assert_eq!((rows(&cx), selected(&cx, &view).len()), (4, 2));
        click(&mut cx, "lookup-verse-3", 2, Modifiers::default());
        let words = boxes(&cx, &view).remove(1).words;
        assert!(words.ends_with("\nJohn 3:18 (SYA)"), "{words}");
        // A click elsewhere closes the list and adds nothing.
        open(&mut cx, &view);
        caret(&mut cx, &view, 0, LYRICS, 0);
        assert!(!is_open(&cx, &view));
        assert_eq!(boxes(&cx, &view).len(), 2);
    }

    #[gpui::test]
    fn another_bible_keeps_the_verses_and_is_remembered(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        let used = |options, translation: &str| ScriptureUse {
            options,
            translation: Some(translation.into()),
        };
        // The translation of the Scriptures tab comes first.
        cx.update(|_, cx| cx.set_global(used(Some(Options::default()), "SYB")));
        open(&mut cx, &view);
        found(&mut cx, &view, "John 3:17");
        let current = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.lookup.current.clone());
        assert_eq!(current(&cx).as_deref(), Some("SYB"));
        click(&mut cx, "lookup-verse-0", 1, Modifiers::default());
        cx.simulate_keystrokes("left");
        until(&mut cx, &view, "SYA", |v| v.lookup.rows.len() == 4);
        assert_eq!(selected(&cx, &view), [(3, 16)], "not the typed one");
        click(&mut cx, "verse-bible-SYB", 1, Modifiers::default());
        until(&mut cx, &view, "SYB", |v| v.lookup.rows.len() == 2);
        cx.simulate_keystrokes("escape");
        cx.update(|_, cx| {
            let options = Options {
                numbers: false,
                place: passage::Place::Before,
                words_font: sela::slides::VerseFont {
                    color: Some([255, 230, 0]),
                    ..Default::default()
                },
                ..Options::default()
            };
            cx.set_global(used(Some(options), "SYA"));
        });
        // Another window begins with the one chosen last.
        view.update(&mut cx, |v, cx| {
            v.lookup = Lookup::new(cx);
            v.lookup.bundles = bundles();
            v.canvas.subscriptions.clear();
            cx.notify();
        });
        cx.run_until_parked();
        open(&mut cx, &view);
        cx.simulate_input("John 3:16");
        cx.simulate_keystrokes("enter");
        until(&mut cx, &view, "the text box", |v| v.element().is_some());
        let added = boxes(&cx, &view).remove(0);
        assert_eq!(added.words, "John 3:16 (SYB)\nBeta 16 lamp");
        assert_eq!(added.format.color, Some([255, 230, 0]));
        // Without scripture support there is no list.
        cx.update(|_, cx| cx.set_global(used(None, "SYA")));
        cx.run_until_parked();
        open(&mut cx, &view);
        assert!(!is_open(&cx, &view));
    }

    #[gpui::test]
    fn verses_are_dragged_to_their_place(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        open(&mut cx, &view);
        found(&mut cx, &view, "John 3:16-17");
        let none = Modifiers::default();
        let from = cx.debug_bounds("lookup-verse-2").unwrap().center();
        let slide = cx.debug_bounds("slide-canvas").unwrap();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.simulate_mouse_move(from + point(px(9.), px(9.)), MouseButton::Left, none);
        cx.run_until_parked();
        assert!(!is_open(&cx, &view), "the list is out of the way");
        assert!(cx.debug_bounds("drag-label").is_some());
        let to = slide.center() + point(px(20.), px(-30.));
        cx.simulate_mouse_move(to, MouseButton::Left, none);
        cx.simulate_mouse_up(to, MouseButton::Left, none);
        cx.run_until_parked();
        let added = boxes(&cx, &view);
        assert_eq!(added.len(), 1);
        assert!(added[0].words.ends_with("John 3:16-17 (SYA)"));
        let at = view.read_with(&cx, |v, _| v.canvas.place(to));
        let middle = (added[0].frame.left + 800, added[0].frame.top + 350);
        assert!((middle.0 as f32 - at.0).abs() <= 1. && (middle.1 as f32 - at.1).abs() <= 1.);
        // One that is not among the selected goes alone.
        open(&mut cx, &view);
        until(&mut cx, &view, "the Bibles", |v| !v.lookup.busy);
        let from = cx.debug_bounds("lookup-verse-3").unwrap().center();
        cx.simulate_mouse_down(from, MouseButton::Left, none);
        cx.simulate_mouse_move(from + point(px(9.), px(9.)), MouseButton::Left, none);
        let corner = view.read_with(&cx, |v, _| v.canvas.slide.get().bottom_right());
        cx.simulate_mouse_move(corner, MouseButton::Left, none);
        cx.simulate_mouse_up(corner, MouseButton::Left, none);
        cx.run_until_parked();
        let alone = boxes(&cx, &view).remove(1);
        assert!(alone.words.ends_with("John 3:18 (SYA)"));
        // All of its box is on the slide.
        assert_eq!((alone.frame.left, alone.frame.top), (320, 380));
    }

    #[gpui::test]
    fn what_cannot_be_found_or_added_is_said(cx: &mut TestAppContext) {
        let (_dir, mut cx, view) = editor(cx);
        let note = |cx: &VisualTestContext| {
            let note = view.read_with(cx, |v, _| v.lookup.note.clone());
            note.map(|(text, _)| text)
        };
        open(&mut cx, &view);
        found(&mut cx, &view, "John 4");
        assert_eq!(note(&cx), None);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(note(&cx).as_deref(), Some(t!(Msg::VersesTooMany)));
        assert!(is_open(&cx, &view));
        assert_eq!(boxes(&cx, &view), []);
        // Dropped they are too many as well. The list is closed by then.
        drag(&mut cx, "lookup-verse-1");
        let status = |cx: &VisualTestContext| view.read_with(cx, |v, _| v.status.clone());
        assert_eq!(status(&cx), t!(Msg::VersesTooMany));
        assert_eq!(boxes(&cx, &view), []);
        // The next choice is a new one.
        open(&mut cx, &view);
        until(&mut cx, &view, "the Bibles", |v| !v.lookup.busy);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(note(&cx).as_deref(), Some(t!(Msg::VersesTooMany)));
        click(&mut cx, "lookup-verse-1", 1, Modifiers::default());
        assert_eq!(note(&cx), None);
        cx.update(|w, cx| {
            let field = view.read(cx).lookup.field.read(cx).focus_handle(cx);
            field.focus(w, cx);
        });
        cx.run_until_parked();
        // The rows stay for a reference that is not there.
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 9:1");
        assert_eq!(note(&cx).as_deref(), Some("John 9 is not in SYA"));
        assert_eq!(view.read_with(&cx, |v, _| v.lookup.rows.len()), 40);
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 4:7");
        assert_eq!(selected(&cx, &view), [(4, 7)]);
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "John 9:1");
        cx.simulate_keystrokes("enter enter");
        cx.run_until_parked();
        assert_eq!(boxes(&cx, &view), [], "not the verse found before");
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "x");
        assert_eq!(note(&cx).as_deref(), Some(t!(Msg::ScriptureSearchShort)));
        cx.simulate_keystrokes("enter enter");
        cx.run_until_parked();
        assert_eq!(boxes(&cx, &view), [], "nor the first of them");
        // The name of a book is also a word.
        cx.simulate_keystrokes("ctrl-a");
        found(&mut cx, &view, "acts");
        assert_eq!(view.read_with(&cx, |v, _| v.lookup.rows.len()), 1);
        assert_eq!(note(&cx).as_deref(), Some("Type a chapter after Acts"));
        cx.simulate_keystrokes("ctrl-a backspace");
        cx.run_until_parked();
        assert_eq!(view.read_with(&cx, |v, _| v.lookup.rows.len()), 0);
        assert_eq!(note(&cx), None);
    }
}
