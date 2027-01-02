use super::controls::chrome_button;
use super::*;
use crate::song_library::slide_kind;
use sela::{
    element::paint::Play, masks::SubmissionState, preparation::cue::LIVE_DEPTH, scene::Part,
    transition::Transitions,
};

/// Thumbnails kept for tiles at once: every slide of the largest item.
const MAX_THUMBNAILS: usize = sela::arrangement::MAX_SECTIONS;

/// What an item's slides were projected from: the song revision and the
/// stored arrangement choice. Items with the same key show the same slides,
/// so only they can share a face resolution; Preview and Live may hold two
/// arrangements of one revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Projected {
    version: Version,
    chosen: Option<VariantId>,
    /// `Theme::key` of the look the slides were built with (M1-08): a font
    /// job for another theme of the same revision never lands on them.
    theme: u64,
    /// `Item::fonts_key`: Live keeps the faces it has when Options change.
    fonts: u64,
    /// Verses have other slides with other options.
    laid: Option<Laid>,
}

/// A revision's default projection: no stored choice, so the first
/// arrangement.
impl From<Version> for Projected {
    fn from(version: Version) -> Self {
        Self {
            version,
            chosen: None,
            theme: 0,
            fonts: sela::output_fonts::OutputFonts::default().stamp(),
            laid: None,
        }
    }
}

impl Item {
    pub(crate) fn projected(&self) -> Projected {
        Projected {
            version: self.version,
            chosen: self.chosen,
            theme: self.theme_key,
            fonts: self.fonts_key,
            laid: self.passage.as_ref().map(|passage| passage.laid.clone()),
        }
    }
}

/// GPUI draws BGRA; the fitted background is RGBA.
pub(super) fn render_image(rgba: &[u8], extent: Extent) -> Option<Arc<gpui::RenderImage>> {
    let mut bgra = rgba.to_vec();
    bgra.as_chunks_mut::<4>()
        .0
        .iter_mut()
        .for_each(|px| px.swap(0, 2));
    let buffer = image::RgbaImage::from_raw(extent.width, extent.height, bgra)?;
    Some(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
        buffer,
    )])))
}

const TILE_W: f32 = 168.;
const TILE_PAD: f32 = 4.;
const TILE_BORDER: f32 = 2.;
const TILE_CAPTION_H: f32 = 18.;
/// Tallest slide picture, for an output that stands upright.
const TILE_MAX_H: f32 = 240.;
/// Room kept free around the plain text of a tile without a picture yet.
const TILE_TEXT_PAD: f32 = 4.;
const TILE_LINE_HEIGHT: f32 = 1.3;
/// Average glyph advance in em, for the width fit of unshaped tile text.
const TILE_GLYPH_EM: f32 = 0.6;
const TILE_MIN_TEXT: f32 = 2.;

/// Text view: one card per slide, its label above its lines.
const TEXT_LINE_H: f32 = 18.;
const TEXT_HEAD_H: f32 = 22.;
/// Room above and below the lines.
const TEXT_BODY_PAD: f32 = 5.;
/// Room around a card, where keyboard focus shows.
const TEXT_ROW_PAD: f32 = 2.;

/// Size of a tile's slide picture: the output's own shape.
pub(crate) fn tile_picture(output: Extent) -> (f32, f32) {
    let width = TILE_W - 2. * (TILE_PAD + TILE_BORDER);
    let shape = output.height.max(1) as f32 / output.width.max(1) as f32;
    let height = (width * shape).min(TILE_MAX_H);
    (height / shape, height)
}

/// Every tile has this height, drawn in full or not, so the rows above the
/// visible ones keep their place.
fn tile_height(output: Extent) -> f32 {
    tile_picture(output).1 + 2. * TILE_BORDER + 3. * TILE_PAD + TILE_CAPTION_H
}

/// The size background thumbnails are fitted to: the output's shape at twice
/// the tile's width, for high-DPI displays.
pub(crate) fn thumbnail_extent(output: Extent) -> Extent {
    let height = u64::from(images::TILE.width) * u64::from(output.height.max(1))
        / u64::from(output.width.max(1));
    Extent {
        width: images::TILE.width,
        height: (height as u32 & !1).clamp(2, 4 * images::TILE.width),
    }
}

/// Text size that fits every line of `text` inside a `width` x `height`
/// picture, the same whole-page rule the audience applies (height by line
/// count, width by the longest line), never above the regular tile size.
fn tile_text_size(text: &str, (width, height): (f32, f32)) -> f32 {
    let lines = text.lines().count().max(1) as f32;
    let widest = text
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    TEXT_TILE
        .min((height - 2. * TILE_TEXT_PAD) / (lines * TILE_LINE_HEIGHT))
        .min((width - 2. * TILE_TEXT_PAD) / (widest * TILE_GLYPH_EM))
        .max(TILE_MIN_TEXT)
}

/// Where the rows of a slide list are: tiles in columns, or one row of text
/// per slide.
pub(crate) struct Rows {
    columns: usize,
    gap: f32,
    /// Top of each row, then where a further one would start.
    tops: Vec<f32>,
}

impl Rows {
    fn tiles(count: usize, width: f32, height: f32) -> Self {
        let columns = ((width - 2. * SPACE_S + ROW_GAP) / (TILE_W + ROW_GAP)).max(1.) as usize;
        Self {
            columns,
            gap: ROW_GAP,
            tops: (0..=count.div_ceil(columns))
                .map(|row| row as f32 * (height + ROW_GAP))
                .collect(),
        }
    }

    fn text(slides: &[Slide]) -> Self {
        let mut tops = vec![0.];
        let mut top = 0.;
        for slide in slides {
            top += text_row_height(slide);
            tops.push(top);
        }
        Self {
            columns: 1,
            gap: 0.,
            tops,
        }
    }

    /// Where the last row ends.
    pub(crate) fn last(&self) -> f32 {
        (self.tops.last().copied().unwrap_or(0.) - self.gap).max(0.)
    }

    /// Top and bottom of the row that holds slide `index`.
    pub(crate) fn place(&self, index: usize) -> (f32, f32) {
        let row = (index / self.columns).min(self.tops.len().saturating_sub(2));
        (self.tops[row], self.tops[row + 1] - self.gap)
    }

    /// How far a list `height` tall can scroll: the clamp GPUI applies.
    fn end(&self, height: f32) -> f32 {
        (self.last() + 2. * SPACE_S - height).max(0.)
    }

    /// The slides as rows, each at its own place: not a wrap, `Rows` relies on
    /// every row holding `columns` of them.
    pub(crate) fn lay(&self, slides: Vec<gpui::Stateful<gpui::Div>>) -> gpui::Div {
        let mut slides = slides.into_iter().peekable();
        let columns = self.columns;
        let rows = std::iter::from_fn(move || {
            slides.peek()?;
            let row = slides.by_ref().take(columns).collect::<Vec<_>>();
            Some(div().flex().flex_shrink_0().gap(px(ROW_GAP)).children(row))
        });
        let list = div().flex().flex_col().flex_shrink_0();
        list.gap(px(self.gap)).children(rows)
    }

    /// The slides of `count` that can show in a list at most `height` tall,
    /// scrolled down by `scrolled`, plus one row on each side. `height` may
    /// exceed the real viewport (it is known before layout); that only draws
    /// a few more, while too small a value would leave gaps.
    pub(crate) fn drawn(&self, count: usize, height: f32, scrolled: f32) -> Range<usize> {
        let top = scrolled.clamp(0., self.end(height)) - SPACE_S;
        let first = self.tops.partition_point(|row| *row <= top);
        let last = self.tops.partition_point(|row| *row < top + height) + 1;
        (first.saturating_sub(2) * self.columns).min(count)..(last * self.columns).min(count)
    }
}

fn text_row_height(slide: &Slide) -> f32 {
    slide.said().lines().count().max(1) as f32 * TEXT_LINE_H
        + TEXT_HEAD_H
        + 2. * (TEXT_BODY_PAD + TILE_BORDER + TEXT_ROW_PAD)
}

/// The item and slide a list last scrolled to.
pub(crate) type Followed = (Version, Option<EntryId>, usize);

/// Scrolls a slide list just far enough to show the whole tile of its current
/// slide, once per change of slide or item: scrolling by hand is left alone
/// until the next step (EW8-OBS-084). Waits for the first layout.
fn follow_slide(
    handle: &gpui::ScrollHandle,
    followed: &mut Option<Followed>,
    current: Option<Followed>,
    rows: &Rows,
) {
    follow(handle, followed, current, rows.last(), |index| {
        rows.place(index)
    });
}

/// The same for any list: `end` is where its content ends, `place` the top and
/// the bottom of a slide.
pub(crate) fn follow(
    handle: &gpui::ScrollHandle,
    followed: &mut Option<Followed>,
    current: Option<Followed>,
    end: f32,
    place: impl FnOnce(usize) -> (f32, f32),
) {
    let height = f32::from(handle.bounds().size.height);
    if *followed == current || (current.is_some() && height <= 0.) {
        return;
    }
    *followed = current;
    let Some((_, _, index)) = current else {
        return;
    };
    let (top, bottom) = place(index);
    let bottom = bottom + 2. * SPACE_S;
    let end = (end + 2. * SPACE_S - height).max(0.);
    let shown = scrolled(handle).clamp(0., end);
    // The top wins when the pane is lower than one row.
    let wanted = shown.max(bottom - height).min(top).clamp(0., end);
    if wanted != scrolled(handle) {
        handle.set_offset(gpui::point(handle.offset().x, px(-wanted)));
    }
}

/// The copyright strip text an item's cues carry under the current Options
/// (EW8-OBS-055): `None` without copyright text or with Display Copyright
/// Information off. Built per cue, so an Options change reaches the next
/// cue and never replaces the scene already live.
pub(crate) fn copyright_footer(
    item: &Item,
    options: &slides::CopyrightOptions,
) -> Option<Arc<str>> {
    item.copyright
        .as_ref()
        .filter(|_| options.display)
        .map(|strip| strip.text(options).into())
}

/// A tile out of view: its place only. The caller still adds the id, focus
/// handle and accessibility, so Tab, a focused slide and a screen reader work
/// as if it were drawn.
pub(crate) fn tile_place(output: Extent) -> gpui::Div {
    div()
        .w(px(TILE_W))
        .h(px(tile_height(output)))
        .flex_shrink_0()
}

/// A slide as the output shows it, in the output's shape: its image or fill
/// (black while an image is still loading) under `picture`, the slide's text
/// drawn for the output and scaled down. Until that has landed the text is
/// set plainly in the middle.
pub(crate) fn tile(
    slide: &Slide,
    index: usize,
    page: Option<slides::Page>,
    border: Color,
    thumb: Option<Arc<gpui::RenderImage>>,
    picture: Option<Arc<gpui::RenderImage>>,
    output: Extent,
) -> gpui::Div {
    let fill = match background::plan(slide.background.as_ref()) {
        Plan::Color([r, g, b]) => u32::from_be_bytes([0, r, g, b]).into(),
        Plan::Image(..) | Plan::Video(..) => BLACK,
    };
    let (width, height) = tile_picture(output);
    let layer = |image: Arc<gpui::RenderImage>| {
        gpui::img(image)
            .absolute()
            .top_0()
            .left_0()
            .w(px(width))
            .h(px(height))
            .object_fit(gpui::ObjectFit::Fill)
    };
    let said = slide.said();
    let plain = picture.is_none().then(|| {
        // One text element: GPUI lays out its lines, empty ones included. A
        // div per line was thousands of elements on every frame for a long
        // item, and delayed the Black indicator past its bound (PP-TIME-01).
        div()
            .debug_selector(move || format!("tile-text-{index}"))
            .text_center()
            .whitespace_nowrap()
            .child(said.clone().into_owned())
    });
    tile_place(output)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(TILE_PAD))
        .p(px(TILE_PAD))
        .rounded(px(RADIUS))
        .child(
            div()
                .w(px(width + 2. * TILE_BORDER))
                .h(px(height + 2. * TILE_BORDER))
                .flex_shrink_0()
                .border_2()
                .border_color(rgb(border))
                .bg(rgb(fill))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .relative()
                .debug_selector(move || format!("tile-box-{index}"))
                .text_size(px(tile_text_size(&said, (width, height))))
                .line_height(gpui::relative(TILE_LINE_HEIGHT))
                .text_color(rgb(SLIDE_TEXT))
                .children(thumb.map(layer))
                .children(picture.map(|image| {
                    div()
                        .debug_selector(move || format!("tile-picture-{index}"))
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .child(layer(image))
                }))
                .children(plain),
        )
        .child(
            div()
                .w_full()
                .h(px(TILE_CAPTION_H))
                .flex_shrink_0()
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(CANVAS_TEXT))
                .truncate()
                .child(slide_caption(index, slide, page)),
        )
}

/// A text row out of view: its place only, like `tile_place`.
pub(crate) fn text_place(slide: &Slide) -> gpui::Div {
    div().w_full().h(px(text_row_height(slide))).flex_shrink_0()
}

/// Text view: the slide's number and label in the color its kind has in the
/// Song Editor, above its lines, with the border a tile would have.
pub(crate) fn text_row(
    slide: &Slide,
    index: usize,
    page: Option<slides::Page>,
    border: Color,
) -> gpui::Div {
    let kind = slide_kind(slide);
    // The bar tint of the editor is too pale beside this canvas.
    let bar = match slide.label.trim().is_empty() {
        true => kind.bar,
        false => kind.border,
    };
    // The caller names the row itself.
    let card = div()
        .size_full()
        .debug_selector(move || format!("text-row-{index}"))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(RADIUS))
        .border_2()
        .border_color(rgb(border))
        .bg(rgb(SURFACE))
        .line_height(px(TEXT_LINE_H))
        .child(
            div()
                .debug_selector(move || format!("text-head-{index}"))
                .h(px(TEXT_HEAD_H))
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(SPACE_S))
                .bg(rgb(bar))
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(kind.ink))
                .font_weight(FontWeight::SEMIBOLD)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(slide_caption(index, slide, page)),
                ),
        )
        .child(
            div()
                .px(px(SPACE_S))
                .py(px(TEXT_BODY_PAD))
                .text_color(rgb(TEXT))
                .children(
                    slide
                        .said()
                        .lines()
                        .map(|line| div().h(px(TEXT_LINE_H)).truncate().child(line.to_owned())),
                ),
        );
    text_place(slide).p(px(TEXT_ROW_PAD)).child(card)
}

/// How far down a slide list is scrolled.
pub(crate) fn scrolled(handle: &gpui::ScrollHandle) -> f32 {
    -f32::from(handle.offset().y)
}

/// A line of a pane's status and its color; without one it is only read out by
/// screen readers, because the slides already show it.
pub(crate) type StatusLine = (String, Option<Color>);

// Each argument is a distinct pane region; a struct would only rename them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn slide_pane(
    id: &'static str,
    title: String,
    views: gpui::AnyElement,
    width: f32,
    footer: String,
    status: Option<Vec<StatusLine>>,
    toolbar: Option<gpui::AnyElement>,
    // What it lists; `None` when there is nothing.
    list: Option<gpui::Div>,
    scroll: &gpui::ScrollHandle,
    focus: Option<FocusHandle>,
) -> impl IntoElement {
    let list_name = title.clone();
    let status_id = SharedString::from(format!("{id}-status"));
    div()
        .debug_selector(|| id.into())
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(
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
                .child(div().flex_1().min_w_0().truncate().child(title))
                .child(views),
        )
        .children(toolbar)
        .children(status.map(|lines| {
            let spoken = lines
                .iter()
                .map(|(line, _)| line.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            let shown = lines
                .into_iter()
                .filter_map(|(line, color)| Some((line, color?)));
            div()
                .id(status_id.clone())
                .role(Role::Group)
                .aria_label(spoken)
                .accessibility_id(status_id.clone())
                .debug_selector(move || format!("{id}-status"))
                .flex_shrink_0()
                .px(px(PANE_PAD_X))
                .py_1()
                .bg(rgb(SURFACE))
                .border_b_1()
                .border_color(rgb(BORDER))
                .text_size(px(TEXT_SMALL))
                .children(shown.enumerate().map(|(n, (line, color))| {
                    div()
                        .id(("status-line", n))
                        .debug_selector(move || format!("{id}-status-{n}"))
                        .truncate()
                        .text_color(rgb(color))
                        // What is true on the audience screen comes first.
                        .when(color == TEXT, |d| d.font_weight(FontWeight::MEDIUM))
                        .tooltip(StatusHint::builder(line.clone()))
                        .child(line)
                }))
        }))
        .child(
            div()
                .id(id)
                .role(Role::List)
                .aria_label(list_name)
                .accessibility_id(id)
                .flex_1()
                .min_h_0()
                .p(px(SPACE_S))
                .overflow_y_scroll()
                .track_scroll(scroll)
                .bg(rgb(CANVAS))
                .text_size(px(TEXT_BASE))
                .text_color(rgb(CANVAS_TEXT))
                .when_some(focus, |d, handle| {
                    d.track_focus(&handle).key_context("SelaLivePane")
                })
                .when(list.is_none(), |d| {
                    d.flex()
                        .items_center()
                        .justify_center()
                        .child(if id == "Live" {
                            t!(Msg::NothingLive)
                        } else {
                            t!(Msg::NothingSelected)
                        })
                })
                .children(list),
        )
        .child(
            div()
                .h(px(PANE_FOOTER_H))
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(PANE_PAD_X))
                .border_t_1()
                .border_color(rgb(BORDER))
                .bg(rgb(CHROME))
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(MUTED))
                .truncate()
                .child(footer),
        )
}

pub(crate) fn slide_rows(item: Option<&Item>, text: bool, width: f32, output: Extent) -> Rows {
    let slides = item.map_or(&[][..], |item| &item.slides[..]);
    if text {
        Rows::text(slides)
    } else {
        Rows::tiles(slides.len(), width, tile_height(output))
    }
}

impl Operator {
    /// Shows a pane's slides as pictures or as text; kept in the settings.
    pub(crate) fn set_text_view(&mut self, live: bool, text: bool) {
        let settings = &mut self.settings.current;
        let shown = if live {
            &mut settings.live_text
        } else {
            &mut settings.preview_text
        };
        if std::mem::replace(shown, text) == text {
            return;
        }
        // The current slide is somewhere else in the other view.
        if live {
            self.live_followed = None;
        } else {
            self.preview_followed = None;
        }
        self.save_settings_now();
    }

    /// View › Interface Color: every window of Sela changes at once. The
    /// audience and the stage never do.
    pub(crate) fn set_dark(&mut self, dark: bool, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.settings.current.dark, dark) != dark {
            crate::ui::theme::set_dark(dark);
            self.save_settings_now();
            cx.refresh_windows();
        }
    }

    /// Slides or Text, in a pane's header. The View menu has both for the
    /// keyboard, so these are not Tab stops.
    pub(crate) fn view_buttons(&self, live: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let settings = &self.settings.current;
        let shown = if live {
            settings.live_text
        } else {
            settings.preview_text
        };
        let button = |id: &'static str, label: &'static str, text: bool| {
            let on = shown == text;
            chrome_button(id, label)
                .px_2()
                .h(px(CONTROL_H - 4.))
                .text_size(px(TEXT_SMALL))
                .role(Role::Button)
                .aria_label(label)
                .accessibility_id(id)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .when(on, |d| d.bg(rgb(SELECTED_ROW)).text_color(rgb(TEXT)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_text_view(live, text);
                    cx.notify();
                }))
        };
        let ids = if live {
            ["live-view-slides", "live-view-text"]
        } else {
            ["preview-view-slides", "preview-view-text"]
        };
        div()
            .flex()
            .flex_shrink_0()
            .gap(px(2.))
            .child(button(ids[0], t!(Msg::ViewSlides), false))
            .child(button(ids[1], t!(Msg::ViewText), true))
            .into_any_element()
    }

    /// Double-click in Songs goes straight to Live (documented) and gives the
    /// Live pane the focus (EW8-OBS-081): from the slide chosen in Preview
    /// when the song is already there, else from the first.
    pub(crate) fn song_to_live(&mut self, index: usize) {
        if let Some((version, _)) = self.songs().get(index).cloned() {
            self.version_to_live(version);
        }
    }

    /// Goes live with a library document, once it is in Preview.
    pub(crate) fn version_to_live(&mut self, version: Version) {
        // A library Go Live is a newer explicit request even while its song is
        // still loading; an older double-click must not unmask the previous item.
        self.unmask.cancel();
        self.selected_song = Some(version);
        self.clear_entry_selection();
        if self
            .preview
            .as_ref()
            .is_some_and(|p| p.version == version && p.entry.is_none() && !p.foreign)
        {
            self.live_on_load = None;
            self.go_live_requested();
        } else {
            self.live_on_load = Some(version);
        }
    }

    /// What was asked to go live is still on its way to Preview. A request
    /// whose row was left meanwhile never goes.
    pub(crate) fn waits_to_go_live(&self) -> bool {
        (self.live_on_load.is_some() && self.live_on_load == self.selected_song)
            || (self.live_entry_on_load.is_some() && self.live_entry_on_load == self.selected_entry)
    }

    pub(crate) fn background_extent(&self) -> Extent {
        self.output_extent.unwrap_or(NOMINAL_EXTENT)
    }

    /// What an import fits to: the connected output, else the configured
    /// audience monitor, else the nominal size.
    pub(crate) fn import_extent(&self) -> Extent {
        self.output_extent
            .or_else(|| self.settings.audience_extent())
            .unwrap_or(NOMINAL_EXTENT)
    }

    /// Backgrounds wanted soon, most urgent first: a deferred cue, the live
    /// slide, the previewed slide, then both neighbours of each. Capped at
    /// what the cache holds for this extent, so prefetching never evicts its
    /// own work.
    pub(crate) fn wanted_backgrounds(&self) -> Vec<images::BackgroundKey> {
        let extent = self.background_extent();
        let mut centers: Vec<(&Item, usize)> = Vec::new();
        if let Some(live) = &self.live {
            centers.extend(self.deferred_send.map(|d| (live, d.index)));
            centers.extend(self.live_slide.map(|index| (live, index)));
        }
        if let Some(preview) = &self.preview {
            centers.push((preview, self.preview_slide));
        }
        let mut wanted = Vec::new();
        for offset in [0, 1, -1] {
            for (item, index) in &centers {
                let near = item.neighbour(*index, offset);
                let Some(slide) = near.and_then(|i| item.slides.get(i)) else {
                    continue;
                };
                if let Plan::Image(image, aspect) = background::plan(slide.background.as_ref()) {
                    let key = (image.clone(), aspect, extent);
                    if !wanted.contains(&key) {
                        wanted.push(key);
                    }
                }
            }
        }
        wanted.truncate(self.backgrounds.capacity(extent));
        wanted
    }

    /// Tile thumbnails wanted for the file whose properties are open, the
    /// previewed and live items and the open items of the Schedule: the image
    /// backgrounds of their slides at tile size, bounded.
    pub(crate) fn wanted_thumbnails(&self) -> Vec<images::BackgroundKey> {
        let tile = thumbnail_extent(self.slide_extent());
        let mut wanted = Vec::new();
        let edited = self.edited_media();
        let items = self
            .preview
            .iter()
            .chain(&self.live)
            .chain(self.views.confirmed_item());
        let slides = edited
            .iter()
            .chain(items.flat_map(|item| item.slides.iter()));
        let backgrounds = slides
            .filter_map(|slide| slide.background.as_ref())
            .chain(self.item_slides.pictures())
            .chain(self.schedule_check.backgrounds());
        for shown in backgrounds {
            if let Plan::Image(image, aspect) = background::plan(Some(shown)) {
                let key = (image.clone(), aspect, tile);
                if !wanted.contains(&key) {
                    wanted.push(key);
                }
                if wanted.len() >= MAX_THUMBNAILS {
                    return wanted;
                }
            }
        }
        wanted
    }

    /// The decoded tile thumbnail for a slide's image background, once the
    /// image worker has delivered it.
    pub(crate) fn thumbnail(&self, slide: &Slide) -> Option<Arc<gpui::RenderImage>> {
        let (image, aspect) = match background::plan(slide.background.as_ref()) {
            Plan::Image(image, aspect) => (image, aspect),
            // A video tile shows the first frame it plays (UNOBSERVED best guess).
            Plan::Video(video, aspect, _, clip) => {
                return self.video_tile(video, aspect, clip.start);
            }
            Plan::Color(_) => return None,
        };
        let key = (image.clone(), aspect, thumbnail_extent(self.slide_extent()));
        match self.tile_images.iter().find(|(k, _)| *k == key) {
            Some((_, rendered)) => rendered.clone(),
            // The Media tab's picture until then, not a moment of black.
            None => self.image_picture(&image.name),
        }
    }

    /// Keeps a landed thumbnail (a failed one is remembered as `None` so it is
    /// not requested again) and drops those no longer wanted.
    pub(crate) fn store_thumbnail(&mut self, key: images::BackgroundKey, fitted: images::Fitted) {
        let rendered = fitted.ok().and_then(|rgba| render_image(&rgba, key.2));
        let wanted = self.wanted_thumbnails();
        self.tile_images.retain(|(k, _)| wanted.contains(k));
        self.tile_images.retain(|(k, _)| *k != key);
        self.tile_images.push((key, rendered));
    }

    /// Hands the most urgent missing background to the image worker. Wanted
    /// entries are refreshed least urgent first, so eviction spares them.
    pub(crate) fn prefetch_backgrounds(&mut self) {
        if self.background_job.is_some() || self.image_worker.is_none() {
            return;
        }
        let mut missing = None;
        // Tile thumbnails are the least urgent, so they are tried first and
        // any missing full-size background overwrites them.
        for key in self.wanted_thumbnails().into_iter().rev() {
            if !self.tile_images.iter().any(|(k, _)| *k == key) {
                missing = Some(key);
            }
        }
        for key in self.wanted_backgrounds().into_iter().rev() {
            if self.backgrounds.get(&key).is_none() {
                missing = Some(key);
            }
        }
        let (Some(key), Some(worker)) = (missing, &self.image_worker) else {
            return;
        };
        // A full queue (an import is running) is retried on the next poll.
        if worker.submit(images::Job::Background(key.clone())).is_ok() {
            self.background_job = Some(key);
        }
    }

    /// The previewed slide's background substitution, if its image could
    /// not be prepared (owner rule: black plus this warning).
    pub(crate) fn preview_warning(&self) -> Option<String> {
        self.preview_background_warning().or_else(|| {
            let item = self.preview.as_ref()?.version;
            let name = self.slide_images.missing(item, self.preview_slide)?;
            Some(sela::element::left_out(name))
        })
    }

    fn preview_background_warning(&self) -> Option<String> {
        let slide = self.preview.as_ref()?.slides.get(self.preview_slide)?;
        let (image, aspect) = match background::plan(slide.background.as_ref()) {
            Plan::Image(image, aspect) => (image, aspect),
            Plan::Video(..) => return self.preview_video_warning(),
            Plan::Color(_) => return None,
        };
        if self.image_worker.is_none() {
            return Some(images::Substitute::Missing.warning(&image.name));
        }
        match self
            .backgrounds
            .peek(&(image.clone(), aspect, self.background_extent()))
        {
            Some(Err(why)) => Some(why.warning(&image.name)),
            _ => None,
        }
    }

    pub(crate) fn toggle_mask(&mut self, mask: Mask) {
        if mask == Mask::Logo && !self.masks.is_on(Mask::Logo) && self.logo.is_none() {
            self.live_message = Some(t!(Msg::NoLogoSet).into());
            return;
        }
        self.masks.toggle(mask);
        self.unmask.cancel();
        self.live_message = None;
        self.sync_show(Instant::now());
    }

    /// EW8-OBS-014: a single click on a Live slide applies it. EW8-OBS-016: a
    /// double-click also turns a single mask off; clearing combined masks is
    /// provisional (EW8-OBS-020), as is keeping a mask on a single click.
    pub(crate) fn click_live(&mut self, index: usize, double: bool) {
        self.end_waiting_go_live();
        // The first click of a double-click already sent this slide.
        let latest = self
            .deferred_send
            .map(|d| d.index)
            .or_else(|| self.requested_slide());
        if double && latest == Some(index) {
            self.unmask.cancel();
        } else if latest == Some(index) {
            self.send(index);
        } else {
            self.send_from_start(index);
        }
        if double && self.masks.any() {
            let generation = self.request_generation;
            let waiting = self
                .pending_cues
                .back()
                .is_some_and(|p| p.generation == generation && p.index == index)
                || self
                    .deferred_send
                    .is_some_and(|d| d.generation == generation && d.index == index);
            // The mask lifts only on the Applied receipt that carries this
            // exact submission (`sync_show`), whichever stage it is in.
            if waiting
                || self.presented.is_some_and(|sent| {
                    (sent.submission, sent.slide, sent.clean) == (generation, index, true)
                })
            {
                self.unmask.arm(generation);
            }
        }
        self.sync_show(Instant::now());
    }

    pub(crate) fn logo_ready(&self) -> bool {
        let (Some(output), Some(logo)) = (&self.output, &self.logo) else {
            return false;
        };
        let Status::Connected { extent, .. } = output.status() else {
            return false;
        };
        let version = images::logo_version(logo.resource.version, extent);
        self.logo_sent == Some(version)
            && (output.logo() == Some(version) || output.logo_pending() == Some(version))
    }

    /// The layer to send. A Logo intent covers with Black until the logo for
    /// this surface is with the renderer, so text never shows in between. One
    /// that is up in another size stays up meanwhile.
    pub(crate) fn wire_layer(&self) -> Layer {
        let confirmed = self.output.as_ref().and_then(Supervisor::mask);
        let up = confirmed == Some(Layer::Logo) && self.logo_sent.is_some();
        match self.masks.layer() {
            Layer::Logo if !up && !self.logo_ready() => Layer::Black,
            layer => layer,
        }
    }

    pub(crate) fn indicator(&self, mask: Mask) -> Indicator {
        let output = self.output.as_ref();
        let confirmed = output.and_then(Supervisor::mask);
        let synced = confirmed == Some(self.masks.layer())
            && output.is_some_and(|o| o.mask_pending().is_none());
        let layer = match mask {
            Mask::Black => Layer::Black,
            Mask::Clear => Layer::Clear,
            Mask::Logo => Layer::Logo,
        };
        match (self.masks.is_on(mask), synced) {
            (true, true) => Indicator::On,
            (true, false) => Indicator::Pending,
            (false, false) if confirmed == Some(layer) && self.wire_layer() != layer => {
                Indicator::Pending
            }
            _ => Indicator::Off,
        }
    }

    /// The next item wanting face resolution: the live item first, then the
    /// preview item. Items are resolved whole, one job at a time.
    pub(crate) fn unresolved(&self) -> Option<Projected> {
        let wants = |item: &Item| item.resolved.is_none().then(|| item.projected());
        self.live
            .as_ref()
            .and_then(wants)
            .or(self.preview.as_ref().and_then(wants))
            .or_else(|| self.contiguous_items().find_map(wants))
    }

    /// Resolve the unresolved item's formats off the UI thread. The landing
    /// callback re-derives the next want, so a busy job is simply skipped.
    pub(crate) fn resolve_fonts(&mut self, cx: &mut Context<Self>) {
        let Some(projected) = self.unresolved() else {
            return;
        };
        if self.font_job.is_some() {
            return;
        }
        let slides = self
            .preview
            .iter()
            .chain(self.live.iter())
            .chain(self.contiguous_items())
            .find(|item| item.projected() == projected)
            .map(|item| item.slides.clone());
        let Some(slides) = slides.filter(|slides| !slides.is_empty()) else {
            return;
        };
        self.font_job = Some(projected.version);
        let executor = cx.background_executor().clone();
        self.font_task = Some(cx.spawn(async move |this, cx| {
            let resolved = executor
                .spawn(async move {
                    let fonts = fonts::shared();
                    slides
                        .iter()
                        .map(|slide| slide.faces(|format| fonts.resolve(format)))
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |operator, cx| {
                operator.fonts_resolved(projected, resolved, cx)
            });
        }));
    }

    /// A background resolution landed: attach it to the items it was made
    /// for, retry the deferred cue, then derive the next wanting item.
    /// `pub(super)` for the late-landing transition test in `tests`.
    pub(crate) fn fonts_resolved(
        &mut self,
        projected: impl Into<Projected>,
        resolved: Vec<fonts::Resolved>,
        cx: &mut Context<Self>,
    ) {
        let projected = projected.into();
        self.font_job = None;
        self.font_task = None;
        let resolved: Arc<[fonts::Resolved]> = resolved.into();
        let mut replaced = false;
        // A Go Live held for its file check keeps a copy of its item, which would
        // otherwise go live later and wait for faces nobody resolves again.
        let held = self.assets.held_item();
        let shown = [&mut self.live, &mut self.preview].into_iter().flatten();
        for item in shown.chain(held) {
            // Cues index the resolution by slide, so it must be parallel.
            if item.projected() == projected && item.slides.len() == resolved.len() {
                replaced = item.resolved.is_some();
                item.resolved = Some(resolved.clone());
            }
        }
        for item in self.item_slides.items_mut() {
            if item.projected() == projected && item.slides.len() == resolved.len() {
                item.resolved = Some(resolved.clone());
            }
        }
        if replaced {
            // Improved resolution (the catalog landed after a bundled
            // fallback): sizes re-fit, so drop the cap and refresh the cue.
            self.size_cap = None;
            if self
                .live
                .as_ref()
                .is_some_and(|live| live.projected() == projected)
            {
                self.refresh_live_request();
            }
        } else {
            self.retry_deferred();
        }
        self.resolve_fonts(cx);
        cx.notify();
    }

    /// The background catalog scan landed: formats that named a family fell
    /// back to bundled before the catalog existed, so resolve them again.
    pub(crate) fn fonts_scanned(&mut self, cx: &mut Context<Self>) {
        let named = |item: &Item| {
            let mut slides = item.slides.iter();
            slides.any(|slide| {
                let formats = Part::ALL.map(|part| slide.part_format(part));
                let names = formats.iter().flatten().filter_map(|f| f.font.as_deref());
                let boxes = slide.elements.list.iter();
                let mut boxes = boxes.filter_map(|element| element.format.font.as_deref());
                names.chain(&mut boxes).any(|name| !name.trim().is_empty())
            })
        };
        let strip = self.settings.current.copyright.font.font.is_some();
        let shown = [&mut self.live, &mut self.preview].into_iter().flatten();
        for item in shown.chain(self.item_slides.items_mut()) {
            if named(item) || strip && item.copyright.is_some() {
                item.resolved = None;
            }
        }
        self.resolve_fonts(cx);
        cx.notify();
    }

    pub(crate) fn select_slide(&mut self, index: usize, go_live: bool, cx: &mut Context<Self>) {
        if self
            .preview
            .as_ref()
            .is_some_and(|item| index < item.slides.len())
        {
            self.choose_in_preview(index);
            if go_live {
                self.end_waiting_go_live();
                self.go_live();
            }
            cx.notify();
        }
    }

    /// Submits the deferred cue if it is still the newest request for the
    /// live item and this output session; anything older is dropped.
    pub(crate) fn retry_deferred(&mut self) {
        let Some(deferred) = self.deferred_send.take() else {
            return;
        };
        let current = self.live.as_ref().map(|live| live.version) == Some(deferred.item)
            && self.output_session == deferred.session;
        if current {
            self.dispatch(deferred.index, deferred.generation);
        }
    }

    fn defer(&mut self, index: usize, generation: u64, item: Version, busy: bool) {
        self.deferred_send = Some(DeferredSend {
            index,
            generation,
            item,
            session: self.output_session,
            busy,
        });
    }

    pub(crate) fn toggle_output(&mut self) {
        self.cancel_cues();
        self.video.refused_film = None;
        self.assets.drop_held();
        self.output_session += 1;
        self.settings.start_live = false;
        if self.output.take().is_none() {
            let launcher = self.launcher.clone();
            self.output = Some(Supervisor::start(
                move |epoch| launcher(epoch),
                Instant::now(),
            ));
        }
        if self.level != Level::default() {
            self.set_level(self.level);
        }
        if self.settings.current.transitions != Transitions::default() {
            self.send_transitions();
        }
        if self.settings.current.screen_margins != Default::default() {
            self.send_margins();
        }
        self.live_message = None;
        // A new session never replays earlier intent; Go Live must be repeated.
        self.output_extent = None;
        self.live_slide = None;
        self.on_air = None;
        self.on_air_slide = None;
        // Masks do carry over (EW8-OBS-017); a fresh renderer starts unmasked.
        self.sent_mask = self.output.as_ref().map(|_| Layer::None);
        self.unmask.cancel();
        self.logo_requested = None;
        self.logo_sent = None;
        self.sync_show(Instant::now());
        self.follow_live_output();
    }

    /// Ctrl+Space: with one monitor, between Live output and this window.
    /// A key held down repeats, and the whole screen would flicker.
    pub(crate) fn switch_output(&mut self, now: Instant) {
        const REPEAT: Duration = Duration::from_millis(300);
        let before = self.switch_pressed.replace(now);
        let held = before.is_some_and(|at| now.saturating_duration_since(at) < REPEAT);
        if !held && let Some(output) = &mut self.output {
            output.switch_front(now);
        }
    }

    /// The previewed slide goes live and nothing else moves: a double-click in
    /// Preview. Only a slide of an item whose song was just replaced goes live
    /// as with the Go Live button, once Preview has the new one.
    pub(crate) fn go_live(&mut self) {
        if !self.go_live_replaced() {
            self.start_go_live(false);
        }
    }

    pub(crate) fn start_go_live(&mut self, advance: bool) {
        // Refused or not, this is the newest explicit request.
        self.unmask.cancel();
        self.assets.drop_held();
        let Some(item) = self.preview.clone() else {
            self.live_message = Some(t!(Msg::LiveSelectSongFirst).into());
            return;
        };
        if item.slides.is_empty() {
            self.live_message = Some(t!(Msg::LivePreviewNoSlides).into());
            return;
        }
        let index = self.preview_slide.min(item.slides.len() - 1);
        if !self.ready_for_cue() {
            return;
        }
        // A slide with an image or a video waits for its check; a missing
        // or damaged file asks before anything goes live, so the audience never gets a
        // black slide the operator did not choose.
        if self.hold_go_live_for_check(&item, index, advance) {
            return;
        }
        self.go_live_item(item, index, advance);
    }

    /// The Go Live cue itself, once any file check has passed or been waived.
    pub(crate) fn go_live_item(&mut self, item: Item, index: usize, advance: bool) {
        if self.ready_for_cue() {
            // Another item, including another schedule entry of the same
            // revision (SC2-LIVE-02): cues still being prepared for the old
            // one are stale, and its presented slide index means nothing for
            // the new one (SC2-LIVE-01). Until a cue of the new item lands,
            // nothing of it is on screen.
            let same = |live: &Item| {
                (live.version, live.entry, live.chosen, live.foreign)
                    == (item.version, item.entry, item.chosen, item.foreign)
                    && live.verses == item.verses
            };
            if !self.live.as_ref().is_some_and(same) {
                self.keep_place(&item);
                self.cancel_cues();
                self.video.refused_film = None;
                self.live_slide = None;
            }
            if item.resolved.is_none() {
                self.scripture.resolve_soon();
            }
            let entry = item.entry.filter(|_| advance);
            self.live = Some(item);
            self.send_from_start(index);
            if let Some(entry) = entry {
                self.advance_schedule(entry);
            }
        }
    }

    pub(crate) fn step_live(&mut self, forward: bool) {
        let Some((item, index)) = self.live.as_ref().zip(self.requested_slide()) else {
            self.live_message = Some(match &self.live {
                // Its Go Live failed or was dropped: nothing to step from.
                Some(item) => t!(Msg::LiveItemNotShown, title = item.title),
                None => t!(Msg::LiveNothingLive).into(),
            });
            return;
        };
        let target = item.neighbour(index, if forward { 1 } else { -1 });
        // Contiguous goes on through the Schedule; else it stops here.
        if let Some(target) = target {
            self.end_waiting_go_live();
            self.unmask.cancel();
            self.send_from_start(target);
        } else {
            self.step_into_next(forward);
        }
    }

    pub(crate) fn ready_for_cue(&mut self) -> bool {
        let message = match self.output.as_ref().map(Supervisor::status) {
            None => t!(Msg::TurnOnLiveFirst),
            Some(Status::Starting) => t!(Msg::LiveStillStarting),
            Some(Status::Lost(_)) => t!(Msg::OutputStateUnknown),
            Some(Status::Connected { .. }) => return true,
        };
        self.live_message = Some(message.into());
        false
    }

    /// Builds the cue on the preparation worker; `poll_cues` presents it. Font
    /// and background lookups are cheap map reads; fitting, sizing and cue
    /// assembly never run here.
    pub(crate) fn send(&mut self, index: usize) {
        // A newer explicit request supersedes any double-click unmask intent,
        // including one already queued with the renderer.
        self.request_generation += 1;
        self.unmask.cancel();
        self.cue_failed = false;
        // A video background is checked again for this request.
        self.video.cue_request = Instant::now();
        self.dispatch(index, self.request_generation);
    }

    /// Submits (or defers) the cue for request `generation`; retries of the
    /// same request pass the generation through unchanged.
    pub(crate) fn dispatch(&mut self, index: usize, generation: u64) {
        if !self.ready_for_cue() {
            return;
        }
        let (Some(Status::Connected { extent, caps }), Some(item)) = (
            self.output.as_ref().map(Supervisor::status),
            self.live.clone(),
        ) else {
            return;
        };
        // This request supersedes any cue still waiting on fonts or an image.
        self.deferred_send = None;
        let Some((slide, version)) = item
            .slides
            .get(index)
            .zip(slides::slide_version(item.version, index))
        else {
            return;
        };
        // Installed faces resolve off the UI thread. Until they land, the
        // current live scene stays; the deferred cue is retried by
        // `fonts_resolved` (M1-05g2b).
        let Some(resolved) = item.resolved.clone() else {
            self.defer(index, generation, item.version, false);
            self.live_message = None;
            return;
        };
        // Image backgrounds are fitted by the image worker; until this one
        // lands the current scene stays and the cue is retried on landing.
        // An image that cannot be prepared is shown as black, with a warning.
        let (background, warning) = match background::plan(slide.background.as_ref()) {
            Plan::Color(rgb) => (slides::color_background(rgb), None),
            Plan::Image(image, aspect) => {
                let fitted = if self.image_worker.is_none() {
                    Some(Err(images::Substitute::Missing))
                } else {
                    self.backgrounds.get(&(image.clone(), aspect, extent))
                };
                match fitted {
                    Some(Ok(rgba)) => (
                        PreparedBackground::Image {
                            version: images::background_version(image, aspect),
                            extent,
                            rgba,
                        },
                        None,
                    ),
                    Some(Err(why)) => (
                        slides::color_background(background::BLACK),
                        Some(why.warning(&image.name)),
                    ),
                    None => {
                        self.defer(index, generation, item.version, false);
                        self.live_message = None;
                        return;
                    }
                }
            }
            // The renderer plays it; the pin is checked off the UI thread
            // first, and a missing or changed file shows black with the
            // warning like an image (M1-05h rule).
            Plan::Video(video, aspect, repeat, clip) => {
                match self.video_background(video, aspect, repeat, clip) {
                    Some(prepared) => prepared,
                    None => {
                        self.defer(index, generation, item.version, false);
                        self.live_message = None;
                        return;
                    }
                }
            }
        };
        // The one among its elements likewise; the slide goes without it.
        let film = background::plan(slide.elements.film());
        if let Plan::Video(video, ..) = film
            && let Some(refused) = &self.video.refused_film
            && refused.slides >= 2
            && refused.video == *video
        {
            self.video.without_film = Some(generation);
        }
        let play = if self.video.without_film == Some(generation) {
            Play::Gone
        } else if let Plan::Video(video, aspect, repeat, clip) = film {
            match self.video_source(video, aspect, repeat, clip) {
                Some(Ok(source)) => Play::Film(source),
                Some(Err(_)) => Play::Gone,
                None => {
                    self.defer(index, generation, item.version, false);
                    self.live_message = None;
                    return;
                }
            }
        } else {
            Play::Still
        };
        let label = format!("{} · {}", item.title, slide_name(index, slide));
        let options = &self.settings.current.copyright;
        let footer = copyright_footer(&item, options);
        let footer_shown = options.shown_on(index);
        let job = CueJob {
            item: item.version,
            index,
            version,
            slides: item.slides.clone(),
            resolved,
            extent,
            caps,
            sizing: self.sizing,
            background,
            footer,
            footer_font: options.font.clone(),
            footer_shown,
            pictures: self.pictures.clone(),
            play,
        };
        let sizing = job.sizing;
        let mut given = views::Given {
            item: item.clone(),
            slide: index,
            options: options.clone(),
            sizing,
        };
        if warning.is_some() {
            // The audience gets black instead.
            let mut slides = item.slides.to_vec();
            slides[index].background = None;
            given.item.slides = slides.into();
        }
        if self.cue_preparer.is_none() {
            self.cue_preparer = CuePreparer::new().ok();
        }
        let submitted = match &self.cue_preparer {
            Some(preparer) => preparer.submit(Lane::Live, job),
            None => Err(PrepareError::Disconnected),
        };
        match submitted {
            Ok(ticket) => self.pending_cues.push_back(PendingCue {
                ticket,
                index,
                generation,
                item: item.version,
                sizing,
                extent,
                label,
                warning,
                given,
            }),
            Err(PrepareError::Busy) => {
                // Kept in order: `poll_cues` resubmits it once the lane drains.
                self.defer(index, generation, item.version, true);
                self.live_message = None;
            }
            Err(error) => {
                self.live_message = Some(t!(Msg::CueFailed, error = error.to_string()));
            }
        }
    }

    /// Presents cues that finished preparing. A failed cue leaves the current
    /// scene alone and only reports; results from cancelled requests never
    /// surface because the preparer fences them.
    pub(crate) fn poll_cues(&mut self) -> bool {
        let mut changed = false;
        for _ in 0..=LIVE_DEPTH {
            let Some(event) = self.cue_preparer.as_ref().and_then(CuePreparer::poll) else {
                break;
            };
            changed = true;
            let Some(at) = self
                .pending_cues
                .iter()
                .position(|p| p.ticket == event.ticket())
            else {
                continue;
            };
            let Some(pending) = self.pending_cues.remove(at) else {
                continue;
            };
            match event {
                CueEvent::Ready {
                    cue,
                    size_cap,
                    missing,
                    ..
                } => {
                    let left_out = || Some(sela::element::left_out(missing.first()?));
                    let warning = pending.warning.or_else(left_out);
                    self.size_cap = Some((pending.item, pending.extent, pending.sizing, size_cap));
                    let Some(output) = self.output.as_mut() else {
                        self.unmask.drop_submission(pending.generation);
                        continue;
                    };
                    #[cfg(test)]
                    self.presented_footers
                        .push((pending.index, cue.footer().map(|f| f.content().to_owned())));
                    let background = matches!(cue.background(), PreparedBackground::Video { .. });
                    let sent = Presented {
                        submission: pending.generation,
                        slide: pending.index,
                        clean: warning.is_none(),
                        background,
                        film: cue.film().is_some(),
                    };
                    match output.present_submission(cue, pending.generation, Instant::now()) {
                        Ok(()) => {
                            let version = slides::slide_version(pending.item, pending.index);
                            if let Some(version) = version {
                                if self.labels.len() == LABELS {
                                    self.labels.pop_front();
                                }
                                self.labels.retain(|(v, _)| *v != version);
                                self.labels.push_back((version, pending.label));
                            }
                            self.live_slide = Some(pending.index);
                            // Cancelled on every item change, so a cue in
                            // flight always belongs to `live`.
                            self.on_air = self
                                .live
                                .clone()
                                .filter(|live| live.version == pending.item);
                            self.on_air_slide = Some(pending.index);
                            self.views.sent(pending.generation, pending.given);
                            self.presented = Some(sent);
                            if !sent.clean {
                                // A substituted background keeps the mask on.
                                self.unmask.drop_submission(pending.generation);
                            }
                            self.live_message = warning;
                        }
                        Err(refusal) => {
                            self.unmask.drop_submission(pending.generation);
                            self.live_message = Some(match refusal {
                                Refusal::NotConnected => t!(Msg::RefusalNotConnected).into(),
                                Refusal::WrongExtent => t!(Msg::RefusalWrongExtent).into(),
                            });
                        }
                    }
                }
                CueEvent::Failed { error, .. } => {
                    self.cue_failed = true;
                    self.unmask.drop_submission(pending.generation);
                    self.live_message = Some(t!(Msg::CueFailed, error = error.to_string()));
                }
            }
        }
        if self.deferred_send.is_some_and(|d| d.busy) && self.pending_cues.len() < LIVE_DEPTH {
            self.retry_deferred();
            changed = true;
        }
        changed
    }

    /// The renderer refused a slide with a video among its elements. Most
    /// likely it cannot open that file, which must not hold back the rest of the
    /// slide: it goes out once more without it.
    pub(crate) fn retry_without_film(&mut self) -> bool {
        let Some(sent) = self.presented else {
            return false;
        };
        let output = self.output.as_ref();
        if let (Some(refused), Some(output)) = (&mut self.video.refused_film, output)
            && let Some(retry) = refused.retry
            && output.submission(retry) == SubmissionState::Applied
        {
            refused.retry = None;
            refused.slides += 1;
        }
        if sent.submission != self.request_generation
            || !self.pending_cues.is_empty()
            || self.deferred_send.is_some()
            || output.is_none_or(|o| o.submission(sent.submission) != SubmissionState::Failed)
        {
            return false;
        }
        if self.video.without_film == Some(sent.submission) {
            // It was not that video, so nothing is shown without it.
            self.video.without_film = None;
            self.video.refused_film = None;
            self.live_message = None;
            return true;
        }
        if !sent.film {
            return false;
        }
        let slides = self.on_air.as_ref().map(|item| &item.slides);
        let film = slides.and_then(|slides| slides.get(sent.slide)?.elements.film());
        if let Plan::Video(video, ..) = background::plan(film) {
            let before = self.video.refused_film.take();
            let before = before.filter(|refused| refused.video == *video);
            self.video.refused_film = Some(video::RefusedFilm {
                video: video.clone(),
                slides: before.map_or(0, |refused| refused.slides),
                retry: Some(self.request_generation + 1),
            });
        }
        self.video.without_film = Some(self.request_generation + 1);
        self.send(sent.slide);
        self.keep_chosen_slide();
        true
    }

    /// Everything submitted for Live so far is stale (new item, session or
    /// surface); its results are dropped even if they finish later.
    pub(crate) fn cancel_cues(&mut self) {
        self.pending_cues.clear();
        self.deferred_send = None;
        self.assets.drop_held();
        if let Some(preparer) = &self.cue_preparer {
            preparer.cancel(Lane::Live);
        }
    }

    /// The newest live request and the generation that owns it: a deferred
    /// send first (it is newer than anything in preparation), then the newest
    /// cue in preparation, then the slide on screen.
    fn latest_request(&self) -> Option<(usize, u64)> {
        if let Some(deferred) = self.deferred_send {
            return Some((deferred.index, deferred.generation));
        }
        if let Some(pending) = self.pending_cues.back() {
            return Some((pending.index, pending.generation));
        }
        self.live_slide
            .map(|index| (index, self.request_generation))
    }

    /// Same session, new parameters (surface or faces): rebuild the newest
    /// request. It keeps its own slide AND its own generation, so a
    /// double-click unmask intent can only ever match that exact request; if
    /// the intent's request is gone, the intent dies here.
    pub(crate) fn refresh_live_request(&mut self) {
        let Some((index, generation)) = self.latest_request() else {
            return;
        };
        // A new attempt, like `send`: an earlier failure no longer stands
        // (this one sets it again if it fails too).
        self.cue_failed = false;
        self.cancel_cues();
        self.video.cue_request = Instant::now();
        self.dispatch(index, generation);
        self.unmask.retain_only(generation);
        // Without a cue carrying the id, the `live_slide` fallback could later
        // present another slide under it.
        let carried = self
            .deferred_send
            .is_some_and(|d| d.generation == generation)
            || self.pending_cues.iter().any(|p| p.generation == generation);
        if !carried {
            self.unmask.drop_submission(generation);
        }
    }

    /// The slide the operator last asked for: the newest cue in preparation,
    /// else the one on screen.
    pub(crate) fn requested_slide(&self) -> Option<usize> {
        self.deferred_send
            .map(|d| d.index)
            .or_else(|| self.pending_cues.back().map(|p| p.index))
            .or(self.live_slide)
    }
    /// What the renderer has acknowledged, by label, if anything.
    pub(crate) fn on_screen(&self) -> Option<&str> {
        let LiveState::Confirmed(version) = self.output.as_ref()?.live() else {
            return None;
        };
        self.labels
            .iter()
            .find(|(v, _)| *v == version)
            .map(|(_, label)| label.as_str())
    }

    pub(crate) fn live_index(&self, version: Option<ContentVersion>) -> Option<usize> {
        slides::slide_index(self.live.as_ref()?.version, version?)
    }

    /// The slide of the live item that the renderer has acknowledged.
    pub(crate) fn confirmed_index(&self) -> Option<usize> {
        let (item, index) = self.confirmed_place()?;
        // Verses may be on other slides since, while the audience still has the
        // one before: the same place in the item is then another slide.
        let slide = |item: &Item| {
            let words = item.slides.get(index).map(|slide| slide.text.clone());
            (item.entry, item.verses.get(index).copied(), words)
        };
        (self.live.as_ref().map(slide) == Some(slide(item))).then_some(index)
    }

    /// The revision that is live as the audience has it, maybe laid out
    /// otherwise than the live item, and its slide on screen.
    pub(crate) fn confirmed_place(&self) -> Option<(&Item, usize)> {
        let LiveState::Confirmed(version) = self.output.as_ref()?.live() else {
            return None;
        };
        let index = self.live_index(Some(version))?;
        let item = self.views.confirmed_item().or(self.live.as_ref())?;
        Some((item, index))
    }

    pub(crate) fn output_line(&self) -> String {
        match self.output.as_ref().map(Supervisor::status) {
            None => t!(Msg::OutputOff).into(),
            Some(Status::Starting) => t!(Msg::OutputStarting).into(),
            Some(Status::Connected { extent, .. }) => t!(
                Msg::OutputConnected,
                width = extent.width,
                height = extent.height
            ),
            Some(Status::Lost(loss)) => t!(Msg::OutputLost, loss = loss),
        }
    }

    /// What there is to say about the slide in Preview.
    pub(crate) fn preview_notes(&self) -> Vec<StatusLine> {
        let mut notes = Vec::new();
        if let Some(page) = self
            .preview
            .as_ref()
            .and_then(|item| item.pages.get(self.preview_slide).copied().flatten())
        {
            let note = t!(Msg::SlideSplitNote, number = page.number, count = page.of);
            notes.push((note, Some(MUTED)));
        }
        notes.extend(self.preview_warning().map(|w| (w, Some(ERROR))));
        notes.extend(self.theme_label().map(|w| (w, Some(MUTED))));
        notes.extend(self.theme_notes().into_iter().map(|w| (w, Some(ERROR))));
        notes
    }

    /// `height` is the whole pane's, an upper bound for its slide list.
    pub(crate) fn preview_pane(
        &mut self,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let count = self.preview.as_ref().map_or(0, |item| item.slides.len());
        let text = self.settings.current.preview_text;
        let output = self.slide_extent();
        let rows = slide_rows(self.preview.as_ref(), text, width, output);
        let current = self
            .preview
            .as_ref()
            .filter(|_| count > 0)
            .map(|item| (item.version, item.entry, self.preview_slide.min(count - 1)));
        follow_slide(
            &self.preview_scroll,
            &mut self.preview_followed,
            current,
            &rows,
        );
        let drawn = rows.drawn(count, height, scrolled(&self.preview_scroll));
        let look = self
            .preview
            .as_ref()
            // Also for a Live pane that shows slides: they are ready at Go Live.
            .filter(|_| !text || !self.settings.current.live_text)
            .and_then(|item| self.look(item));
        let look = self.want_slide_images(look, drawn.clone(), Some(self.preview_slide));
        while self.slide_rows.len() < count {
            let index = self.slide_rows.len() as isize;
            self.slide_rows.push(
                cx.focus_handle()
                    .tab_index(SLIDE_TAB_INDEX + index)
                    .tab_stop(true),
            );
        }
        let footer = match &self.preview {
            Some(item) if count > 0 => t!(
                Msg::PreviewFooter,
                title = item.title,
                index = self.preview_slide + 1,
                count = count
            ),
            Some(item) => t!(Msg::PreviewNoSlides, title = item.title),
            // The empty pane already says so.
            None => String::new(),
        };
        let one_slide = self.preview_takes_media().1;
        let tiles = self.preview.as_ref().map(|item| {
            item.slides
                .iter()
                .enumerate()
                .map(|(index, slide)| {
                    let selected = index == self.preview_slide;
                    let page = item.pages.get(index).copied().flatten();
                    match (drawn.contains(&index), text) {
                        (true, false) => tile(
                            slide,
                            index,
                            page,
                            if selected { CHOSEN_BORDER } else { CANVAS },
                            self.thumbnail(slide),
                            self.slide_images.get(look.as_ref(), index),
                            output,
                        ),
                        (false, false) => tile_place(output),
                        (true, true) => text_row(
                            slide,
                            index,
                            page,
                            if selected { CHOSEN_BORDER } else { CANVAS },
                        ),
                        (false, true) => text_place(slide),
                    }
                    .id(("preview-slide", index))
                    .debug_selector(move || format!("preview-slide-{index}"))
                    .role(Role::ListItem)
                    .aria_label(slide_caption(index, slide, page))
                    .aria_selected(selected)
                    .accessibility_id(format!("preview-slide-{index}"))
                    .track_focus(&self.slide_rows[index])
                    .key_context("SelaControl SelaPreviewSlide")
                    .focus_visible(|d| d.bg(rgb(CANVAS_FOCUS)))
                    .cursor_pointer()
                    .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                        window.prevent_default();
                        this.select_slide(index, false, cx);
                    }))
                    .on_click(
                        cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                            if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                                return;
                            }
                            this.slide_rows[index].focus(window, cx);
                            // Documented (EasyWorship 7 guide): double-click sends to output.
                            this.select_slide(index, event.click_count() >= 2, cx);
                        }),
                    )
                    .when(one_slide, |d| {
                        d.drag_over::<MediaDrag>(|s, _, _, _| s.bg(rgb(CANVAS_FOCUS)))
                            .on_drop(cx.listener(move |this, drag: &MediaDrag, window, cx| {
                                let ctrl = window.modifiers().control;
                                this.media_to_preview(drag, Some(index), ctrl);
                                cx.notify();
                            }))
                    })
                    .drag_over::<ThemeDrag>(|s, _, _, _| s.bg(rgb(CANVAS_FOCUS)))
                    .on_drop(cx.listener(
                        move |this, drag: &ThemeDrag, _, cx| {
                            this.theme_to_preview(&drag.0, Some(index));
                            cx.notify();
                        },
                    ))
                })
                .collect::<Vec<_>>()
        });
        let notes = Some(self.preview_notes()).filter(|notes| !notes.is_empty());
        let toolbar = self.arrangement_button(cx);
        slide_pane(
            "Preview",
            t!(Msg::PanePreview).to_string(),
            self.view_buttons(false, cx),
            width,
            footer,
            notes,
            toolbar,
            tiles.filter(|tiles| !tiles.is_empty()).map(|t| rows.lay(t)),
            &self.preview_scroll,
            None,
        )
    }

    /// Live pane status, top to bottom. Mask lines reflect acknowledged state.
    /// The slide on screen and one on its way have no visible line (owner
    /// decision): the red border names the first and moves when it changes.
    pub(crate) fn live_lines(&self) -> Vec<StatusLine> {
        let output = self.output.as_ref();
        let connected = matches!(
            output.map(Supervisor::status),
            Some(Status::Connected { .. })
        );
        let sending = self.live_index(output.and_then(|o| o.wanted().or(o.in_flight())));
        let slow = self.waits.live.slow();
        let mut lines = vec![(self.output_line(), Some(MUTED))];
        if output.and_then(Supervisor::front) == Some(false) {
            lines.push((t!(Msg::OneMonitor).into(), Some(TEXT)));
        }
        let slide = match self.on_screen() {
            Some(label) => label.to_owned(),
            None if connected => t!(Msg::NothingConfirmed).into(),
            None => t!(Msg::UnknownState).into(),
        };
        match output.and_then(Supervisor::mask) {
            Some(layer) if layer != Layer::None => {
                lines.push((t!(Msg::MaskLine, layer = layer_name(layer)), Some(TEXT)));
                lines.push((t!(Msg::UnderMask, slide = slide), None));
            }
            // Nothing can be on a screen that is off.
            _ if output.is_none() => {}
            _ => lines.push((t!(Msg::OnScreen, slide = slide), None)),
        }
        if self
            .live
            .as_ref()
            .and_then(|item| item.entry)
            .is_some_and(|id| self.schedule.get(id).is_none())
        {
            lines.push((t!(Msg::LiveItemGone).into(), Some(MUTED)));
        }
        if let Some(layer) = output.and_then(Supervisor::mask_pending).filter(|_| slow) {
            lines.push((
                t!(Msg::SendingMask, layer = layer_name(layer)),
                Some(WARNING),
            ));
        }
        if self.masks.any() && output.is_none() {
            lines.push((
                t!(Msg::MaskArmed, layer = layer_name(self.masks.layer())),
                Some(MUTED),
            ));
        }
        if self.masks.is_on(Mask::Logo) {
            if let Some(error) = &self.logo_error {
                lines.push((error.clone(), Some(ERROR)));
            } else if slow && connected && !self.logo_ready() {
                lines.push((t!(Msg::PreparingLogo).into(), Some(WARNING)));
            }
        }
        let preparing =
            !self.pending_cues.is_empty() || self.deferred_send.is_some() || self.assets.is_held();
        if slow && preparing {
            lines.push((t!(Msg::IndicatorPreparing).into(), None));
        }
        if slow && sending.is_some() {
            lines.push((t!(Msg::Sending).into(), None));
        }
        if self.cue_failed || output.is_some_and(|o| o.rejected().is_some()) {
            lines.push((t!(Msg::IndicatorFailed).into(), Some(ERROR)));
        }
        if matches!(output.map(Supervisor::status), Some(Status::Lost(_))) {
            lines.insert(
                1,
                (t!(Msg::IndicatorDisconnected).into(), Some(DISCONNECTED)),
            );
        }
        if let Some((_, error)) = output.and_then(|o| o.rejected()) {
            lines.push((t!(Msg::CueNotShown, error = error), Some(ERROR)));
        }
        if let Some((layer, error)) = output.and_then(|o| o.mask_rejected()) {
            lines.push((
                t!(Msg::MaskNotShown, layer = layer_name(layer), error = error),
                Some(ERROR),
            ));
        }
        if let Some((_, error)) = output.and_then(|o| o.logo_rejected()) {
            lines.push((t!(Msg::LogoNotShown, error = error), Some(ERROR)));
        }
        lines.extend(
            self.stage_lines()
                .into_iter()
                .map(|(line, color)| (line, Some(color))),
        );
        if let Some(message) = &self.live_message {
            // Mostly what to do next, such as turning Live on first.
            let color = if self.cue_failed { ERROR } else { WARNING };
            lines.push((message.clone(), Some(color)));
        }
        lines
    }

    /// Live pane footer: the live item and the slide last presented from it.
    pub(crate) fn live_footer(&self) -> String {
        match (&self.live, self.live_slide) {
            (Some(item), Some(index)) => t!(
                Msg::PreviewFooter,
                title = item.title,
                index = index + 1,
                count = item.slides.len()
            ),
            // On its way: "not sent" would only flash by.
            (Some(item), None) if self.live_busy() => item.title.clone(),
            (Some(item), None) => t!(Msg::LiveNotSent, title = item.title),
            // The empty pane already says so.
            _ => String::new(),
        }
    }

    /// `height` is the whole pane's, an upper bound for its slide list.
    pub(crate) fn live_pane(
        &mut self,
        width: f32,
        height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let count = self.live.as_ref().map_or(0, |item| item.slides.len());
        let text = self.settings.current.live_text;
        let extent = self.slide_extent();
        let rows = slide_rows(self.live.as_ref(), text, width, extent);
        let current = self
            .live
            .as_ref()
            .zip(self.requested_slide().filter(|index| *index < count))
            .map(|(item, index)| (item.version, item.entry, index));
        follow_slide(&self.live_scroll, &mut self.live_followed, current, &rows);
        let drawn = rows.drawn(count, height, scrolled(&self.live_scroll));
        let look = self
            .live
            .as_ref()
            .filter(|_| !text)
            .and_then(|item| self.look(item));
        let look = self.want_slide_images(look, drawn.clone(), self.requested_slide());
        // Preview was built before this pane, so both have asked by now.
        self.draw_slide_images(cx);
        let confirmed = self.confirmed_index();
        let lines = self.live_lines();
        let footer = self.live_footer();
        let tiles = self.live.as_ref().map(|item| {
            item.slides
                .iter()
                .enumerate()
                .map(|(index, slide)| {
                    // It moves once the audience sees the new slide.
                    let border = if Some(index) == confirmed {
                        ON_SCREEN_BORDER
                    } else {
                        CANVAS
                    };
                    let page = item.pages.get(index).copied().flatten();
                    let tile = match (drawn.contains(&index), text) {
                        (true, false) => tile(
                            slide,
                            index,
                            page,
                            border,
                            self.thumbnail(slide),
                            self.slide_images.get(look.as_ref(), index),
                            extent,
                        ),
                        (false, false) => tile_place(extent),
                        (true, true) => text_row(slide, index, page, border),
                        (false, true) => text_place(slide),
                    };
                    tile.id(("live-slide", index))
                        .debug_selector(move || format!("live-slide-{index}"))
                        .role(Role::ListItem)
                        .aria_label(slide_caption(index, slide, page))
                        .aria_selected(Some(index) == confirmed)
                        .accessibility_id(format!("live-slide-{index}"))
                        .cursor_pointer()
                        .on_click(
                            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                                if matches!(event, gpui::ClickEvent::Keyboard(_))
                                    || event.is_right_click()
                                {
                                    return;
                                }
                                this.live_focus.focus(window, cx);
                                this.click_live(index, event.click_count() >= 2);
                                cx.notify();
                            }),
                        )
                })
                .collect::<Vec<_>>()
        });
        slide_pane(
            "Live",
            t!(Msg::PaneLive).to_string(),
            self.view_buttons(true, cx),
            width,
            footer,
            Some(lines),
            self.go_back_button(cx),
            tiles.filter(|tiles| !tiles.is_empty()).map(|t| rows.lay(t)),
            &self.live_scroll,
            Some(self.live_focus.clone()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};

    struct Host(String);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let slide = Slide {
                elements: Default::default(),
                verse: None,
                label: "Verse".into(),
                text: self.0.clone(),
                format: Default::default(),
                background: None,
            };
            div()
                .p_4()
                .child(tile(&slide, 0, None, CANVAS, None, None, NOMINAL_EXTENT))
        }
    }

    fn lines(count: usize) -> String {
        (1..=count)
            .map(|n| format!("Line {n} of the page"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn render_tile(
        cx: &mut TestAppContext,
        text: String,
    ) -> (gpui::Bounds<Pixels>, gpui::Bounds<Pixels>) {
        let window = cx.update(|cx| {
            cx.open_window(Default::default(), |_, cx| cx.new(|_| Host(text)))
                .unwrap()
        });
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        (
            visual.debug_bounds("tile-box-0").expect("box"),
            visual.debug_bounds("tile-text-0").expect("text"),
        )
    }

    #[test]
    fn tile_text_size_shrinks_with_lines_and_width() {
        let room = tile_picture(NOMINAL_EXTENT);
        let size = |text: &str| tile_text_size(text, room);
        assert_eq!(size("one"), TEXT_TILE);
        assert!(size(&lines(14)) < size(&lines(4)));
        assert!(size(&"w".repeat(80)) < TEXT_TILE);
        assert!(size(&lines(14)) * TILE_LINE_HEIGHT * 14. <= room.1);
    }

    #[test]
    fn a_tile_has_the_shape_of_the_output() {
        for (width, height) in [(1920, 1080), (2560, 1600), (1024, 768), (1080, 1920)] {
            let output = Extent { width, height };
            let shape = width as f32 / height as f32;
            let (w, h) = tile_picture(output);
            assert!((w / h - shape).abs() < 0.001, "{width}x{height}");
            assert!(w <= TILE_W && h <= TILE_MAX_H);
            let thumb = thumbnail_extent(output);
            let thumb_shape = thumb.width as f32 / thumb.height as f32;
            assert!((thumb_shape - shape).abs() < 0.02 * shape, "{thumb:?}");
        }
        assert_eq!(thumbnail_extent(NOMINAL_EXTENT), images::TILE);
    }

    #[gpui::test]
    fn tall_paginated_page_fits_the_whole_tile(cx: &mut TestAppContext) {
        let (frame, text) = render_tile(cx, lines(14));
        assert!(
            text.top() >= frame.top() && text.bottom() <= frame.bottom(),
            "all 14 lines inside the tile: text {text:?} box {frame:?}"
        );
        assert!(text.left() >= frame.left() && text.right() <= frame.right());
    }

    #[gpui::test]
    fn an_empty_line_keeps_its_height_in_a_tile(cx: &mut TestAppContext) {
        let (_, three) = render_tile(cx, "One\nTwo\nThree".into());
        let (_, gap) = render_tile(cx, "One\n\nThree".into());
        assert_eq!(gap.size.height, three.size.height);
    }

    #[gpui::test]
    fn short_text_keeps_the_regular_size(cx: &mut TestAppContext) {
        let (frame, text) = render_tile(cx, "Glory\nto the King".into());
        assert!(text.bottom() <= frame.bottom() && text.size.height < frame.size.height / 2.);
    }
}
