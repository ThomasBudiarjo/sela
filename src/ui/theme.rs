//! Sela design tokens for operator chrome: colors, type sizes, bar heights,
//! radii and keyboard-order bands. Neutral light chrome; the canvas behind the
//! slides is a soft gray, so the slides are the only dark areas on screen.
//! Content/output state must not share selection colors with chrome selection.
//!
//! Colors are `0xRRGGBB` for `gpui::rgb`. Slide fills and rendered text come
//! from the slide data and never from here.
#![allow(dead_code)]

// Surfaces and text.
pub(crate) const CHROME: u32 = 0xf4f4f3;
pub(crate) const SURFACE: u32 = 0xfafaf9;
pub(crate) const TEXT: u32 = 0x292c30;
pub(crate) const MUTED: u32 = 0x646971;
pub(crate) const FAINT: u32 = 0xa5a9af;
pub(crate) const INACTIVE: u32 = 0x92969c;
pub(crate) const DISABLED: u32 = 0xb0b3b8;

// Borders.
pub(crate) const BORDER: u32 = 0xdcdedc;
/// Outline of text fields and secondary buttons.
pub(crate) const FIELD_BORDER: u32 = 0xcbd0d6;
/// `0xRRGGBBAA`: selected characters.
pub(crate) const TEXT_SELECTION: u32 = 0x536aca40;
pub(crate) const FIELD: u32 = 0xffffff;
/// `0xRRGGBBAA`: the window behind a modal dialog.
pub(crate) const SCRIM: u32 = 0x1c1f2447;

// Interaction states.
pub(crate) const HOVER: u32 = 0xe8e9e7;
pub(crate) const PRESSED: u32 = 0xdedfdc;
pub(crate) const ACCENT: u32 = 0x536aca;
/// Keyboard focus fill (the focus ring is a fill, not an outline).
pub(crate) const FOCUS_BG: u32 = 0xdce3fa;
pub(crate) const FOCUS_TEXT: u32 = 0x253c91;
pub(crate) const SELECTED_ROW: u32 = 0xe3e7f3;
pub(crate) const ACCENT_HOVER: u32 = 0x465cb8;
pub(crate) const ACCENT_PRESSED: u32 = 0x3b4fa3;
/// Text and icons on an `ACCENT` or `ON_SCREEN` fill.
pub(crate) const ON_FILL: u32 = 0xffffff;
pub(crate) const SPLITTER_HOVER: u32 = 0xdde2f2;
pub(crate) const DROP_TARGET: u32 = 0xeef1fa;

// Status.
pub(crate) const ON_SCREEN: u32 = 0xc93f35;
pub(crate) const ON_SCREEN_HOVER: u32 = 0xb5362d;
/// Amber border or dot of a request the renderer has not confirmed.
pub(crate) const SENDING: u32 = 0xd99a2b;
/// Amber text; `SENDING` is too pale to read on light chrome.
pub(crate) const WARNING: u32 = 0x8a5a0b;
pub(crate) const ERROR: u32 = 0xb33232;
pub(crate) const DISCONNECTED: u32 = 0x8f3a86;
/// Lit Black/Clear/Logo button.
pub(crate) const MASK_ON: u32 = 0xf6dfdc;

// Canvas behind the slides of Preview and Live.
pub(crate) const CANVAS: u32 = 0xe5e6e7;
pub(crate) const CANVAS_BORDER: u32 = 0xd2d4d7;
pub(crate) const CANVAS_FOCUS: u32 = 0xc6d1f5;
pub(crate) const CANVAS_TEXT: u32 = 0x54595f;
/// Plain text of a slide whose picture is not drawn yet.
pub(crate) const SLIDE_TEXT: u32 = 0xf2f2f2;
pub(crate) const BLACK: u32 = 0x000000;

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
    fn pane_header_uses_chrome_fill_border_and_height() {
        assert_eq!(PANE_HEADER_H, 32.);
        assert_eq!(CHROME, 0xf4f4f3);
        assert_eq!(BORDER, 0xdcdedc);
    }

    #[test]
    fn spacing_tokens_match_the_rendered_chrome() {
        assert_eq!((SPACE_XS, SPACE_S, SPACE_M), (4., 8., 12.));
        assert_eq!(PANE_PAD_X, 12.);
        assert_eq!(ROW_GAP, 8.);
        assert_eq!((MENU_ITEM_PAD_X, MENU_ITEM_MARGIN_X), (12., 4.));
        assert_eq!((DIALOG_PAD, DIALOG_GAP), (16., 12.));
    }

    #[test]
    fn selected_row_and_focus_ring_tokens() {
        assert_eq!(SELECTED_ROW, 0xe3e7f3);
        assert_eq!(FOCUS_BG, 0xdce3fa);
        assert_ne!(SELECTED_ROW, FOCUS_BG);
        assert_ne!(SELECTED_ROW, SURFACE);
    }

    #[test]
    fn mask_button_lit_state_is_distinct_from_chrome_states() {
        assert_eq!(MASK_ON, 0xf6dfdc);
        for other in [CHROME, SURFACE, HOVER, PRESSED, FOCUS_BG, SELECTED_ROW] {
            assert_ne!(MASK_ON, other);
        }
    }

    /// WCAG AA for the text colors on every surface they are used on.
    #[test]
    fn text_colors_stay_readable_on_their_surfaces() {
        fn luminance(color: u32) -> f32 {
            let [_, r, g, b] = color.to_be_bytes().map(|c| {
                let c = f32::from(c) / 255.;
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        let contrast = |a: u32, b: u32| {
            let (a, b) = (luminance(a), luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for (text, surface) in [
            (TEXT, CANVAS),
            (CANVAS_TEXT, CANVAS),
            (MUTED, CHROME),
            (MUTED, SURFACE),
            (WARNING, CHROME),
            (ERROR, CHROME),
            (DISCONNECTED, CHROME),
            (FOCUS_TEXT, FOCUS_BG),
            (ON_FILL, ACCENT),
            (ON_FILL, ON_SCREEN),
        ] {
            let found = contrast(text, surface);
            assert!(found >= 4.5, "{text:06x} on {surface:06x}: {found:.2}");
        }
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
