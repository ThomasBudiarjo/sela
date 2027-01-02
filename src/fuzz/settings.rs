//! `settings.txt` (`settings::parse`, `render`, `load`). The profile file is
//! written by Sela, but it survives crashes, disk errors, hand edits and
//! downgrades, so a damaged file must give defaults and never a panic.
use super::codecs::slide_formats;
use super::{config, corpus, mutated, within};
use crate::capitals::{Capitals, Listed};
use crate::format::{
    Join, LineEdge, LinePlace, MAX_OPACITY, Margins, Outline, Script, SlideFormat,
};
use crate::i18n::Language;
use crate::labels::{Label, Labels, OTHER};
use crate::output_fonts::{LABEL_SIZES, OutputFonts};
use crate::output_place::{self, MAX_SCREEN_MARGIN, OutputPlace};
use crate::pane_layout::{Layout, Placement};
use crate::settings::{self, MAX_RECENT, ParseError, Settings, StageSettings};
use crate::slides::CopyrightOptions;
use crate::song_order::{SongOrder, SongSort};
use proptest::prelude::*;
use std::path::PathBuf;
use std::time::Duration;

fn check(text: &str) {
    let parsed = within(Duration::from_secs(5), "settings parse", || {
        settings::parse(text)
    });
    assert_eq!(settings::parse(text), parsed, "same input, same result");
    match parsed {
        Ok(found) => {
            assert!(found.recent_schedules.len() <= MAX_RECENT);
            let mut unique = found.recent_schedules.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), found.recent_schedules.len(), "no duplicates");
            // Saving what was loaded keeps every setting: a load-save cycle
            // never changes the operator's monitor, recent files or layout.
            let rendered = settings::render(&found);
            assert_eq!(settings::parse(&rendered), Ok(found), "{rendered:?}");
        }
        Err(ParseError::Empty | ParseError::Header | ParseError::Line(_)) => {}
        Err(ParseError::Version(v)) => assert!(v == 0 || v > settings::VERSION),
    }
}

const TOKENS: &[&str] = &[
    "sela-settings 1\n",
    "sela-settings 2\n",
    "sela-settings 0\n",
    "sela-settings 4294967296\n",
    "output_monitor=",
    "output_place=-1920,0,1280,720\n",
    "screen_margins=10,20,30,40\n",
    "live_on_start=1\n",
    "stage_place=0,0,1280,720\n",
    "stage_margins=40,30,20,10\n",
    "language=",
    "id",
    "en",
    "song_sort=",
    "modified",
    "song_sort_descending=1\n",
    "song_number",
    "copyright_display=0\n",
    "copyright_first_slide=1\n",
    "license_info=",
    "font_default=",
    "font_song=01020001\n",
    "font_label=\n",
    "font_label_show=1\n",
    "font_label_size=",
    "font_words=1\n",
    "font_word_list=",
    "font_copyright=",
    "font_copyright_opacity=40\n",
    "font_song_script=super\n",
    "font_song_wrap=1\n",
    "font_song_outline=inner,miter\n",
    "font_default_opacity=",
    "CCLI License # 1",
    "stage_enabled=1\n",
    "stage_monitor=",
    "\\\\.\\DISPLAY2",
    "advance_schedule=0\n",
    "stage_clock=0\n",
    "stage_next=0\n",
    "recent=",
    "C:/s/a.selaschedule",
    "pane_ratios=",
    "2400,6200,6200",
    "resources_collapsed=",
    "window=",
    "-100,0,1280,720,max",
    "=",
    ",",
    "\n",
    "\r\n",
    "\r",
    "\t",
    "\u{85}",
    "\u{2028}",
    "\u{0}",
    "\u{7f}",
    " ",
    "\u{1f600}",
    "+1",
];

fn layouts() -> impl Strategy<Value = Layout> {
    let window = (
        -100_000i32..=100_000,
        -100_000i32..=100_000,
        1u32..=30_000,
        1u32..=30_000,
        any::<bool>(),
    )
        .prop_map(|(x, y, width, height, maximized)| Placement {
            x,
            y,
            width,
            height,
            maximized,
        });
    (
        1u16..9998,
        1u16..9999,
        any::<bool>(),
        proptest::option::of(window),
    )
        .prop_map(|(a, c, collapsed, window)| Layout {
            ratios: [a, a + 1 + (c % (9999 - a)), c],
            collapsed,
            window,
        })
}

fn labels() -> impl Strategy<Value = Labels> {
    let color = || proptest::option::of(any::<[u8; 3]>());
    let key = proptest::option::of(proptest::char::range('a', 'z'));
    let name = prop_oneof![any::<String>(), Just(OTHER.to_owned())];
    let row = (name, [color(), color()], key);
    let row = row.prop_map(|(name, colors, key)| Label { name, colors, key });
    proptest::collection::vec(row, 0..6).prop_map(|rows| match rows.is_empty() {
        true => Labels::default(),
        false => Labels::new(rows),
    })
}

/// Where the output is, its margins, and whether it starts by itself.
fn output() -> impl Strategy<Value = (Option<OutputPlace>, Margins, bool)> {
    let at = || -32768i32..=32767;
    let place = (at(), at(), 120u32..=4096, 120u32..=4096);
    let place = place.prop_map(|(x, y, width, height)| OutputPlace {
        x,
        y,
        width,
        height,
    });
    let side = || 0..=MAX_SCREEN_MARGIN;
    let margins = [side(), side(), side(), side()];
    let margins = margins.prop_map(|sides| output_place::margins(sides).unwrap());
    (proptest::option::of(place), margins, any::<bool>())
}

fn capitals() -> impl Strategy<Value = Option<Capitals>> {
    proptest::option::of(proptest::sample::select(&Capitals::ALL[..]))
}

/// A font of Options, which has no time but what only Options say. Boxed: seven of
/// them overflow the stack.
fn fonts() -> BoxedStrategy<SlideFormat> {
    let edge = (
        proptest::sample::select(&LinePlace::ALL[..]),
        proptest::sample::select(&Join::ALL[..]),
    );
    let look = (
        proptest::option::of(proptest::sample::select(&Script::ALL[..])),
        proptest::option::of(0..=MAX_OPACITY),
        proptest::option::of(any::<bool>()),
        edge,
    );
    let said = |(format, (script, opacity, wrap, (place, join))): (SlideFormat, _)| SlideFormat {
        timing: None,
        script,
        opacity,
        wrap,
        outline: format.outline.map(|outline| Outline {
            edge: LineEdge { place, join },
            ..outline
        }),
        ..format
    };
    (slide_formats(), look).prop_map(said).boxed()
}

/// Settings as the operator UI produces them: names and paths without
/// control characters (a Windows path or device name cannot contain them).
fn operator_settings() -> impl Strategy<Value = Settings> {
    (
        proptest::option::of("[^\\x00-\\x1f\\x7f-\\x9f]{1,40}"),
        prop_oneof![Just(Language::English), Just(Language::Indonesian)],
        proptest::collection::vec("[^\\x00-\\x1f\\x7f-\\x9f]{1,60}", 0..12),
        (
            proptest::sample::select(
                &[
                    SongSort::Title,
                    SongSort::Author,
                    SongSort::Copyright,
                    SongSort::Administrator,
                    SongSort::SongNumber,
                    SongSort::Modified,
                ][..],
            ),
            any::<bool>(),
        ),
        proptest::option::of(layouts()),
        (any::<bool>(), any::<bool>(), any::<String>(), fonts()).prop_map(
            |(display, first_slide_only, license, font)| CopyrightOptions {
                display,
                first_slide_only,
                // The Options field stores the cleaned line.
                license_info: CopyrightOptions::clean_license(&license),
                font,
            },
        ),
        (
            any::<bool>(),
            proptest::option::of("[^\\x00-\\x1f\\x7f-\\x9f]{1,40}"),
            any::<bool>(),
            any::<bool>(),
            output(),
        )
            .prop_map(|(enabled, monitor, clock, next, at)| StageSettings {
                enabled,
                monitor,
                place: at.0,
                margins: at.1,
                clock,
                next,
                ..StageSettings::default()
            }),
        (
            fonts(),
            fonts(),
            any::<bool>(),
            slide_formats(),
            LABEL_SIZES,
            (any::<bool>(), any::<String>(), capitals(), capitals()),
            labels(),
            output(),
            (
                fonts(),
                fonts(),
                fonts(),
                [capitals(), capitals(), capitals()],
            ),
        ),
    )
        .prop_map(
            |(
                output_monitor,
                language,
                recent,
                (sort, descending),
                layout,
                copyright,
                stage,
                (
                    mut default,
                    mut song,
                    show_label,
                    mut label,
                    label_percent,
                    (on, words, all, songs),
                    labels,
                    (output_place, screen_margins, live_on_start),
                    (mut title, mut subtitle, mut content, boxes),
                ),
            )| {
                (default.capitals, song.capitals) = (all, songs);
                label.timing = None;
                [title.capitals, subtitle.capitals, content.capitals] = boxes;
                let mut settings = Settings {
                    output_monitor,
                    output_place,
                    screen_margins,
                    live_on_start,
                    language,
                    song_order: SongOrder { sort, descending },
                    layout,
                    copyright,
                    stage,
                    labels,
                    fonts: OutputFonts {
                        default,
                        song,
                        listed: Listed {
                            on,
                            words: Listed::parse(&words),
                        },
                        show_label,
                        label,
                        label_percent,
                        title,
                        subtitle,
                        content,
                    },
                    ..Settings::default()
                };
                for path in recent.into_iter().rev() {
                    settings.remember_recent(PathBuf::from(path));
                }
                settings
            },
        )
}

fn seeds() -> Vec<Vec<u8>> {
    let mut seeds: Vec<Vec<u8>> = corpus("settings").into_iter().map(|(_, b)| b).collect();
    seeds.push(b"sela-settings 1\n".to_vec());
    seeds
}

proptest! {
    #![proptest_config(config(0x5e1a_0501, 512, "tests/fixtures/fuzz/settings.proptest-regressions"))]

    #[test]
    fn saved_settings_load_back_unchanged(settings in operator_settings()) {
        let text = settings::render(&settings);
        prop_assert_eq!(settings::parse(&text), Ok(settings));
        check(&text);
    }

    #[test]
    fn mutated_files_load_or_fall_back(bytes in mutated(seeds(), TOKENS)) {
        check(&String::from_utf8_lossy(&bytes));
    }

    #[test]
    fn any_text_loads_or_falls_back(text in any::<String>()) {
        check(&text);
        check(&format!("sela-settings 1\n{text}"));
    }

    #[test]
    fn control_characters_never_change_a_saved_value(
        settings in operator_settings(),
        control in (0u32..64).prop_map(|n| char::from_u32(if n < 32 { n } else { 0x7f + n - 32 }).unwrap()),
        name in "[a-z]{1,8}",
    ) {
        // A path or monitor name that cannot be written faithfully is left
        // out instead of being saved as a different name.
        let mut with = settings.clone();
        let odd = PathBuf::from(format!("{name}{control}{name}"));
        with.remember_recent(odd.clone());
        with.output_monitor = Some(format!("{name}{control}"));
        with.stage.monitor = Some(format!("{control}{name}"));
        let rendered = settings::render(&with);
        let loaded = settings::parse(&rendered).unwrap();
        prop_assert_eq!(&loaded.recent_schedules, &settings.recent_schedules[..settings.recent_schedules.len().min(MAX_RECENT - 1)].to_vec());
        prop_assert_eq!(loaded.output_monitor, None);
        prop_assert_eq!(loaded.stage.monitor, None);
        check(&rendered);
    }
}

#[test]
fn worst_case_files_finish_within_their_time_bound() {
    let mib = 1024 * 1024;
    for text in [
        format!("sela-settings 1\n{}", "recent=x\n".repeat(mib / 9)),
        format!("sela-settings 1\n{}", "\n".repeat(mib)),
        format!("sela-settings 1\nrecent={}\n", "x".repeat(mib)),
        format!("sela-settings 1\npane_ratios={}\n", ",".repeat(mib)),
        format!(
            "sela-settings 1\n{}",
            "pane_ratios=1,2,3\n".repeat(mib / 18)
        ),
    ] {
        check(&text);
    }
}

#[test]
fn retained_corpus_replays_cleanly() {
    for (_, bytes) in corpus("settings") {
        check(&String::from_utf8_lossy(&bytes));
    }
}
