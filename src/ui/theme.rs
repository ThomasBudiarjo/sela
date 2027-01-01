//! Sela design tokens for operator chrome: colors, type sizes, bar heights,
//! radii and keyboard-order bands. Neutral chrome in a light and a dark palette
//! (View › Interface Color); the canvas behind the slides is a gray that sets
//! off a black slide in both. Content/output state must not share selection
//! colors with chrome selection.
//!
//! Colors are `0xRRGGBB` pairs for `rgb` below. Slide fills and rendered text
//! come from the slide data: a plain number is the same in both palettes.
#![allow(dead_code)]

use std::cell::Cell;

/// One interface color in the light and in the dark palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Color {
    pub(crate) light: u32,
    pub(crate) dark: u32,
}

pub(crate) const fn color(light: u32, dark: u32) -> Color {
    Color { light, dark }
}

const fn both(color: u32) -> Color {
    Color {
        light: color,
        dark: color,
    }
}

impl From<u32> for Color {
    fn from(color: u32) -> Self {
        both(color)
    }
}

thread_local! {
    /// Every window draws on the one UI thread, and each test on its own.
    static DARK: Cell<bool> = const { Cell::new(false) };
}

/// Chooses the palette of all windows; the caller repaints them.
pub(crate) fn set_dark(dark: bool) {
    DARK.set(dark);
}

pub(crate) fn is_dark() -> bool {
    DARK.get()
}

fn shown(color: Color) -> u32 {
    if is_dark() { color.dark } else { color.light }
}

/// `gpui::rgb` for a color of the palette in use.
pub(crate) fn rgb(color: impl Into<Color>) -> gpui::Rgba {
    gpui::rgb(shown(color.into()))
}

/// `gpui::rgba` for a color of the palette in use.
pub(crate) fn rgba(color: impl Into<Color>) -> gpui::Rgba {
    gpui::rgba(shown(color.into()))
}

/// Black or white, whichever is easier to read on `fill`.
pub(crate) fn ink_on(fill: [u8; 3]) -> [u8; 3] {
    let linear = fill.map(|c| (f32::from(c) / 255.).powf(2.2));
    let light = 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
    // Where the contrast with black and with white is the same.
    if light > 0.179 { [0; 3] } else { [255; 3] }
}

// Surfaces and text.
pub(crate) const CHROME: Color = color(0xf4f4f3, 0x202224);
pub(crate) const SURFACE: Color = color(0xfafaf9, 0x27292c);
pub(crate) const TEXT: Color = color(0x292c30, 0xe0e2e5);
pub(crate) const MUTED: Color = color(0x646971, 0xa2a7ae);
pub(crate) const FAINT: Color = color(0xa5a9af, 0x6c7178);
pub(crate) const INACTIVE: Color = color(0x92969c, 0x7d828a);
pub(crate) const DISABLED: Color = color(0xb0b3b8, 0x666b72);

// Borders.
pub(crate) const BORDER: Color = color(0xdcdedc, 0x373a3e);
/// Outline of text fields and secondary buttons.
pub(crate) const FIELD_BORDER: Color = color(0xcbd0d6, 0x4a4e55);
/// `0xRRGGBBAA`: selected characters.
pub(crate) const TEXT_SELECTION: Color = color(0x536aca40, 0x8ea2f050);
pub(crate) const FIELD: Color = color(0xffffff, 0x1a1c1e);
/// `0xRRGGBBAA`: the window behind a modal dialog.
pub(crate) const SCRIM: Color = color(0x1c1f2447, 0x00000085);

// Interaction states.
pub(crate) const HOVER: Color = color(0xe8e9e7, 0x313438);
pub(crate) const PRESSED: Color = color(0xdedfdc, 0x3b3e43);
pub(crate) const ACCENT: Color = both(0x536aca);
/// Keyboard focus fill (the focus ring is a fill, not an outline).
pub(crate) const FOCUS_BG: Color = color(0xdce3fa, 0x303c68);
pub(crate) const FOCUS_TEXT: Color = color(0x253c91, 0xd0d9ff);
pub(crate) const SELECTED_ROW: Color = color(0xe3e7f3, 0x343b50);
pub(crate) const ACCENT_HOVER: Color = both(0x465cb8);
pub(crate) const ACCENT_PRESSED: Color = both(0x3b4fa3);
/// Text and icons on an `ACCENT` or `ON_SCREEN` fill.
pub(crate) const ON_FILL: Color = both(0xffffff);
pub(crate) const SPLITTER_HOVER: Color = color(0xdde2f2, 0x3a4262);
pub(crate) const DROP_TARGET: Color = color(0xeef1fa, 0x2b3143);

// Status.
pub(crate) const ON_SCREEN: Color = both(0xc93f35);
/// The same as text or an icon on chrome.
pub(crate) const ON_SCREEN_TEXT: Color = color(0xb5342b, 0xf48f88);
pub(crate) const ON_SCREEN_HOVER: Color = both(0xb5362d);
/// Amber border or dot of a request the renderer has not confirmed.
pub(crate) const SENDING: Color = both(0xd99a2b);
/// Amber text; `SENDING` is too pale to read on light chrome.
pub(crate) const WARNING: Color = color(0x8a5a0b, 0xe2b465);
pub(crate) const ERROR: Color = color(0xb33232, 0xf29189);
pub(crate) const DISCONNECTED: Color = color(0x8f3a86, 0xd99ad1);
/// Lit Black/Clear/Logo button.
pub(crate) const MASK_ON: Color = color(0xf6dfdc, 0x5c2d29);

// Canvas behind the slides of Preview and Live.
pub(crate) const CANVAS: Color = color(0xe5e6e7, 0x303338);
pub(crate) const CANVAS_BORDER: Color = color(0xd2d4d7, 0x3f4247);
/// Around the slide that is live, and around the chosen one.
pub(crate) const ON_SCREEN_BORDER: Color = color(0xc93f35, 0xe2675d);
pub(crate) const CHOSEN_BORDER: Color = color(0x536aca, 0x7f93e8);
pub(crate) const CANVAS_FOCUS: Color = color(0xc6d1f5, 0x3c4876);
pub(crate) const CANVAS_TEXT: Color = color(0x54595f, 0xb9bdc3);
/// Plain text of a slide whose picture is not drawn yet.
pub(crate) const SLIDE_TEXT: Color = both(0xf2f2f2);
pub(crate) const BLACK: Color = both(0x000000);

// Marks on a slide in the editor; the same in both palettes, like the slide.
/// `0xRRGGBBAA`: light rim that keeps a mark visible on a dark slide.
pub(crate) const MARK_RIM: Color = both(0xffffff80);
/// `0xRRGGBBAA`: outline of an element that draws nothing yet.
pub(crate) const MARK_UNSEEN: Color = both(0xffffffb0);
/// Handle that changes the form of a shape.
pub(crate) const MARK_RESHAPE: Color = both(0xffd23f);

/// The interface typeface, embedded so every platform draws the same chrome
/// (`load_fonts`). Slides keep their own faces (`sela::fonts`).
pub(crate) const FONT: &str = "Inter";

/// Hands the embedded faces to GPUI; before the first window opens.
pub(crate) fn load_fonts(cx: &gpui::App) -> gpui::Result<()> {
    cx.text_system().add_fonts(vec![
        include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf").into(),
        include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf").into(),
        include_bytes!("../../assets/fonts/inter/Inter-SemiBold.ttf").into(),
    ])
}

// Type sizes in logical pixels.
/// Dialog titles.
pub(crate) const TEXT_TITLE: f32 = 15.;
pub(crate) const TEXT_BASE: f32 = 13.;
pub(crate) const TEXT_SMALL: f32 = 12.;
pub(crate) const TEXT_CAPTION: f32 = 11.5;
pub(crate) const TEXT_TILE: f32 = 9.;

// Bar and row heights.
/// The EW-style menu row above the toolbar (File, Edit, Live, …).
pub(crate) const MENU_BAR_H: f32 = 28.;
pub(crate) const TOP_BAR_H: f32 = 40.;
pub(crate) const PANE_HEADER_H: f32 = 32.;
pub(crate) const TAB_BAR_H: f32 = 32.;
pub(crate) const STATUS_BAR_H: f32 = 30.;
pub(crate) const PANE_FOOTER_H: f32 = 26.;
pub(crate) const CONTROL_H: f32 = 26.;
pub(crate) const ICON: f32 = 16.;

// Spacing in logical pixels. The scale equals GPUI's 16 px-rem utilities
// (`*_1` = 4, `*_2` = 8, `*_3` = 12).
pub(crate) const SPACE_XS: f32 = 4.;
pub(crate) const SPACE_S: f32 = 8.;
pub(crate) const SPACE_M: f32 = 12.;
pub(crate) const SPACE_L: f32 = 16.;
/// Horizontal padding of pane headers, footers and message rows.
pub(crate) const PANE_PAD_X: f32 = SPACE_M;
/// Gap between sibling controls and tiles.
pub(crate) const ROW_GAP: f32 = SPACE_S;
pub(crate) const MENU_ITEM_PAD_X: f32 = SPACE_M;
/// Inset of a menu row from the popup edge.
pub(crate) const MENU_ITEM_MARGIN_X: f32 = SPACE_XS;
pub(crate) const DIALOG_PAD: f32 = SPACE_L;
pub(crate) const DIALOG_GAP: f32 = SPACE_M;

// Radii.
pub(crate) const RADIUS: f32 = 4.;
pub(crate) const RADIUS_SMALL: f32 = 3.;
/// Menus and dialogs.
pub(crate) const RADIUS_PANEL: f32 = 8.;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_tokens_match_the_rendered_chrome() {
        assert_eq!((SPACE_XS, SPACE_S, SPACE_M), (4., 8., 12.));
        assert_eq!(PANE_PAD_X, 12.);
        assert_eq!(ROW_GAP, 8.);
        assert_eq!((MENU_ITEM_PAD_X, MENU_ITEM_MARGIN_X), (12., 4.));
        assert_eq!((DIALOG_PAD, DIALOG_GAP), (16., 12.));
    }

    /// Both palettes, one after the other.
    fn palettes(check: impl Fn(&str, &dyn Fn(Color) -> u32)) {
        check("light", &|color| color.light);
        check("dark", &|color| color.dark);
    }

    #[test]
    fn states_that_mean_different_things_look_different() {
        palettes(|name, at| {
            let states = [CHROME, HOVER, PRESSED, FOCUS_BG, SELECTED_ROW, MASK_ON];
            for (i, a) in states.iter().enumerate() {
                for b in &states[i + 1..] {
                    assert_ne!(at(*a), at(*b), "{name}");
                }
            }
            assert_ne!(at(SELECTED_ROW), at(SURFACE), "{name}");
        });
    }

    #[test]
    fn a_slide_color_is_the_same_in_both_palettes() {
        let (text, slide) = (rgb(TEXT), rgb(0x123456));
        set_dark(true);
        assert_ne!(rgb(TEXT), text);
        assert_eq!(rgb(0x123456), slide);
    }

    #[test]
    fn interface_modules_hold_no_color_literals() {
        fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (n, line) in text.lines().enumerate() {
                        if line.contains("rgb(0x") || line.contains("rgba(0x") {
                            found.push(format!("{}:{}", path.display(), n + 1));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        walk(&src.join("operator"), &mut found);
        walk(&src.join("song_library"), &mut found);
        assert!(found.is_empty(), "color literals outside theme: {found:?}");
    }
}
