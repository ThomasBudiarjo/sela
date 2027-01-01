//! The Theme list of the Presentation Editor (M4-01b, EW8-OBS-118): the theme in
//! use with its kinds of slide, and the library's themes for presentations. A theme
//! chosen here is put into the presentation (`look::with_own_theme`).
use super::format_pane::Menu;
use super::master_mode::master_page;
use super::presentation_mode::{blank_presentation, kind_name};
use super::*;
use sela::{
    look,
    theme::{Kind, Theme, ThemeId, ThemeSet},
};

const COLUMNS: usize = 2;
const TILE: f32 = 136.;
/// Rows of the menu before the themes.
const KINDS: usize = SlideKind::ALL.len();

/// The themes for presentations of the library that the operator's window shows.
#[derive(Clone)]
pub struct ThemeList {
    /// Sela's own first, as in the Themes tab.
    themes: Arc<[Arc<Listed>]>,
    default: ThemeId,
}

pub(super) struct Listed {
    theme: Theme,
    stamp: u64,
    /// Its Master with samples.
    page: sela::slides::Slide,
}

impl Global for ThemeList {}

impl ThemeList {
    pub fn of(set: &ThemeSet) -> Self {
        let own = set.themes.iter().filter(|t| t.kind == Kind::Presentation);
        let all = std::iter::once(Theme::built_in()).chain(own.cloned());
        let listed = all.map(|theme| {
            Arc::new(Listed {
                stamp: theme.stamp(),
                page: master_page(&theme.masters(), theme.background.as_ref(), None),
                theme,
            })
        });
        Self {
            themes: listed.collect(),
            default: set.default_theme(Kind::Presentation).id,
        }
    }

    fn default(&self) -> Option<&Theme> {
        let mut themes = self.themes.iter().map(|listed| &listed.theme);
        themes.find(|theme| theme.id == self.default)
    }
}

/// A new presentation has the default theme of the library in it from the start.
pub(super) fn new_presentation(cx: &App) -> Song {
    let song = blank_presentation();
    let list = cx.try_global::<ThemeList>();
    let theme = list.and_then(ThemeList::default);
    let themed = theme.map(|theme| look::with_own_theme(&song, theme));
    // One with too much on it shows as the library's default does.
    themed.filter(valid_draft).unwrap_or(song)
}

fn theme_name(id: ThemeId, name: &str) -> String {
    match id {
        ThemeId::BUILT_IN => t!(Msg::ThemeBuiltIn).into(),
        _ => name.into(),
    }
}

impl Listed {
    fn name(&self) -> String {
        theme_name(self.theme.id, &self.theme.name)
    }
}

/// Pictures of the themes, for as long as the window is open.
#[derive(Default)]
pub(super) struct Tiles {
    /// The themes as they were when the list was opened: none moves under the
    /// pointer or the highlight.
    list: Option<ThemeList>,
    pictures: HashMap<u64, Option<Arc<RenderImage>>>,
    task: Option<Task<()>>,
    scroll: ScrollHandle,
}

impl Library {
    /// The themes that the search field asks for.
    fn found_themes(&self, cx: &App) -> Vec<Arc<Listed>> {
        let wanted = self.canvas.search.read(cx).text().trim().to_lowercase();
        let shown = self.tiles.list.as_ref();
        let list = shown.or_else(|| cx.try_global::<ThemeList>());
        let all = list.into_iter().flat_map(|list| list.themes.iter());
        all.filter(|listed| listed.name().to_lowercase().contains(&wanted))
            .cloned()
            .collect()
    }

    /// The kinds of slide, then the themes found.
    pub(super) fn kind_rows(&self, cx: &App) -> Vec<(String, bool, bool)> {
        let section = self.draft.sections.get(self.section);
        let has = section.and_then(|section| section.elements.kind);
        let kinds = SlideKind::ALL.iter();
        let kinds = kinds.map(|kind| (kind_name(*kind).into(), true, has == Some(*kind)));
        let used = self.draft.masters().theme().map(|theme| theme.id);
        let themes = self.found_themes(cx).into_iter();
        let themes = themes.map(|l| (l.name(), true, used == Some(l.theme.id)));
        kinds.chain(themes).collect()
    }

    /// The kinds are a column with the themes at its right.
    pub(super) fn move_in_themes(
        &mut self,
        (right, down): (isize, isize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self.found_themes(cx).len();
        let Some(open) = &mut self.pane.menu else {
            return;
        };
        let at = open.highlight;
        let to = match at.checked_sub(KINDS) {
            None if right > 0 && found > 0 => KINDS,
            None => at.saturating_add_signed(down).min(KINDS - 1),
            Some(theme) if right < 0 && theme % COLUMNS == 0 => 0,
            Some(theme) if down < 0 && theme < COLUMNS => {
                let search = self.canvas.search.read(cx).focus_handle(cx);
                search.focus(window, cx);
                KINDS
            }
            Some(theme) => {
                let to = theme.saturating_add_signed(right + down * COLUMNS as isize);
                KINDS + to.min(found.saturating_sub(1))
            }
        };
        open.highlight = to;
        if let Some(theme) = to.checked_sub(KINDS) {
            self.tiles.scroll.scroll_to_item(theme / COLUMNS);
        }
        cx.notify();
    }

    /// The presentation gets this theme, as one undo step.
    pub(super) fn choose_theme(
        &mut self,
        found: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(listed) = self.found_themes(cx).into_iter().nth(found) else {
            return;
        };
        if self.locked() {
            return;
        }
        let song = look::with_own_theme(&self.current(cx), &listed.theme);
        if let Some(why) = refused(&song, Msg::SongWouldExceed) {
            self.reject_status(why);
            cx.notify();
            return;
        }
        self.set_chosen(None);
        self.record(song);
        self.load_fields(cx);
        self.pane.reload();
        self.focus_cell(self.section, LABEL, usize::MAX, window, cx);
        self.set_status(t!(Msg::ThemeUsing, name = listed.name()));
    }

    /// Draws the next theme that is listed and has no picture.
    pub(super) fn ensure_tiles(&mut self, cx: &mut Context<Self>) {
        let open = self.pane.menu.as_ref().map(|open| open.menu) == Some(Menu::Kinds);
        if !open {
            self.tiles.list = None;
            return;
        }
        let shown = self.tiles.list.take();
        let Some(list) = shown.or_else(|| cx.try_global::<ThemeList>().cloned()) else {
            return;
        };
        self.tiles.list = Some(list.clone());
        let listed = |stamp: &u64| list.themes.iter().any(|listed| listed.stamp == *stamp);
        for (_, old) in self.tiles.pictures.extract_if(|stamp, _| !listed(stamp)) {
            if let Some(old) = old {
                cx.drop_image(old, None);
            }
        }
        let pictures = &self.tiles.pictures;
        let mut missing = list.themes.iter();
        let missing = missing.find(|listed| !pictures.contains_key(&listed.stamp));
        let Some(next) = missing.filter(|_| self.tiles.task.is_none()) else {
            return;
        };
        let (stamp, page, backdrops) = (next.stamp, next.page.clone(), self.backdrops.clone());
        let picture = cx
            .background_executor()
            .spawn(async move { render_thumbnail(&page, &backdrops) });
        self.tiles.task = Some(cx.spawn(async move |this, cx| {
            let picture = picture.await;
            let _ = this.update(cx, |this, cx| {
                this.tiles.task = None;
                this.tiles.pictures.insert(stamp, picture);
                cx.notify();
            });
        }));
    }

    pub(super) fn forget_tiles(&mut self, cx: &mut Context<Self>) {
        for (_, old) in self.tiles.pictures.drain() {
            if let Some(old) = old {
                cx.drop_image(old, None);
            }
        }
    }

    /// EasyWorship's: the theme in use with its kinds, and More Themes.
    pub(super) fn theme_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        let caption = |text: &'static str| {
            div()
                .px_2()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let at = self.pane.menu.as_ref().map_or(0, |open| open.highlight);
        let mut rows = self.kind_rows(cx);
        // Typing can leave fewer than there were.
        let at = at.min(rows.len() - 1);
        let themes = rows.split_off(KINDS);
        let used = self.draft.masters().theme();
        let used = used.map(|theme| theme_name(theme.id, &theme.name));
        let kinds = rows.into_iter().enumerate().map(|(i, (name, _, checked))| {
            div()
                .id(("format-menu-row", i))
                .debug_selector(move || format!("format-menu-{i}"))
                .role(Role::MenuItem)
                .aria_label(name.clone())
                .h(px(26.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(theme::RADIUS_SMALL))
                .cursor_pointer()
                .when(i == at, |d| d.bg(rgb(theme::FOCUS_BG)))
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |s, _, w, cx| s.choose(Menu::Kinds, i, w, cx)))
                .child(div().w(px(10.)).child(if checked { "●" } else { "" }))
                .child(name)
        });
        let kinds: Vec<_> = kinds.collect();
        let found = self.found_themes(cx);
        let tiles = themes.into_iter().zip(found).enumerate();
        let tiles = tiles.map(|(i, ((name, _, checked), listed))| {
            let index = KINDS + i;
            let picture = self.tiles.pictures.get(&listed.stamp);
            let chosen = index == at;
            div()
                .id(("theme-tile", i))
                .debug_selector(move || format!("theme-tile-{i}"))
                .role(Role::MenuItem)
                .aria_label(name.clone())
                .aria_selected(checked)
                .accessibility_id(format!("theme-tile-{i}"))
                .w(px(TILE))
                .p_1()
                .rounded(px(theme::RADIUS))
                .border_2()
                .border_color(rgb(match checked {
                    true => theme::ACCENT,
                    false => theme::FIELD,
                }))
                .cursor_pointer()
                .when(chosen, |d| d.bg(rgb(theme::FOCUS_BG)))
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |s, _, w, cx| s.choose(Menu::Kinds, index, w, cx)))
                .child(
                    div()
                        .w_full()
                        .h(px((TILE - 12.) * 9. / 16.))
                        .rounded(px(theme::RADIUS_SMALL))
                        .overflow_hidden()
                        .bg(rgb(theme::BLACK))
                        .children(picture.cloned().flatten().map(|p| img(p).size_full())),
                )
                .child(
                    div()
                        .pt_1()
                        .truncate()
                        .when(checked, |d| d.font_weight(FontWeight::MEDIUM))
                        .child(name),
                )
        });
        let mut tiles: Vec<_> = tiles.collect();
        let none = tiles.is_empty();
        let mut lines = Vec::new();
        while !tiles.is_empty() {
            let rest = tiles.split_off(COLUMNS.min(tiles.len()));
            lines.push(div().flex().flex_shrink_0().children(tiles));
            tiles = rest;
        }
        div()
            .flex()
            .child(
                div()
                    .w(px(170.))
                    .flex_shrink_0()
                    .py_1()
                    .flex()
                    .flex_col()
                    .child(caption(t!(Msg::ThemeInUse)))
                    .child(
                        div()
                            .debug_selector(|| "theme-in-use".into())
                            .px_2()
                            .pb_2()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(used.unwrap_or_else(|| t!(Msg::ThemeFromLibrary).into())),
                    )
                    .children(kinds),
            )
            .child(
                div()
                    .w(px(COLUMNS as f32 * TILE + 17.))
                    .pl_2()
                    .py_1()
                    .border_l_1()
                    .border_color(rgb(theme::BORDER))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(caption(t!(Msg::MoreThemes)))
                    .child(
                        div()
                            .h(px(28.))
                            .px_1()
                            .flex()
                            .items_center()
                            .rounded(px(theme::RADIUS))
                            .border_1()
                            .border_color(rgb(theme::FIELD_BORDER))
                            .on_action(cx.listener(|s, _: &text_input::Enter, w, cx| {
                                s.choose(Menu::Kinds, KINDS, w, cx)
                            }))
                            .on_action(cx.listener(|s, _: &text_input::Down, w, cx| {
                                if s.found_themes(cx).is_empty() {
                                    return;
                                }
                                if let Some(open) = &mut s.pane.menu {
                                    open.highlight = KINDS;
                                }
                                s.pane.menu_focus.focus(w, cx);
                                cx.notify();
                            }))
                            .child(self.canvas.search.clone()),
                    )
                    .child(
                        div()
                            .id("theme-tiles")
                            .max_h(px(248.))
                            .overflow_y_scroll()
                            .track_scroll(&self.tiles.scroll)
                            .flex()
                            .flex_col()
                            .children(lines)
                            .when(none, |d| {
                                let note = div().p_2().text_color(rgb(theme::MUTED));
                                d.child(note.child(t!(Msg::ThemeNone)))
                            }),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::super::master_mode::MASTERS;
    use super::super::presentation_mode::tests::{editor, keys, save, write};
    use super::super::tests::{action, click, fixture, wait};
    use super::*;
    use core::prelude::v1::test;
    use sela::background::Background;
    use sela::element::{Masters, Role as Holds};
    use sela::storage::Repository;

    const RED: Option<[u8; 3]> = Some([200, 0, 0]);

    /// Titles of this color, over a background of it.
    fn colored(name: &str, color: [u8; 3]) -> Theme {
        let mut elements = Masters::built_in().elements(None).clone();
        elements.holding_mut(Holds::Title).unwrap().format.color = Some(color);
        let masters = Masters::built_in().with(None, elements);
        Theme {
            kind: Kind::Presentation,
            background: Some(Background::color(color)),
            ..Theme::new(name)
        }
        .with_masters(masters)
    }

    /// A list of Sela's own, Advent (the default), Church and Easter.
    fn share(cx: &mut VisualTestContext) -> [Theme; 3] {
        let themes = [
            colored("Advent", [0, 0, 200]),
            colored("Church", [200, 0, 0]),
            colored("Easter", [0, 200, 0]),
        ];
        let set = ThemeSet {
            themes: [&themes[..], &[Theme::new("Of songs")]].concat(),
            defaults: [None, None, Some(themes[0].id)],
        };
        cx.update(|_, cx| cx.set_global(ThemeList::of(&set)));
        themes
    }

    fn rows(cx: &VisualTestContext, view: &Entity<Library>) -> Vec<(String, bool)> {
        view.read_with(cx, |v, cx| {
            let rows = v.kind_rows(cx).into_iter().skip(KINDS);
            rows.map(|(name, _, used)| (name, used)).collect()
        })
    }

    fn used(cx: &VisualTestContext, view: &Entity<Library>) -> Option<String> {
        view.read_with(cx, |v, _| Some(v.draft.masters().theme()?.name.clone()))
    }

    fn title(cx: &VisualTestContext, view: &Entity<Library>) -> Option<[u8; 3]> {
        view.read_with(cx, |v, _| {
            let slide = &v.draft.sections[0].elements;
            slide.holding(Holds::Title).unwrap().format.color
        })
    }

    #[gpui::test]
    fn a_theme_from_the_list_is_in_the_presentation_from_then_on(cx: &mut TestAppContext) {
        let (_dir, path, mut cx, view) = editor(cx);
        share(&mut cx);
        write(&mut cx, "Welcome");
        action(&mut cx, &view, super::super::presentation_mode::KINDS);
        cx.run_until_parked();
        let names = ["Default (built-in)", "Advent", "Church", "Easter"];
        assert_eq!(rows(&cx, &view), names.map(|name| (name.into(), false)));
        // To the themes, over their first row to the field, and down again.
        keys(&mut cx, "right up");
        write(&mut cx, "chu");
        assert_eq!(rows(&cx, &view), [("Church".into(), false)]);
        keys(&mut cx, "down enter");
        view.read_with(&cx, |v, _| {
            assert!(v.pane.menu.is_none());
            assert_eq!(v.status, "Theme: Church");
            let background = v.draft.master.clone();
            assert_eq!(background, Some(Background::color([200, 0, 0])));
            assert_eq!(v.draft.sections[0].said(), "Welcome");
        });
        assert_eq!(
            (used(&cx, &view).as_deref(), title(&cx, &view)),
            (Some("Church"), RED)
        );
        // The keys are where they were.
        write(&mut cx, "!");
        view.read_with(&cx, |v, _| {
            assert_eq!(v.draft.sections[0].said(), "Welcome!");
        });
        keys(&mut cx, "ctrl-z ctrl-z");
        assert_eq!((used(&cx, &view), title(&cx, &view)), (None, None));
        keys(&mut cx, "ctrl-shift-z");
        assert_eq!(title(&cx, &view), RED);

        // It is marked, and what the library does with it changes nothing here.
        cx.update(|_, cx| cx.set_global(ThemeList::of(&ThemeSet::default())));
        assert_eq!(used(&cx, &view).as_deref(), Some("Church"));
        share(&mut cx);
        cx.update(|_, cx| {
            let name = view.read(cx).fields[0].clone();
            name.update(cx, |f, cx| f.set_text("Notices", cx)).unwrap();
        });
        let version = save(&mut cx, &view);
        let stored = Repository::open(&path).unwrap().song(version).unwrap();
        assert_eq!(stored.masters().theme().unwrap().name, "Church");
        assert_eq!(stored, view.read_with(&cx, |v, cx| v.current(cx)));
    }

    #[gpui::test]
    fn the_keys_go_through_the_kinds_and_the_themes(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        share(&mut cx);
        action(&mut cx, &view, super::super::presentation_mode::KINDS);
        cx.run_until_parked();
        let at = |cx: &VisualTestContext| {
            view.read_with(cx, |v, _| v.pane.menu.as_ref().unwrap().highlight)
        };
        assert_eq!(at(&cx), 0, "the kind of the slide");
        keys(&mut cx, "down down down down down down");
        assert_eq!(at(&cx), KINDS - 1);
        for (key, to) in [
            ("right", KINDS),
            ("right", KINDS + 1),
            ("down", KINDS + 3),
            ("down", KINDS + 3),
            ("right", KINDS + 3),
            ("left", KINDS + 2),
            ("up", KINDS),
            ("down", KINDS + 2),
            ("left", 0),
        ] {
            keys(&mut cx, key);
            assert_eq!(at(&cx), to, "{key}");
        }
        // A click takes one too.
        click(&mut cx, "theme-tile-3");
        assert_eq!(used(&cx, &view).as_deref(), Some("Easter"));
        // No theme of that name: Enter does nothing.
        action(&mut cx, &view, super::super::presentation_mode::KINDS);
        cx.run_until_parked();
        keys(&mut cx, "right up");
        write(&mut cx, "xyz");
        keys(&mut cx, "down enter");
        view.read_with(&cx, |v, _| assert!(v.pane.menu.is_some()));
        assert_eq!(used(&cx, &view).as_deref(), Some("Easter"));
    }

    #[gpui::test]
    fn a_new_presentation_has_the_default_theme_in_it(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, _) = editor(cx);
        let new = |cx: &mut VisualTestContext| cx.update(|_, cx| new_presentation(cx));
        assert!(new(&mut cx).masters.is_none(), "no list yet");
        let [advent, ..] = share(&mut cx);
        let song = new(&mut cx);
        assert_eq!(song.masters().theme().unwrap().id, advent.id);
        assert_eq!(song.master, advent.background);
        // Sela's own is one too: another default later does not change it.
        cx.update(|_, cx| cx.set_global(ThemeList::of(&ThemeSet::default())));
        let theme = new(&mut cx).masters().theme().unwrap().id;
        assert_eq!(theme, ThemeId::BUILT_IN);
    }

    #[gpui::test]
    fn a_margin_is_for_the_box_it_was_typed_for(cx: &mut TestAppContext) {
        use super::super::canvas::tests::place_of;
        for left_by in [(900., 100.), (900., 700.)] {
            let mut one = cx.clone();
            let dir = tempfile::tempdir().unwrap();
            let (mut cx, view) = fixture(&mut one, dir.path().join("library.sqlite"));
            cx.simulate_resize(size(px(1180.), px(1500.)));
            view.update(&mut cx, |v, cx| {
                v.start_theme(colored("Church", [200, 0, 0]), false, cx)
            });
            cx.update(|w, _| w.activate_window());
            cx.run_until_parked();
            click(&mut cx, "master-1");
            view.update(&mut cx, |v, cx| {
                v.set_chosen(Some(0));
                v.pane.element_tab = super::super::format_pane::Tab::Text;
                cx.notify();
            });
            cx.run_until_parked();
            let at = cx.debug_bounds("theme-margin-left").unwrap();
            cx.simulate_click(
                gpui::point(at.right() - px(12.), at.center().y),
                Default::default(),
            );
            keys(&mut cx, "ctrl-a");
            write(&mut cx, "50");
            let at = place_of(&cx, &view, left_by);
            cx.simulate_click(at, Default::default());
            cx.run_until_parked();
            let theme = view.read_with(&cx, |v, cx| v.probe_theme(cx)).unwrap();
            let masters = theme.masters();
            let title = &masters.of(SlideKind::Title).elements;
            let left = |holds| {
                let margins = title.holding(holds).unwrap().format.margins;
                margins.map(|m| m.left)
            };
            assert_eq!(left(Holds::Title), Some(50));
            assert_eq!(left(Holds::Subtitle), None);
            assert_eq!(theme.format.margins, None);
        }
    }

    /// On a slide without a kind nothing else is marked.
    #[gpui::test]
    fn the_theme_in_use_is_highlighted_also_after_a_search(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        share(&mut cx);
        view.update(&mut cx, |v, cx| {
            let mut song = v.current(cx);
            song.sections[0].elements = Default::default();
            song.sections[0].lyrics = "Words".into();
            v.record(song);
            v.load_fields(cx);
        });
        super::super::tests::caret(&mut cx, &view, 0, LYRICS, 0);
        action(&mut cx, &view, super::super::presentation_mode::KINDS);
        cx.run_until_parked();
        keys(&mut cx, "right up");
        write(&mut cx, "east");
        keys(&mut cx, "enter");
        assert_eq!(used(&cx, &view).as_deref(), Some("Easter"));
        action(&mut cx, &view, super::super::presentation_mode::KINDS);
        cx.run_until_parked();
        keys(&mut cx, "enter");
        assert_eq!(used(&cx, &view).as_deref(), Some("Easter"));
    }

    /// An older theme may have as much on it as a slide, without the boxes.
    #[gpui::test]
    fn a_default_theme_that_is_too_full_does_not_keep_a_presentation_from_being_saved(
        cx: &mut TestAppContext,
    ) {
        use sela::element::{Element, Frame, MAX_ELEMENTS};
        let frame = Frame {
            left: 0,
            top: 0,
            width: 300,
            height: 90,
        };
        let mut full = Theme {
            kind: Kind::Presentation,
            ..Theme::new("Full")
        };
        full.elements.list = vec![Element::text(frame); MAX_ELEMENTS];
        assert!(full.is_valid());
        let set = ThemeSet {
            defaults: [None, None, Some(full.id)],
            themes: vec![full],
        };
        let (_dir, _, mut cx, _) = editor(cx);
        cx.update(|_, cx| cx.set_global(ThemeList::of(&set)));
        assert!(valid_draft(&cx.update(|_, cx| new_presentation(cx))));
    }

    #[gpui::test]
    fn the_list_stays_as_it_was_opened_and_a_locked_editor_takes_none(cx: &mut TestAppContext) {
        let (_dir, _, mut cx, view) = editor(cx);
        let themes = share(&mut cx);
        action(&mut cx, &view, super::super::presentation_mode::KINDS);
        cx.run_until_parked();
        keys(&mut cx, "right right");
        // Another window stores one that is listed before all others.
        let set = ThemeSet {
            themes: [&[colored("Aaa", [1; 3])][..], &themes[..]].concat(),
            defaults: [None; 3],
        };
        cx.update(|_, cx| cx.set_global(ThemeList::of(&set)));
        view.update(&mut cx, |_, cx| cx.notify());
        cx.run_until_parked();
        view.update(&mut cx, |v, _| v.pending = Some(Pending::Catalog));
        cx.update(|window, cx| view.update(cx, |v, cx| v.choose_theme(1, window, cx)));
        view.update(&mut cx, |v, _| v.pending = None);
        assert_eq!(used(&cx, &view), None, "locked");
        keys(&mut cx, "enter");
        assert_eq!(used(&cx, &view).as_deref(), Some("Advent"));
        action(&mut cx, &view, super::super::presentation_mode::KINDS);
        cx.run_until_parked();
        assert_eq!(rows(&cx, &view)[1].0, "Aaa", "opened again");
    }

    /// A theme from before there were masters, with a size, margins and as much on
    /// it as there may be.
    #[gpui::test]
    fn an_older_theme_keeps_what_its_masters_do_not_say(cx: &mut TestAppContext) {
        use sela::element::{Element, Frame, MAX_ELEMENTS};
        use sela::format::{Size, VAlign};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        let mut old = Theme {
            kind: Kind::Presentation,
            ..Theme::new("Old")
        };
        old.format.size = Some(Size::Fixed(40));
        old.format.valign = Some(VAlign::Bottom);
        old.format.bold = Some(true);
        let open = |cx: &mut VisualTestContext, theme: &Theme| {
            view.update(cx, |v, cx| v.start_theme(theme.clone(), false, cx));
            view.update(cx, |v, cx| {
                v.apply_background(cx, |b| *b = Some(Background::color([9; 3])));
            });
            action(cx, &view, 1);
            wait(cx, &view);
        };
        open(&mut cx, &old);
        let stored = Repository::open(&path).unwrap().themes().unwrap().themes;
        assert_eq!(stored[0].background, Some(Background::color([9; 3])));
        assert_eq!(stored[0].format, old.format);
        // With the two boxes of the Master it is too much, and that is said.
        let frame = Frame {
            left: 0,
            top: 0,
            width: 300,
            height: 90,
        };
        old.elements.list = vec![Element::text(frame); MAX_ELEMENTS];
        open(&mut cx, &old);
        let full = t!(Msg::ElementsFull, max = MAX_ELEMENTS);
        view.read_with(&cx, |v, _| assert_eq!(v.status, full));
    }

    /// The Theme Editor of a theme for presentations is its masters.
    #[gpui::test]
    fn a_theme_for_presentations_is_edited_on_its_masters(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let (mut cx, view) = fixture(cx, path.clone());
        cx.simulate_resize(size(px(1180.), px(740.)));
        let church = colored("Church", [200, 0, 0]);
        view.update(&mut cx, |v, cx| v.start_theme(church.clone(), false, cx));
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        let draft = |cx: &VisualTestContext| view.read_with(cx, |v, cx| v.probe_theme(cx)).unwrap();
        assert_eq!(draft(&cx), church);
        view.read_with(&cx, |v, cx| assert!(v.on_masters() && !v.dirty(cx)));
        // There is no slide to go to, and no theme in a theme.
        for button in [14, 17, MASTERS, super::super::presentation_mode::KINDS] {
            action(&mut cx, &view, button);
            cx.run_until_parked();
            let shown = view.read_with(&cx, |v, _| v.on_masters() && v.pane.menu.is_none());
            assert!(shown, "{button}");
        }
        click(&mut cx, "master-1");
        view.update(&mut cx, |v, cx| {
            v.set_chosen(Some(0));
            v.toggle_style(format_pane::Ctl::Italic, cx);
            v.set_chosen(None);
            v.apply_background(cx, |b| *b = Some(Background::color([9; 3])));
        });
        cx.run_until_parked();
        let theme = draft(&cx);
        let masters = theme.masters();
        let titles = masters.of(SlideKind::Title);
        assert_eq!(titles.background, Some(Background::color([9; 3])));
        let look = &titles.elements.holding(Holds::Title).unwrap().format;
        assert_eq!((look.italic, look.color), (Some(true), RED));
        let others = masters.of(SlideKind::TitleContent).elements.clone();
        assert_eq!(others.holding(Holds::Title).unwrap().format.italic, None);
        assert_eq!(theme.background, church.background);

        action(&mut cx, &view, 1);
        wait(&mut cx, &view);
        let stored = Repository::open(&path).unwrap().themes().unwrap().themes;
        assert_eq!(stored, std::slice::from_ref(&theme));
        action(&mut cx, &view, theme_mode::RESET);
        cx.run_until_parked();
        let bare = draft(&cx);
        assert!(bare.masters.is_none() && bare.background.is_none());
        keys(&mut cx, "ctrl-z");
        assert_eq!(draft(&cx), theme);
        action(&mut cx, &view, theme_mode::COPYRIGHT);
        assert!(!draft(&cx).show_copyright);
        keys(&mut cx, "ctrl-z");
        view.read_with(&cx, |v, _| assert!(v.on_masters()));
        assert_eq!(draft(&cx), theme);
    }
}
