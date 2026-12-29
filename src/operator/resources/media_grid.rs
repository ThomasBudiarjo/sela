//! The pictures of the Media tab (M2-06): images and videos as tiles with
//! their names, as in EasyWorship's Media tab (EW8-OBS-101), and the search
//! under them. Only the rows in view are drawn, so a folder may be large.
//! Pictures are made on worker threads, those in view first.
use super::super::video::Category;
use super::*;
use sela::{
    collections::Shelf,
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
        DeleteMediaTile,
        OpenMediaMenu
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
        KeyBinding::new("shift-f10", OpenMediaMenu, context),
        KeyBinding::new("menu", OpenMediaMenu, context),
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
    /// What is searched for, as `title_key` writes it.
    query: String,
    /// The files shown, as places in the list of their category.
    shown: Vec<(Category, usize)>,
    _typed: Subscription,
}

impl MediaGrid {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let search = cx.new(|cx| {
            TextInput::new("", false, MAX_QUERY_BYTES, SEARCH_TAB, cx).expect("empty text is valid")
        });
        let typed = cx.observe(&search, |this, search, cx| {
            let query = title_key(search.read(cx).text());
            if this.media_grid.query != query {
                this.media_grid.query = query;
                this.media_grid.scroll_to_top();
                this.list_media();
            }
            cx.notify();
        });
        Self {
            tiles: Vec::new(),
            list: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            columns: 1,
            drawn: 0..0,
            search,
            query: String::new(),
            shown: Vec::new(),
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
    fn wanted(&self) -> impl Iterator<Item = usize> {
        let tiles = self.shown.len();
        let (first, end) = (self.drawn.start.min(tiles), self.drawn.end.min(tiles));
        let after = end..(end + PICTURE_MARGIN).min(tiles);
        let before = first.saturating_sub(PICTURE_MARGIN)..first;
        let wanted = (first..end).chain(after).chain(before.rev());
        wanted.take(WANTED_PICTURES)
    }
}

impl Operator {
    /// The tile at `index`: its file, and what the folder says of it.
    fn media_at(&self, index: usize) -> Option<(MediaFile, &Listed)> {
        let &(category, place) = self.media_grid.shown.get(index)?;
        self.listed_media(category, place)
    }

    fn listed_media(&self, category: Category, place: usize) -> Option<(MediaFile, &Listed)> {
        match category {
            Category::Images => {
                let listed = self.images.get(place)?;
                Some((MediaFile::Image(listed.name.clone()), listed))
            }
            Category::Videos => {
                let listed = self.video.listed.get(place)?;
                Some((MediaFile::Video(listed.name.clone()), listed))
            }
        }
    }

    /// The files shown, in order.
    pub(crate) fn media_shown(&self) -> Vec<MediaFile> {
        let tiles = (0..self.media_grid.shown.len()).filter_map(|index| self.media_at(index));
        tiles.map(|(file, _)| file).collect()
    }

    /// Works out the tiles again: the search, the folder, the category or the
    /// collection changed.
    pub(crate) fn list_media(&mut self) {
        let collection = self.collections.selected(Shelf::Media).is_some();
        let mut shown = Vec::new();
        for (category, count) in [
            (Category::Images, self.images.len()),
            (Category::Videos, self.video.listed.len()),
        ] {
            shown.extend((0..count).filter_map(|place| {
                let (file, _) = self.listed_media(category, place)?;
                let title = self.media_title(&file);
                let listed = if collection {
                    self.collections.media.as_ref()?.has(&file, title)
                } else {
                    self.video.category == category
                };
                let query = &self.media_grid.query;
                let found = |name: &str| title_key(name).contains(query);
                (listed && (query.is_empty() || found(title) || found(file.title())))
                    .then(|| (title.to_lowercase(), (category, place)))
            }));
        }
        // By title; in a collection images and videos together.
        shown.sort_by(|(a, _), (b, _)| a.cmp(b));
        self.media_grid.shown = shown.into_iter().map(|(_, tile)| tile).collect();
    }

    pub(crate) fn clear_media_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.media_grid.search.update(cx, |input, cx| {
            let _ = input.set_text("", cx);
        });
        let field = self.media_grid.search.read(cx).focus_handle(cx);
        field.focus(window, cx);
    }

    /// Pictures the Media tab wants while it is open.
    pub(crate) fn wanted_media_pictures(&self) -> Vec<ThumbKey> {
        if self.collapsed || self.tab != 2 {
            return Vec::new();
        }
        let wanted = self.media_grid.wanted();
        let tiles = wanted.filter_map(|index| self.media_at(index));
        tiles
            .map(|(file, listed)| picture_key(&file, listed))
            .collect()
    }

    /// The picture of an image of the profile, if the Media tab has made it.
    pub(crate) fn image_picture(&self, name: &str) -> Option<Arc<gpui::RenderImage>> {
        let listed = self.images.iter().find(|listed| listed.name == name)?;
        self.video.picture(&ThumbKey::Image(listed.clone()))
    }

    fn choose_tile(&mut self, index: usize, to: MediaUse) {
        if let Some((file, _)) = self.media_at(index) {
            // In a collection the tiles are of both kinds.
            self.video.category = match file {
                MediaFile::Image(_) => Category::Images,
                MediaFile::Video(_) => Category::Videos,
            };
            self.select_media(file, to);
        }
    }

    /// The tile the keys are about: the one with the focus, else the selected.
    fn tile_cursor(&self, window: &Window) -> Option<usize> {
        let mut tiles = self
            .media_grid
            .tiles
            .iter()
            .take(self.media_grid.shown.len());
        let focused = tiles.position(|tile| tile.is_focused(window));
        focused.or_else(|| self.selected_tile())
    }

    fn selected_tile(&self) -> Option<usize> {
        let selected = self.selected_media()?;
        let mut tiles = (0..self.media_grid.shown.len()).filter_map(|index| self.media_at(index));
        tiles.position(|(file, _)| file == selected)
    }

    /// An arrow key: the tile it points to gets the focus and goes to Preview,
    /// as in Songs.
    fn step_tile(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.tile_cursor(window);
        let to = from.map_or(Some(0), |from| from.checked_add_signed(by));
        if let Some(to) = to.filter(|&to| to < self.media_grid.shown.len()) {
            self.choose_tile(to, MediaUse::Preview);
            self.show_tile(to, window, cx);
            cx.notify();
        }
    }

    /// A new title can move the tile.
    pub(super) fn focus_selected_tile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.selected_tile() {
            self.show_tile(index, window, cx);
        }
    }

    fn show_tile(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let row = index / self.media_grid.columns;
        let scroll = &self.media_grid.scroll;
        scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        self.media_grid.tiles[index].clone().focus(window, cx);
    }

    /// Shift+F10 and the Menu key: the menu of the tile, under its picture.
    fn open_tile_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.tile_cursor(window) else {
            return;
        };
        self.choose_tile(index, MediaUse::Preview);
        let columns = self.media_grid.columns;
        let list = self.media_grid.scroll.0.borrow().base_handle.clone();
        let at = list.bounds().origin
            + list.offset()
            + point(
                px(2. * TILE_PAD + (index % columns) as f32 * TILE_W),
                px(2. * TILE_PAD + PICTURE_H + (index / columns) as f32 * TILE_H),
            );
        let tile = self.media_grid.tiles[index].clone();
        self.open_media_menu(tile, at, window, cx);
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
        let collection = self.collections.selected(Shelf::Media).is_some();
        let nothing = self.media_grid.shown.is_empty();
        if collection && nothing && self.media_grid.query.is_empty() {
            return self
                .empty_collection()
                .unwrap_or_else(|| div().into_any_element());
        }
        let listed = if images {
            self.images.len()
        } else {
            self.video.listed.len()
        };
        if listed == 0 && !collection {
            return if images {
                empty_detail(t!(Msg::ImagesEmptyTitle), t!(Msg::ImagesEmptyHint))
            } else {
                empty_detail(t!(Msg::VideosHeader), t!(Msg::VideosEmptyHint))
            };
        }
        let list = if nothing {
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
        let grid = &mut self.media_grid;
        let count = grid.shown.len();
        grid.tiles.resize_with(count.max(grid.tiles.len()), || {
            cx.focus_handle().tab_index(IMAGE_TAB_INDEX)
        });
        grid.columns = ((width - 2. * TILE_PAD) / TILE_W).max(1.) as usize;
        let columns = grid.columns;
        let (id, name) = match self.collections.current(Shelf::Media) {
            Some(collection) => ("media-list", collection.name.clone()),
            None => match self.video.category {
                Category::Images => ("image-list", t!(Msg::ImagesEmptyTitle).into()),
                Category::Videos => ("video-list", t!(Msg::VideosHeader).into()),
            },
        };
        let rows = uniform_list(
            "media-rows",
            count.div_ceil(columns),
            cx.processor(move |this, rows: Range<usize>, _, cx| {
                let drawn =
                    rows.start * columns..(rows.end * columns).min(this.media_grid.shown.len());
                this.media_grid.drawn = drawn.clone();
                let selected = this.selected_tile();
                // One stop for Tab; the arrow keys go on from there.
                let stop = selected.filter(|index| drawn.contains(index));
                let stop = stop.unwrap_or(drawn.start);
                rows.map(|row| {
                    let tiles = row * columns..((row + 1) * columns).min(drawn.end);
                    let tiles = tiles.filter_map(|index| {
                        let selected = selected == Some(index);
                        this.media_tile(index, selected, index == stop, cx)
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
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::List)
            .aria_label(name)
            .accessibility_id(id)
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
                    this.ask_delete_media(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenMediaMenu, window, cx| {
                this.open_tile_menu(window, cx);
            }))
            .flex_1()
            .min_h_0()
            .child(rows)
            .into_any_element()
    }

    fn media_tile(
        &self,
        index: usize,
        selected: bool,
        tab_stop: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let (file, listed) = self.media_at(index)?;
        let picture = self.video.picture(&picture_key(&file, listed));
        let kind = match file {
            MediaFile::Image(_) => "image",
            MediaFile::Video(_) => "video",
        };
        let title = self.media_title(&file).to_owned();
        let dragged = SharedString::from(title.clone());
        let logo = self.logo.as_ref().map(|logo| logo.name.as_str());
        let label = if matches!(&file, MediaFile::Image(name) if logo == Some(name)) {
            t!(Msg::ImageLogoSuffix, name = title)
        } else {
            title
        };
        let handle = self.media_grid.tiles[index].clone().tab_stop(tab_stop);
        let focus = handle.clone();
        let tile = div()
            .id((kind, index))
            .debug_selector(move || format!("{kind}-{index}"))
            .role(Role::ListItem)
            .aria_label(label.clone())
            .aria_selected(selected)
            .aria_position_in_set(index)
            .aria_size_of_set(self.media_grid.shown.len())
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
            .on_drag(MediaDrag(file), move |_, grabbed, _, cx| {
                let text = dragged.clone();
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

fn picture_key(file: &MediaFile, listed: &Listed) -> ThumbKey {
    match file {
        MediaFile::Image(_) => ThumbKey::Image(listed.clone()),
        MediaFile::Video(_) => ThumbKey::File(listed.clone()),
    }
}
