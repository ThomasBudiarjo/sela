//! Framework-independent preparation and presentation contracts.
// Unsafe code is listed and justified in docs/security.md; new unsafe code
// needs an explicit allow and an entry there.
#![deny(unsafe_code)]
pub mod alerts;
pub mod arrangement;
pub mod arrangement_edit;
pub mod assistant;
pub mod autosave;
pub mod background;
pub mod bundle;
pub mod capitals;
pub mod clocks;
pub mod collections;
pub mod deck;
pub mod delivery;
pub mod diagnostics;
pub mod element;
pub mod fonts;
pub mod format;
#[cfg(test)]
mod fuzz;
pub mod i18n;
pub mod images;
pub mod import;
pub mod labels;
pub mod light;
pub mod look;
pub mod masks;
pub mod media;
pub mod output;
pub mod output_fonts;
pub mod output_place;
pub mod pane_layout;
pub mod playback;
pub mod preflight;
pub mod preparation;
pub mod profile;
pub mod scene;
pub mod schedule;
pub mod schedule_file;
pub mod scripture;
pub mod search;
pub mod services;
pub mod settings;
pub mod slides;
pub mod song_order;
pub mod stage;
pub mod storage;
pub mod text;
pub mod theme;
pub mod timer;
pub mod timing;
pub mod transition;
pub mod transport;
pub mod videos;
