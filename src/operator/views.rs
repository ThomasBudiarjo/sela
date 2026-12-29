//! The other two views of the window (M1-02f, EW8-OBS-111), from the View menu.
//!
//! Preview and Live Combined has one pane for both: it shows what is selected,
//! and a click on one of its slides sends that to the audience. Contiguous
//! makes it list the whole Schedule. Live with Resource Preview keeps Live and
//! has Preview as one large slide beside the resources. Both show a picture of
//! the output, since the pane may show something else than what is live.
use super::controls::Look;
use super::item_slides::Wanted;
use super::playlist::SlidePart;
use super::preview_live::{
    Followed, Rows, follow, scrolled, slide_pane, slide_rows, text_place, text_row, tile,
    tile_place,
};
use super::*;
use crate::ui::icons;
use sela::{
    masks::{Submission, SubmissionState},
    settings::WindowView,
};

/// The line above the slides of an item in Contiguous.
const HEAD_H: f32 = 28.;
/// Below the last slide of an item, before the next line.
const PART_GAP: f32 = 12.;
/// At most this part of the height goes to the output above the Schedule.
const OUTPUT_SHARE: f32 = 0.5;
/// The Schedule below the output keeps room for its bars and one item.
const SCHEDULE_ROOM: f32 = 136.;
/// A picture lower than this says nothing: its bar with the controls stays.
const LOWEST_PICTURE: f32 = 36.;
/// A line above the slide in the resource area.
const NOTE_H: f32 = 20.;
/// The second click of a double-click comes within this, also after a slow
/// first one.
const DOUBLE_CLICK: Duration = Duration::from_secs(2);
/// Slides on their way to the renderer: it takes one and keeps the newest.
const MAX_SENT: usize = 8;

/// A slide as the renderer was given it, whatever its item, the options or the
/// files are by now.
#[derive(Clone)]
pub(crate) struct Given {
    pub(crate) item: Item,
    pub(crate) slide: usize,
    pub(crate) options: slides::CopyrightOptions,
    pub(crate) sizing: Sizing,
}

impl Given {
    pub(crate) fn of_another_profile(mut self) -> Self {
        self.item = self.item.of_another_profile();
        self
    }
}

#[derive(Default)]
pub(crate) struct Views {
    scroll: ScrollHandle,
    followed: Option<Followed>,
    /// Items of the Schedule that the pane shows slides of now.
    shown: Vec<EntryId>,
    /// An item in view and where it starts in the list: it stays where it is
    /// when those above it get longer.
    anchor: Option<(EntryId, f32)>,
    /// The slide a click was on. Its item may come into Preview before the
    /// second click of a double-click, which moves the list.
    clicked: Option<(Option<EntryId>, Wanted, Instant)>,
    /// The request that Live showed when the selection went with it last.
    moved: Option<(u64, usize)>,
    sent: VecDeque<(Submission, Given)>,
    /// What the renderer said the audience has.
    confirmed: Option<Given>,
}

impl Views {
    /// The current slide is somewhere else in the list now.
    pub(crate) fn follow_again(&mut self) {
        self.followed = None;
    }

    /// Preview has another item: when it is live, its slide is the live one, not
    /// one chosen of the item before.
    pub(crate) fn other_item(&mut self) {
        self.moved = None;
    }

    pub(crate) fn sent(&mut self, submission: Submission, given: Given) {
        self.sent.retain(|(earlier, _)| *earlier != submission);
        if self.sent.len() == MAX_SENT {
            // The renderer may still be busy with the first.
            self.sent.remove(1);
        }
        self.sent.push_back((submission, given));
    }

    /// Takes over what the renderer confirmed since; nothing is known without
    /// a renderer.
    pub(crate) fn settle(&mut self, output: Option<&Supervisor>) {
        let Some(output) = output.filter(|o| o.live() != LiveState::Unknown) else {
            self.confirmed = None;
            if output.is_none() {
                self.sent.clear();
            }
            return;
        };
        let applied =
            |(submission, _): &_| output.submission(*submission) == SubmissionState::Applied;
        if let Some(at) = self.sent.iter().rposition(applied) {
            self.confirmed = self.sent.remove(at).map(|(_, given)| given);
            self.sent.drain(..at);
        }
    }

    pub(crate) fn confirmed_item(&self) -> Option<&Item> {
        self.confirmed.as_ref().map(|given| &given.item)
    }

    pub(crate) fn of_another_profile(mut self) -> Self {
        self.confirmed = self.confirmed.map(Given::of_another_profile);
        let sent = self.sent.into_iter();
        self.sent = sent
            .map(|(submission, given)| (submission, given.of_another_profile()))
            .collect();
        (self.clicked, self.anchor) = (None, None);
        self
    }
}

/// One item in the combined pane, at its place in the list.
struct Part {
    id: Option<EntryId>,
    top: f32,
    /// Height of the line with its name; none for a single item.
    head: f32,
    rows: Rows,
    count: usize,
}

impl Part {
    /// Whole pixels, as the layout rounds them: what is below stays in place.
    fn height(&self) -> f32 {
        (self.head + self.rows.last()).ceil()
    }

    fn bottom(&self) -> f32 {
        self.top + self.height()
    }
}

/// The largest picture of `output`'s shape inside `room`.
fn fitted(output: Extent, (width, height): (f32, f32)) -> (f32, f32) {
    let shape = output.width.max(1) as f32 / output.height.max(1) as f32;
    let width = width.min(height * shape).max(1.);
    (width, width / shape)
}

/// The title bar of a pane.
fn pane_title(title: impl Into<SharedString>) -> gpui::Div {
    div()
        .h(px(PANE_HEADER_H))
        .flex_shrink_0()
        .flex()
        .items_center()
        .px(px(PANE_PAD_X))
        .font_weight(FontWeight::MEDIUM)
        .border_b_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CHROME))
        .child(div().flex_1().min_w_0().truncate().child(title.into()))
}

/// "Slide 1 of 3", before the buttons of its row.
fn caption(text: String) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(TEXT_CAPTION))
        .text_color(rgb(MUTED))
        .child(text)
}

impl Operator {
    pub(crate) fn view(&self) -> WindowView {
        self.settings.current.view
    }

    pub(crate) fn set_view(
        &mut self,
        view: WindowView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if std::mem::replace(&mut self.settings.current.view, view) == view {
            return;
        }
        // Slides and buttons of Preview are not in every view, and keys that go
        // to nothing do nothing.
        let buttons = [
            Control::PreviewAdd,
            Control::PreviewPlay,
            Control::PreviewBack,
            Control::PreviewForward,
        ];
        let buttons = buttons.map(|button| &self.controls[button]);
        let gone = self
            .slide_rows
            .iter()
            .chain(buttons)
            .any(|handle| handle.is_focused(window));
        if gone {
            self.focus.focus(window, cx);
        }
        self.drag = None;
        self.views.follow_again();
        self.views.anchor = None;
        (self.preview_followed, self.live_followed) = (None, None);
        self.save_settings_now();
    }

    /// The combined pane lists the whole Schedule.
    pub(crate) fn is_contiguous(&self) -> bool {
        self.view() == WindowView::Combined && self.settings.current.contiguous
    }

    /// Live has exactly this item, with the look it has here, and a slide of it
    /// was sent.
    fn is_live(&self, item: &Item) -> bool {
        let live = self
            .live
            .as_ref()
            .filter(|_| self.requested_slide().is_some());
        live.is_some_and(|live| {
            (live.projected(), live.entry, live.foreign)
                == (item.projected(), item.entry, item.foreign)
        })
    }

    /// The Go Live button, its key and its menu row. In the combined view the
    /// Schedule does not move on by itself, so pressing it on what is live
    /// already, or on its way, means the next item, as it does in Preview and
    /// Live. Another slide chosen of it, or a change of it that Preview does not
    /// show yet, goes live first.
    pub(crate) fn go_live_pressed(&mut self) {
        // A file just chosen comes before what the pane still shows.
        if self.go_live_with_media() {
            return;
        }
        let shown = self.preview.as_ref().filter(|item| self.is_live(item));
        let sent = shown.filter(|_| self.requested_slide() == Some(self.preview_slide));
        let next = self
            .live_entry_on_load
            .or_else(|| {
                let id = sent.and_then(|item| item.entry);
                id.filter(|id| self.entry_previewed(*id))
            })
            .filter(|id| self.view() == WindowView::Combined && self.selected_entry == Some(*id))
            .filter(|_| !self.settings.current.hold_schedule && self.selected_ids().len() < 2)
            .and_then(|id| self.schedule.neighbor(Some(id), true));
        match next {
            Some(next) => self.choose_slide(next, Wanted::First, true),
            None => self.go_live_requested(),
        }
    }

    /// Next on the last slide of an item, or Previous on its first, in
    /// Contiguous: the item beside it goes live, or the next one that has
    /// slides.
    pub(crate) fn step_into_next(&mut self, forward: bool) {
        let from = self.live.as_ref().and_then(|item| item.entry);
        let from = from.filter(|id| self.is_contiguous() && self.schedule.get(*id).is_some());
        let mut next = from;
        while let Some(id) = next.and_then(|id| self.schedule.neighbor(Some(id), forward)) {
            if !self.has_no_slides(id) {
                let slide = if forward { Wanted::First } else { Wanted::Last };
                self.assets.drop_held();
                return self.choose_slide(id, slide, true);
            }
            next = Some(id);
        }
    }

    /// A click on a slide of the combined pane sends it: what the list showed
    /// there, or nothing. The second click of a double-click is for the same
    /// slide as the first, whatever is under the pointer by then.
    fn click_combined(&mut self, id: Option<EntryId>, slide: Wanted, double: bool) {
        let before = self.views.clicked.take();
        let (id, slide, at) = match (double, before) {
            (false, _) => (id, slide, Instant::now()),
            (true, Some(first)) if first.2.elapsed() < DOUBLE_CLICK => first,
            // The first click was on something else.
            (true, _) => return,
        };
        self.views.clicked = Some((id, slide.clone(), at));
        self.media_items.forget_shown();
        let item = match id {
            Some(id) => self.combined_item(id),
            None => self.preview.as_ref().filter(|item| item.entry.is_none()),
        };
        let live = item.is_some_and(|item| self.is_live(item));
        let place = item.and_then(|item| slide.place(item));
        match (id, place.filter(|_| live || id.is_none())) {
            (Some(id), None) => self.choose_slide(id, slide, true),
            (None, None) => self.refuse_changed_slide(),
            (id, Some(place)) => {
                if let Some(id) = id {
                    self.choose_slide(id, slide, false);
                }
                self.preview_slide = place;
                if live {
                    return self.click_live(place, double);
                }
                self.end_waiting_go_live();
                self.go_live();
            }
        }
    }

    /// A click on a theme (EW8-OBS-109, -111). A double-click tries it on what
    /// Preview shows. Beside the resources one click does that to a library
    /// song, which only wears it for now, and a double-click goes live with it,
    /// unless what Preview shows takes no theme.
    pub(crate) fn compose(&mut self, theme: &sela::theme::Theme, double: bool) {
        let beside = self.view() == WindowView::ResourcePreview;
        let library = self.selected_entry.is_none();
        if (double || beside && library) && self.theme_to_preview(theme, None) && double && beside {
            self.go_live_requested();
        }
    }

    /// The plus above Preview in the resource area: what that shows, whichever
    /// tab is open. A song comes with the theme it wears there.
    pub(crate) fn add_previewed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.preview.as_ref().filter(|item| item.entry.is_none());
        let verses = shown.is_some_and(|item| item.footers.is_some());
        let song = shown.and_then(|item| {
            let mut songs = self.catalog.iter();
            songs.find(|(version, _)| *version == item.version).cloned()
        });
        match song {
            _ if verses => self.add_scripture_to_schedule(),
            Some((version, title)) => {
                self.add_entry(usize::MAX, version, title);
            }
            None => self.activate(Control::AddToSchedule, window, cx),
        }
    }

    /// An item of the Schedule as the combined pane shows it: Preview has the
    /// selected one with its faces resolved, the others were read for the list.
    fn combined_item(&self, id: EntryId) -> Option<&Item> {
        let version = self.schedule.get(id)?.version;
        self.preview
            .as_ref()
            .filter(|item| item.entry == Some(id) && item.version == version)
            .or_else(|| self.item_slides.item(id))
    }

    /// Items the combined pane shows slides of, besides Preview's.
    pub(crate) fn contiguous_items(&self) -> impl Iterator<Item = &Item> {
        let shown = self.views.shown.iter();
        shown.filter_map(|id| self.combined_item(*id))
    }

    /// The items of the combined pane from top to bottom. A song that is not in
    /// the Schedule is shown alone, also in Contiguous.
    fn combined_parts(&mut self, width: f32) -> Vec<Part> {
        let text = self.settings.current.live_text;
        let extent = self.slide_extent();
        let single = |item: &Item| Part {
            id: item.entry,
            top: 0.,
            head: 0.,
            rows: slide_rows(Some(item), text, width, extent),
            count: item.slides.len(),
        };
        let library = self.preview.as_ref().filter(|item| item.entry.is_none());
        if !self.is_contiguous() || self.schedule.entries().is_empty() || library.is_some() {
            return self.preview.iter().map(single).collect();
        }
        let ids: Vec<EntryId> = self.schedule.entries().iter().map(|e| e.id).collect();
        let mut top = 0.;
        let mut parts = Vec::with_capacity(ids.len());
        for id in ids {
            self.read_verses(id);
            let item = self.combined_item(id);
            let rows = slide_rows(item, text, width, extent);
            let part = Part {
                id: Some(id),
                top,
                head: HEAD_H + ROW_GAP,
                count: item.map_or(0, |item| item.slides.len()),
                rows,
            };
            top += part.height() + PART_GAP;
            parts.push(part);
        }
        parts
    }

    /// The slide on Live is not chosen over the one somebody just chose, which
    /// the pane may not have shown yet.
    pub(crate) fn keep_chosen_slide(&mut self) {
        let sent = self.requested_slide();
        self.views.moved = sent.map(|slide| (self.request_generation, slide));
    }

    /// Preview and Live in one pane. `height` is the whole pane's, an upper
    /// bound for its list.
    pub(crate) fn combined_pane(
        &mut self,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // Live moves on by keys and by itself; the selection goes with it. A
        // slide chosen in the Schedule since stays.
        let shown = self.preview.as_ref().filter(|item| self.is_live(item));
        let moved = shown.and(self.requested_slide());
        let moved = moved.map(|slide| (self.request_generation, slide));
        if let Some((_, slide)) = moved.filter(|_| self.views.moved != moved) {
            self.preview_slide = slide;
        }
        self.views.moved = moved;
        let parts = self.combined_parts(width);
        let end = parts.last();
        let end = end.map_or(0., Part::bottom);
        let current = self.preview.as_ref().and_then(|item| {
            let part = parts.iter().find(|part| part.id == item.entry)?;
            let slide = self.preview_slide.min(item.slides.len().checked_sub(1)?);
            Some((part, (item.version, item.entry, slide)))
        });
        if let Some((id, top)) = self.views.anchor.take()
            && let Some(part) = parts.iter().find(|part| part.id == Some(id))
            && part.top != top
        {
            let seen = f32::from(self.views.scroll.bounds().size.height);
            let last = (end + 2. * SPACE_S - seen).max(0.);
            let to = (scrolled(&self.views.scroll) + part.top - top).clamp(0., last);
            let x = self.views.scroll.offset().x;
            self.views.scroll.set_offset(gpui::point(x, px(-to)));
        }
        if let Some((part, slide)) = current {
            let (scroll, followed) = (&self.views.scroll, &mut self.views.followed);
            follow(scroll, followed, Some(slide), end, |index| {
                let (top, bottom) = part.rows.place(index);
                let above = part.top + part.head;
                // The name of the item stays with its first row.
                let top = if top == 0. { part.top } else { above + top };
                (top, above + bottom)
            });
        }
        let down = scrolled(&self.views.scroll).clamp(0., (end - height).max(0.) + 2. * SPACE_S);
        let in_view =
            |part: &Part| part.bottom() + PART_GAP >= down - SPACE_S && part.top <= down + height;
        self.views.shown = parts
            .iter()
            .filter(|part| part.head > 0. && in_view(part))
            .filter_map(|part| part.id)
            .collect();
        let anchor = current.map(|(part, _)| part).filter(|part| in_view(part));
        let anchor = anchor.or_else(|| parts.iter().find(|part| in_view(part)));
        self.views.anchor = anchor.and_then(|part| Some((part.id?, part.top)));
        let many = parts.iter().any(|part| part.head > 0.);
        // EasyWorship calls it Live also while it only shows an item.
        let title = match self.preview.as_ref() {
            Some(item) if self.is_live(item) => format!("{} · {}", t!(Msg::PaneLive), item.title),
            Some(item) => format!("{} · {}", t!(Msg::PanePreview), item.title),
            None => t!(Msg::PaneLive).to_string(),
        };
        let mut blocks = Vec::with_capacity(parts.len());
        for (at, part) in parts.iter().enumerate() {
            let place = div()
                .flex_shrink_0()
                .h(px(part.height()))
                .when(many, |d| d.mb(px(PART_GAP)));
            let takes = part.id.filter(|_| many);
            let place = place.when_some(takes, |d, id| {
                d.debug_selector(move || format!("combined-part-{at}"))
                    .drag_over::<MediaDrag>(|s, _, _, _| s.bg(rgb(CANVAS_FOCUS)))
                    .on_drop(cx.listener(move |this, drag: &MediaDrag, window, cx| {
                        this.media_to_item(drag, id, window.modifiers().control);
                        cx.notify();
                    }))
                    .drag_over::<ThemeDrag>(|s, _, _, _| s.bg(rgb(CANVAS_FOCUS)))
                    .on_drop(cx.listener(move |this, drag: &ThemeDrag, _, cx| {
                        this.theme_to_item(&drag.0, id, None);
                        cx.notify();
                    }))
            });
            blocks.push(if !many || in_view(part) {
                let head = part
                    .id
                    .filter(|_| many)
                    .map(|id| self.part_head(at, id, cx));
                place
                    .children(head)
                    .child(self.part_slides(part, at, down, height, cx))
            } else {
                place
            });
        }
        self.resolve_fonts(cx);
        self.draw_slide_images(cx);
        let list = parts.iter().any(|part| part.head > 0. || part.count > 0);
        let list = list.then(|| div().flex().flex_col().children(blocks));
        let mut lines = self.live_lines();
        lines.extend(self.preview_notes());
        let tools = [self.go_back_button(cx), self.arrangement_button(cx)];
        let tools = tools.iter().any(Option::is_some).then(|| {
            let tools = tools.into_iter().flatten();
            div().flex_shrink_0().children(tools).into_any_element()
        });
        slide_pane(
            "Combined",
            title,
            self.view_buttons(true, cx),
            width,
            self.combined_footer(),
            Some(lines),
            tools,
            list,
            &self.views.scroll,
            Some(self.live_focus.clone()),
        )
    }

    /// What the pane shows; that it is not live yet, when it is not.
    fn combined_footer(&self) -> String {
        match &self.preview {
            Some(item) if !item.slides.is_empty() => t!(
                Msg::PreviewFooter,
                title = item.title,
                index = self.preview_slide + 1,
                count = item.slides.len()
            ),
            Some(item) => t!(Msg::PreviewNoSlides, title = item.title),
            None => String::new(),
        }
    }

    /// The line above an item in Contiguous.
    fn part_head(&self, at: usize, id: EntryId, cx: &mut Context<Self>) -> gpui::AnyElement {
        let entry = self.schedule.get(id);
        let title = entry.map_or_else(String::new, |entry| shown_title(entry.name()));
        let selected = self.selected_entry == Some(id);
        let icon = match self.combined_item(id) {
            _ if entry.is_some_and(|entry| entry.scripture.is_some()) => icons::SCRIPTURE,
            Some(item) if item.is_deck() => icons::LOGO,
            _ => icons::SONGS,
        };
        div()
            .id(("combined-item", at))
            .debug_selector(move || format!("combined-item-{at}"))
            .role(Role::Heading)
            .aria_label(title.clone())
            .accessibility_id(format!("combined-item-{at}"))
            .h(px(HEAD_H))
            .mb(px(ROW_GAP))
            .px(px(SPACE_S))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .rounded(px(RADIUS))
            .bg(rgb(if selected { SELECTED_ROW } else { CHROME }))
            .hover(|d| d.bg(rgb(HOVER)))
            .cursor_pointer()
            .text_color(rgb(TEXT))
            .child(div().text_color(rgb(MUTED)).child(format!("{}", at + 1)))
            .child(icons::icon(icon, MUTED).size(px(13.)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.views.clicked = None;
                this.select_entry(id);
                cx.notify();
            }))
            .into_any_element()
    }

    /// The slides of one item in the combined pane.
    fn part_slides(
        &mut self,
        part: &Part,
        at: usize,
        down: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let item = match part.id.filter(|_| part.head > 0.) {
            Some(id) => self.combined_item(id).cloned(),
            None => self.preview.clone(),
        };
        let Some(item) = item.filter(|item| !item.slides.is_empty()) else {
            return div();
        };
        let (id, text) = (part.id, self.settings.current.live_text);
        let extent = self.slide_extent();
        let live = self.is_live(&item);
        let shown = self.preview.as_ref();
        let current = shown.is_some_and(|p| p.entry == id && p.version == item.version);
        let current = current.then_some(self.preview_slide);
        let confirmed = self.output.as_ref().and_then(|o| match o.live() {
            LiveState::Confirmed(version) => Some(version),
            LiveState::Unknown => None,
        });
        let confirmed = self.live_index(confirmed).filter(|_| live);
        let drawn = part
            .rows
            .drawn(part.count, height, down - part.top - part.head);
        let look = (!text).then(|| self.look(&item)).flatten();
        let look = self.want_slide_images(look, drawn.clone(), current);
        self.item_slides
            .show(id.filter(|_| part.head > 0.), &item.slides[drawn.clone()]);
        let takes = id.is_some() && !item.is_deck();
        // A button pressed on one song, or one order of it, and let go on another is
        // no click.
        let key = format!("{at} {id:?} {:?} {:?}", item.version, item.chosen);
        let key = SharedString::from(key);
        let tiles = item.slides.iter().enumerate().map(|(index, slide)| {
            let border = match (confirmed == Some(index), current == Some(index)) {
                (true, _) => ON_SCREEN_BORDER,
                (_, true) => CHOSEN_BORDER,
                _ => CANVAS,
            };
            let page = item.pages.get(index).copied().flatten();
            let wanted = drawn.contains(&index).then(|| Wanted::of(&item, index));
            let wanted = wanted.flatten();
            let on = SlidePart::of(&item, index);
            let slide_at = match (drawn.contains(&index), text) {
                (true, false) => {
                    let picture = self.slide_images.get(look.as_ref(), index);
                    let behind = self.thumbnail(slide);
                    tile(slide, index, page, border, behind, picture, extent)
                }
                (false, false) => tile_place(extent),
                (true, true) => text_row(slide, index, page, border),
                (false, true) => text_place(slide),
            };
            let name = match part.head > 0. {
                true => format!("combined-slide-{at}-{index}"),
                false => format!("combined-slide-{index}"),
            };
            slide_at
                .id((key.clone(), index))
                .debug_selector({
                    let name = name.clone();
                    move || name
                })
                .role(Role::ListItem)
                .aria_label(slide_caption(index, slide, page))
                .aria_selected(border != CANVAS)
                .accessibility_id(name)
                .cursor_pointer()
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if matches!(event, gpui::ClickEvent::Keyboard(_)) || event.is_right_click()
                        {
                            return;
                        }
                        this.live_focus.focus(window, cx);
                        if let Some(wanted) = wanted.clone() {
                            this.click_combined(id, wanted, event.click_count() >= 2);
                        }
                        cx.notify();
                    }),
                )
                .when(takes, |d| {
                    d.drag_over::<MediaDrag>(|s, _, _, _| s.bg(rgb(CANVAS_FOCUS)))
                        .on_drop(cx.listener(move |this, drag: &MediaDrag, window, cx| {
                            let ctrl = window.modifiers().control;
                            match id {
                                Some(id) => this.file_on_slide(drag, id, on, ctrl),
                                None => this.media_to_preview(drag, Some(index), ctrl),
                            }
                            cx.notify();
                        }))
                })
                .drag_over::<ThemeDrag>(|s, _, _, _| s.bg(rgb(CANVAS_FOCUS)))
                .on_drop(cx.listener(move |this, drag: &ThemeDrag, _, cx| {
                    match id {
                        Some(id) => this.theme_on_slide(drag, id, on),
                        None => {
                            this.theme_to_preview(&drag.0, Some(index));
                        }
                    }
                    cx.notify();
                }))
        });
        let tiles = tiles.collect();
        part.rows.lay(tiles)
    }

    // -----------------------------------------------------------------------
    // The output

    /// How high the output above the Schedule is, in a column `width` wide.
    pub(crate) fn output_height(&self, width: f32, upper: f32) -> f32 {
        let controls = PANE_HEADER_H + self.live_video().map_or(0., |_| PANE_HEADER_H);
        let around = controls + PANE_HEADER_H + 2. * SPACE_S;
        let (_, picture) = fitted(self.slide_extent(), (width - 2. * SPACE_S, f32::MAX));
        let room = (upper * OUTPUT_SHARE).min(upper - SCHEDULE_ROOM);
        match (picture + around).min(room) {
            height if height >= around + LOWEST_PICTURE => height,
            _ => controls,
        }
    }

    /// The picture of the output with the controls of Live below it.
    pub(crate) fn output_pane(
        &mut self,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let transport = self.video_transport(cx);
        let bars = PANE_HEADER_H * 2. + transport.as_ref().map_or(0., |_| PANE_HEADER_H);
        let room = (width - 2. * SPACE_S, height - bars - 2. * SPACE_S);
        let place = self.views.confirmed.as_ref().map(|given| {
            let count = given.item.slides.len();
            t!(Msg::CompareSlide, index = given.slide + 1, count = count)
        });
        let picture = (room.1 >= LOWEST_PICTURE).then(|| self.output_picture(room));
        self.draw_slide_images(cx);
        let picture = picture.map(|picture| {
            let around = div().flex_1().min_h_0().flex().items_center();
            around.justify_center().bg(rgb(CANVAS)).child(picture)
        });
        div()
            .debug_selector(|| "output-pane".into())
            .w(px(width))
            .h(px(height))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(picture.is_some(), |d| {
                d.child(pane_title(t!(Msg::PaneLiveOutput)))
            })
            .children(picture)
            .children(transport)
            .child(
                div()
                    .h(px(PANE_HEADER_H))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pl(px(PANE_PAD_X))
                    .pr(px(SPACE_XS))
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .child(caption(place.unwrap_or_default()))
                    .child(self.volume(width, cx))
                    .child(self.step_button(Control::Previous, "live-previous", false, cx))
                    .child(self.step_button(Control::Next, "live-next", true, cx)),
            )
    }

    /// The slide the audience sees, or whose background it sees, and the mask,
    /// as the renderer confirmed them.
    pub(crate) fn output_shown(&self) -> (Option<&Given>, Layer) {
        let output = self.output.as_ref();
        let layer = output.and_then(Supervisor::mask).unwrap_or(Layer::None);
        let live = self.views.confirmed.as_ref();
        let live = live.filter(|_| matches!(layer, Layer::None | Layer::Clear));
        (live, layer)
    }

    /// What the audience has now: a still picture, also of a video.
    fn output_picture(&mut self, room: (f32, f32)) -> gpui::AnyElement {
        let extent = self.slide_extent();
        let size = fitted(extent, room);
        let (live, layer) = self.output_shown();
        let slide = live.and_then(|given| {
            let slide = given.item.slides.get(given.slide)?;
            Some((given.slide, slide.clone()))
        });
        let look = live.filter(|_| layer == Layer::None);
        let look = look.and_then(|given| self.look_given(given, size));
        let logo = self.logo.as_ref().filter(|_| layer == Layer::Logo);
        let logo = logo.and_then(|logo| self.image_picture(&logo.name));
        // Media has not drawn it yet.
        let unknown = layer == Layer::Logo && logo.is_none();
        let name = match (&slide, layer) {
            (Some((_, slide)), Layer::None) => slide.text.clone(),
            (_, Layer::None) => String::new(),
            _ => layer_name(layer).to_string(),
        };
        self.slide_view(slide, look, size, logo)
            .when(unknown, |d| {
                let label = div().text_size(px(TEXT_CAPTION)).child(layer_name(layer));
                let label = label.text_color(rgb(SLIDE_TEXT));
                d.flex().items_center().justify_center().child(label)
            })
            .id("output-picture")
            .debug_selector(|| "output-picture".into())
            .role(Role::Image)
            .aria_label(name)
            .accessibility_id("output-picture")
            .into_any_element()
    }

    /// A slide `size` large: what is behind it, then its words.
    fn slide_view(
        &mut self,
        slide: Option<(usize, Slide)>,
        look: Option<slide_images::Look>,
        size: (f32, f32),
        over: Option<Arc<gpui::RenderImage>>,
    ) -> gpui::Div {
        let words = slide.as_ref().and_then(|(index, _)| {
            let look = self.want_slide_images(look, *index..*index + 1, Some(*index));
            self.slide_images.get(look.as_ref(), *index)
        });
        let layers = words.into_iter().chain(over).map(|image| {
            let image = gpui::img(image).object_fit(gpui::ObjectFit::Fill);
            image.absolute().top_0().left_0().size_full()
        });
        self.slide_picture(slide.as_ref().map(|(_, slide)| slide), size)
            .relative()
            .children(layers)
    }

    // -----------------------------------------------------------------------
    // Preview in the resource area

    /// Preview as one large slide at the right of the resources, `width` wide
    /// and at most `height` high.
    pub(crate) fn resource_preview(
        &mut self,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let count = self.preview.as_ref().map_or(0, |item| item.slides.len());
        let index = self.preview_slide.min(count.saturating_sub(1));
        let arrangement = self.arrangement_button(cx);
        // In a low window the slide has the room.
        let mut notes = self.preview_notes();
        notes.retain(|_| height >= 4. * PANE_HEADER_H + LOWEST_PICTURE);
        let notes: Vec<_> = notes
            .into_iter()
            .enumerate()
            .map(|(at, (note, color))| {
                div()
                    .id(("preview-note", at))
                    .debug_selector(move || format!("preview-note-{at}"))
                    .role(Role::Label)
                    .aria_value(note.clone())
                    .h(px(NOTE_H))
                    .px(px(PANE_PAD_X))
                    .flex_shrink_0()
                    .truncate()
                    .text_size(px(TEXT_CAPTION))
                    .text_color(rgb(color.unwrap_or(MUTED)))
                    .tooltip(StatusHint::builder(note.clone()))
                    .child(note)
            })
            .collect();
        let used = PANE_HEADER_H * 2. + arrangement.as_ref().map_or(0., |_| PANE_HEADER_H);
        let used = used + notes.len() as f32 * NOTE_H + 2. * SPACE_S;
        let size = fitted(self.slide_extent(), (width - 2. * SPACE_S, height - used));
        let shown = self.preview.as_ref();
        let slide = shown.and_then(|item| Some((index, item.slides.get(index)?.clone())));
        let look = shown.and_then(|item| self.look_sized(item, size));
        let name = slide.as_ref().map(|(at, slide)| {
            let page = shown.and_then(|item| item.pages.get(*at).copied().flatten());
            slide_caption(*at, slide, page)
        });
        let title = match shown {
            Some(item) => format!("{} · {}", t!(Msg::PanePreview), item.title),
            None => t!(Msg::PanePreview).to_string(),
        };
        let add = shown.is_some_and(|item| item.entry.is_none());
        let picture = name.map(|name| {
            self.slide_view(slide, look, size, None)
                .id("resource-picture")
                .debug_selector(|| "resource-picture".into())
                .role(Role::Image)
                .aria_label(name)
                .accessibility_id("resource-picture")
        });
        self.draw_slide_images(cx);
        let place = (count > 0).then(|| t!(Msg::CompareSlide, index = index + 1, count = count));
        let step = |forward: bool, on: bool, cx: &mut Context<Self>| {
            let (control, id) = match forward {
                false => (Control::PreviewBack, "preview-back"),
                true => (Control::PreviewForward, "preview-forward"),
            };
            let button = self.step_button(control, id, forward, cx);
            button.when(!on, |d| mark_disabled(d).opacity(0.4))
        };
        div()
            .debug_selector(|| "resource-preview".into())
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_l_1()
            .border_color(rgb(BORDER))
            .child(
                pane_title(title)
                    .pr(px(SPACE_XS))
                    .child(
                        self.icon_button(
                            Control::PreviewAdd,
                            "preview-add",
                            t!(Msg::AddToSchedule),
                            Look::Plain,
                            icons::PLUS,
                            cx,
                        )
                        .tooltip(StatusHint::builder(t!(Msg::AddToSchedule)))
                        .when(!add, |d| mark_disabled(d).opacity(0.4)),
                    )
                    .child(
                        self.icon_button(
                            Control::PreviewPlay,
                            "preview-play",
                            t!(Msg::ToolbarGoLive),
                            Look::Plain,
                            icons::GO_LIVE,
                            cx,
                        )
                        .tooltip(StatusHint::builder(t!(Msg::ToolbarGoLive))),
                    ),
            )
            .children(arrangement)
            .children(notes)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(CANVAS))
                    .text_color(rgb(CANVAS_TEXT))
                    .map(|d| match picture {
                        Some(picture) => d.child(picture),
                        None => d.child(t!(Msg::NothingSelected)),
                    }),
            )
            .child(
                div()
                    .h(px(PANE_HEADER_H))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .pl(px(PANE_PAD_X))
                    .pr(px(SPACE_XS))
                    .border_t_1()
                    .border_color(rgb(BORDER))
                    .child(caption(place.unwrap_or_default()))
                    .child(step(false, index > 0, cx))
                    .child(step(true, index + 1 < count, cx)),
            )
    }

    /// ‹ or ›, with the name of what it does.
    fn step_button(
        &self,
        control: Control,
        id: &'static str,
        forward: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let (label, icon) = match forward {
            false => (t!(Msg::PreviousSlide), icons::CHEVRON_LEFT),
            true => (t!(Msg::NextSlide), icons::CHEVRON_RIGHT),
        };
        self.icon_button(control, id, label, Look::Plain, icon, cx)
            .tooltip(StatusHint::builder(label))
    }
}
