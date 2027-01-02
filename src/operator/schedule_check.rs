//! Check Schedule for changes… (M1-09c, EW8-OBS-110): items the library does
//! not have, or has otherwise. The operator chooses for each whether the
//! library or the Schedule changes, and can look at both side by side. It also
//! comes up when a schedule is opened, unless that is off. Live keeps what it
//! has until the next Go Live.
use super::controls::{
    DropDown, DropDownEvent, DropDowns, Look, check_box, check_button, dialog_surface,
    dialog_title, drop_down, drop_down_row, push_button,
};
use super::preview_live::text_row;
use super::*;
use sela::{
    background::Background,
    deck,
    storage::{Checked, TakeOver},
};

const TAB: isize = DIALOG_TAB_INDEX - 200;
/// After the rows; each has its choice after it.
const REST_TAB: isize = DIALOG_TAB_INDEX - 40;
const WIDTH: f32 = 600.;
const LIST_H: f32 = 290.;
const ROW_H: f32 = 52.;
const PICTURE: (f32, f32) = (64., 36.);
const PICK_W: f32 = 168.;
const COMPARE_W: f32 = 760.;
const COMPARE_LIST_H: f32 = 230.;
/// Highest picture under the slides, and what else stands above and below it.
const COMPARE_PICTURE_H: f32 = 200.;
const COMPARE_REST_H: f32 = 330.;

/// What becomes of one item, in EasyWorship's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Nothing,
    Add,
    Replace,
    Update,
}

impl Action {
    const ALL: [Self; 4] = [Self::Nothing, Self::Add, Self::Replace, Self::Update];

    fn label(self) -> &'static str {
        t!(match self {
            Self::Nothing => Msg::CheckNothing,
            Self::Add => Msg::CheckAdd,
            Self::Replace => Msg::CheckReplace,
            Self::Update => Msg::CheckUpdate,
        })
    }
}

/// The focus handles after the rows, by place. Those of a side of Compare have
/// the right one after the left.
#[derive(Clone, Copy)]
enum Part {
    AllLibrary,
    AllSchedule,
    OnlyLyrics,
    Compare,
    OnOpen,
    Slides,
    Previous = 7,
    Next = 9,
    UseSchedule = 11,
    UseLibrary,
    Skip,
}

const PARTS: usize = Part::Skip as usize + 1;

struct Row {
    checked: Checked,
    /// As the Schedule shows it.
    item: Item,
    action: Action,
}

impl Row {
    fn can(&self, action: Action) -> bool {
        self.checked.resource.is_some() || matches!(action, Action::Nothing | Action::Add)
    }

    /// Whether it was made from what the library has.
    fn related(&self) -> bool {
        self.checked.resource.is_some() && self.checked.related
    }
}

/// The item in the Schedule, then what the library has.
struct Compare {
    sides: [Item; 2],
    /// Of each side, the slides that differ from the other one. Themes do not
    /// count: the check does not look at them either.
    changed: [Vec<bool>; 2],
    slide: [usize; 2],
    scroll: [ScrollHandle; 2],
    _fonts: Task<()>,
}

struct Review {
    why: Why,
    /// The schedule it is about.
    document: u64,
    rows: Vec<Row>,
    selected: usize,
    only_lyrics: bool,
    saving: bool,
    compare: Option<Compare>,
    lists: DropDowns<usize>,
    row_focus: Vec<FocusHandle>,
    pick_focus: Vec<FocusHandle>,
    focus: [FocusHandle; PARTS],
    scroll: ScrollHandle,
}

impl Review {
    fn new(why: Why, document: u64, rows: Vec<Row>, cx: &mut App) -> Self {
        let handles = |after: isize, cx: &mut App| {
            let handle = |index| {
                cx.focus_handle()
                    .tab_index(TAB + 2 * index as isize + after)
            };
            (0..rows.len()).map(handle).collect()
        };
        let mut review = Self {
            why,
            document,
            selected: 0,
            only_lyrics: false,
            saving: false,
            compare: None,
            lists: DropDowns::default(),
            row_focus: handles(0, cx),
            pick_focus: handles(1, cx),
            focus: std::array::from_fn(|part| {
                let tab = REST_TAB + part as isize;
                cx.focus_handle().tab_index(tab).tab_stop(true)
            }),
            scroll: ScrollHandle::new(),
            rows,
        };
        for at in 0..review.rows.len() {
            review.propose(at);
        }
        review
    }

    /// Whether another item already replaces the same song.
    fn replaced_by_another(&self, at: usize) -> bool {
        let song = |row: &Row| row.checked.resource.as_ref().map(|r| r.version);
        let wanted = song(&self.rows[at]);
        let mut others = self.rows.iter().enumerate().filter(|(row, _)| *row != at);
        others.any(|(_, row)| row.action == Action::Replace && song(row) == wanted)
    }

    /// Whether the same song is already added for another item.
    fn added_by_another(&self, at: usize) -> bool {
        let same = |row: &Row| row.checked.twin.unwrap_or(row.checked.version);
        let wanted = same(&self.rows[at]);
        let mut others = self.rows.iter().enumerate().filter(|(row, _)| *row != at);
        others.any(|(_, row)| row.action == Action::Add && same(row) == wanted)
    }

    /// How the library takes this item over: as something new unless it was
    /// made from what the library has. Nothing when another item does it.
    fn library_action(&self, at: usize) -> Action {
        match self.rows[at].related() {
            true if self.replaced_by_another(at) => Action::Nothing,
            true => Action::Replace,
            false if self.added_by_another(at) => Action::Nothing,
            false => Action::Add,
        }
    }

    /// What EasyWorship offers first: the library takes the item over. An item
    /// that is only behind the library follows it.
    fn propose(&mut self, at: usize) {
        self.rows[at].action = match self.rows[at].checked.older {
            true => Action::Update,
            false => self.library_action(at),
        };
    }

    /// The choices made in `old`, which was about the same schedule. An item
    /// whose song is another one by now has to be looked at again.
    fn keep_choices(&mut self, old: &Self) {
        let song = |row: &Row| row.checked.resource.as_ref().map(|r| r.version);
        self.only_lyrics = old.only_lyrics;
        for row in &mut self.rows {
            let version = row.checked.version;
            let before = old.rows.iter().find(|r| r.checked.version == version);
            let before = before.filter(|before| song(before) == song(row));
            row.action = before.map_or(Action::Nothing, |before| before.action);
        }
        let selected = old.rows[old.selected].checked.version;
        let selected = |row: &Row| row.checked.version == selected;
        self.selected = self.rows.iter().position(selected).unwrap_or(0);
    }

    /// One song can only be replaced by one item, and of equal ones only one is
    /// added.
    fn choose(&mut self, at: usize, action: Action) {
        if self.saving || !self.rows[at].can(action) {
            return;
        }
        if action == Action::Replace {
            let song = |row: &Row| row.checked.resource.as_ref().map(|r| r.version);
            let wanted = song(&self.rows[at]);
            for row in &mut self.rows {
                if row.action == Action::Replace && song(row) == wanted {
                    row.action = Action::Nothing;
                }
            }
        }
        if action == Action::Add {
            let same = |row: &Row| row.checked.twin.unwrap_or(row.checked.version);
            let wanted = same(&self.rows[at]);
            for row in &mut self.rows {
                if row.action == Action::Add && same(row) == wanted {
                    row.action = Action::Nothing;
                }
            }
        }
        self.rows[at].action = action;
    }

    fn flip(&mut self, at: usize) {
        if self.rows[at].action != Action::Nothing {
            self.choose(at, Action::Nothing);
        } else if !self.saving {
            self.propose(at);
            // Another item does it for this one: now it is this one.
            if let Some(action) = self.all(at, true)
                && self.rows[at].action == Action::Nothing
            {
                self.choose(at, action);
            }
        }
    }

    /// What the box for all items stands for in this one; `None` when the item
    /// has nothing to do with it.
    fn all(&self, at: usize, library: bool) -> Option<Action> {
        match (library, self.rows[at].related()) {
            (true, true) => Some(Action::Replace),
            (true, false) => Some(Action::Add),
            (false, true) => Some(Action::Update),
            (false, false) => None,
        }
    }

    fn all_chosen(&self, library: bool) -> bool {
        let mut some = false;
        let every = (0..self.rows.len()).all(|at| {
            let row = &self.rows[at];
            let Some(action) = self.all(at, library) else {
                return true;
            };
            some = true;
            let another = library && self.library_action(at) == Action::Nothing;
            row.action == action || another
        });
        some && every
    }

    fn choose_all(&mut self, library: bool) {
        let on = !self.all_chosen(library);
        for at in 0..self.rows.len() {
            let action = match self.all(at, library) {
                Some(_) if on && library => self.library_action(at),
                Some(action) if on => action,
                _ => Action::Nothing,
            };
            self.choose(at, action);
        }
    }
}

/// Why the check runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// Chosen in the menu: an answer is expected also when nothing differs.
    Asked,
    /// A schedule was opened.
    Opened,
    /// Something changed under the open window.
    Again,
}

#[derive(Default)]
pub(crate) struct ScheduleCheck {
    pub(crate) wanted: Option<Why>,
    /// Found, but another dialog is open or on its way.
    waiting: Option<Review>,
    review: Option<Review>,
}

impl ScheduleCheck {
    pub(crate) fn close(&mut self) {
        self.review = None;
    }

    /// Backgrounds the open window shows.
    pub(crate) fn backgrounds(&self) -> impl Iterator<Item = &Background> {
        let review = self.review.iter();
        let rows = review.clone().flat_map(|review| &review.rows);
        let first = rows.filter_map(|row| row.item.slides.first());
        let compared = review.filter_map(|review| review.compare.as_ref());
        let shown = compared.flat_map(|compare| {
            let sides = compare.sides.iter().zip(compare.slide);
            sides.filter_map(|(item, slide)| item.slides.get(slide))
        });
        first
            .chain(shown)
            .filter_map(|slide| slide.background.as_ref())
    }

    #[cfg(test)]
    pub(crate) fn probe(&self) -> Vec<(String, Action)> {
        let rows = self.review.iter().flat_map(|review| &review.rows);
        rows.map(|row| (row.item.title.clone(), row.action))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn probe_compare(&self) -> Option<[usize; 2]> {
        Some(self.review.as_ref()?.compare.as_ref()?.slide)
    }

    /// The words of the slides on both sides of Compare.
    #[cfg(test)]
    pub(crate) fn probe_compared(&self) -> Option<[Vec<String>; 2]> {
        let sides = &self.review.as_ref()?.compare.as_ref()?.sides;
        let words = |item: &Item| {
            item.slides
                .iter()
                .map(|slide| slide.said().into_owned())
                .collect()
        };
        Some(sides.each_ref().map(words))
    }
}

impl Operator {
    /// The next storage request of the check.
    pub(crate) fn take_check_job(&mut self) -> Option<(storage::Command, Request)> {
        let why = self.schedule_check.wanted.take()?;
        let entries = self.schedule.entries().iter();
        let songs = entries.filter(|entry| entry.scripture.is_none());
        let versions = songs.map(|entry| entry.version).collect();
        Some((
            storage::Command::CheckSchedule(versions),
            Request::ScheduleCheck(why, self.schedule.document()),
        ))
    }

    pub(crate) fn schedule_checked(
        &mut self,
        why: Why,
        document: u64,
        reply: Result<Reply, storage::Error>,
        cx: &mut Context<Self>,
    ) {
        let open = self.dialog == Some(Dialog::ScheduleCheck);
        // Closed meanwhile, or about a schedule that is gone.
        if document != self.schedule.document() || why == Why::Again && !open {
            return;
        }
        let checked = match reply {
            Ok(Reply::Checked(checked)) => checked,
            Ok(_) => return,
            Err(error) => {
                let error = format!("{error:?}");
                self.schedule_message = Some(t!(Msg::ScheduleStorageFailed, error = error));
                return;
            }
        };
        let rows: Vec<Row> = checked
            .into_iter()
            // One image or video: the Media tab has it.
            .filter(|checked| {
                let slides = &checked.song.sections;
                let file = slides.len() == 1 && slides[0].id == deck::MEDIA_SLIDE;
                !file || !deck::is_deck(&checked.song)
            })
            .map(|checked| {
                let entries = self.schedule.entries().iter();
                let entry = entries.clone().find(|e| e.version == checked.version);
                let id = entry.map(|entry| entry.id);
                let mut item = self.themed_entry(id, checked.version, &checked.song, checked.wish);
                if let Some(entry) = entry {
                    item.title = entry.name().to_owned();
                }
                Row {
                    checked,
                    item,
                    action: Action::Nothing,
                }
            })
            .collect();
        if rows.is_empty() {
            if why == Why::Asked {
                self.schedule_message = Some(t!(Msg::ScheduleUpToDate).into());
            }
            // What it was about is settled.
            if why == Why::Again {
                self.end_schedule_check();
            }
            return;
        }
        let mut review = Review::new(why, document, rows, cx);
        if why == Why::Again {
            if let Some(old) = &self.schedule_check.review {
                review.keep_choices(old);
            }
            self.schedule_check.review = Some(review);
            self.assets.focus_dialog = true;
        } else {
            self.schedule_check.waiting = Some(review);
        }
    }

    /// Closes the window from `poll`, unless another dialog took its place.
    fn end_schedule_check(&mut self) {
        if self.dialog == Some(Dialog::ScheduleCheck) {
            self.dialog = None;
            self.dialog_message = None;
        }
        self.schedule_check.close();
    }

    /// Shows what was found once no other dialog is open; the check of the
    /// files comes first. While something is live it does not come up by itself,
    /// for it would take the keys away from Live.
    pub(crate) fn poll_schedule_check(&mut self) -> bool {
        let document = self.schedule.document();
        let review = self.schedule_check.review.as_ref();
        if review.is_some_and(|review| review.document != document) {
            self.end_schedule_check();
            return true;
        }
        let Some(waiting) = &self.schedule_check.waiting else {
            return false;
        };
        if waiting.document != document || self.close_in_progress() {
            self.schedule_check.waiting = None;
            return false;
        }
        if self.assets.checking {
            return false;
        }
        let live = self.live.is_some() && self.output.is_some();
        if waiting.why == Why::Opened && live {
            let count = waiting.rows.len();
            self.schedule_message = Some(t!(Msg::CheckLater, count = count));
            self.schedule_check.waiting = None;
            return true;
        }
        if !self.show_dialog_later(Dialog::ScheduleCheck) {
            return false;
        }
        self.schedule_check.review = self.schedule_check.waiting.take();
        true
    }

    /// The items Update Schedule is chosen for, and what they become.
    fn checked_updates(&self) -> Vec<(EntryId, Version, sela::storage::Song)> {
        let review = self.schedule_check.review.iter();
        let rows = review.flat_map(|review| &review.rows);
        let rows = rows.filter(|row| row.action == Action::Update);
        rows.filter_map(|row| Some((row.checked.version, row.checked.resource.as_ref()?)))
            .flat_map(|(version, resource)| {
                let entries = self.schedule.entries().iter();
                let same = entries.filter(move |entry| entry.version == version);
                same.map(|entry| (entry.id, resource.version, resource.song.clone()))
            })
            .collect()
    }

    /// Import: the library first, then the Schedule, so nothing changes when
    /// the library cannot.
    pub(crate) fn confirm_schedule_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The list is about to be another one.
        let checking = self.schedule_check.wanted.is_some()
            || matches!(self.request, Some(Request::ScheduleCheck(..)));
        let Some(review) = &mut self.schedule_check.review else {
            return;
        };
        if review.saving || review.compare.is_some() || checking {
            return;
        }
        let chosen = review.rows.iter().filter(|r| r.action != Action::Nothing);
        let chosen: Vec<Version> = chosen.map(|row| row.checked.version).collect();
        let entries = self.schedule.entries().iter();
        let entries: Vec<_> = entries.filter(|e| chosen.contains(&e.version)).collect();
        // The library would get the words from before.
        if entries
            .iter()
            .any(|entry| crate::song_library::ask_item_editor(Some(entry.id), cx))
        {
            self.dialog_message = Some(t!(Msg::ItemEditorWaits).into());
            return;
        }
        let left = |version| !entries.iter().any(|entry| entry.version == version);
        if chosen.into_iter().any(left) {
            self.dialog_message = Some(t!(Msg::CheckConflict).into());
            self.schedule_check.wanted = Some(Why::Again);
            return;
        }
        let Some(review) = &self.schedule_check.review else {
            return;
        };
        let takes: Vec<TakeOver> = review
            .rows
            .iter()
            .filter(|row| matches!(row.action, Action::Add | Action::Replace))
            .map(|row| TakeOver {
                version: row.checked.version,
                replace: match row.action {
                    Action::Replace => row.checked.resource.as_ref().map(|r| r.version),
                    _ => None,
                },
                only_lyrics: review.only_lyrics,
            })
            .collect();
        if takes.is_empty() {
            self.update_checked_items(cx);
            self.close_dialog(window, cx);
        } else if self.queue(storage::Command::TakeOver(takes), Request::TakeOver) {
            self.dialog_message = None;
            if let Some(review) = &mut self.schedule_check.review {
                review.saving = true;
                review.lists.open = None;
            }
        } else {
            self.dialog_message = Some(t!(Msg::WaitScheduleBusy).into());
        }
    }

    pub(crate) fn taken_over(
        &mut self,
        reply: Result<Reply, storage::Error>,
        cx: &mut Context<Self>,
    ) {
        if let Some(review) = &mut self.schedule_check.review {
            review.saving = false;
        }
        // Another dialog may have taken its place, such as the question before
        // closing.
        let open = self.dialog == Some(Dialog::ScheduleCheck);
        match reply {
            Ok(_) => {
                self.catalog_stale = true;
                self.update_checked_items(cx);
                self.end_schedule_check();
            }
            Err(error) if !open => {
                self.schedule_message = Some(match error {
                    storage::Error::Conflict | storage::Error::Missing => {
                        t!(Msg::CheckConflictClosed).into()
                    }
                    error => t!(Msg::ScheduleStorageFailed, error = format!("{error:?}")),
                });
            }
            Err(storage::Error::Conflict | storage::Error::Missing) => {
                self.dialog_message = Some(t!(Msg::CheckConflict).into());
                self.schedule_check.wanted = Some(Why::Again);
            }
            Err(error) => {
                let error = format!("{error:?}");
                self.dialog_message = Some(t!(Msg::ScheduleStorageFailed, error = error));
            }
        }
    }

    /// Update Schedule for the items it was chosen for, and what was done.
    fn update_checked_items(&mut self, cx: &mut App) {
        let Some(review) = &self.schedule_check.review else {
            return;
        };
        let count = |action| review.rows.iter().filter(|r| r.action == action).count();
        let counts = (count(Action::Add), count(Action::Replace));
        let (mut updated, mut waits) = (0, false);
        for (id, version, song) in self.checked_updates() {
            // Words typed for it since Import.
            if crate::song_library::ask_item_editor(Some(id), cx) {
                waits = true;
                continue;
            }
            let chosen = schedule::entry_arrangement(&self.schedule, Some(id));
            let has = |chosen: &VariantId| song.variants.iter().any(|v| v.id == *chosen);
            self.schedule.set_arrangement(id, chosen.filter(has));
            self.schedule.set_version(id, version, song.title.clone());
            crate::song_library::close_item_editors(Some(id), cx);
            if self.selected_entry == Some(id) {
                self.selected_song = Some(version);
            }
            updated += 1;
        }
        self.schedule_message = Some(if waits {
            t!(Msg::ItemEditorWaits).into()
        } else if counts == (0, 0) && updated == 0 {
            t!(Msg::CheckNoChange).into()
        } else {
            t!(
                Msg::CheckDone,
                added = counts.0,
                replaced = counts.1,
                updated = updated
            )
        });
    }

    /// Esc and Cancel: an open list first, then Compare, then the window.
    pub(crate) fn leave_schedule_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.schedule_check.review {
            // The library is changing; its answer closes the window.
            Some(review) if review.saving => {}
            Some(review) if review.lists.open.is_some() => review.lists.open = None,
            Some(review) if review.compare.is_some() => {
                review.compare = None;
                let row = review.row_focus[review.selected].clone();
                row.focus(window, cx);
            }
            _ => self.close_dialog(window, cx),
        }
    }

    fn select_checked(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(review) = &mut self.schedule_check.review {
            review.selected = at.min(review.rows.len() - 1);
            review.scroll.scroll_to_item(review.selected);
            let row = review.row_focus[review.selected].clone();
            row.focus(window, cx);
        }
    }

    // -----------------------------------------------------------------------
    // Compare

    fn compare_checked(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let review = self.schedule_check.review.as_ref();
        let Some(row) = review.filter(|r| !r.saving).and_then(|r| r.rows.get(at)) else {
            return;
        };
        let Some(resource) = &row.checked.resource else {
            return;
        };
        let version = resource.version;
        let library = self.themed_entry(None, version, &resource.song, resource.wish);
        let own = slides::project(&row.checked.song, row.item.chosen).slides;
        let theirs = slides::project(&resource.song, None).slides;
        let differs = |a: &[Slide], b: &[Slide]| {
            let slides = a.iter().enumerate();
            let differs = slides.map(|(at, slide)| b.get(at) != Some(slide));
            differs.collect::<Vec<_>>()
        };
        let changed = [differs(&own, &theirs), differs(&theirs, &own)];
        // Both start at the first slide that is not the same.
        let firsts = changed.iter().filter_map(|c| c.iter().position(|c| *c));
        let first = firsts.min().unwrap_or(0);
        let mut sides = [row.item.clone(), library];
        // As written: capitals of Options could hide what differs.
        for (item, written) in sides.iter_mut().zip([&own, &theirs]) {
            if item.slides.len() == written.len() {
                let slides = item.slides.iter().zip(written);
                let slides = slides.map(|(slide, written)| {
                    let mut slide = slide.clone();
                    slide.text = written.text.clone();
                    for role in sela::element::Role::ALL {
                        let both = (
                            slide.elements.holding_mut(role),
                            written.elements.holding(role),
                        );
                        if let (Some(shown), Some(written)) = both {
                            shown.words = written.words.clone();
                        }
                    }
                    slide
                });
                item.slides = slides.collect();
            }
        }
        let slide = [0, 1].map(|side: usize| first.min(sides[side].slides.len().max(1) - 1));
        let scroll = [ScrollHandle::new(), ScrollHandle::new()];
        for side in 0..2 {
            scroll[side].scroll_to_item(slide[side]);
        }
        let slides = sides.each_ref().map(|item| item.slides.clone());
        let resolving = cx.background_executor().spawn(async move {
            let fonts = fonts::shared();
            slides.map(|slides| {
                let faces = slides.iter().map(|slide| slide.faces(|f| fonts.resolve(f)));
                faces.collect::<Vec<_>>()
            })
        });
        let resolve = cx.spawn(async move |this, cx| {
            let faces = resolving.await;
            let _ = this.update(cx, |this, cx| {
                let review = this.schedule_check.review.as_mut();
                if let Some(compare) = review.and_then(|review| review.compare.as_mut()) {
                    for (item, faces) in compare.sides.iter_mut().zip(faces) {
                        item.resolved = Some(faces.into());
                    }
                    cx.notify();
                }
            });
        });
        if let Some(review) = &mut self.schedule_check.review {
            review.selected = at;
            review.lists.open = None;
            review.compare = Some(Compare {
                sides,
                changed,
                slide,
                scroll,
                _fonts: resolve,
            });
            review.focus[Part::Slides as usize].focus(window, cx);
        }
    }

    fn step_compared(&mut self, side: usize, forward: bool) {
        let review = self.schedule_check.review.as_mut();
        if let Some(compare) = review.and_then(|review| review.compare.as_mut()) {
            let slide = compare.slide[side];
            let to = if forward {
                slide + 1
            } else {
                slide.saturating_sub(1)
            };
            if to < compare.sides[side].slides.len() {
                compare.slide[side] = to;
                compare.scroll[side].scroll_to_item(to);
            }
        }
    }

    /// The three buttons of Compare: the item gets its choice, and the next
    /// one that the library also has is compared.
    fn settle_compared(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(review) = &mut self.schedule_check.review else {
            return;
        };
        let at = review.selected;
        review.choose(at, action);
        review.compare = None;
        let next = (at + 1..review.rows.len()).find(|at| review.rows[*at].can(Action::Replace));
        match next {
            Some(next) => self.compare_checked(next, window, cx),
            None => self.controls[Control::DialogConfirm].focus(window, cx),
        }
    }

    // -----------------------------------------------------------------------
    // The window

    pub(crate) fn schedule_check_overlay(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if self.dialog != Some(Dialog::ScheduleCheck) {
            return None;
        }
        // Taken out for a moment: drawing asks for pictures.
        let review = self.schedule_check.review.take()?;
        let comparing = review.compare.is_some();
        let (heading, note) = match comparing {
            true => (
                t!(Msg::CompareHeading),
                review.rows[review.selected].item.title.clone(),
            ),
            false => (t!(Msg::CheckHeading), t!(Msg::CheckIntro).to_owned()),
        };
        let page = match &review.compare {
            Some(compare) => self.compare_page(compare, &review.focus, window, cx),
            None => self.check_page(&review, cx),
        };
        let buttons = match comparing {
            true => self.compare_buttons(&review.focus, cx),
            false => self.check_buttons(&review, cx),
        };
        let message = self.dialog_message.clone().map(|message| {
            div()
                .id("check-message")
                .debug_selector(|| "check-message".into())
                .role(Role::Label)
                // AccessKit names a Label node by its value.
                .aria_label(message.clone())
                .aria_value(message.clone())
                .accessibility_id("check-message")
                .flex_shrink_0()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(ERROR))
                .child(message)
        });
        self.schedule_check.review = Some(review);
        let panel = dialog_surface()
            .id("check-dialog")
            .debug_selector(|| "check-dialog".into())
            .role(Role::Dialog)
            .aria_label(heading)
            .aria_description(note.clone())
            .accessibility_id("check-dialog")
            .w(px(if comparing { COMPARE_W } else { WIDTH }))
            .p(px(DIALOG_PAD))
            .gap(px(DIALOG_GAP))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(dialog_title(heading))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(MUTED))
                            .child(note),
                    ),
            )
            .child(page)
            .children(message)
            .child(buttons)
            .into_any_element();
        Some(self.modal("check-backdrop", panel, cx))
    }

    fn check_page(&self, review: &Review, cx: &mut Context<Self>) -> gpui::Div {
        let rows = (0..review.rows.len()).map(|at| self.check_row(review, at, cx));
        let rows: Vec<gpui::AnyElement> = rows.collect();
        let all = |part: Part, id, label: Msg, library: bool, cx: &mut Context<Self>| {
            let flip = move |this: &mut Self| {
                if let Some(review) = &mut this.schedule_check.review {
                    review.choose_all(library);
                }
            };
            let on = review.all_chosen(library);
            check_button(id, t!(label), on, &review.focus[part as usize], flip, cx)
        };
        let library = all(
            Part::AllLibrary,
            "check-all-library",
            Msg::CheckAllLibrary,
            true,
            cx,
        );
        let schedule = all(
            Part::AllSchedule,
            "check-all-schedule",
            Msg::CheckAllSchedule,
            false,
            cx,
        );
        let lyrics = check_button(
            "check-only-lyrics",
            t!(Msg::CheckOnlyLyrics),
            review.only_lyrics,
            &review.focus[Part::OnlyLyrics as usize],
            |this| {
                if let Some(review) = &mut this.schedule_check.review {
                    review.only_lyrics ^= !review.saving;
                }
            },
            cx,
        );
        let both = review.rows[review.selected].can(Action::Replace);
        let compare = push_button(
            "check-compare",
            t!(Msg::CheckCompare),
            &review.focus[Part::Compare as usize],
            None,
            |this, window, cx| {
                let review = this.schedule_check.review.as_ref();
                if let Some(at) = review.map(|review| review.selected) {
                    this.compare_checked(at, window, cx);
                }
            },
            cx,
        )
        .child(t!(Msg::CheckCompare))
        .when(!both, |d| mark_disabled(d).text_color(rgb(DISABLED)));
        div()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(SPACE_S))
            .child(
                div()
                    .id("check-rows")
                    .debug_selector(|| "check-rows".into())
                    .role(Role::List)
                    .aria_label(t!(Msg::CheckHeading))
                    .accessibility_id("check-rows")
                    .key_context("SelaPopupMenu")
                    .on_action(cx.listener(|this, _: &MenuNext, window, cx| {
                        this.step_checked(true, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &MenuPrevious, window, cx| {
                        this.step_checked(false, window, cx);
                    }))
                    .min_h_0()
                    .max_h(px(LIST_H))
                    .p(px(SPACE_XS))
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&review.scroll)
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
                    .items_start()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .child(library)
                            .child(schedule)
                            .child(lyrics),
                    )
                    .child(compare),
            )
    }

    fn step_checked(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let review = self.schedule_check.review.as_ref();
        if let Some(at) = review.map(|review| review.selected) {
            let to = if down { at + 1 } else { at.saturating_sub(1) };
            self.select_checked(to, window, cx);
            cx.notify();
        }
    }

    fn check_row(&self, review: &Review, at: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let row = &review.rows[at];
        let selected = at == review.selected;
        let on = row.action != Action::Nothing;
        let title = shown_title(&row.item.title);
        let theirs = row.checked.resource.as_ref().map(|r| &r.song.title);
        let renamed = theirs.filter(|theirs| theirs.trim() != row.checked.song.title.trim());
        let why = match theirs {
            None => t!(Msg::CheckNotInLibrary).to_owned(),
            Some(_) if row.checked.older => t!(Msg::CheckOlder).to_owned(),
            Some(theirs) if !row.checked.related => {
                t!(Msg::CheckSameTitle, title = shown_title(theirs))
            }
            Some(_) => match renamed {
                Some(theirs) => t!(Msg::CheckDiffersFrom, title = shown_title(theirs)),
                None => t!(Msg::CheckDiffers).to_owned(),
            },
        };
        let choices: Vec<Action> = Action::ALL.into_iter().filter(|a| row.can(*a)).collect();
        let place = choices.iter().position(|a| *a == row.action).unwrap_or(0);
        let choose = move |this: &mut Self, action: Action| {
            if let Some(review) = &mut this.schedule_check.review {
                review.choose(at, action);
            }
        };
        let list = (review.lists.open == Some(at)).then(|| {
            let rows = choices.iter().map(|action| {
                let action = *action;
                let pick = move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                    choose(this, action);
                    if let Some(review) = &mut this.schedule_check.review {
                        review.lists.open = None;
                    }
                };
                let id = format!("check-choice-{at}-{}", action as usize);
                drop_down_row(id, action.label(), action == row.action, pick, cx)
            });
            div().children(rows.collect::<Vec<_>>()).into_any_element()
        });
        // Passing Replace on the way must not take it from another item.
        let taken = review.replaced_by_another(at);
        let free = |action: &&Action| !(taken && **action == Action::Replace);
        let before = choices[..place].iter().rfind(free);
        let after = choices[place + 1..].iter().find(free);
        let steps = [before, after].map(|action| *action.unwrap_or(&row.action));
        let on_pick = move |this: &mut Self, event, _: &mut Window, _: &mut Context<Self>| {
            if let Some(review) = &mut this.schedule_check.review {
                review.selected = at;
                match event {
                    DropDownEvent::Step(down) => review.choose(at, steps[usize::from(down)]),
                    event => review.lists.handle(at, event),
                }
            }
        };
        let pick = drop_down(
            DropDown {
                id: format!("check-action-{at}"),
                name: t!(Msg::CheckAction),
                value: row.action.label().into(),
                face: None,
                width: PICK_W,
                enabled: !review.saving,
                focus: &review.pick_focus[at].clone().tab_stop(selected),
                list,
            },
            on_pick,
            cx,
        );
        let flip = move |this: &mut Self| {
            if let Some(review) = &mut this.schedule_check.review {
                review.selected = at;
                review.flip(at);
            }
        };
        div()
            .id(("check-row", at))
            .debug_selector(move || format!("check-row-{at}"))
            .role(Role::ListItem)
            .aria_label(format!("{title}, {why}"))
            .aria_selected(selected)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .aria_position_in_set(at)
            .aria_size_of_set(review.rows.len())
            .accessibility_id(format!("check-row-{at}"))
            .track_focus(&review.row_focus[at].clone().tab_stop(selected))
            .key_context("SelaControl")
            .h(px(ROW_H))
            .px_2()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS))
            .cursor_pointer()
            .when(selected, |d| d.bg(rgb(SELECTED_ROW)))
            .hover(|d| d.bg(rgb(HOVER)))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                window.prevent_default();
                flip(this);
                cx.notify();
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        return;
                    }
                    this.select_checked(at, window, cx);
                    if event.click_count() == 2 {
                        this.compare_checked(at, window, cx);
                    }
                    cx.notify();
                }),
            )
            .child(
                // The row says whether it is checked.
                div()
                    .id(("check-box", at))
                    .debug_selector(move || format!("check-box-{at}"))
                    .p_1()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.select_checked(at, window, cx);
                        flip(this);
                        cx.notify();
                    }))
                    .child(check_box(on, !review.saving)),
            )
            .child(self.picture_of(Some(&row.item), false, PICTURE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(title))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(MUTED))
                            .child(why),
                    ),
            )
            .child(pick)
            .into_any_element()
    }

    fn check_buttons(&self, review: &Review, cx: &mut Context<Self>) -> gpui::Div {
        let on_open = check_button(
            "check-on-open",
            t!(Msg::CheckOnOpen),
            !self.settings.current.no_schedule_check,
            &review.focus[Part::OnOpen as usize],
            |this| {
                this.settings.current.no_schedule_check ^= true;
                this.save_settings_now();
            },
            cx,
        );
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child(on_open)
            .child(div().flex_1())
            .child(
                self.dialog_button(
                    Control::DialogConfirm,
                    "dialog-confirm",
                    t!(Msg::ImportPrompt),
                    Look::Primary,
                    cx,
                )
                .when(review.saving, |d| {
                    mark_disabled(d).text_color(rgb(DISABLED))
                }),
            )
            .child(self.dialog_button(
                Control::DialogCancel,
                "dialog-cancel",
                t!(Msg::ButtonCancel),
                Look::Secondary,
                cx,
            ))
    }

    fn compare_buttons(&self, focus: &[FocusHandle; PARTS], cx: &mut Context<Self>) -> gpui::Div {
        let button = |part: Part, id, label: Msg, action: Action, cx: &mut Context<Self>| {
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.settle_compared(action, window, cx);
            };
            push_button(id, t!(label), &focus[part as usize], None, press, cx).child(t!(label))
        };
        let schedule = button(
            Part::UseSchedule,
            "compare-use-schedule",
            Msg::CompareUseSchedule,
            Action::Replace,
            cx,
        );
        let library = button(
            Part::UseLibrary,
            "compare-use-library",
            Msg::CompareUseLibrary,
            Action::Update,
            cx,
        );
        let skip = button(
            Part::Skip,
            "compare-skip",
            Msg::ImportChoiceSkip,
            Action::Nothing,
            cx,
        );
        // Each choice stands under its own side.
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(SPACE_L))
            .child(div().flex_1().flex().child(schedule))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(library)
                    .child(div().flex_1())
                    .child(skip)
                    .child(self.dialog_button(
                        Control::DialogCancel,
                        "dialog-cancel",
                        t!(Msg::ButtonCancel),
                        Look::Secondary,
                        cx,
                    )),
            )
    }

    fn compare_page(
        &mut self,
        compare: &Compare,
        focus: &[FocusHandle; PARTS],
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let output = self.slide_extent();
        let shape = output.height.max(1) as f32 / output.width.max(1) as f32;
        let room = window.viewport_size();
        let width = COMPARE_W.min(f32::from(room.width) - 2. * SPACE_L);
        let width = (width - 2. * DIALOG_PAD - SPACE_L) / 2. - 1.;
        let height = (width * shape)
            .min(COMPARE_PICTURE_H)
            .min((f32::from(room.height) - COMPARE_REST_H).max(60.));
        let size = (height / shape, height);
        let sides = [0, 1].map(|side| self.compare_side(compare, side, size, focus, cx));
        self.draw_slide_images(cx);
        div().min_h_0().flex().gap(px(SPACE_L)).children(sides)
    }

    fn compare_side(
        &mut self,
        compare: &Compare,
        side: usize,
        size: (f32, f32),
        focus: &[FocusHandle; PARTS],
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let item = &compare.sides[side];
        let (at, count) = (compare.slide[side], item.slides.len());
        let id = ["compare-schedule", "compare-library"][side];
        let name = t!([Msg::PaneSchedule, Msg::CompareLibrary][side]);
        // The heading has the title of the item.
        let name = match item.title.trim() == compare.sides[0].title.trim() {
            true => name.to_owned(),
            false => format!("{name} · {}", shown_title(&item.title)),
        };
        let slides = item.slides.iter().enumerate().map(|(index, slide)| {
            let page = item.pages.get(index).copied().flatten();
            let border = if index == at { ACCENT } else { FIELD };
            let changed = compare.changed[side].get(index) == Some(&true);
            text_row(slide, index, page, border)
                .id((id, index))
                .debug_selector(move || format!("{id}-{index}"))
                .role(Role::ListItem)
                .aria_label(slide_caption(index, slide, page))
                .when(changed, |d| d.aria_description(t!(Msg::CompareChanged)))
                .aria_selected(index == at)
                .accessibility_id(format!("{id}-{index}"))
                .relative()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let review = this.schedule_check.review.as_mut();
                    if let Some(compare) = review.and_then(|review| review.compare.as_mut()) {
                        compare.slide[side] = index;
                    }
                    cx.notify();
                }))
                .when(changed, |d| {
                    d.child(
                        div()
                            .debug_selector(move || format!("{id}-changed-{index}"))
                            .absolute()
                            .top(px(8.))
                            .right(px(8.))
                            .size(px(8.))
                            .rounded_full()
                            .bg(rgb(ACCENT)),
                    )
                })
        });
        let slides: Vec<_> = slides.collect();
        let step = |next: bool, cx: &mut Context<Self>| {
            let part = if next { Part::Next } else { Part::Previous } as usize + side;
            let label = t!(if next {
                Msg::ButtonNext
            } else {
                Msg::ButtonPrevious
            });
            let enabled = if next { at + 1 < count } else { at > 0 };
            let press = move |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
                this.step_compared(side, next);
            };
            let id = format!("{id}-{}", if next { "next" } else { "previous" });
            push_button(id, label, &focus[part], None, press, cx)
                .when(!enabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
                .child(label)
        };
        let (previous, next) = (step(false, cx), step(true, cx));
        let picture = self.compared_picture(item, at, size);
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(SPACE_S))
            .child(
                div()
                    .flex_shrink_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(name.clone()),
            )
            .child(
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .role(Role::List)
                    .aria_label(name)
                    .accessibility_id(id)
                    .track_focus(&focus[Part::Slides as usize + side])
                    .key_context("SelaPopupMenu")
                    .on_action(cx.listener(move |this, _: &MenuNext, _, cx| {
                        this.step_compared(side, true);
                        cx.notify();
                    }))
                    .on_action(cx.listener(move |this, _: &MenuPrevious, _, cx| {
                        this.step_compared(side, false);
                        cx.notify();
                    }))
                    .h(px(COMPARE_LIST_H))
                    .min_h(px(60.))
                    .p(px(SPACE_XS))
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&compare.scroll[side])
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgb(FIELD_BORDER))
                    .focus(|d| d.border_color(rgb(ACCENT)))
                    .bg(rgb(FIELD))
                    .children(slides),
            )
            .child(picture)
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(TEXT_SMALL))
                            .text_color(rgb(MUTED))
                            .child(t!(
                                Msg::CompareSlide,
                                index = (at + 1).min(count),
                                count = count
                            )),
                    )
                    .child(previous)
                    .child(next),
            )
    }

    /// A slide as the output would show it.
    fn compared_picture(&mut self, item: &Item, at: usize, size: (f32, f32)) -> gpui::Div {
        let look = self.look_sized(item, size);
        let look = self.want_slide_images(look, at..at + 1, Some(at));
        let slide = item.slides.get(at);
        let words = slide
            .map(|slide| slide.said().into_owned())
            .unwrap_or_default();
        let drawn = self.slide_images.get(look.as_ref(), at);
        let plain = drawn.is_none().then(|| {
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_center()
                .text_size(px(TEXT_BASE))
                .text_color(rgb(SLIDE_TEXT))
                .child(words)
        });
        self.slide_picture(slide, size)
            .relative()
            .children(plain)
            .children(drawn.map(|image| {
                gpui::img(image)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .object_fit(gpui::ObjectFit::Fill)
            }))
    }
}
