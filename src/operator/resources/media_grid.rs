//! The pictures of the Media tab (M2-06): images and videos as tiles with
//! their names, as in EasyWorship's Media tab (EW8-OBS-101), and the search
//! under them. Only the rows in view are drawn, so a folder may be large.
//! Pictures are made on worker threads, those in view first.
use super::super::video::Category;
use super::*;
use sela::{
    import::batch::title_key,
    videos::{Listed, ThumbKey},
};

/// Of the picture in a tile, in logical pixels: half of `videos::THUMB`.
const PICTURE_W: f32 = 144.;
const PICTURE_H: f32 = 81.;
const TILE_PAD: f32 = 6.;
const TILE_GAP: f32 = 4.;
const NAME_H: f32 = 16.;
const TILE_W: f32 = PICTURE_W + 2. * TILE_PAD;
const TILE_H: f32 = PICTURE_H + TILE_GAP + NAME_H + 2. * TILE_PAD;
/// Pictures wanted at once: those in view, then their neighbours. The rest
/// waits until it is scrolled into view.
pub(crate) const WANTED_PICTURES: usize = 64;
/// Tiles beyond each edge of the view whose pictures are wanted too.
const PICTURE_MARGIN: usize = 16;
/// The search field and the tiles are the last stops of the tab.
const SEARCH_TAB: isize = IMAGE_TAB_INDEX - 1;
const MAX_QUERY_BYTES: usize = 256;

actions!(
    operator,
    [
        NextMediaTile,
        PreviousMediaTile,
        MediaTileBelow,
        MediaTileAbove,
        DeleteMediaTile
    ]
);

pub(crate) fn bind_media_keys(cx: &mut App) {
    let context = Some("SelaMediaTile");
    cx.bind_keys([
        KeyBinding::new("right", NextMediaTile, context),
        KeyBinding::new("left", PreviousMediaTile, context),
        KeyBinding::new("down", MediaTileBelow, context),
        KeyBinding::new("up", MediaTileAbove, context),
        KeyBinding::new("delete", DeleteMediaTile, context),
    ]);
}

pub(crate) struct MediaGrid {
    pub(crate) tiles: Vec<FocusHandle>,
    /// Takes the focus of a tile that scrolled out of view.
    pub(crate) list: FocusHandle,
    scroll: UniformListScrollHandle,
    columns: usize,
    /// The tiles in view.
    drawn: Range<usize>,
    pub(crate) search: Entity<TextInput>,
    /// The files shown, as places in the list of the open category. `None`
    /// while nothing is searched for.
    found: Option<Vec<usize>>,
    _typed: Subscription,
}

impl MediaGrid {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let search = cx.new(|cx| {
            TextInput::new("", false, MAX_QUERY_BYTES, SEARCH_TAB, cx).expect("empty text is valid")
        });
        let typed = cx.observe(&search, |this, _, cx| {
            this.search_media(cx);
            cx.notify();
        });
        Self {
            tiles: Vec::new(),
            list: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            columns: 1,
            drawn: 0..0,
            search,
            found: None,
            _typed: typed,
        }
    }

    pub(crate) fn focused(&self, window: &Window) -> bool {
        self.list.is_focused(window) || self.tiles.iter().any(|tile| tile.is_focused(window))
    }

    pub(crate) fn scroll_to_top(&self) {
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }

    /// Tiles whose pictures are wanted, most urgent first: those in view, then
    /// up to `PICTURE_MARGIN` past each edge.
    fn wanted(&self, tiles: usize) -> impl Iterator<Item = usize> {
        let (first, end) = (self.drawn.start.min(tiles), self.drawn.end.min(tiles));
        let after = end..(end + PICTURE_MARGIN).min(tiles);
        let before = first.saturating_sub(PICTURE_MARGIN)..first;
        let wanted = (first..end).chain(after).chain(before.rev());
        wanted.take(WANTED_PICTURES)
    }
}

impl Operator {
    fn media_listed(&self) -> &[Listed] {
        match self.video.category {
            Category::Images => &self.images,
            Category::Videos => &self.video.listed,
        }
    }

    /// The tile at `index`, counted among those shown.
    fn media_at(&self, index: usize) -> Option<&Listed> {
        let place = match &self.media_grid.found {
            Some(found) => *found.get(index)?,
            None => index,
        };
        self.media_listed().get(place)
    }

    fn media_count(&self) -> usize {
        let found = self.media_grid.found.as_ref();
        found.map_or(self.media_listed().len(), Vec::len)
    }

    fn media_file(&self, listed: &Listed) -> MediaFile {
        match self.video.category {
            Category::Images => MediaFile::Image(listed.name.clone()),
            Category::Videos => MediaFile::Video(listed.name.clone()),
        }
    }

    /// The files shown, in order.
    pub(crate) fn media_shown(&self) -> Vec<MediaFile> {
        let tiles = (0..self.media_count()).filter_map(|index| self.media_at(index));
        tiles.map(|listed| self.media_file(listed)).collect()
    }

    /// Takes the search text again: it changed, or the list did.
    pub(crate) fn search_media(&mut self, cx: &App) {
        let wanted = title_key(self.media_grid.search.read(cx).text());
        let found = (!wanted.is_empty()).then(|| {
            let listed = self.media_listed().iter().enumerate();
            listed
                .filter(|(_, file)| title_key(videos::stem(&file.name)).contains(&wanted))
                .map(|(place, _)| place)
                .collect()
        });
        if self.media_grid.found != found {
            self.media_grid.found = found;
            self.media_grid.scroll_to_top();
        }
    }

    pub(crate) fn clear_media_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.media_grid.search.update(cx, |input, cx| {
            let _ = input.set_text("", cx);
        });
        self.search_media(cx);
        let field = self.media_grid.search.read(cx).focus_handle(cx);
        field.focus(window, cx);
    }

    /// Pictures the Media tab wants while it is open.
    pub(crate) fn wanted_media_pictures(&self) -> Vec<ThumbKey> {
        if self.collapsed || self.tab != 2 {
            return Vec::new();
        }
        let wanted = self.media_grid.wanted(self.media_count());
        let listed = wanted.filter_map(|index| self.media_at(index).cloned());
        match self.video.category {
            Category::Images => listed.map(ThumbKey::Image).collect(),
            Category::Videos => listed.map(ThumbKey::File).collect(),
        }
    }

    /// The picture of an image of the profile, if the Media tab has made it.
    pub(crate) fn image_picture(&self, name: &str) -> Option<Arc<gpui::RenderImage>> {
        let listed = self.images.iter().find(|listed| listed.name == name)?;
        self.video.picture(&ThumbKey::Image(listed.clone()))
    }

    fn choose_tile(&mut self, index: usize, to: MediaUse) {
        if let Some(listed) = self.media_at(index) {
            self.select_media(self.media_file(listed), to);
        }
    }

    /// The tile the keys are about: the one with the focus, else the selected.
    fn tile_cursor(&self, window: &Window) -> Option<usize> {
        let mut tiles = self.media_grid.tiles.iter().take(self.media_count());
        let focused = tiles.position(|tile| tile.is_focused(window));
        focused.or_else(|| self.selected_tile())
    }

    fn selected_tile(&self) -> Option<usize> {
        let selected = self.selected_media()?;
        (0..self.media_count()).find(|&index| {
            let listed = self.media_at(index);
            listed.is_some_and(|listed| self.media_file(listed) == selected)
        })
    }

    /// An arrow key: the tile it points to gets the focus and goes to Preview,
    /// as in Songs.
    fn step_tile(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.tile_cursor(window);
        let to = from.map_or(Some(0), |from| from.checked_add_signed(by));
        if let Some(to) = to.filter(|&to| to < self.media_count()) {
            self.choose_tile(to, MediaUse::Preview);
            let row = to / self.media_grid.columns;
            let scroll = &self.media_grid.scroll;
            scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            self.media_grid.tiles[to].clone().focus(window, cx);
            cx.notify();
        }
    }

    /// `width` is the list's.
    pub(crate) fn media_list(&mut self, width: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let images = self.video.category == Category::Images;
        if self.profile.is_none() {
            let title = if images {
                Msg::ImagesNoProfile
            } else {
                Msg::VideosNoProfile
            };
            return empty_detail(t!(title), t!(Msg::ImagesNoProfileHint));
        }
        if self.media_listed().is_empty() {
            return if images {
                empty_detail(t!(Msg::ImagesEmptyTitle), t!(Msg::ImagesEmptyHint))
            } else {
                empty_detail(t!(Msg::VideosHeader), t!(Msg::VideosEmptyHint))
            };
        }
        let list = if self.media_count() == 0 {
            div()
                .id("media-no-results")
                .debug_selector(|| "media-no-results".into())
                .flex_1()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(MUTED))
                .child(t!(Msg::MediaNoResults))
                .into_any_element()
        } else {
            self.media_tiles(width, cx)
        };
        self.media_grid.search.update(cx, |input, _| {
            input.set_placeholder(t!(Msg::SongSearchPlaceholder));
            input.set_accessible("media-search", t!(Msg::MediaSearchLabel));
        });
        let search = self.media_grid.search.clone();
        let search = search_field(search, "media-search-clear", Self::clear_media_search, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(list)
            .child(search)
            .into_any_element()
    }

    fn media_tiles(&mut self, width: f32, cx: &mut Context<Self>) -> gpui::AnyElement {
        let count = self.media_count();
        let grid = &mut self.media_grid;
        grid.tiles.resize_with(count.max(grid.tiles.len()), || {
            cx.focus_handle().tab_index(IMAGE_TAB_INDEX)
        });
        grid.columns = ((width - 2. * TILE_PAD) / TILE_W).max(1.) as usize;
        let columns = grid.columns;
        let (kind, name) = match self.video.category {
            Category::Images => ("image", Msg::ImagesEmptyTitle),
            Category::Videos => ("video", Msg::VideosHeader),
        };
        let rows = uniform_list(
            "media-rows",
            count.div_ceil(columns),
            cx.processor(move |this, rows: Range<usize>, _, cx| {
                let drawn = rows.start * columns..(rows.end * columns).min(this.media_count());
                this.media_grid.drawn = drawn.clone();
                let selected = this.selected_tile();
                // One stop for Tab; the arrow keys go on from there.
                let stop = selected.filter(|index| drawn.contains(index));
                let stop = stop.unwrap_or(drawn.start);
                rows.map(|row| {
                    let tiles = row * columns..((row + 1) * columns).min(drawn.end);
                    let tiles = tiles.filter_map(|index| {
                        let selected = selected == Some(index);
                        this.media_tile(kind, index, selected, index == stop, cx)
                    });
                    div().flex().h(px(TILE_H)).children(tiles)
                })
                .collect()
            }),
        )
        .track_scroll(&self.media_grid.scroll)
        .size_full()
        .p(px(TILE_PAD));
        div()
            .id(format!("{kind}-list"))
            .debug_selector(move || format!("{kind}-list"))
            .role(Role::List)
            .aria_label(t!(name))
            .accessibility_id(format!("{kind}-list"))
            .track_focus(&self.media_grid.list)
            .key_context("SelaControl SelaMediaTile")
            .on_action(cx.listener(|this, _: &NextMediaTile, window, cx| {
                this.step_tile(1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PreviousMediaTile, window, cx| {
                this.step_tile(-1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MediaTileBelow, window, cx| {
                this.step_tile(this.media_grid.columns as isize, window, cx);
            }))
            .on_action(cx.listener(|this, _: &MediaTileAbove, window, cx| {
                this.step_tile(-(this.media_grid.columns as isize), window, cx);
            }))
            .on_action(cx.listener(|this, _: &DeleteMediaTile, window, cx| {
                if let Some(index) = this.tile_cursor(window) {
                    this.choose_tile(index, MediaUse::Preview);
                    this.delete_media(window, cx);
                }
            }))
            .flex_1()
            .min_h_0()
            .child(rows)
            .into_any_element()
    }

    fn media_tile(
        &self,
        kind: &'static str,
        index: usize,
        selected: bool,
        tab_stop: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let listed = self.media_at(index)?.clone();
        let file = self.media_file(&listed);
        let title = file.title().to_owned();
        let logo = self.logo.as_ref().map(|logo| logo.name.as_str());
        let label = if matches!(&file, MediaFile::Image(name) if logo == Some(name)) {
            t!(Msg::ImageLogoSuffix, name = title)
        } else {
            title
        };
        let picture = self.video.picture(&match file {
            MediaFile::Image(_) => ThumbKey::Image(listed),
            MediaFile::Video(_) => ThumbKey::File(listed),
        });
        let handle = self.media_grid.tiles[index].clone().tab_stop(tab_stop);
        let focus = handle.clone();
        let tile = div()
            .id((kind, index))
            .debug_selector(move || format!("{kind}-{index}"))
            .role(Role::ListItem)
            .aria_label(label.clone())
            .aria_selected(selected)
            .aria_position_in_set(index)
            .aria_size_of_set(self.media_count())
            .accessibility_id(format!("{kind}-{index}"))
            .track_focus(&handle)
            .key_context("SelaControl SelaMediaTile")
            .flex_shrink_0()
            .w(px(TILE_W))
            .p(px(TILE_PAD))
            .flex()
            .flex_col()
            .gap(px(TILE_GAP))
            .rounded(px(RADIUS))
            .cursor_pointer()
            .bg(rgb(if selected { SELECTED_ROW } else { SURFACE }))
            .hover(|d| d.bg(rgb(if selected { SELECTED_ROW } else { HOVER })))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                window.prevent_default();
                this.choose_tile(index, MediaUse::Preview);
                cx.notify();
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) || event.is_right_click() {
                        return;
                    }
                    focus.focus(window, cx);
                    this.choose_tile(index, MediaUse::clicked(event));
                    cx.notify();
                }),
            )
            .on_drag(MediaDrag(file), |drag, grabbed, _, cx| {
                let text = drag.0.title().to_owned().into();
                cx.new(|_| DragLabel { text, grabbed })
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    this.choose_tile(index, MediaUse::Preview);
                    // The menu takes the keys and the focus, not the tile
                    // (SC2-FOCUS-02).
                    window.prevent_default();
                    this.open_media_menu(handle.clone(), event.position, window, cx);
                }),
            )
            .child(
                div()
                    .debug_selector(move || format!("{kind}-picture-{index}"))
                    .w(px(PICTURE_W))
                    .h(px(PICTURE_H))
                    .rounded(px(RADIUS_SMALL))
                    .overflow_hidden()
                    .bg(rgb(CANVAS))
                    .children(picture.map(|image| {
                        gpui::img(image)
                            .size_full()
                            .object_fit(gpui::ObjectFit::Cover)
                    })),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(TEXT_CAPTION))
                    .line_height(px(NAME_H))
                    .child(label),
            );
        Some(tile)
    }
}
