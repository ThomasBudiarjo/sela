//! Typed registry of the operator's focusable controls. Keyboard order,
//! focus handles and activation all key off `Control`, never bare integers.

use super::*;
use crate::{song_library::palette, ui::icons};
use std::ops::Index;

/// Every focusable operator control. Declaration order is the keyboard order
/// except for the few controls that `tab_position` places explicitly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Control {
    ResetLayout,
    Quit,
    CollapseResources,
    TabSongs,
    TabScriptures,
    TabMedia,
    TabPresentations,
    TabThemes,
    NewSongButton,
    NewMenu,
    NewSongItem,
    LiveOutput,
    GoLive,
    /// Opens the Alerts panel (M3-04).
    Alerts,
    Previous,
    Next,
    Logo,
    Black,
    Clear,
    ImportImage,
    ImportPresentation,
    DeletePresentation,
    UseAsLogo,
    ImageMenuLogo,
    Normalize,
    OpenSchedule,
    SaveSchedule,
    AddToSchedule,
    /// Preview in the resource area (EW8-OBS-111).
    PreviewAdd,
    PreviewPlay,
    PreviewBack,
    PreviewForward,
    MoveUp,
    MoveDown,
    RemoveItem,
    DialogSave,
    DialogConfirm,
    DialogCancel,
    NewSchedule,
    ItemMenuRemove,
    ItemMenuExpand,
    ItemMenuCollapse,
    ItemMenuCheck,
    ItemMenuAutoExpand,
    ItemMenuRefresh,
    ItemMenuAdd,
    AddSchedule,
    AddBlank,
    AddPowerPoint,
    AddMedia,
    ItemMenuView,
    ViewSmall,
    ViewMedium,
    ViewLarge,
    ViewSummary,
    ViewContiguous,
    /// The two buttons at the right of the Schedule's header.
    ScheduleView,
    ScheduleMore,
    CancelImport,
    ReviewFiles,
    ItemMenuDuplicate,
    Arrangement,
    /// At the top of Live, while there is a presentation to return to.
    GoBack,
    /// Media tab categories (Videos, Images) and the video import.
    MediaVideos,
    MediaImages,
    ImportVideo,
    /// A row's menu in the Media tab, with `ImageMenuLogo` for images.
    MediaMenuImport,
    MediaMenuProperties,
    MediaMenuSongTheme,
    MediaMenuScriptureTheme,
    MediaMenuPresentationTheme,
    MediaMenuDelete,
    MediaMenuLocation,
    MediaMenuRefresh,
    /// The menu of a translation.
    BibleName,
    /// Live pane video transport (M2-03).
    VideoPlayPause,
    VideoRestart,
    VideoStop,
    VideoSeek,
    /// Beside Previous and Next: how loud the output plays (M2-04).
    Mute,
    Volume,
    /// The Songs list itself. Its rows are the tab stops; the list holds
    /// focus after a click below the rows or once the focused row is no
    /// longer rendered.
    SongList,
    /// Shows or hides the assistant panel (M6-01).
    Assistant,
    /// Profiles Manager…: + and − under the list, then its buttons (M1-12b).
    ProfileAdd,
    ProfileDelete,
    ProfileNew,
    ProfileSwitch,
    ProfileEdit,
    /// Songs › collections: the + button, then the items of its menu and of
    /// a row's menu (M1-04).
    CollectionAdd,
    CollectionNewFolder,
    CollectionNew,
    CollectionEdit,
    CollectionDelete,
    /// The buttons inside the Alerts panel (M3-04).
    AlertAdd,
    AlertNew,
    AlertTemplates,
    AlertHide,
    AlertMore,
    AlertFewer,
    AlertPriority,
    AlertNext,
    /// How loud a video is set, in its properties (M2-06).
    MediaVolume,
    /// Items of the Schedule made of media (M4-02).
    ItemMenuEdit,
    ItemMenuCombine,
    /// Of every item (M1-09a).
    ItemMenuTitle,
    ItemMenuNote,
    ItemMenuUp,
    ItemMenuDown,
    /// The sliders of Options › Transitions (M0-07e).
    TransitionDuration,
    TransitionEase,
    /// The Presentation Editor from the New menu, the Presentations tab and the
    /// menu of its rows (M4-01b).
    NewPresentationItem,
    PresentationNew,
    PresentationEdit,
    PresentationMenuNew,
    PresentationMenuEdit,
    PresentationMenuImport,
    PresentationMenuDelete,
    PresentationMenuUpdate,
}

/// First tab index of each focus band. Rows are placed by band so lists of
/// any length keep their position between the controls around them.
pub(crate) const SONG_TAB_INDEX: isize = 100;
pub(crate) const SCHEDULE_TAB_INDEX: isize = 500;
pub(crate) const DIALOG_TAB_INDEX: isize = 900;
pub(crate) const SLIDE_TAB_INDEX: isize = 1000;
pub(crate) const IMAGE_TAB_INDEX: isize = 2000;

impl Control {
    pub(crate) const ALL: [Control; 118] = [
        Self::ResetLayout,
        Self::Quit,
        Self::CollapseResources,
        Self::TabSongs,
        Self::TabScriptures,
        Self::TabMedia,
        Self::TabPresentations,
        Self::TabThemes,
        Self::NewSongButton,
        Self::NewMenu,
        Self::NewSongItem,
        Self::LiveOutput,
        Self::GoLive,
        Self::Alerts,
        Self::Previous,
        Self::Next,
        Self::Logo,
        Self::Black,
        Self::Clear,
        Self::ImportImage,
        Self::ImportPresentation,
        Self::DeletePresentation,
        Self::UseAsLogo,
        Self::ImageMenuLogo,
        Self::Normalize,
        Self::OpenSchedule,
        Self::SaveSchedule,
        Self::AddToSchedule,
        Self::PreviewAdd,
        Self::PreviewPlay,
        Self::PreviewBack,
        Self::PreviewForward,
        Self::MoveUp,
        Self::MoveDown,
        Self::RemoveItem,
        Self::DialogSave,
        Self::DialogConfirm,
        Self::DialogCancel,
        Self::NewSchedule,
        Self::ItemMenuRemove,
        Self::ItemMenuExpand,
        Self::ItemMenuCollapse,
        Self::ItemMenuCheck,
        Self::ItemMenuAutoExpand,
        Self::ItemMenuRefresh,
        Self::ItemMenuAdd,
        Self::AddSchedule,
        Self::AddBlank,
        Self::AddPowerPoint,
        Self::AddMedia,
        Self::ItemMenuView,
        Self::ViewSmall,
        Self::ViewMedium,
        Self::ViewLarge,
        Self::ViewSummary,
        Self::ViewContiguous,
        Self::ScheduleView,
        Self::ScheduleMore,
        Self::CancelImport,
        Self::ReviewFiles,
        Self::ItemMenuDuplicate,
        Self::Arrangement,
        Self::GoBack,
        Self::MediaVideos,
        Self::MediaImages,
        Self::ImportVideo,
        Self::MediaMenuImport,
        Self::MediaMenuProperties,
        Self::MediaMenuSongTheme,
        Self::MediaMenuScriptureTheme,
        Self::MediaMenuPresentationTheme,
        Self::MediaMenuDelete,
        Self::MediaMenuLocation,
        Self::MediaMenuRefresh,
        Self::BibleName,
        Self::VideoPlayPause,
        Self::VideoRestart,
        Self::VideoStop,
        Self::VideoSeek,
        Self::Mute,
        Self::Volume,
        Self::SongList,
        Self::Assistant,
        Self::ProfileAdd,
        Self::ProfileDelete,
        Self::ProfileNew,
        Self::ProfileSwitch,
        Self::ProfileEdit,
        Self::CollectionAdd,
        Self::CollectionNewFolder,
        Self::CollectionNew,
        Self::CollectionEdit,
        Self::CollectionDelete,
        Self::AlertAdd,
        Self::AlertNew,
        Self::AlertTemplates,
        Self::AlertHide,
        Self::AlertMore,
        Self::AlertFewer,
        Self::AlertPriority,
        Self::AlertNext,
        Self::MediaVolume,
        Self::ItemMenuEdit,
        Self::ItemMenuCombine,
        Self::ItemMenuTitle,
        Self::ItemMenuNote,
        Self::ItemMenuUp,
        Self::ItemMenuDown,
        Self::TransitionDuration,
        Self::TransitionEase,
        Self::NewPresentationItem,
        Self::PresentationNew,
        Self::PresentationEdit,
        Self::PresentationMenuNew,
        Self::PresentationMenuEdit,
        Self::PresentationMenuImport,
        Self::PresentationMenuDelete,
        Self::PresentationMenuUpdate,
    ];

    pub(crate) const COUNT: usize = Self::ALL.len();

    /// Everything in the Alerts panel, right after the button that opens it
    /// and in the order it is drawn.
    pub(crate) const PANEL_TAB: isize = 2 * (Self::Alerts as isize + 1) + 1;

    /// Resource tab buttons, in `TABS` order.
    pub(crate) const TABS: [Control; 5] = [
        Self::TabSongs,
        Self::TabScriptures,
        Self::TabMedia,
        Self::TabPresentations,
        Self::TabThemes,
    ];

    pub(crate) fn index(self) -> usize {
        self as usize
    }

    /// The resource tab this button selects.
    pub(crate) fn tab_number(self) -> Option<usize> {
        Self::TABS.iter().position(|tab| *tab == self)
    }

    /// Controls inside the Resources area, which hide when it collapses.
    fn in_resources(self) -> bool {
        matches!(
            self,
            Self::TabSongs
                | Self::TabScriptures
                | Self::TabMedia
                | Self::TabPresentations
                | Self::TabThemes
                | Self::NewSongButton
                | Self::NewMenu
                | Self::NewSongItem
                | Self::NewPresentationItem
                | Self::PresentationNew
                | Self::PresentationEdit
                | Self::PresentationMenuNew
                | Self::PresentationMenuEdit
                | Self::PresentationMenuImport
                | Self::PresentationMenuDelete
                | Self::PresentationMenuUpdate
                | Self::ImportImage
                | Self::ImportPresentation
                | Self::DeletePresentation
                | Self::CancelImport
                | Self::UseAsLogo
                | Self::ImageMenuLogo
                | Self::MediaVideos
                | Self::MediaImages
                | Self::ImportVideo
                | Self::MediaMenuImport
                | Self::MediaMenuProperties
                | Self::MediaMenuSongTheme
                | Self::MediaMenuScriptureTheme
                | Self::MediaMenuPresentationTheme
                | Self::MediaMenuDelete
                | Self::MediaMenuLocation
                | Self::MediaMenuRefresh
                | Self::BibleName
                | Self::Normalize
                | Self::AddToSchedule
                | Self::PreviewAdd
                | Self::PreviewPlay
                | Self::PreviewBack
                | Self::PreviewForward
                | Self::SongList
                | Self::CollectionAdd
        )
    }

    /// Keyboard order follows declaration order, with room to place the New
    /// menu's second item next to the first and dialog buttons after their rows.
    pub(crate) fn tab_position(self) -> isize {
        match self {
            Self::NewPresentationItem => Self::NewSongItem.tab_position(),
            Self::NewSchedule => 2 * 11 + 1,
            // Drawn before it.
            Self::PresentationNew | Self::PresentationEdit => {
                Self::ImportPresentation.tab_position()
            }
            Self::ScheduleView | Self::ScheduleMore => SCHEDULE_TAB_INDEX - 1,
            // Drawn before it.
            Self::Mute | Self::Volume => Self::Previous.tab_position(),
            Self::AlertAdd
            | Self::AlertNew
            | Self::AlertTemplates
            | Self::AlertHide
            | Self::AlertMore
            | Self::AlertFewer
            | Self::AlertPriority
            | Self::AlertNext => Self::PANEL_TAB,
            Self::ProfileAdd | Self::MediaVolume => DIALOG_TAB_INDEX - 2,
            Self::TransitionDuration => super::options::DURATION_TAB,
            Self::TransitionEase => super::options::EASE_TAB,
            Self::ProfileDelete => DIALOG_TAB_INDEX - 1,
            Self::ProfileNew => DIALOG_TAB_INDEX,
            Self::ProfileSwitch => DIALOG_TAB_INDEX + 1,
            Self::ProfileEdit => DIALOG_TAB_INDEX + 2,
            Self::DialogSave => DIALOG_TAB_INDEX + 1,
            Self::DialogConfirm => DIALOG_TAB_INDEX + 2,
            Self::DialogCancel => DIALOG_TAB_INDEX + 3,
            Self::CollectionAdd
            | Self::CollectionNewFolder
            | Self::CollectionNew
            | Self::CollectionEdit
            | Self::CollectionDelete => SONG_TAB_INDEX - 1,
            Self::SongList => SONG_TAB_INDEX,
            // Last, right before the panel it opens.
            Self::Assistant => super::assistant::TAB,
            _ => 2 * (self.index() as isize + 1),
        }
    }

    /// AccessKit role exposed to UI Automation (zed rev a846890
    /// gpui/src/elements/div.rs `StatefulInteractiveElement::role`).
    pub(crate) fn role(self) -> Role {
        if self.tab_number().is_some() || matches!(self, Self::MediaVideos | Self::MediaImages) {
            return Role::Tab;
        }
        match self {
            Self::ItemMenuAutoExpand
            | Self::ViewSmall
            | Self::ViewMedium
            | Self::ViewLarge
            | Self::ViewSummary
            | Self::ViewContiguous => Role::MenuItemCheckBox,
            Self::NewSongItem
            | Self::NewPresentationItem
            | Self::PresentationMenuNew
            | Self::PresentationMenuEdit
            | Self::PresentationMenuImport
            | Self::PresentationMenuDelete
            | Self::PresentationMenuUpdate
            | Self::NewSchedule
            | Self::ItemMenuRemove
            | Self::ItemMenuExpand
            | Self::ItemMenuCollapse
            | Self::ItemMenuCheck
            | Self::ItemMenuRefresh
            | Self::ItemMenuAdd
            | Self::AddSchedule
            | Self::AddBlank
            | Self::AddPowerPoint
            | Self::AddMedia
            | Self::ItemMenuView
            | Self::ItemMenuDuplicate
            | Self::ItemMenuEdit
            | Self::ItemMenuCombine
            | Self::ItemMenuTitle
            | Self::ItemMenuNote
            | Self::ItemMenuUp
            | Self::ItemMenuDown
            | Self::CollectionNewFolder
            | Self::CollectionNew
            | Self::CollectionEdit
            | Self::CollectionDelete
            | Self::AlertNew
            | Self::AlertTemplates
            | Self::ImageMenuLogo
            | Self::MediaMenuImport
            | Self::MediaMenuProperties
            | Self::MediaMenuSongTheme
            | Self::MediaMenuScriptureTheme
            | Self::MediaMenuPresentationTheme
            | Self::MediaMenuDelete
            | Self::MediaMenuLocation
            | Self::MediaMenuRefresh
            | Self::BibleName => Role::MenuItem,
            Self::SongList => Role::List,
            Self::VideoSeek
            | Self::Volume
            | Self::MediaVolume
            | Self::TransitionDuration
            | Self::TransitionEase => Role::Slider,
            _ => Role::Button,
        }
    }
}

/// The accessibility toggle state of a mask button follows the lit
/// indicator: lit means on, a pending request is mixed (VAL-A11Y-002).
pub(crate) fn mask_toggled(state: Indicator) -> Toggled {
    match state {
        Indicator::On => Toggled::True,
        Indicator::Pending => Toggled::Mixed,
        Indicator::Off => Toggled::False,
    }
}

/// Expose a visually disabled control as disabled to assistive technology.
/// GPUI's builder has no `disabled` setter at this rev, so the flag is
/// written onto the element's accessibility node directly.
pub(crate) fn mark_disabled(element: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    element.a11y_synthetic_children(|builder| builder.parent_node().set_disabled())
}

/// One focus handle per `Control`.
pub(crate) struct ControlSet([FocusHandle; Control::COUNT]);

impl ControlSet {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self(std::array::from_fn(|index| {
            let control = Control::ALL[index];
            cx.focus_handle()
                .tab_index(control.tab_position())
                .tab_stop(control != Control::SongList)
        }))
    }

    fn resources_focused(&self, window: &Window) -> bool {
        Control::ALL
            .iter()
            .filter(|control| control.in_resources())
            .any(|control| self[*control].is_focused(window))
    }
}

impl Index<Control> for ControlSet {
    type Output = FocusHandle;

    fn index(&self, control: Control) -> &FocusHandle {
        &self.0[control.index()]
    }
}

/// How much a button stands out. One `Primary` per window area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Text only until hovered: bars, lists and menus.
    Plain,
    /// Outlined: the other choices beside a primary button.
    Secondary,
    /// Filled: what the operator most likely wants next.
    Primary,
    /// Filled red: the audience output is on.
    OnAir,
    /// Pale red: a mask covers the audience output.
    Lit,
}

impl Look {
    fn icon_color(self) -> Color {
        match self {
            Look::Plain | Look::Secondary => MUTED,
            Look::Primary | Look::OnAir => ON_FILL,
            Look::Lit => ON_SCREEN_TEXT,
        }
    }
}

pub(crate) fn chrome_button(
    id: &'static str,
    label: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    styled_button(id, label, Look::Plain, None)
}

/// A chrome button in one of the four looks. Keyboard focus shows as a fill,
/// or as a pale ring inside a filled button, and only while the keyboard is in
/// use: a clicked button does not stay lit (zed a846890
/// `gpui/src/elements/div.rs` `focus_visible`).
fn styled_button(
    id: &'static str,
    label: impl Into<SharedString>,
    look: Look,
    icon: Option<gpui::Svg>,
) -> gpui::Stateful<gpui::Div> {
    let button = div()
        .id(id)
        .debug_selector(|| id.into())
        .px_3()
        .h(px(CONTROL_H))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(RADIUS))
        .cursor_pointer();
    let filled = |fill: Color, hover: Color, pressed: Color| {
        move |d: gpui::Stateful<gpui::Div>| {
            d.bg(rgb(fill))
                .border_2()
                .border_color(rgb(fill))
                .text_color(rgb(ON_FILL))
                .font_weight(FontWeight::MEDIUM)
                .hover(move |d| d.bg(rgb(hover)).border_color(rgb(hover)))
                .active(move |d| d.bg(rgb(pressed)))
                .focus_visible(|d| d.border_color(rgb(FOCUS_BG)))
        }
    };
    let focused = |d: gpui::StyleRefinement| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT));
    match look {
        Look::Plain => button
            .text_color(rgb(MUTED))
            .hover(|d| d.bg(rgb(HOVER)).text_color(rgb(TEXT)))
            .active(|d| d.bg(rgb(PRESSED)))
            .focus_visible(focused),
        Look::Secondary => button
            .border_1()
            .border_color(rgb(FIELD_BORDER))
            .bg(rgb(FIELD))
            .text_color(rgb(TEXT))
            .hover(|d| d.bg(rgb(HOVER)))
            .active(|d| d.bg(rgb(PRESSED)))
            .focus_visible(focused),
        Look::Primary => button.map(filled(ACCENT, ACCENT_HOVER, ACCENT_PRESSED)),
        Look::OnAir => button.map(filled(ON_SCREEN, ON_SCREEN_HOVER, ERROR)),
        // No hover fill: the pointer rests here right after the click.
        Look::Lit => button
            .bg(rgb(MASK_ON))
            .text_color(rgb(ON_SCREEN_TEXT))
            .font_weight(FontWeight::MEDIUM)
            .focus_visible(focused),
    }
    .children(icon)
    .child(label.into())
}

/// The box of a check row.
pub(crate) fn check_box(on: bool, enabled: bool) -> gpui::Div {
    let fill = match (on, enabled) {
        (true, true) => ACCENT,
        (true, false) => DISABLED,
        (false, _) => FIELD,
    };
    div()
        .flex_shrink_0()
        .size(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_SMALL))
        .border_1()
        .border_color(rgb(if on { fill } else { FIELD_BORDER }))
        .bg(rgb(fill))
        .text_size(px(TEXT_CAPTION))
        .text_color(rgb(ON_FILL))
        .child(if on { "\u{2713}" } else { "" })
}

/// A check box with its text; `flip` turns it on or off.
pub(crate) fn check_button(
    id: &'static str,
    label: &'static str,
    on: bool,
    focus: &FocusHandle,
    flip: impl Fn(&mut Operator) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::Stateful<gpui::Div> {
    let click_focus = focus.clone();
    div()
        .id(id)
        .debug_selector(|| id.into())
        .role(Role::CheckBox)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .accessibility_id(id)
        .track_focus(focus)
        .key_context("SelaControl")
        .h(px(CONTROL_H))
        .px_2()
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
            flip(this);
            cx.notify();
        }))
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                    click_focus.focus(window, cx);
                    flip(this);
                    cx.notify();
                }
            }),
        )
        .child(check_box(on, true))
        .child(label)
}

/// The surface of a popup menu.
pub(crate) fn menu_surface() -> gpui::Div {
    div()
        .p(px(MENU_ITEM_MARGIN_X))
        .flex()
        .flex_col()
        .rounded(px(RADIUS_PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(FIELD))
        .shadow_md()
        .text_size(px(TEXT_BASE))
        .text_color(rgb(TEXT))
}

/// The surface of a modal dialog, never larger than its window.
pub(crate) fn dialog_surface() -> gpui::Div {
    div()
        .max_w_full()
        .max_h_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(RADIUS_PANEL))
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(SURFACE))
        .shadow_md()
        .text_size(px(TEXT_BASE))
        .text_color(rgb(TEXT))
}

/// The title of a modal dialog.
pub(crate) fn dialog_title(title: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex_shrink_0()
        .text_size(px(TEXT_TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(title.into())
}

/// What the operator did to a `drop_down`.
#[derive(Clone, Copy)]
pub(crate) enum DropDownEvent {
    /// Enter or Space on the button.
    Toggle,
    Click(Point<Pixels>),
    /// A press beside the open list.
    Outside(Point<Pixels>),
    /// Down (`true`) or Up on the button.
    Step(bool),
}

/// Which list of a group of drop-downs is open.
pub(crate) struct DropDowns<P> {
    pub(crate) open: Option<P>,
    /// The press that closed a list must not open it again.
    closed_by: Option<(P, Point<Pixels>)>,
}

impl<P> Default for DropDowns<P> {
    fn default() -> Self {
        Self {
            open: None,
            closed_by: None,
        }
    }
}

impl<P: Copy + PartialEq> DropDowns<P> {
    /// Opens or closes `pick`'s list. `Step` is the caller's to handle.
    pub(crate) fn handle(&mut self, pick: P, event: DropDownEvent) {
        match event {
            DropDownEvent::Click(at) if self.closed_by.take() == Some((pick, at)) => {}
            DropDownEvent::Toggle | DropDownEvent::Click(_) => {
                self.open = (self.open != Some(pick)).then_some(pick);
            }
            DropDownEvent::Outside(at) => {
                self.open = None;
                self.closed_by = Some((pick, at));
            }
            DropDownEvent::Step(_) => {}
        }
    }
}

pub(crate) struct DropDown<'a> {
    pub(crate) id: String,
    pub(crate) name: &'static str,
    pub(crate) value: SharedString,
    /// Drawn in place of `value`.
    pub(crate) face: Option<gpui::AnyElement>,
    pub(crate) width: f32,
    pub(crate) enabled: bool,
    pub(crate) focus: &'a FocusHandle,
    /// What the open list holds.
    pub(crate) list: Option<gpui::AnyElement>,
}

/// A button with a list under it: Up and Down change the choice in place, as
/// in a Windows form; a click or Enter opens the list.
pub(crate) fn drop_down(
    spec: DropDown,
    on: impl Fn(&mut Operator, DropDownEvent, &mut Window, &mut Context<Operator>) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::AnyElement {
    let DropDown {
        id,
        name,
        value,
        face,
        width,
        enabled,
        focus,
        list,
    } = spec;
    let (selector, click_focus) = (id.clone(), focus.clone());
    let expanded = list.is_some();
    // zed a846890 crates/gpui/examples/popover.rs: deferred, so a dialog does
    // not clip it.
    let list = list.map(|list| {
        div().absolute().top(gpui::relative(1.)).left_0().child(
            deferred(
                anchored()
                    .offset(point(px(0.), px(4.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        menu_surface()
                            .occlude()
                            .min_w(px(width))
                            .on_mouse_down_out(cx.listener(
                                move |this, event: &gpui::MouseDownEvent, window, cx| {
                                    on(this, DropDownEvent::Outside(event.position), window, cx);
                                    cx.notify();
                                },
                            ))
                            .child(list),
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
                .aria_label(name)
                .aria_value(value.clone())
                .aria_expanded(expanded)
                .accessibility_id(id)
                .track_focus(focus)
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
                .focus(|d| d.border_color(rgb(ACCENT)))
                .map(|d| match enabled {
                    true => d.cursor_pointer().hover(|d| d.bg(rgb(HOVER))),
                    false => mark_disabled(d).text_color(rgb(DISABLED)),
                })
                .on_action(cx.listener(move |this, _: &MenuNext, window, cx| {
                    if enabled {
                        on(this, DropDownEvent::Step(true), window, cx);
                        cx.notify();
                    }
                }))
                .on_action(cx.listener(move |this, _: &MenuPrevious, window, cx| {
                    if enabled {
                        on(this, DropDownEvent::Step(false), window, cx);
                        cx.notify();
                    }
                }))
                .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                    window.prevent_default();
                    if enabled {
                        on(this, DropDownEvent::Toggle, window, cx);
                        cx.notify();
                    }
                }))
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if enabled && !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                            click_focus.focus(window, cx);
                            on(this, DropDownEvent::Click(event.position()), window, cx);
                            cx.notify();
                        }
                    }),
                )
                .child(match face {
                    Some(face) => face,
                    None => div().min_w_0().truncate().child(value).into_any_element(),
                })
                .child(icons::icon(
                    icons::CHEVRON_DOWN,
                    if enabled { MUTED } else { DISABLED },
                )),
        )
        .children(list)
        .into_any_element()
}

/// An outlined button of a page; `on` makes it a toggle.
pub(crate) fn push_button(
    id: impl Into<String>,
    label: &'static str,
    focus: &FocusHandle,
    on: Option<bool>,
    press: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::Stateful<gpui::Div> {
    let click_focus = focus.clone();
    let lit = on == Some(true);
    let id = id.into();
    let selector = id.clone();
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(label)
        .when_some(on, |d, on| {
            d.aria_toggled(if on { Toggled::True } else { Toggled::False })
        })
        .accessibility_id(id)
        .track_focus(focus)
        .key_context("SelaControl")
        .flex_shrink_0()
        .h(px(CONTROL_H + 2.))
        .px_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(rgb(if lit { ACCENT } else { FIELD_BORDER }))
        .bg(rgb(if lit { SELECTED_ROW } else { FIELD }))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(HOVER)))
        .focus_visible(|d| d.bg(rgb(FOCUS_BG)).text_color(rgb(FOCUS_TEXT)))
        .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
            window.prevent_default();
            press(this, window, cx);
            cx.notify();
        }))
        .on_click(
            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                if !matches!(event, gpui::ClickEvent::Keyboard(_)) {
                    click_focus.focus(window, cx);
                    press(this, window, cx);
                    cx.notify();
                }
            }),
        )
}

/// One choice in the list of a `drop_down`; `on` marks the current one.
pub(crate) fn drop_down_row(
    id: String,
    label: impl Into<SharedString>,
    on: bool,
    choose: impl Fn(&mut Operator, &mut Window, &mut Context<Operator>) + 'static,
    cx: &mut Context<Operator>,
) -> gpui::Stateful<gpui::Div> {
    let (label, selector) = (label.into(), id.clone());
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || selector)
        .role(Role::MenuItem)
        .aria_label(label.clone())
        .accessibility_id(id)
        .h(px(CONTROL_H))
        .px_2()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(px(RADIUS))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(HOVER)))
        .on_click(cx.listener(move |this, _, window, cx| {
            choose(this, window, cx);
            cx.notify();
        }))
        .child(div().min_w_0().truncate().child(label))
        .when(on, |d| d.child("\u{2713}"))
}

/// The family of `fonts::BUNDLED`.
pub(crate) const BUNDLED: &str = "DejaVu Sans";
const FONT_ROW_H: f32 = 28.;

/// How many choices the list of a font has, and the current one: no font of its
/// own, then the installed families.
pub(crate) fn font_choice(name: Option<&str>) -> (usize, usize) {
    let catalog = fonts::shared().catalog();
    let families = catalog.as_ref().map_or(&[][..], |c| c.families());
    let at = name.and_then(|name| families.iter().position(|family| family == name));
    (families.len() + 1, at.map_or(0, |at| at + 1))
}

pub(crate) fn chosen_font(choice: usize) -> Option<String> {
    let catalog = fonts::shared().catalog()?;
    catalog.families().get(choice.checked_sub(1)?).cloned()
}

/// `font_choice` of a color: none of its own, then the swatches of the Song
/// Editor.
pub(crate) fn color_choice(color: Option<[u8; 3]>) -> (usize, usize) {
    let colors: Vec<[u8; 3]> = palette().into_iter().flatten().collect();
    let at = color.and_then(|color| colors.iter().position(|c| *c == color));
    (colors.len() + 1, at.map_or(0, |at| at + 1))
}

pub(crate) fn chosen_color(choice: usize) -> Option<[u8; 3]> {
    palette().into_iter().flatten().nth(choice.checked_sub(1)?)
}

/// The installed families, each with a sample in itself, under `first`. Only
/// the rows in view are drawn, so only their fonts are loaded.
pub(crate) fn font_list(
    id: &'static str,
    first: SharedString,
    (count, at): (usize, usize),
    scroll: &gpui::UniformListScrollHandle,
    choose: impl Fn(&mut Operator, usize, &mut Context<Operator>) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::AnyElement {
    let rows = move |_: &mut Operator, range: Range<usize>, _: &mut Window, cx: &mut Context<_>| {
        let catalog = fonts::shared().catalog();
        let families = catalog.as_ref().map_or(&[][..], |c| c.families());
        let row = |choice: usize| {
            let family = match choice.checked_sub(1) {
                None => BUNDLED.to_owned(),
                Some(at) => families.get(at)?.clone(),
            };
            let name = match choice {
                0 => first.clone(),
                _ => family.clone().into(),
            };
            let sample = div()
                .flex_shrink_0()
                .w(px(120.))
                .truncate()
                .text_size(px(15.))
                .font_family(SharedString::from(family.clone()))
                .child(family);
            let pick = move |this: &mut Operator, _: &mut Window, cx: &mut Context<Operator>| {
                choose(this, choice, cx);
            };
            let row = drop_down_row(format!("{id}-{choice}"), name, choice == at, pick, cx);
            Some(row.w_full().h(px(FONT_ROW_H)).child(sample))
        };
        range.filter_map(row).collect::<Vec<_>>()
    };
    let list = gpui::uniform_list(
        SharedString::from(format!("{id}s")),
        count,
        cx.processor(rows),
    );
    div()
        .w(px(340.))
        .h(px(FONT_ROW_H * count.min(9) as f32))
        .child(list.track_scroll(scroll).size_full())
        .into_any_element()
}

/// `first`, then the swatches of the Song Editor.
pub(crate) fn color_list(
    id: &'static str,
    first: &'static str,
    at: usize,
    choose: impl Fn(&mut Operator, usize, &mut Context<Operator>) + Copy + 'static,
    cx: &mut Context<Operator>,
) -> gpui::AnyElement {
    let rows = palette();
    let columns = rows[0].len();
    let swatches = rows.into_iter().enumerate().map(|(row, colors)| {
        let cells = colors.into_iter().enumerate().map(|(column, color)| {
            let choice = 1 + row * columns + column;
            let [r, g, b] = color;
            let name = format!("#{r:02X}{g:02X}{b:02X}");
            let [r, g, b] = color.map(u32::from);
            div()
                .id((id, choice))
                .debug_selector(move || format!("{id}-{choice}"))
                .role(Role::MenuItem)
                .aria_label(name)
                .accessibility_id(format!("{id}-{choice}"))
                .size(px(18.))
                .rounded(px(RADIUS_SMALL))
                .border_1()
                .border_color(rgb(if choice == at { ACCENT } else { FIELD_BORDER }))
                .when(choice == at, |d| d.border_2())
                .bg(rgb(r << 16 | g << 8 | b))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    choose(this, choice, cx);
                    cx.notify();
                }))
        });
        div().flex().gap(px(2.)).children(cells.collect::<Vec<_>>())
    });
    let swatches = swatches.collect::<Vec<_>>();
    let none = move |this: &mut Operator, _: &mut Window, cx: &mut Context<Operator>| {
        choose(this, 0, cx);
    };
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(drop_down_row(format!("{id}-0"), first, at == 0, none, cx))
        .child(div().p_1().flex().flex_col().gap(px(2.)).children(swatches))
        .into_any_element()
}

/// The chosen color on the button of its `drop_down`.
pub(crate) fn color_face(color: [u8; 3]) -> gpui::AnyElement {
    let [r, g, b] = color.map(u32::from);
    div()
        .w(px(26.))
        .h(px(14.))
        .rounded(px(RADIUS_SMALL))
        .border_1()
        .border_color(rgb(FIELD_BORDER))
        .bg(rgb(r << 16 | g << 8 | b))
        .into_any_element()
}

impl Operator {
    pub(crate) fn activate(
        &mut self,
        control: Control,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match control {
            Control::ResetLayout => {
                self.ratios = [0.24, 0.62, 0.62];
                self.collapsed = false;
                self.drag = None;
            }
            Control::NewMenu => self.toggle_new_menu(),
            Control::Quit => window.dispatch_action(Box::new(Quit), cx),
            Control::CollapseResources => {
                self.collapsed = !self.collapsed;
                self.drag = None;
                if self.collapsed
                    && (self.controls.resources_focused(window)
                        || self.song_rows.values().any(|f| f.is_focused(window))
                        || self.collections.focused(window)
                        || self.media_grid.focused(window)
                        || self.presentations.row_focused(window))
                {
                    self.controls[Control::CollapseResources].focus(window, cx);
                }
            }
            tab if tab.tab_number().is_some() && !self.collapsed => {
                self.tab = tab.tab_number().unwrap_or_default();
                self.leave_scriptures(cx);
            }
            Control::NewSongButton | Control::NewSongItem => {
                self.new_menu = false;
                if control == Control::NewSongItem {
                    self.controls[Control::NewMenu].focus(window, cx);
                }
                self.open_editor(None, cx);
            }
            Control::NewPresentationItem => {
                self.new_menu = false;
                self.controls[Control::NewMenu].focus(window, cx);
                self.open_presentation_editor(None, cx);
            }
            Control::PresentationNew => self.open_presentation_editor(None, cx),
            Control::PresentationEdit => self.edit_presentation(cx),
            Control::PresentationMenuNew
            | Control::PresentationMenuEdit
            | Control::PresentationMenuImport
            | Control::PresentationMenuDelete
            | Control::PresentationMenuUpdate => {
                self.dismiss_popup_menus(true, window, cx);
                match control {
                    Control::PresentationMenuNew => self.open_presentation_editor(None, cx),
                    Control::PresentationMenuEdit => self.edit_presentation(cx),
                    Control::PresentationMenuImport => self.prompt_presentation(false, cx),
                    Control::PresentationMenuUpdate => self.begin_update_scan(),
                    _ => self.delete_presentation(window, cx),
                }
            }
            Control::LiveOutput => self.toggle_output(),
            Control::Assistant => self.toggle_assistant(window, cx),
            Control::GoLive => self.go_live_pressed(),
            Control::PreviewAdd => self.add_previewed(window, cx),
            Control::PreviewPlay => self.go_live_requested(),
            Control::PreviewBack | Control::PreviewForward => {
                self.step_preview(control == Control::PreviewForward);
            }
            Control::Alerts => self.toggle_alerts(window, cx),
            Control::AlertAdd => self.add_nursery_alert(window, cx),
            Control::AlertNew => self.open_alert_message(window, cx),
            Control::AlertTemplates => self.open_alert_templates(window, cx),
            Control::AlertHide
            | Control::AlertMore
            | Control::AlertFewer
            | Control::AlertPriority
            | Control::AlertNext => self.steer_alerts(control),
            Control::Previous => self.step_live(false),
            Control::Next => self.step_live(true),
            Control::Logo => self.toggle_mask(Mask::Logo),
            Control::Black => self.toggle_mask(Mask::Black),
            Control::Clear => self.toggle_mask(Mask::Clear),
            Control::ImportImage | Control::ImportVideo => self.prompt_media_import(false, cx),
            Control::ImportPresentation => self.prompt_presentation(false, cx),
            Control::DeletePresentation => self.delete_presentation(window, cx),
            Control::MediaVideos if !self.collapsed && self.tab == 2 => {
                self.show_media_category(video::Category::Videos);
                // Videos imported elsewhere (the Song Editor's Select
                // Media…) show up without a restart.
                self.video.rescan();
            }
            Control::MediaImages if !self.collapsed && self.tab == 2 => {
                self.show_media_category(video::Category::Images);
            }
            Control::VideoPlayPause => self.toggle_video_playback(),
            Control::VideoRestart => self.restart_video(),
            Control::VideoStop => self.stop_video(),
            Control::Mute => self.toggle_mute(),
            Control::CancelImport => self.cancel_import(),
            Control::ReviewFiles => self.review_files(window, cx),
            Control::UseAsLogo => self.use_as_logo(),
            Control::MediaMenuImport
            | Control::MediaMenuProperties
            | Control::ImageMenuLogo
            | Control::MediaMenuSongTheme
            | Control::MediaMenuScriptureTheme
            | Control::MediaMenuPresentationTheme
            | Control::MediaMenuDelete
            | Control::MediaMenuLocation
            | Control::MediaMenuRefresh => self.choose_media_item(control, window, cx),
            Control::BibleName => self.ask_bible_name(window, cx),
            Control::Normalize if !self.collapsed && self.tab == 0 => {
                self.sizing = match self.sizing {
                    Sizing::PerSlide => Sizing::Normalized,
                    Sizing::Normalized => Sizing::PerSlide,
                };
                // Applies to the live slide now, so its size never changes
                // only on the next navigation. The newest request, not only
                // the acknowledged slide: a cue still in preparation (a new
                // item's Go Live, a step) was built with the old sizing
                // (SC2-LIVE-04). It is rebuilt in place under its own
                // generation, so the stale-sized cue never reaches the
                // audience and a double-click unmask intent stays with it
                // (SC2-LIVE-05).
                if matches!(
                    self.output.as_ref().map(Supervisor::status),
                    Some(Status::Connected { .. })
                ) {
                    self.refresh_live_request();
                }
            }
            Control::Arrangement => self.cycle_arrangement(),
            Control::GoBack => {
                self.go_back_requested();
                self.live_focus.focus(window, cx);
            }
            Control::OpenSchedule => self.open_schedule(window, cx),
            Control::SaveSchedule => self.save_schedule(cx),
            Control::AddToSchedule if !self.collapsed && self.tab == 2 => self.add_media(),
            Control::AddToSchedule if !self.collapsed && self.tab == 3 => {
                self.add_presentation();
            }
            Control::AddToSchedule if !self.collapsed && self.tab == 0 => {
                let mut songs = self.selected_songs();
                if songs.is_empty() {
                    songs.extend(
                        self.selected_song
                            .filter(|_| self.selected_entry.is_none())
                            .and_then(|v| self.catalog.iter().find(|(c, _)| *c == v).cloned()),
                    );
                }
                if songs.is_empty() {
                    self.schedule_message = Some(t!(Msg::SelectSongFirst).into());
                }
                for (version, title) in songs {
                    self.add_entry(usize::MAX, version, title);
                }
            }
            Control::MoveUp | Control::MoveDown => {
                let group = self.selected_ids();
                if group.is_empty() {
                    self.schedule_message = Some(t!(Msg::SelectScheduleItem).into());
                } else {
                    self.schedule
                        .move_group_by(&group, control == Control::MoveUp);
                }
            }
            Control::RemoveItem => match self.selected_entry {
                Some(id) => self.open_dialog(Dialog::Remove(id), window, cx),
                None => self.schedule_message = Some(t!(Msg::SelectScheduleItem).into()),
            },
            Control::ItemMenuEdit
            | Control::ItemMenuTitle
            | Control::ItemMenuNote
            | Control::ItemMenuUp
            | Control::ItemMenuDown
            | Control::ItemMenuDuplicate
            | Control::ItemMenuCombine
            | Control::ItemMenuRemove
            | Control::ItemMenuExpand
            | Control::ItemMenuCollapse
            | Control::ItemMenuCheck
            | Control::ItemMenuAutoExpand
            | Control::ItemMenuRefresh
            | Control::ItemMenuAdd
            | Control::AddSchedule
            | Control::AddBlank
            | Control::AddPowerPoint
            | Control::AddMedia
            | Control::ItemMenuView
            | Control::ViewSmall
            | Control::ViewMedium
            | Control::ViewLarge
            | Control::ViewSummary
            | Control::ViewContiguous => self.choose_item(control, window, cx),
            Control::ScheduleView | Control::ScheduleMore => {
                self.open_schedule_menu(control, window, cx);
            }
            Control::NewSchedule if self.new_menu => {
                self.new_menu = false;
                self.controls[Control::NewMenu].focus(window, cx);
                self.guard(Then::New, window, cx);
            }
            Control::DialogSave if self.dialog == Some(Dialog::StageMessage) => {
                self.clear_stage_message(window, cx);
            }
            Control::DialogConfirm if self.dialog == Some(Dialog::StageMessage) => {
                self.confirm_stage_message(window, cx);
            }
            Control::DialogConfirm if self.dialog == Some(Dialog::AlertMessage) => {
                self.confirm_alert_message(window, cx);
            }
            Control::DialogConfirm if self.dialog == Some(Dialog::AlertTemplates) => {
                self.confirm_template(window, cx);
            }
            Control::DialogCancel if self.dialog == Some(Dialog::AlertTemplates) => {
                self.leave_template(window, cx);
            }
            Control::ProfileAdd
            | Control::ProfileDelete
            | Control::ProfileNew
            | Control::ProfileSwitch
            | Control::ProfileEdit => self.manage_profiles(control, window, cx),
            Control::CollectionAdd if !self.collapsed && matches!(self.tab, 0 | 2) => {
                self.toggle_collection_menu(window, cx);
            }
            Control::CollectionNewFolder
            | Control::CollectionNew
            | Control::CollectionEdit
            | Control::CollectionDelete => self.choose_collection_item(control, window, cx),
            Control::DialogConfirm if self.dialog == Some(Dialog::EditCollection) => {
                self.confirm_collection(window, cx);
            }
            Control::DialogCancel if self.dialog == Some(Dialog::EditCollection) => {
                self.leave_collection(window, cx);
            }
            Control::DialogConfirm if self.dialog == Some(Dialog::MediaProperties) => {
                self.confirm_media(window, cx);
            }
            Control::DialogCancel if self.dialog == Some(Dialog::MediaProperties) => {
                self.leave_media(window, cx);
            }
            Control::DialogConfirm if self.dialog == Some(Dialog::Playlist) => {
                self.confirm_playlist(window, cx);
            }
            Control::DialogCancel if self.dialog == Some(Dialog::Playlist) => {
                self.leave_playlist(window, cx);
            }
            Control::DialogConfirm if self.dialog == Some(Dialog::ScheduleCheck) => {
                self.confirm_schedule_check(window, cx);
            }
            Control::DialogCancel if self.dialog == Some(Dialog::ScheduleCheck) => {
                self.leave_schedule_check(window, cx);
            }
            Control::DialogConfirm if self.dialog == Some(Dialog::Profiles) => {
                self.confirm_profile_page(window, cx);
            }
            Control::DialogCancel if self.dialog == Some(Dialog::Profiles) => {
                self.leave_profile_page(window, cx);
            }
            Control::DialogSave => {
                let Some(Dialog::Unsaved(then)) = self.dialog.clone() else {
                    return;
                };
                self.close_dialog(window, cx);
                // What was not stored in time may be by the time this is saved.
                if then == Then::Quit {
                    self.cancel_close_request();
                }
                self.save_then(Some(then), cx);
            }
            Control::DialogConfirm => match self.dialog.clone() {
                Some(Dialog::Remove(id)) => {
                    self.close_dialog(window, cx);
                    self.remove_group(id);
                }
                Some(Dialog::ItemRemarks(id)) => self.confirm_remarks(id, window, cx),
                Some(Dialog::EditVerses) => self.confirm_verses(window, cx),
                Some(Dialog::BibleName) => self.confirm_bible_name(window, cx),
                Some(Dialog::DeleteSong(version)) => {
                    self.close_dialog(window, cx);
                    self.queue_delete(version);
                }
                Some(Dialog::DeleteMedia) => {
                    if self.media_files.can_delete() {
                        self.confirm_media_deletion(window, cx);
                    }
                }
                Some(Dialog::ResetSongs) => {
                    self.close_dialog(window, cx);
                    self.queue(storage::Command::ResetSongs, Request::ResetSongs);
                }
                Some(Dialog::DeleteCollection(id)) => {
                    self.close_dialog(window, cx);
                    self.delete_collection(id);
                }
                Some(Dialog::TakeSongs) => {
                    self.confirm_taking();
                    self.close_dialog(window, cx);
                }
                Some(Dialog::Unsaved(then)) => {
                    self.close_dialog(window, cx);
                    if then == Then::Quit {
                        self.discard_for_quit();
                    }
                    self.proceed(then, window, cx);
                }
                Some(Dialog::Options) => {
                    if !self.check_output(window, cx)
                        || !self.check_services(window, cx)
                        || !self.check_labels(window, cx)
                        || !self.check_clock(window, cx)
                    {
                        cx.notify();
                        return;
                    }
                    self.apply_options(cx);
                    self.close_dialog(window, cx);
                }
                Some(Dialog::GoLiveMissing) => {
                    self.close_dialog(window, cx);
                    self.go_live_anyway();
                }
                Some(Dialog::UpdateItems) => {
                    self.close_dialog(window, cx);
                    self.apply_update_review(cx);
                }
                // Stays open until the commit lands (`song_import`).
                Some(Dialog::ImportSongs) => self.confirm_song_import(),
                Some(Dialog::Recovery) => {
                    self.close_dialog(window, cx);
                    self.restore_recovery();
                }
                Some(Dialog::Diagnostics) => self.prompt_support_report(cx),
                Some(Dialog::Presentation) => self.confirm_presentation(),
                Some(
                    Dialog::Preflight
                    | Dialog::FileError
                    | Dialog::StageMessage
                    | Dialog::AlertMessage
                    | Dialog::AlertTemplates
                    | Dialog::Profiles
                    | Dialog::EditCollection
                    | Dialog::MediaProperties
                    | Dialog::Playlist
                    | Dialog::ScheduleCheck
                    | Dialog::Bundle
                    | Dialog::About,
                )
                | None => return,
            },
            Control::DialogCancel
                if self.close_service_list()
                    || self.close_label_list()
                    || self.close_clock_list()
                    || self.close_scripture_list()
                    || self.close_font_list()
                    || self.close_transition_list() => {}
            Control::DialogCancel if self.dialog.is_some() => {
                if self.dialog == Some(Dialog::UpdateItems) {
                    self.discard_update_review();
                }
                if self.dialog == Some(Dialog::Unsaved(Then::Quit)) {
                    self.cancel_close_request();
                }
                if self.dialog == Some(Dialog::GoLiveMissing) {
                    self.hold_go_live_back();
                }
                if self.dialog == Some(Dialog::ImportSongs) {
                    self.cancel_song_import();
                }
                if self.dialog == Some(Dialog::Recovery) {
                    self.decline_recovery();
                }
                if self.dialog == Some(Dialog::AlertMessage) {
                    self.alerts.message_input = None;
                }
                if self.dialog == Some(Dialog::Presentation) {
                    self.cancel_presentation();
                }
                if self.dialog == Some(Dialog::Bundle)
                    && self.bundles.view.as_ref().is_some_and(|v| v.working)
                {
                    self.cancel_bundle_job();
                }
                self.close_dialog(window, cx);
            }
            _ => return,
        }
        cx.notify();
    }

    pub(crate) fn button(
        &self,
        control: Control,
        id: &'static str,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        self.look_button(control, id, label, Look::Plain, None, cx)
    }

    /// An item of a popup menu.
    pub(crate) fn menu_button(
        &self,
        control: Control,
        id: &'static str,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        self.button(control, id, label, cx)
            .justify_start()
            .text_color(rgb(TEXT))
    }

    /// A choice at the foot of a dialog. The focused one keeps a ring even
    /// after a click, because Enter presses it and it is rarely the filled one.
    pub(crate) fn dialog_button(
        &self,
        control: Control,
        id: &'static str,
        label: impl Into<SharedString>,
        look: Look,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let ring = if look == Look::Primary {
            FOCUS_TEXT
        } else {
            ACCENT
        };
        self.look_button(control, id, label, look, None, cx)
            .flex_shrink_0()
            .min_w(px(76.))
            .focus(move |d| d.border_color(rgb(ring)))
    }

    /// `button` in another look, with the icon data before its label.
    pub(crate) fn look_button(
        &self,
        control: Control,
        id: &'static str,
        label: impl Into<SharedString>,
        look: Look,
        icon: Option<&'static [u8]>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let label = label.into();
        let icon = icon.map(|data| icons::icon(data, look.icon_color()));
        let button = styled_button(id, label.clone(), look, icon);
        self.wired(button, control, id, label, cx)
    }

    /// A square button that only shows its icon; its name is the hint.
    pub(crate) fn icon_button(
        &self,
        control: Control,
        id: &'static str,
        label: &'static str,
        look: Look,
        icon: &'static [u8],
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let icon = icons::icon(icon, look.icon_color());
        let button = styled_button(id, "", look, Some(icon))
            .flex_shrink_0()
            .w(px(CONTROL_H + 2.))
            .px_0()
            .gap_0();
        self.wired(button, control, id, label.into(), cx)
    }

    /// A drawn button that is `control`: its name, focus and activation.
    fn wired(
        &self,
        button: gpui::Stateful<gpui::Div>,
        control: Control,
        id: &'static str,
        label: SharedString,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        button
            .role(control.role())
            .aria_label(label)
            .accessibility_id(id)
            .track_focus(&self.controls[control])
            .key_context("SelaControl")
            .on_action(cx.listener(move |this, _: &ActivateControl, window, cx| {
                if this.controls[control].is_focused(window) {
                    // GPUI also synthesizes keyboard clicks for on_click; use only
                    // this semantic route for keyboard activation.
                    window.prevent_default();
                    this.activate(control, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, event, window, cx| {
                if matches!(event, gpui::ClickEvent::Keyboard(_)) {
                    return;
                }
                this.controls[control].focus(window, cx);
                if matches!(control, Control::NewMenu | Control::CollectionAdd)
                    && this.swallow_new_menu_click()
                {
                    cx.notify();
                    return;
                }
                this.activate(control, window, cx);
            }))
    }

    pub(crate) fn mask_button(
        &self,
        control: Control,
        id: &'static str,
        label: &'static str,
        mask: Mask,
        icon: Option<&'static [u8]>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let state = self.indicator(mask);
        let disabled = mask == Mask::Logo && self.logo.is_none() && !self.masks.is_on(mask);
        let look = if state == Indicator::On {
            Look::Lit
        } else {
            Look::Plain
        };
        self.look_button(control, id, label, look, icon, cx)
            .when(look == Look::Plain, |d| d.text_color(rgb(TEXT)))
            .aria_toggled(mask_toggled(state))
            .border_1()
            .border_color(rgb(if state == Indicator::Pending {
                SENDING
            } else {
                CHROME
            }))
            .when(disabled, |d| mark_disabled(d).text_color(rgb(DISABLED)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_control_has_an_exposed_role() {
        for control in Control::ALL {
            assert!(
                matches!(
                    control.role(),
                    Role::Button
                        | Role::Tab
                        | Role::MenuItem
                        | Role::MenuItemCheckBox
                        | Role::List
                        | Role::Slider
                ),
                "{control:?} has no accessibility role"
            );
        }
        for tab in Control::TABS {
            assert_eq!(tab.role(), Role::Tab, "{tab:?} is a resource tab");
        }
        for item in [
            Control::NewSongItem,
            Control::NewSchedule,
            Control::ItemMenuRemove,
            Control::ItemMenuDuplicate,
            Control::ImageMenuLogo,
        ] {
            assert_eq!(
                item.role(),
                Role::MenuItem,
                "{item:?} lives in a popup menu"
            );
        }
        assert_eq!(Control::GoLive.role(), Role::Button);
        assert_eq!(Control::LiveOutput.role(), Role::Button);
    }

    #[test]
    fn mask_toggle_state_matches_the_lit_indicator() {
        assert_eq!(mask_toggled(Indicator::On), Toggled::True);
        assert_eq!(mask_toggled(Indicator::Pending), Toggled::Mixed);
        assert_eq!(mask_toggled(Indicator::Off), Toggled::False);
    }
}
