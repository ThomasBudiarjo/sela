//! Resource library tabs under the show panes.

use super::*;

mod collection_editor;
mod collections;
mod media;
mod media_files;
mod media_grid;
mod media_items;
mod media_properties;
mod presentations;
mod scriptures;
mod song_search;
mod song_select;
mod songs;
mod themes;

pub(crate) use collections::{CollectionJob, CollectionState, bind_collection_keys};
pub(crate) use media_files::MediaFiles;
#[cfg(test)]
pub(crate) use media_grid::WANTED_PICTURES;
pub(crate) use media_grid::{MediaGrid, bind_media_keys};
pub(crate) use media_items::{MediaItems, MediaUse};
pub(crate) use media_properties::{MediaDetails, MediaJob};
pub(crate) use presentations::PresentationsTab;
pub(crate) use scriptures::{Mode as ScriptureMode, ScriptureTab, bind_scripture_keys};
pub(crate) use scriptures::{mark_verses, missing_note, parse_note, read_error, translation_label};
pub(super) use song_search::SongSearch;
pub(super) use song_select::{SONG_ROW_H, SongSelection};
use songs::search_field;
pub(super) use songs::{
    ClearSongSearch, DeleteSongRow, ExtendFirstSongRow, ExtendLastSongRow, ExtendNextSongRow,
    ExtendPreviousSongRow, FirstSongRow, LastSongRow, NextSongRow, PageDownSongRow, PageUpSongRow,
    PreviousSongRow, SEARCH_TAB_INDEX, SelectAllSongRows,
};
pub(crate) use themes::{ThemeJob, ThemeState, VERSES, theme_name};

/// Tab labels, translated at render time.
pub(crate) const TABS: [Msg; 5] = [
    Msg::TabSongs,
    Msg::TabScriptures,
    Msg::TabMedia,
    Msg::TabPresentations,
    Msg::TabThemes,
];

/// Static element ids/selectors for the tabs; ids never change with language
/// so tests and scripts can find the controls in any language.
pub(crate) const TAB_IDS: [&str; 5] = ["Songs", "Scriptures", "Media", "Presentations", "Themes"];

pub(crate) fn empty_detail(title: impl Into<SharedString>, text: &'static str) -> gpui::AnyElement {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
        .child(
            div()
                .mt_2()
                .text_size(px(TEXT_SMALL))
                .text_color(rgb(MUTED))
                .child(text),
        )
        .into_any_element()
}

impl Operator {
    /// Whether the tab at `index` of `TABS` is there.
    pub(crate) fn tab_available(&self, index: usize) -> bool {
        index != 1 || !self.settings.current.no_scripture_tab
    }

    /// The detail area of the selected resource tab, `width` wide.
    pub(crate) fn resource_detail(
        &mut self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        match self.tab {
            0 => self.song_list(cx),
            1 => self.scripture_detail(cx),
            2 => {
                let list = self.media_list(width, cx);
                self.media_drop_zone(list, cx)
            }
            3 => self.presentation_list(cx),
            _ => self.theme_list(window, cx),
        }
    }
}
