//! Items of the Schedule that are open show their slides under them (M1-09c,
//! EW8-OBS-110): to look at one in Preview, to go live from it, and to drop a
//! file or a theme on it. Which items are open is not saved.
use super::playlist::{Becomes, SlidePart};
use super::*;
use crate::{song_library::slide_kind, ui::icons};
use item_edit::ItemMenu;
use sela::{deck, schedule::Entry, settings::ItemsView};

const SLIDE_ROW_H: f32 = 26.;
const PICTURE: (f32, f32) = (32., 18.);
const ARROW_W: f32 = 14.;
/// Slides start under the title of their item.
const INDENT: f32 = ARROW_W + SPACE_S;
/// How long a drag rests on a closed item before that opens.
const OPEN_AFTER: Duration = Duration::from_millis(700);
/// Slides drawn above and below what the list shows.
const OVERDRAW: f32 = 6. * SLIDE_ROW_H;
/// Until the first layout has said how high the list is.
const FIRST_HEIGHT: f32 = 1200.;

#[derive(Default)]
pub(crate) struct ItemSlides {
    open: HashSet<EntryId>,
    /// What the open items show; kept while a newer look is read, so a row
    /// never empties for a moment.
    read: HashMap<EntryId, Item>,
    /// Read again although nothing changed (Refresh Thumbnails).
    stale: HashSet<EntryId>,
    /// A song that could not be read is not asked for again until it changes.
    failed: HashMap<EntryId, Version>,
    /// Items whose picture or slides the list shows now; they follow every change.
    shown: Vec<EntryId>,
    /// What is behind the slides the list shows now.
    pictures: Vec<background::Background>,
    choose: Option<Choice>,
    /// A closed item a drag rests on.
    resting: Option<(EntryId, Task<()>)>,
}

/// What a slide in the list showed when it was clicked, to find it again in the
/// item once Preview has it. A theme or a background dropped since does not make
/// it another slide; other words do.
#[derive(Clone, PartialEq)]
pub(crate) struct Shown {
    /// `None` when it says nothing about which slide this is.
    section: Option<SectionId>,
    page: Option<slides::Page>,
    text: String,
    /// Of a slide with neither: the picture is all it is.
    picture: Option<background::Background>,
}

impl Shown {
    fn of(item: &Item, at: usize) -> Option<Self> {
        let slide = item.slides.get(at)?;
        let section = item.sections.get(at).copied();
        let section = section.filter(|id| deck::says_origin(*id));
        let picture = slide.background.as_ref();
        let picture = picture.filter(|_| section.is_none() && slide.text.is_empty());
        Some(Self {
            section,
            page: item.pages.get(at).copied().flatten(),
            text: slide.said().into_owned(),
            picture: picture.cloned(),
        })
    }

    /// Where `item` shows the same.
    fn places(&self, item: &Item) -> impl Iterator<Item = usize> {
        let same = |at: &usize| Self::of(item, *at).as_ref() == Some(self);
        (0..item.slides.len()).filter(same)
    }
}

/// Which slide of an item somebody wants.
#[derive(Clone)]
pub(crate) enum Wanted {
    /// The one that shows this; which of them, for a chorus comes back.
    Same {
        shown: Shown,
        nth: usize,
    },
    First,
    Last,
}

impl Wanted {
    pub(crate) fn of(item: &Item, slide: usize) -> Option<Self> {
        let shown = Shown::of(item, slide)?;
        let nth = shown.places(item).position(|at| at == slide)?;
        Some(Self::Same { shown, nth })
    }

    /// Where `item` has it.
    pub(crate) fn place(&self, item: &Item) -> Option<usize> {
        match self {
            Self::Same { shown, nth } => shown.places(item).nth(*nth),
            Self::First => Some(0),
            Self::Last => Some(item.slides.len().saturating_sub(1)),
        }
    }
}

/// The slide to choose until Preview shows its item as the item is by then:
/// Preview may load it more than once.
struct Choice {
    entry: EntryId,
    slide: Wanted,
    /// Where Preview has it. Another slide there was chosen since.
    at: Option<usize>,
}

impl ItemSlides {
    pub(crate) fn pictures(&self) -> impl Iterator<Item = &background::Background> {
        self.pictures.iter()
    }

    /// The slide of `item` somebody chose before Preview had it: `Some(None)`
    /// when the item does not have it any more. `now` is the slide in Preview.
    pub(crate) fn choice(&mut self, item: &Item, now: usize) -> Option<Option<usize>> {
        let moved = |c: &mut Choice| c.at.is_some_and(|at| at != now);
        if self.choose.take_if(moved).is_some() {
            return None;
        }
        let choice = self.choose.as_mut();
        let choice = choice.filter(|c| item.entry == Some(c.entry))?;
        choice.at = choice.slide.place(item);
        Some(choice.at)
    }

    pub(crate) fn forget_choice(&mut self) {
        self.choose = None;
    }

    /// The slides of an item, once they were read.
    pub(crate) fn item(&self, id: EntryId) -> Option<&Item> {
        self.read.get(&id)
    }

    pub(crate) fn items_mut(&mut self) -> impl Iterator<Item = &mut Item> {
        self.read.values_mut()
    }

    /// Another list than the Schedule shows these slides of `id` as well.
    pub(crate) fn show(&mut self, id: Option<EntryId>, slides: &[Slide]) {
        self.shown.extend(id);
        let behind = slides.iter().filter_map(|slide| slide.background.clone());
        self.pictures.extend(behind);
    }
}

/// The picture of an item in the Schedule; Summary has none.
pub(crate) fn picture(view: ItemsView) -> Option<(f32, f32)> {
    match view {
        ItemsView::Small => Some((36., 20.)),
        ItemsView::Medium => Some((64., 36.)),
        ItemsView::Large => Some((112., 63.)),
        ItemsView::Summary => None,
    }
}

/// The part of the list that is drawn.
struct Span {
    top: f32,
    bottom: f32,
}

impl Operator {
    pub(crate) fn is_item_open(&self, id: EntryId) -> bool {
        self.item_slides.open.contains(&id)
    }

    fn slides_of(&self, id: EntryId) -> &[Slide] {
        let open = self.is_item_open(id);
        let item = self.item_slides.read.get(&id).filter(|_| open);
        item.map_or(&[], |item| &item.slides)
    }

    /// Height of an item's slides in the Schedule.
    pub(crate) fn slides_h(&self, id: EntryId) -> f32 {
        self.slides_of(id).len() as f32 * SLIDE_ROW_H
    }

    pub(crate) fn open_item(&mut self, id: EntryId, open: bool) {
        let slides = &mut self.item_slides;
        slides.failed.remove(&id);
        if !open {
            slides.open.remove(&id);
        } else if self.schedule.get(id).is_some() {
            slides.open.insert(id);
            self.read_verses(id);
        }
    }

    /// Verses are in the Schedule: nothing has to be loaded.
    pub(crate) fn read_verses(&mut self, id: EntryId) {
        let entry = self.schedule.get(id);
        let verses = entry.and_then(|entry| entry.scripture.clone());
        if let Some(snapshot) = verses.filter(|_| !self.item_slides.read.contains_key(&id)) {
            let item = self.verse_item(snapshot, Some(id));
            self.item_slides.read.insert(id, item);
        }
    }

    /// The item has other verses now.
    pub(crate) fn reread_verses(&mut self, id: EntryId) {
        if self.item_slides.read.remove(&id).is_some() {
            self.read_verses(id);
        }
    }

    /// Verses under items that look otherwise now.
    pub(crate) fn dress_item_slides(&mut self) {
        let read = &self.item_slides.read;
        let stale = read.iter().filter(|(_, item)| self.is_undressed(item));
        for id in stale.map(|(id, _)| *id).collect::<Vec<_>>() {
            if let Some(mut item) = self.item_slides.read.remove(&id) {
                self.dress(&mut item);
                self.item_slides.read.insert(id, item);
            }
        }
    }

    /// Refresh Thumbnails: every picture of the Schedule is made again.
    pub(crate) fn refresh_schedule_pictures(&mut self) {
        let slides = &mut self.item_slides;
        slides.failed.clear();
        slides.stale = slides.read.keys().copied().collect();
        // One that could not be made is not asked for again by itself.
        self.tile_images.retain(|(_, found)| found.is_some());
        self.submit_image_job(images::Job::Scan);
        self.video.forget_checks();
        self.video.rescan();
    }

    pub(crate) fn open_all_items(&mut self, open: bool) {
        let ids: Vec<EntryId> = self.schedule.entries().iter().map(|e| e.id).collect();
        self.item_slides.open.retain(|id| ids.contains(id));
        for id in ids {
            if self.is_item_open(id) != open {
                self.open_item(id, open);
            }
        }
    }

    /// Whether the item is known to have nothing to show.
    pub(crate) fn has_no_slides(&self, id: EntryId) -> bool {
        let failed = self.item_slides.failed.get(&id);
        let read = self.item_slides.item(id);
        self.schedule.get(id).is_some_and(|entry| {
            failed == Some(&entry.version)
                || read.is_some_and(|i| i.version == entry.version && i.slides.is_empty())
        })
    }

    /// The next item the list shows, or that is open, whose slides are not read
    /// or are not what it has any more; with `whole` any item.
    pub(crate) fn take_slides_job(&mut self, whole: bool) -> Option<(storage::Command, Request)> {
        let wanted = self.schedule.entries().iter().find(|entry| {
            let slides = &self.item_slides;
            (whole || slides.open.contains(&entry.id) || slides.shown.contains(&entry.id))
                && entry.scripture.is_none()
                && slides.failed.get(&entry.id) != Some(&entry.version)
                && slides.read.get(&entry.id).is_none_or(|item| {
                    let is = (entry.version, entry.arrangement);
                    slides.stale.contains(&entry.id)
                        || (item.version, item.chosen) != is
                        || slides.shown.contains(&entry.id)
                            && item.theme_view() != self.wanted_theme(item)
                })
        })?;
        Some((
            storage::Command::ThemedSong(wanted.version),
            Request::ItemSlides(wanted.id, wanted.version),
        ))
    }

    pub(crate) fn item_slides_replied(
        &mut self,
        id: EntryId,
        version: Version,
        reply: Result<Reply, storage::Error>,
    ) {
        self.item_slides.stale.remove(&id);
        let entry = self.schedule.get(id);
        if entry.is_none_or(|entry| entry.version != version) {
            return;
        }
        if let Ok(Reply::ThemedSong(song, wish)) = reply {
            let item = self.themed_entry(Some(id), version, &song, wish);
            self.item_slides.read.insert(id, item);
        } else {
            self.item_slides.failed.insert(id, version);
            // It has other slides than these.
            self.item_slides.read.remove(&id);
            if let Err(error) = reply
                && self.is_item_open(id)
            {
                let error = format!("{error:?}");
                self.schedule_message = Some(t!(Msg::ScheduleStorageFailed, error = error));
            }
        }
    }

    // -----------------------------------------------------------------------
    // One slide

    /// Selects the item and, once Preview shows it, this slide of it.
    pub(crate) fn choose_slide(&mut self, id: EntryId, slide: Wanted, go_live: bool) {
        self.select_entry(id);
        self.item_slides.choose = Some(Choice {
            entry: id,
            slide,
            at: None,
        });
        // Preview may still have what the item was before.
        let shown = self.preview.as_ref().filter(|_| self.shows_choice(id));
        let choice = shown.and_then(|item| self.item_slides.choice(item, self.preview_slide));
        match choice {
            Some(Some(slide)) => {
                self.preview_slide = slide;
                self.keep_chosen_slide();
            }
            Some(None) if go_live => return self.refuse_changed_slide(),
            _ => {}
        }
        if go_live {
            self.entry_to_live(id);
        }
    }

    /// This slide of Preview is meant now, and no longer the one a Go Live of
    /// the same item was waiting with. Preview may be about to show the item in
    /// another arrangement, where the slide has another number.
    pub(crate) fn choose_in_preview(&mut self, index: usize) {
        self.preview_slide = index;
        self.media_items.forget_shown();
        let Some(item) = &self.preview else {
            return;
        };
        // Preview is about to show another item: what was chosen there stays.
        if self.selected_entry.is_some() && self.selected_entry != item.entry {
            return;
        }
        self.item_slides.forget_choice();
        let entry_ended = self
            .live_entry_on_load
            .take_if(|id| item.entry == Some(*id));
        let is_it = |song: &mut Version| item.entry.is_none() && item.version == *song;
        let song_ended = self.live_on_load.take_if(is_it);
        if entry_ended.is_some() || song_ended.is_some() {
            self.live_message = Some(t!(Msg::GoLiveHeld).into());
        }
        let entry = item.entry.and_then(|id| self.schedule.get(id));
        // Of an item with other words by now, the number is what was chosen.
        if let Some(entry) = entry.filter(|entry| entry.version == item.version)
            && let Some(slide) = Wanted::of(item, index)
        {
            self.item_slides.choose = Some(Choice {
                entry: entry.id,
                slide,
                at: Some(index),
            });
        }
        // The combined view does not take it back to the slide that is live.
        self.keep_chosen_slide();
    }

    /// Whether Preview has the song and the arrangement of this item.
    fn shows_choice(&self, id: EntryId) -> bool {
        let entry = self.schedule.get(id).zip(self.preview.as_ref());
        entry.is_some_and(|(entry, item)| {
            let now = (entry.version, entry.arrangement);
            entry.scripture.is_some() || (item.version, item.chosen) == now
        })
    }

    /// Preview shows the item of the chosen slide, and it will not load again.
    pub(crate) fn settle_choice(&mut self) {
        let entry = self.item_slides.choose.as_ref().map(|c| c.entry);
        if entry.is_some_and(|id| self.entry_previewed(id)) {
            self.item_slides.forget_choice();
        }
    }

    /// Somebody chose a slide to go live of an item that has others now: nobody
    /// chose one of those.
    pub(crate) fn refuse_changed_slide(&mut self) {
        self.item_slides.forget_choice();
        self.live_on_load = None;
        self.live_entry_on_load = None;
        self.live_message = Some(t!(Msg::LiveSlidesChanged).into());
    }

    pub(crate) fn file_on_slide(
        &mut self,
        drag: &MediaDrag,
        id: EntryId,
        part: Option<SlidePart>,
        ctrl: bool,
    ) {
        let becomes = match (ctrl, part) {
            (true, _) => Becomes::Slide,
            (false, Some(part)) => Becomes::Background(Some(part)),
            (false, None) => {
                self.media_message = Some(t!(Msg::MediaOnItemsOnly).into());
                return;
            }
        };
        self.media_joins(&drag.0, id, becomes);
    }

    pub(crate) fn theme_on_slide(
        &mut self,
        drag: &ThemeDrag,
        id: EntryId,
        part: Option<SlidePart>,
    ) {
        match part {
            Some(part) => self.theme_to_item(&drag.0, id, Some(part)),
            None => self.themes.message = Some((t!(Msg::LookOnlyWords).into(), true)),
        }
    }

    // -----------------------------------------------------------------------
    // Auto-Expand Items When Dragging

    /// A file or a theme is over the item `over`. It opens after a moment when
    /// the option is on.
    pub(crate) fn rest_on_item(&mut self, over: Option<EntryId>, cx: &mut Context<Self>) {
        let over =
            over.filter(|id| self.settings.current.expand_on_drag && !self.is_item_open(*id));
        let Some(id) = over else {
            self.item_slides.resting = None;
            return;
        };
        if matches!(&self.item_slides.resting, Some((resting, _)) if *resting == id) {
            return;
        }
        let wait = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(OPEN_AFTER).await;
            let _ = this.update(cx, |this, cx| {
                if cx.has_active_drag() {
                    this.open_item(id, true);
                    cx.notify();
                }
            });
        });
        self.item_slides.resting = Some((id, wait));
    }

    // -----------------------------------------------------------------------
    // Rows

    /// For each item of the Schedule, the slides under it.
    pub(crate) fn open_rows(
        &mut self,
        on_screen: Option<EntryId>,
        confirmed: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<Vec<gpui::AnyElement>> {
        let span = self.begin_slide_rows();
        let entries = self.schedule.entries().iter();
        let view = self.items_view();
        let items: Vec<(EntryId, f32)> =
            entries.map(|e| (e.id, schedule::row_h(view, e))).collect();
        if self.item_slides.read.len() > items.len() {
            let gone = |id: &EntryId| items.iter().all(|(listed, _)| listed != id);
            self.item_slides.read.retain(|id, _| !gone(id));
        }
        let mut top = 0.;
        let rows = items.into_iter().enumerate().map(|(index, (id, height))| {
            if picture(view).is_some() && top < span.bottom && top + height > span.top {
                self.show_picture(id);
            }
            top += height;
            let live = confirmed.filter(|_| on_screen == Some(id));
            let rows = self.item_slide_rows(index, id, top, &span, live, cx);
            top += self.slides_h(id);
            rows
        });
        rows.collect()
    }

    /// Before the rows are built: what the list shows of them.
    fn begin_slide_rows(&mut self) -> Span {
        self.item_slides.shown.clear();
        self.item_slides.pictures.clear();
        let bounds = self.view.scroll.bounds().size.height;
        let height = match f32::from(bounds) {
            height if height > 0. => height,
            _ => FIRST_HEIGHT,
        };
        let top = -f32::from(self.view.scroll.offset().y);
        Span {
            top: top - OVERDRAW,
            bottom: top + height + OVERDRAW,
        }
    }

    /// The row of an item is in view, so its picture is wanted.
    fn show_picture(&mut self, id: EntryId) {
        self.read_verses(id);
        self.item_slides.shown.push(id);
        let first = self
            .item_slides
            .read
            .get(&id)
            .and_then(|i| i.slides.first());
        let behind = first.and_then(|slide| slide.background.clone());
        self.item_slides.pictures.extend(behind);
    }

    /// What is behind the first slide of an item, and what kind it is.
    pub(crate) fn item_picture(&self, entry: &Entry) -> Option<gpui::Div> {
        let size = picture(self.items_view())?;
        let item = self.item_slides.read.get(&entry.id);
        Some(self.picture_of(item, entry.scripture.is_some(), size))
    }

    pub(crate) fn picture_of(
        &self,
        item: Option<&Item>,
        scripture: bool,
        (w, h): (f32, f32),
    ) -> gpui::Div {
        let icon = if scripture {
            icons::SCRIPTURE
        } else if item.is_some_and(Item::is_presentation) {
            icons::LOGO
        } else {
            icons::SONGS
        };
        let size = if h < 30. { 9. } else { 11. };
        let badge = div()
            .absolute()
            .top_0()
            .right_0()
            .p(px(1.5))
            .rounded_bl(px(RADIUS_SMALL))
            .bg(rgb(FIELD))
            .child(icons::icon(icon, TEXT).size(px(size)));
        let picture = self.slide_picture(item.and_then(|item| item.slides.first()), (w, h));
        picture.relative().child(badge)
    }

    pub(crate) fn slide_picture(&self, slide: Option<&Slide>, (w, h): (f32, f32)) -> gpui::Div {
        let color = match background::plan(slide.and_then(|s| s.background.as_ref())) {
            Plan::Color([r, g, b]) => u32::from_be_bytes([0, r, g, b]).into(),
            _ => BLACK,
        };
        let image = slide.and_then(|slide| self.thumbnail(slide));
        div()
            .w(px(w))
            .h(px(h))
            .flex_shrink_0()
            .rounded(px(2.))
            .overflow_hidden()
            .bg(rgb(color))
            .children(image.map(|image| {
                gpui::img(image)
                    .size_full()
                    .object_fit(gpui::ObjectFit::Fill)
            }))
    }

    /// The arrow before an item, which opens and closes it.
    pub(crate) fn item_arrow(
        &self,
        index: usize,
        id: EntryId,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let icon = match self.is_item_open(id) {
            true => icons::CHEVRON_DOWN,
            false => icons::CHEVRON_RIGHT,
        };
        // The row says that it is open; its arrow keys do the same.
        div()
            .id(("schedule-arrow", index))
            .debug_selector(move || format!("schedule-arrow-{index}"))
            .w(px(ARROW_W))
            .h_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(RADIUS_SMALL))
            .hover(|d| d.bg(rgb(HOVER)))
            .child(icons::icon(icon, MUTED).size(px(12.)))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.open_item(id, !this.is_item_open(id));
                cx.notify();
            }))
    }

    /// The slides of an open item, from `top` in the list on. Those out
    /// of view are one empty box.
    fn item_slide_rows(
        &mut self,
        index: usize,
        id: EntryId,
        top: f32,
        span: &Span,
        on_screen: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(item) = self
            .item_slides
            .read
            .get(&id)
            .filter(|_| self.is_item_open(id))
        else {
            return Vec::new();
        };
        let count = item.slides.len();
        let place = |y: f32| (((y - top) / SLIDE_ROW_H).max(0.) as usize).min(count);
        let drawn = place(span.top)..(place(span.bottom) + 1).min(count);
        let item = item.clone();
        let current = (self.selected_entry == Some(id)
            && self.preview.as_ref().is_some_and(|p| p.entry == Some(id)))
        .then_some(self.preview_slide);
        let space = |rows: usize| {
            let space = div().flex_shrink_0().h(px(rows as f32 * SLIDE_ROW_H));
            (rows > 0).then(|| space.into_any_element())
        };
        let mut rows = Vec::with_capacity(drawn.len() + 2);
        rows.extend(space(drawn.start));
        for slide in drawn.clone() {
            let state = (current == Some(slide), on_screen == Some(slide));
            let row = self.slide_row(index, id, &item, slide, state, cx);
            rows.push(row.into_any_element());
        }
        rows.extend(space(count - drawn.end));
        if top < span.bottom && top + count as f32 * SLIDE_ROW_H > span.top {
            self.item_slides.shown.push(id);
        }
        let behind = item.slides[drawn]
            .iter()
            .filter_map(|s| s.background.clone());
        self.item_slides.pictures.extend(behind);
        rows
    }

    fn slide_row(
        &self,
        index: usize,
        id: EntryId,
        item: &Item,
        at: usize,
        (current, on_screen): (bool, bool),
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let slide = &item.slides[at];
        // What this row shows: the list may be another one when it is clicked.
        let wanted = Wanted::of(item, at);
        let part = SlidePart::of(item, at);
        let caption = slide_caption(at, slide, item.pages.get(at).copied().flatten());
        let said = slide.said();
        let line = said.lines().find(|line| !line.trim().is_empty());
        let line = line.unwrap_or_default().trim().to_owned();
        let label = (!slide.label.trim().is_empty()).then(|| {
            let kind = slide_kind(slide);
            div()
                .flex_shrink_0()
                .max_w(px(96.))
                .px(px(5.))
                .rounded(px(RADIUS_SMALL))
                .bg(rgb(kind.bar))
                .text_color(rgb(kind.ink))
                .truncate()
                .child(caption.clone())
        });
        div()
            .id(("schedule-slide", index * 100_000 + at))
            .debug_selector(move || format!("schedule-slide-{index}-{at}"))
            .role(Role::ListItem)
            .aria_label(caption)
            .when(!line.is_empty(), |d| d.aria_description(line.clone()))
            .aria_selected(current)
            .aria_level(2)
            .aria_position_in_set(at)
            .aria_size_of_set(item.slides.len())
            .accessibility_id(format!("schedule-slide-{index}-{at}"))
            .flex_shrink_0()
            .h(px(SLIDE_ROW_H))
            .pl(px(PANE_PAD_X + INDENT))
            .pr(px(PANE_PAD_X))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .text_size(px(TEXT_CAPTION))
            .cursor_pointer()
            .bg(rgb(if current { SELECTED_ROW } else { SURFACE }))
            .hover(|d| d.bg(rgb(HOVER)))
            .drag_over::<MediaDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
            .drag_over::<ThemeDrag>(|s, _, _, _| s.bg(rgb(FOCUS_BG)))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) || event.is_right_click() {
                        return;
                    }
                    this.schedule_rows[index].focus(window, cx);
                    if let Some(wanted) = wanted.clone() {
                        this.choose_slide(id, wanted, event.click_count() >= 2);
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    if !this.is_entry_selected(id) {
                        this.select_entry(id);
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                    let origin = this.schedule_rows.get(index).cloned();
                    let menu = ItemMenu::new(Some(id), event.position);
                    this.open_item_menu(menu, origin, window, cx);
                }),
            )
            // After the item, not among its slides.
            .on_drop(cx.listener(move |this, drag: &SongDrag, _, cx| {
                this.drop_songs(index + 1, drag);
                cx.notify();
            }))
            .on_drop(cx.listener(move |this, drag: &MediaDrag, window, cx| {
                this.file_on_slide(drag, id, part, window.modifiers().control);
                cx.notify();
            }))
            .on_drop(cx.listener(move |this, drag: &ThemeDrag, _, cx| {
                this.theme_on_slide(drag, id, part);
                cx.notify();
            }))
            .child(self.slide_picture(Some(slide), PICTURE))
            .children(label)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(MUTED))
                    .child(line),
            )
            .when(on_screen, |d| {
                d.child(
                    div()
                        .debug_selector(|| "schedule-slide-live".into())
                        .size(px(7.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(ON_SCREEN)),
                )
            })
    }
}
