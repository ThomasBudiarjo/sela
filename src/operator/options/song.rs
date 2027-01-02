//! Options › Main Output › Song tab: the Copyright Info group observed in
//! EasyWorship 8.0.49 (EW8-OBS-055, EW8-OBS-056): "Display Copyright
//! Information" (on), "Show on first displayed slide only" (off) and the
//! License Info box, under the Song Layout group with Song Font and "Show
//! Verse/Chorus Label" (`fonts.rs`, which has the Copyright Font too).

use super::{fonts::Menu, *};
use sela::slides::{CopyrightOptions, MAX_LICENSE_INFO};

/// Tab headers sit between the sections (`stage::SECTION_TAB_INDEX`) and the page
/// controls in the Tab order.
pub(super) const TAB_HEADER_INDEX: isize = 770;
/// Between them is the Copyright Font (`fonts::Menu`).
const CHECK_TABS: [isize; 2] = [815, 828];
const LICENSE_TAB: isize = 829;

/// The Main Output tab shown in Options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OptionsTab {
    #[default]
    General,
    Song,
    Scripture,
    Presentations,
    Transitions,
    Alerts,
}

impl OptionsTab {
    /// Every choosable tab, in strip order (one focus handle each).
    const ALL: [OptionsTab; 6] = [
        Self::General,
        Self::Song,
        Self::Scripture,
        Self::Presentations,
        Self::Transitions,
        Self::Alerts,
    ];

    fn slug(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Song => "song",
            Self::Scripture => "scripture",
            Self::Presentations => "presentations",
            Self::Transitions => "transitions",
            Self::Alerts => "alerts",
        }
    }

    fn of(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.slug() == slug)
    }
}

/// The two checkboxes of the Copyright Info group, in Tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    Display,
    FirstSlide,
}

impl Check {
    const ALL: [Check; 2] = [Check::Display, Check::FirstSlide];

    fn id(self) -> &'static str {
        match self {
            Self::Display => "options-copyright-display",
            Self::FirstSlide => "options-copyright-first-slide",
        }
    }

    fn label(self) -> &'static str {
        t!(match self {
            Self::Display => Msg::OptionsCopyrightDisplay,
            Self::FirstSlide => Msg::OptionsCopyrightFirstSlide,
        })
    }

    fn get(self, options: &CopyrightOptions) -> bool {
        match self {
            Self::Display => options.display,
            Self::FirstSlide => options.first_slide_only,
        }
    }

    fn flip(self, options: &mut CopyrightOptions) {
        match self {
            Self::Display => options.display = !options.display,
            Self::FirstSlide => options.first_slide_only = !options.first_slide_only,
        }
    }
}

/// Song tab state while Options is open; the License Info text lives in its
/// field until OK.
pub(crate) struct SongOptions {
    pub(crate) tab: OptionsTab,
    /// Copyright choices being edited (`None` while Options is closed).
    pub(crate) draft: Option<CopyrightOptions>,
    tabs: Vec<FocusHandle>,
    checks: Vec<FocusHandle>,
    pub(crate) license: Entity<TextInput>,
}

impl SongOptions {
    pub(crate) fn new(cx: &mut Context<Operator>) -> Self {
        let license = cx.new(|cx| {
            TextInput::new("", false, MAX_LICENSE_INFO, LICENSE_TAB, cx)
                .expect("empty text is valid")
        });
        Self {
            tab: OptionsTab::General,
            draft: None,
            tabs: OptionsTab::ALL
                .iter()
                .map(|&tab| {
                    cx.focus_handle()
                        .tab_index(TAB_HEADER_INDEX + tab as isize)
                        .tab_stop(true)
                })
                .collect(),
            checks: CHECK_TABS
                .iter()
                .map(|at| cx.focus_handle().tab_index(*at).tab_stop(true))
                .collect(),
            license,
        }
    }
}

#[cfg(test)]
impl SongOptions {
    pub(crate) fn tab_focused(&self, index: usize, window: &Window) -> bool {
        self.tabs[index].is_focused(window)
    }

    pub(crate) fn check_focused(&self, index: usize, window: &Window) -> bool {
        self.checks[index].is_focused(window)
    }
}

impl Operator {
    /// Options opened: the General tab, drafts from the stored settings.
    pub(crate) fn begin_song_options(&mut self, cx: &mut Context<Self>) {
        let current = self.settings.current.copyright.clone();
        self.settings.song.tab = OptionsTab::General;
        self.reset_song_options(current, cx);
    }

    /// Replaces the drafts, e.g. when the stored settings load late.
    pub(crate) fn reset_song_options(&mut self, current: CopyrightOptions, cx: &mut Context<Self>) {
        let license = current.license_info.clone();
        self.settings.song.draft = Some(current);
        self.settings.song.license.update(cx, |input, cx| {
            let _ = input.set_text(&license, cx);
        });
    }

    /// The edited copyright choices with the License Info field's text.
    pub(crate) fn song_options_draft(&self, cx: &App) -> Option<CopyrightOptions> {
        let mut draft = self.settings.song.draft.clone()?;
        draft.license_info =
            CopyrightOptions::clean_license(self.settings.song.license.read(cx).text());
        if let Some(fonts) = &self.settings.fonts.draft {
            draft.font = fonts.copyright.clone();
        }
        Some(draft)
    }

    fn toggle_copyright(&mut self, check: Check) {
        if self.settings.loaded
            && let Some(draft) = &mut self.settings.song.draft
        {
            check.flip(draft);
        }
    }

    /// The Main Output tab strip.
    pub(crate) fn options_tabs(
        &mut self,
        tabs: &[(Msg, &'static str, bool)],
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let shown = self.settings.song.tab;
        tabs.iter()
            .map(|&(msg, slug, _)| {
                let Some(tab) = OptionsTab::of(slug) else {
                    return dead_tab(msg, slug);
                };
                let focus = &self.settings.song.tabs[tab as usize];
                let choose = move |this: &mut Self| this.settings.song.tab = tab;
                self.page_tab(msg, slug, tab == shown, focus, choose, cx)
            })
            .collect()
    }

    /// One tab of a strip that can be chosen.
    pub(super) fn page_tab(
        &self,
        msg: Msg,
        slug: &'static str,
        selected: bool,
        focus: &FocusHandle,
        choose: impl Fn(&mut Self) + Copy + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let id = format!("options-tab-{slug}");
        let (key, click) = (focus.clone(), focus.clone());
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || format!("options-tab-{slug}"))
            .role(Role::Tab)
            .aria_label(t!(msg))
            .aria_selected(selected)
            .accessibility_id(id)
            .track_focus(focus)
            .key_context("SelaControl")
            .h_full()
            .px_2()
            .flex()
            .items_center()
            .border_b_2()
            .border_color(rgb(if selected { ACCENT } else { SURFACE }))
            .text_color(rgb(if selected { TEXT } else { MUTED }))
            .when(selected, |d| d.font_weight(FontWeight::MEDIUM))
            .cursor_pointer()
            .hover(|d| d.text_color(rgb(TEXT)))
            .focus_visible(|d| d.bg(rgb(FOCUS_BG)))
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                if key.is_focused(window) {
                    window.prevent_default();
                    choose(this);
                    cx.notify();
                }
            }))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                        return;
                    }
                    click.focus(window, cx);
                    choose(this);
                    cx.notify();
                }),
            )
            .child(t!(msg))
            .into_any_element()
    }

    /// The Song tab page: the Copyright Info group.
    pub(crate) fn song_options_page(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let draft = self.settings.song.draft.clone().unwrap_or_default();
        // Until the stored settings load, OK cannot save and the load
        // replaces the drafts, so nothing here takes input (the General
        // tab's monitor rows behave the same way).
        let loaded = self.settings.loaded;
        self.settings.song.license.update(cx, |input, _| {
            input.set_placeholder(t!(Msg::OptionsLicenseInfoPlaceholder));
            input.set_accessible("options-license-info", t!(Msg::OptionsLicenseInfo));
            input.set_read_only(!loaded);
        });
        let checks = Check::ALL
            .into_iter()
            .enumerate()
            .map(|(index, check)| {
                self.option_check(
                    check.id(),
                    check.label(),
                    (check.get(&draft), true),
                    &self.settings.song.checks[index],
                    move |this| this.toggle_copyright(check),
                    cx,
                )
            })
            .collect::<Vec<_>>();
        let mut checks = checks.into_iter();
        let display = checks
            .next()
            .map(|check| self.font_menu(Menu::Copyright, check, draft.display, cx));
        let hint = |msg: Msg| {
            div()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(t!(msg))
        };
        let fonts = self.settings.fonts.draft.as_ref();
        let labels = fonts.is_some_and(|draft| draft.fonts.show_label);
        let song_font = hint(Msg::OptionsVerseFontHint).into_any_element();
        div()
            .debug_selector(|| "options-song-page".into())
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::OptionsSongLayout)),
            )
            .child(self.font_menu(Menu::Song, song_font, true, cx))
            .child(self.font_menu(Menu::Label, self.label_option(cx), labels, cx))
            .child(
                div()
                    .mt_4()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::OptionsCopyrightHeading)),
            )
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::OptionsCopyrightHint)),
            )
            .children((!loaded && self.waits.options.slow()).then(|| {
                div()
                    .debug_selector(|| "options-song-loading".into())
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::LoadingSettings))
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(display)
                    .children(checks),
            )
            .child(
                div()
                    .mt_4()
                    .font_weight(FontWeight::MEDIUM)
                    .child(t!(Msg::OptionsLicenseInfo)),
            )
            .child(
                div()
                    .debug_selector(|| "options-license-info".into())
                    .child(self.settings.song.license.clone()),
            )
            .child(
                div()
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::OptionsLicenseInfoHint)),
            )
            .into_any_element()
    }
}
