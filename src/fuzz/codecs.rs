//! Binary codecs read back from the library database and from schedule
//! files: slide formats, backgrounds and the song text payload. A schedule
//! file from another machine, or a damaged database row, reaches them with
//! arbitrary bytes.
use super::{config, corpus};
use crate::background::{Aspect, Background, Fill, ImageRef, VideoRef};
use crate::element::{
    Border, Element, Elements, Filling, Frame, Masters, Reflection, Role, Shape, SlideKind,
};
use crate::format::{
    Align, MAX_FIXED_SIZE, MAX_MARGIN, MAX_OPACITY, MAX_OUTLINE_SIZE, MAX_SHADOW_BLUR,
    MAX_SHADOW_OFFSET, Margins, Outline, Shadow, Size, SlideFormat, VAlign,
};
use crate::playback::{Clip, Level};
use crate::storage::{MAX_SONG_BYTES, Song};
use crate::theme::{self, Theme, ThemeId};
use crate::timing::{Advance, Timing};
use proptest::prelude::*;

/// Strict codecs: whatever decodes is valid and encodes to the same bytes.
fn check_format(bytes: &[u8]) {
    if let Some(format) = SlideFormat::decode(bytes) {
        assert!(format.is_valid() && !format.is_default(), "{format:?}");
        assert_eq!(format.encode(), bytes, "canonical encoding");
    }
}

fn check_masters(bytes: &[u8]) {
    if let Some(masters) = Masters::decode(bytes) {
        assert!(masters.is_valid(), "{masters:?}");
        assert_eq!(masters.encode(), bytes, "canonical encoding");
    }
}

fn check_background(bytes: &[u8]) {
    if let Some(background) = Background::decode(bytes) {
        assert!(background.is_valid(), "{background:?}");
        assert_eq!(background.encode(), bytes, "canonical encoding");
    }
}

fn check_elements(bytes: &[u8]) {
    if let Some(elements) = Elements::decode(bytes) {
        assert!(
            elements.is_valid() && !elements.is_default(),
            "{elements:?}"
        );
        assert_eq!(elements.encode(), bytes, "canonical encoding");
    }
}

fn check_theme(bytes: &[u8]) {
    if let Some(theme) = Theme::decode(bytes) {
        assert!(bytes.len() <= theme::MAX_ENCODED);
        assert!(theme.is_valid(), "{theme:?}");
        assert_eq!(theme.encode(), bytes, "canonical encoding");
    }
}

fn check_song_payload(bytes: &[u8]) {
    if let Ok(song) = Song::decode(bytes) {
        assert!(bytes.len() <= MAX_SONG_BYTES);
        assert_eq!(song.encode(), bytes, "canonical encoding");
    }
}

pub(crate) fn slide_formats() -> impl Strategy<Value = SlideFormat> {
    let rgb = any::<[u8; 3]>();
    (
        proptest::option::of("[A-Za-z][A-Za-z0-9 \u{e9}\u{8056}]{0,40}"),
        (
            proptest::option::of(any::<bool>()),
            proptest::option::of(any::<bool>()),
            proptest::option::of(any::<bool>()),
        ),
        proptest::option::of(prop_oneof![
            Just(Size::Auto),
            (1..=MAX_FIXED_SIZE).prop_map(Size::Fixed)
        ]),
        proptest::option::of(rgb),
        proptest::option::of(prop_oneof![
            Just(Align::Left),
            Just(Align::Center),
            Just(Align::Right)
        ]),
        proptest::option::of(prop_oneof![
            Just(VAlign::Top),
            Just(VAlign::Middle),
            Just(VAlign::Bottom)
        ]),
        proptest::option::of(
            (any::<bool>(), rgb, 1..=MAX_OUTLINE_SIZE, 0..=MAX_OPACITY).prop_map(
                |(enabled, color, size, opacity)| Outline {
                    enabled,
                    color,
                    size,
                    opacity,
                    edge: Default::default(),
                },
            ),
        ),
        proptest::option::of(
            (
                any::<bool>(),
                rgb,
                0u16..360,
                0..=MAX_SHADOW_OFFSET,
                0..=MAX_SHADOW_BLUR,
                0..=MAX_OPACITY,
            )
                .prop_map(|(enabled, color, angle, offset, blur, opacity)| Shadow {
                    enabled,
                    color,
                    angle,
                    offset,
                    blur,
                    opacity,
                }),
        ),
        proptest::option::of(
            (
                0..=MAX_MARGIN,
                0..=MAX_MARGIN,
                0..=MAX_MARGIN,
                0..=MAX_MARGIN,
            )
                .prop_map(|(left, right, top, bottom)| Margins {
                    left,
                    right,
                    top,
                    bottom,
                }),
        ),
        proptest::option::of(timings()),
    )
        .prop_map(
            |(
                font,
                (bold, italic, underline),
                size,
                color,
                align,
                valign,
                outline,
                shadow,
                margins,
                timing,
            )| {
                SlideFormat {
                    font: font.map(|f| f.trim_end().to_string()),
                    bold,
                    italic,
                    underline,
                    size,
                    color,
                    align,
                    valign,
                    outline,
                    shadow,
                    margins,
                    timing,
                    capitals: None,
                    script: None,
                    opacity: None,
                    wrap: None,
                }
            },
        )
}

fn timings() -> impl Strategy<Value = Timing> {
    let advance = prop_oneof![
        Just(Advance::Click),
        Just(Advance::Automatic),
        Just(Advance::Fixed)
    ];
    (advance, 0..=Timing::LONGEST, any::<bool>()).prop_map(|(advance, delay, looped)| {
        let looped = looped || advance == Advance::Click;
        Timing::new(advance, delay, looped).expect("one that loops is a timing")
    })
}

fn clips() -> impl Strategy<Value = Clip> {
    let end = proptest::option::of(Clip::SHORTEST..1_000_000);
    (0u32..1_000_000, end, 0u8..=100, any::<bool>()).prop_map(|(start, part, percent, muted)| {
        Clip {
            start,
            end: part.map(|part| start + part),
            level: Level { percent, muted },
        }
    })
}

pub(crate) fn backgrounds() -> impl Strategy<Value = Background> {
    let fill = prop_oneof![
        Just(Fill::None),
        any::<[u8; 3]>().prop_map(Fill::Color),
        Just(Fill::Media(None)),
        (
            "[a-zA-Z0-9 _()\u{e9}\u{8056}-]{1,60}",
            any::<[u8; 32]>(),
            0usize..3
        )
            .prop_map(|(stem, sha256, ext)| Fill::Media(Some(ImageRef {
                name: format!("{}.{}", stem.trim(), ["png", "jpg", "JPEG"][ext]),
                sha256,
            }))),
        // Video fills (video-playback): any length, either repeat choice.
        (
            "[a-zA-Z0-9 _()\u{e9}\u{8056}-]{1,60}",
            any::<u64>(),
            any::<[u8; 32]>(),
            0usize..4,
            any::<bool>(),
            clips()
        )
            .prop_map(
                |(stem, bytes, fingerprint, ext, repeat, clip)| Fill::Video {
                    video: VideoRef {
                        name: format!("{}.{}", stem.trim(), ["mp4", "webm", "MOV", "mkv"][ext]),
                        bytes,
                        fingerprint,
                    },
                    repeat,
                    clip,
                }
            ),
    ];
    let aspect = prop_oneof![
        Just(Aspect::Maintain),
        Just(Aspect::Stretch),
        Just(Aspect::Zoom)
    ];
    (fill, aspect)
        .prop_map(|(fill, aspect)| Background { fill, aspect })
        .prop_filter("a usable image name", Background::is_valid)
}

fn elements() -> impl Strategy<Value = Elements> {
    let percent = 0..=MAX_OPACITY;
    let color = any::<[u8; 3]>();
    let element = (
        (
            0..Shape::ALL.len(),
            percent.clone(),
            0..360u16,
            any::<[bool; 3]>(),
        ),
        (-500..2500i32, -500..1500i32, 4..2000u32, 4..2000u32),
        proptest::option::of((color, percent.clone())),
        proptest::option::of((color, 1..=100u8, percent.clone())),
        proptest::option::of((1..=100u8, 0..=100u8, percent.clone())),
        (percent, "[a-z\u{e9}\n]{0,24}", slide_formats()),
    )
        .prop_map(|(kind, frame, fill, border, reflection, rest)| {
            let (shape, adjust, rotate, [left, up, locked]) = kind;
            let (opacity, words, format) = rest;
            Element {
                role: Default::default(),
                shape: Shape::ALL[shape],
                adjust,
                frame: Frame {
                    left: frame.0,
                    top: frame.1,
                    width: frame.2,
                    height: frame.3,
                },
                rotate,
                flip: (left, up),
                fill: fill.map(|(color, opacity)| Filling {
                    with: Background::color(color),
                    opacity,
                }),
                border: border.map(|(color, size, opacity)| Border {
                    color,
                    size,
                    opacity,
                }),
                shadow: format.shadow,
                reflection: reflection.map(|(size, distance, opacity)| Reflection {
                    size,
                    distance,
                    blur: 3,
                    opacity,
                }),
                opacity,
                locked,
                words,
                format,
                themed: false,
            }
        });
    let media = backgrounds().prop_filter("a file", |b| {
        b.image_ref().is_some() || b.video_ref().is_some()
    });
    let media = proptest::option::of(media);
    let list = proptest::collection::vec(element, 1..4);
    let theme = any::<[bool; 2]>();
    // Which of the slide's elements has each role, if any.
    let kind = (
        proptest::option::of(proptest::sample::select(SlideKind::ALL.to_vec())),
        proptest::option::of(proptest::sample::subsequence(Role::ALL.to_vec(), 1..4)),
    );
    let all = (list, media, any::<u8>(), theme, kind);
    all.prop_map(
        |(mut list, media, behind, [alone, themed], (kind, roles))| {
            for (element, role) in list.iter_mut().zip(roles.into_iter().flatten()) {
                element.role = Some(role);
            }
            if let Some(with) = media {
                list[0].reflection = list[0].reflection.filter(|_| with.video_ref().is_none());
                list[0].fill = Some(Filling { with, opacity: 90 });
            }
            list[0].themed = themed;
            Elements {
                kind,
                behind: usize::from(behind) % (list.len() + 1),
                list,
                alone,
            }
        },
    )
}

/// What a theme can have of them: only a slide is of a kind.
fn plain(elements: Elements) -> Elements {
    let mut plain = elements.undressed();
    plain.kind = None;
    for element in &mut plain.list {
        element.role = None;
    }
    plain
}

/// Masters of a presentation: something on one of them, and a background.
pub(crate) fn masters() -> BoxedStrategy<Masters> {
    let kind = || proptest::sample::select(SlideKind::ALL.to_vec());
    let background = proptest::option::of(backgrounds());
    let one = proptest::option::of(kind());
    let timing = proptest::option::of((one.clone(), timings()));
    let theme = proptest::option::of(any::<[u8; 16]>());
    (one, elements().boxed(), kind(), background, timing, theme)
        .prop_map(|(master, standing, kind, background, timing, theme)| {
            let own = Masters::built_in();
            let mut elements = own.elements(master).clone();
            elements.list.extend(plain(standing).list);
            elements.boxes_in_front(None);
            let mut masters = own.with(master, elements);
            masters.of_mut(kind).background = background;
            let masters = match timing {
                Some((master, timing)) => masters.with_timing(master, Some(timing)),
                None => masters,
            };
            match theme {
                Some(id) => Masters::of_theme(&Theme {
                    id: ThemeId(id),
                    name: "N\u{e9}w".into(),
                    masters: Some(masters.into()),
                    format: SlideFormat {
                        size: (id[0] > 127).then_some(Size::Fixed(40)),
                        ..SlideFormat::default()
                    },
                    ..Theme::built_in()
                }),
                None => masters,
            }
        })
        .prop_filter("changed", |masters| masters != Masters::built_in())
        .boxed()
}

/// Themes (M1-08) as the library and schedule files store them. Boxed: with
/// their elements they are too large for the stack of a test.
pub(crate) fn themes() -> BoxedStrategy<Theme> {
    (
        any::<[u8; 16]>(),
        "[A-Za-z0-9][A-Za-z0-9 \u{e9}\u{8056}]{0,40}",
        slide_formats(),
        proptest::option::of(backgrounds()),
        any::<bool>(),
        proptest::sample::select(crate::theme::Kind::ALL.to_vec()),
        proptest::option::of(elements().boxed()),
        proptest::option::of(masters()),
    )
        .prop_map(
            |(id, name, format, background, show_copyright, kind, elements, masters)| {
                let theme = Theme {
                    id: ThemeId(id),
                    kind,
                    name: name.trim_end().to_string(),
                    format,
                    background,
                    elements: elements.map_or_else(Default::default, plain),
                    masters: None,
                    show_copyright,
                };
                match masters {
                    Some(masters) if kind == crate::theme::Kind::Presentation => {
                        let bare = Masters::built_in().clone();
                        theme.with_masters(masters.timed_as(&bare).without_theme())
                    }
                    _ => theme,
                }
            },
        )
        .prop_filter("a valid theme", Theme::is_valid)
        .boxed()
}

proptest! {
    #![proptest_config(config(0x5e1a_0301, 512, "tests/fixtures/fuzz/codecs.proptest-regressions"))]

    #[test]
    fn arbitrary_bytes_decode_strictly(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        check_format(&bytes);
        check_background(&bytes);
        check_elements(&bytes);
        check_masters(&bytes);
        check_theme(&bytes);
        check_song_payload(&bytes);
    }

    #[test]
    fn mutated_encodings_decode_strictly(
        format in slide_formats(),
        background in backgrounds(),
        elements in elements(),
        masters in masters(),
        theme in themes(),
        edits in super::edits(&["\u{0}", "\u{1}", "\u{ff}", "\u{80}"]),
    ) {
        check_format(&super::apply(format.encode(), &edits));
        check_background(&super::apply(background.encode(), &edits));
        check_elements(&super::apply(elements.encode(), &edits));
        check_masters(&super::apply(masters.encode(), &edits));
        check_theme(&super::apply(theme.encode(), &edits));
    }

    #[test]
    fn valid_values_round_trip(
        format in slide_formats(),
        background in backgrounds(),
        elements in elements(),
        masters in masters(),
        theme in themes(),
    ) {
        prop_assert_eq!(Masters::decode(&masters.encode()), Some(masters));
        prop_assert_eq!(Theme::decode(&theme.encode()), Some(theme));
        if format.is_default() {
            // The default is never stored, so it never decodes.
            prop_assert_eq!(SlideFormat::decode(&format.encode()), None);
        } else {
            prop_assert_eq!(SlideFormat::decode(&format.encode()), Some(format));
        }
        prop_assert_eq!(Background::decode(&background.encode()), Some(background));
        prop_assert_eq!(Elements::decode(&elements.encode()), Some(elements));
    }

    #[test]
    fn song_payload_framing_decodes_strictly(
        strings in proptest::collection::vec(any::<String>(), 0..12),
        edits in super::edits(&["\u{0}\u{0}\u{0}\u{0}", "\u{ff}\u{ff}\u{ff}\u{7f}"]),
    ) {
        let mut bytes = Vec::new();
        for s in &strings {
            bytes.extend_from_slice(&(s.len() as u32).to_le_bytes());
            bytes.extend_from_slice(s.as_bytes());
        }
        check_song_payload(&bytes);
        check_song_payload(&super::apply(bytes, &edits));
    }
}

#[test]
fn retained_corpus_replays_cleanly() {
    for (_, bytes) in corpus("codecs") {
        check_format(&bytes);
        check_background(&bytes);
        check_elements(&bytes);
        check_masters(&bytes);
        check_theme(&bytes);
        check_song_payload(&bytes);
    }
}
