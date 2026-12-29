//! Sela's own toolbar icons (`assets/icons`), 16×16 outlines that take the
//! color they are drawn with. `gpui::svg().data` renders the embedded bytes
//! and caches the mask by their hash (zed a846890
//! `crates/gpui/src/elements/svg.rs`), so no asset source is needed.

use super::theme::ICON;
use gpui::{Styled, Svg, px, rgb, svg};

macro_rules! icons {
    ($($name:ident $file:literal)*) => {
        $(pub(crate) const $name: &[u8] =
            include_bytes!(concat!("../../assets/icons/", $file, ".svg"));)*
    };
}

icons! {
    NEW "new"
    OPEN "open"
    SAVE "save"
    WEB "web"
    REMOTE "remote"
    ASSISTANT "assistant"
    GO_LIVE "go-live"
    ALERTS "alerts"
    LOGO "logo"
    BLACK "black"
    CLEAR "clear"
    CHEVRON_DOWN "chevron-down"
    CHEVRON_UP "chevron-up"
    CHEVRON_RIGHT "chevron-right"
    SONGS "songs"
    COLLECTION "collection"
    PLAY "play"
    PAUSE "pause"
    STOP "stop"
    RESTART "restart"
    SPEAKER "speaker"
    SPEAKER_OFF "speaker-off"
    VIEW "view"
    MORE "more"
    SCRIPTURE "scripture"
}

pub(crate) fn icon(data: &'static [u8], color: u32) -> Svg {
    svg()
        .data(data)
        .size(px(ICON))
        .flex_shrink_0()
        .text_color(rgb(color))
}
