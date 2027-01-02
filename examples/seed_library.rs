//! Creates a new song library with original fixture songs for native checks
//! (`scripts/live-output-windows.py`, `scripts/schedule-windows.py`). Refuses
//! to touch an existing file. `--second-song` adds a one-slide song;
//! `--extra-songs N` adds N one-slide songs "Study Hymn k"\n//! (`scripts/schedule-remainder-windows.py`); `--formatted-song` seeds a single-song library whose three slides
//! exercise the M1-05g2 rendering path (bold bundled face, synth italic,
//! underline, color, right/bottom alignment, Outer outline, shadow, an
//! installed family); `--background-song` seeds a single-song library whose
//! four slides exercise M1-05h backgrounds: a 4:1 profile image (red, green,
//! blue bands) with Zoom, the same image with Maintain, a missing image, and
//! the song master's color; `--metadata-songs` seeds "Metadata Hymn" (author,
//! copyright, administrator, song number) and "Plain Hymn" (none);
//! `--sort-songs` seeds five songs whose Author, Copyright, Administrator
//! and Song Number orders all differ, one with the slide label "Etsaer"
//! (`scripts/songs-browser-x11.py`); `--themes`
//! adds four library themes to the default library (M1-08,
//! `scripts/themes-x11.py`): "Evening Navy" (gold bold left text on navy with
//! margins, copyright hidden), "Low Contrast" (white on near white), "Missing
//! Face" (a family no system has) and "Wide Picture" (a 4:1 image, Stretch);
//! `--heavy-song` seeds one 100-slide song of 28-line slides
//! (`scripts/prep-windows.py`), and with `--second-song` those two songs too
//! (`scripts/go-live-order-windows.py`); `--portable-song` seeds
//! "Harbor Light" for `scripts/bundle-x11.py` (M1-13): slide 1 shows the
//! profile image `harbor.png`, slide 2 the image `lantern.png`, whose
//! original is written to `<database folder>/originals/lantern.png` but
//! not into the profile, and slide 3 names the font "Sela Missing Serif",
//! which no system has.
//! `--video-song CLIP` copies the original clip CLIP into the profile's
//! Resources/Videos as `sela-motion.<ext>` and seeds "Motion Hymn" (three
//! slides over that video as the song master, then one slide whose own
//! background names a missing video) and "Still Hymn" (one slide on the
//! master color), for `scripts/video-x11.py` (M2-02/M2-03).
use image::ImageEncoder;
use sela::{
    arrangement::{Occurrence, OccurrenceId, SectionId, Variant, VariantId},
    background::{Aspect, Background, ImageRef},
    format::{Align, Outline, Shadow, Size, SlideFormat, VAlign},
    storage::{Repository, Section, Song},
};
use sha2::Digest;

const USAGE: &str = "usage: seed_library <new-database-path> [--second-song] [--extra-songs N] [--formatted-song] [--background-song] [--heavy-song] [--vanished-schedule] [--arranged-song] [--metadata-songs] [--sort-songs] [--themes] [--portable-song] [--video-song CLIP]";

/// `scripts/themes-x11.py` samples these.
const NAVY: [u8; 3] = [20, 30, 90];
const GOLD: [u8; 3] = [255, 214, 90];

/// `scripts/live-output-windows.py` samples these.
const BANDS: [[u8; 3]; 3] = [[200, 40, 40], [40, 160, 60], [40, 60, 200]];
const MASTER: [u8; 3] = [20, 30, 90];

/// Writes the 400x100 band image into the profile beside the database.
fn backdrop(path: &std::path::Path) -> Result<ImageRef, Box<dyn std::error::Error>> {
    let images = sela::images::images_dir(path.parent().ok_or("database has no folder")?);
    std::fs::create_dir_all(&images)?;
    let (width, height) = (400u32, 100u32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..height {
        for x in 0..width {
            let band = match x {
                0..100 => 0,
                100..300 => 1,
                _ => 2,
            };
            pixels.extend(BANDS[band]);
            pixels.push(255);
        }
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        &pixels,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )?;
    let name = "sela-backdrop.png";
    let file = images.join(name);
    if file.exists() {
        return Err(format!("{} already exists", file.display()).into());
    }
    std::fs::write(file, &png)?;
    Ok(ImageRef {
        name: name.into(),
        sha256: sha2::Sha256::digest(&png).into(),
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut path = None;
    let (mut second, mut formatted, mut background, mut heavy, mut vanished, mut arranged) =
        (false, false, false, false, false, false);
    let mut metadata = false;
    let mut sort = false;
    let mut themes = false;
    let mut portable = false;
    let mut video_clip: Option<std::path::PathBuf> = None;
    let mut extra = 0usize;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg {
            flag if flag == "--second-song" => second = true,
            flag if flag == "--formatted-song" => formatted = true,
            flag if flag == "--background-song" => background = true,
            flag if flag == "--heavy-song" => heavy = true,
            flag if flag == "--extra-songs" => {
                extra = args
                    .next()
                    .and_then(|n| n.to_string_lossy().parse().ok())
                    .ok_or(USAGE)?;
            }
            flag if flag == "--vanished-schedule" => vanished = true,
            flag if flag == "--arranged-song" => arranged = true,
            flag if flag == "--metadata-songs" => metadata = true,
            flag if flag == "--sort-songs" => sort = true,
            flag if flag == "--themes" => themes = true,
            flag if flag == "--portable-song" => portable = true,
            flag if flag == "--video-song" => {
                video_clip = Some(args.next().ok_or(USAGE)?.into());
            }
            arg if path.is_none() && !arg.to_string_lossy().starts_with("--") => path = Some(arg),
            _ => return Err(USAGE.into()),
        }
    }
    let Some(path) = path else {
        return Err(USAGE.into());
    };
    let path = std::path::Path::new(&path);
    if path.exists() {
        return Err(format!("{} already exists", path.display()).into());
    }
    let mut repository = Repository::open(path).map_err(|e| format!("{e:?}"))?;
    let section = |label: &str, lyrics: &str| Section {
        elements: Default::default(),
        id: SectionId::allocate(),
        label: label.into(),
        lyrics: lyrics.into(),
        format: Default::default(),
        background: None,
    };
    let formatted_section = |label: &str, lyrics: &str, format: SlideFormat| Section {
        elements: Default::default(),
        id: SectionId::allocate(),
        label: label.into(),
        lyrics: lyrics.into(),
        format,
        background: None,
    };
    if sort {
        /// Title, authors, copyright, administrator, song number, labels.
        type Keyed = (
            &'static str,
            &'static str,
            &'static str,
            &'static str,
            &'static str,
            &'static [&'static str],
        );
        let songs: [Keyed; 5] = [
            (
                "Delta Hymn",
                "bravo writer",
                "© 2001 Zeta",
                "Northwind",
                "900",
                &["Verse 1"],
            ),
            ("Alpha Hymn", "", "", "", "", &["Verse 1"]),
            (
                "Echo Hymn",
                "Alpha Writer",
                "(c) 1999 Omega",
                "acme",
                "10",
                &["Verse 1", "Etsaer"],
            ),
            (
                "Bravo Hymn",
                "Charlie Writer",
                "© 2001 Zeta",
                "",
                "0042",
                &["Verse 1"],
            ),
            (
                "Etsaer Praise",
                "Delta Writer",
                "© 2010 Kappa",
                "Bureau",
                "77",
                &["Verse 1"],
            ),
        ];
        for (title, authors, copyright, admin, number, labels) in songs {
            let song = Song {
                masters: Default::default(),
                title: title.into(),
                authors: authors.into(),
                copyright: copyright.into(),
                license: String::new(),
                administrator: admin.into(),
                song_number: number.into(),
                variants: Vec::new(),
                sections: labels
                    .iter()
                    .map(|label| section(label, &format!("{title} original line")))
                    .collect(),
                master: None,
                looping: false,
            };
            repository
                .save_song(None, song)
                .map_err(|e| format!("{e:?}"))?;
        }
        return Ok(());
    }
    if metadata {
        // "Metadata Hymn" carries every song property; "Plain Hymn" has no
        // copyright text, so it must show no strip (VAL-SONG-002).
        let song = |title: &str, authors: &str, copyright: &str, admin: &str, number: &str| Song {
            masters: Default::default(),
            title: title.into(),
            authors: authors.into(),
            copyright: copyright.into(),
            license: String::new(),
            administrator: admin.into(),
            song_number: number.into(),
            variants: Vec::new(),
            sections: vec![
                section("Verse 1", &format!("{title} first original line")),
                section("Chorus", &format!("{title} original refrain")),
                section("Bridge", &format!("{title} last original line")),
            ],
            master: None,
            looping: false,
        };
        for (title, authors, copyright, admin, number) in [
            (
                "Metadata Hymn",
                "Quill Author",
                "Synthetic Copyright 2026",
                "Acme Administration",
                "7654321",
            ),
            ("Plain Hymn", "", "", "", ""),
        ] {
            repository
                .save_song(None, song(title, authors, copyright, admin, number))
                .map_err(|e| format!("{e:?}"))?;
        }
        return Ok(());
    }
    if heavy {
        let line = "Original heavy line of lyrics for the fitting measurement";
        let sections = (0..100)
            .map(|i| {
                section(
                    &format!("Verse {i}"),
                    &vec![format!("{line} {i}"); 28].join("\n"),
                )
            })
            .collect();
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Heavy Hymn".into(),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections,
                    master: None,
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        if !second {
            return Ok(());
        }
    }
    if arranged {
        let sections = vec![
            section("Verse 1", "Arranged verse line"),
            section("Chorus", "Arranged chorus line"),
            section("Bridge", "Arranged bridge line"),
            section(
                "Long Verse",
                &(1..=40)
                    .map(|n| format!("Overflowing line {n}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        ];
        let variant = |name: &str, order: &[usize]| Variant {
            id: VariantId(SectionId::allocate().0),
            name: name.into(),
            occurrences: order
                .iter()
                .map(|n| Occurrence {
                    id: OccurrenceId(SectionId::allocate().0),
                    section: sections[*n].id,
                })
                .collect(),
        };
        let variants = vec![
            variant("Full", &[0, 1, 2]),
            variant("Chorus Twice", &[1, 1]),
            variant("Long", &[3]),
        ];
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Arranged Hymn".into(),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants,
                    sections,
                    master: None,
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        return Ok(());
    }
    if vanished {
        let image = backdrop(path)?;
        let folder = path.parent().ok_or("database has no folder")?;
        let managed = sela::images::images_dir(folder).join(&image.name);
        std::fs::rename(&managed, folder.join("original-backdrop.png"))?;
        let version = repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Vanished Hymn".into(),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections: vec![Section {
                        background: Some(Background::image(image)),
                        ..section("Verse 1", "Verse 1 original line")
                    }],
                    master: Some(Background::color(MASTER)),
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        let song = repository.song(version).map_err(|e| format!("{e:?}"))?;
        let document = sela::schedule_file::ScheduleFile {
            title: "Sunday".into(),
            scripture: Vec::new(),
            items: vec![sela::schedule_file::Item {
                source: version,
                song,
                arrangement: None,
                theme: None,
                remarks: None,
            }],
        };
        let bytes = sela::schedule_file::encode(&document).map_err(|e| format!("{e:?}"))?;
        std::fs::write(folder.join("Sunday.selaschedule"), bytes)?;
        return Ok(());
    }
    if portable {
        let folder = path.parent().ok_or("database has no folder")?;
        let solid = |rgb: [u8; 3]| -> Result<Vec<u8>, Box<dyn std::error::Error>> {
            let (width, height) = (320u32, 180u32);
            let pixels: Vec<u8> = (0..width * height)
                .flat_map(|_| [rgb[0], rgb[1], rgb[2], 255])
                .collect();
            let mut png = Vec::new();
            image::codecs::png::PngEncoder::new(&mut png).write_image(
                &pixels,
                width,
                height,
                image::ExtendedColorType::Rgba8,
            )?;
            Ok(png)
        };
        let images = sela::images::images_dir(folder);
        std::fs::create_dir_all(&images)?;
        let harbor = solid([20, 120, 160])?;
        std::fs::write(images.join("harbor.png"), &harbor)?;
        let lantern = solid([200, 150, 30])?;
        let originals = folder.join("originals");
        std::fs::create_dir_all(&originals)?;
        std::fs::write(originals.join("lantern.png"), &lantern)?;
        let pin = |name: &str, bytes: &[u8]| {
            Some(Background::image(ImageRef {
                name: name.into(),
                sha256: sha2::Sha256::digest(bytes).into(),
            }))
        };
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Harbor Light".into(),
                    authors: "Original fixture".into(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections: vec![
                        Section {
                            background: pin("harbor.png", &harbor),
                            ..section("Verse 1", "Harbor original line")
                        },
                        Section {
                            background: pin("lantern.png", &lantern),
                            ..section("Chorus", "Lantern original line")
                        },
                        formatted_section(
                            "Bridge",
                            "Serif original line",
                            SlideFormat {
                                font: Some("Sela Missing Serif".into()),
                                ..SlideFormat::default()
                            },
                        ),
                    ],
                    master: Some(Background::color(MASTER)),
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        return Ok(());
    }
    if let Some(clip) = video_clip {
        let profile = path.parent().ok_or("database has no folder")?;
        let dir = sela::videos::videos_dir(profile);
        std::fs::create_dir_all(&dir)?;
        let ext = clip
            .extension()
            .and_then(|e| e.to_str())
            .ok_or("the clip needs an extension")?;
        let name = format!("sela-motion.{ext}");
        if dir.join(&name).exists() {
            return Err(format!("{name} already exists").into());
        }
        std::fs::copy(&clip, dir.join(&name))?;
        let video = sela::videos::video_ref(profile, &name).map_err(|e| e.to_string())?;
        let with = |label: &str, background: Option<Background>| Section {
            background,
            ..section(label, &format!("{label} motion line"))
        };
        let missing = sela::background::VideoRef {
            name: "sela-missing.mp4".into(),
            ..video.clone()
        };
        let plain = |title: &str, sections: Vec<Section>, master: Option<Background>| Song {
            masters: Default::default(),
            title: title.into(),
            authors: String::new(),
            copyright: String::new(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            variants: Vec::new(),
            sections,
            master,
            looping: false,
        };
        for song in [
            plain(
                "Motion Hymn",
                vec![
                    with("Verse 1", None),
                    with("Chorus", None),
                    with("Verse 2", None),
                    with("Bridge", Some(Background::video(missing))),
                ],
                Some(Background::video(video)),
            ),
            plain(
                "Still Hymn",
                vec![with("Verse 1", None)],
                Some(Background::color(MASTER)),
            ),
        ] {
            repository
                .save_song(None, song)
                .map_err(|e| format!("{e:?}"))?;
        }
        return Ok(());
    }
    if background {
        let image = backdrop(path)?;
        let with = |label: &str, background: Option<Background>| Section {
            background,
            ..section(label, &format!("{label} original line"))
        };
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Backdrop Hymn".into(),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections: vec![
                        with("Verse 1", Some(Background::image(image.clone()))),
                        with(
                            "Chorus",
                            Some(Background {
                                aspect: Aspect::Maintain,
                                ..Background::image(image.clone())
                            }),
                        ),
                        with(
                            "Bridge",
                            Some(Background::image(ImageRef {
                                name: "sela-missing.png".into(),
                                ..image
                            })),
                        ),
                        with("Tag", None),
                    ],
                    master: Some(Background::color(MASTER)),
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        return Ok(());
    }
    if formatted {
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Formatted Hymn".into(),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections: vec![
                        formatted_section(
                            "Verse 1",
                            "Golden bold refrain",
                            SlideFormat {
                                bold: Some(true),
                                // Fixed so Right/Bottom placement is visible:
                                // auto-fit fills the area width.
                                size: Some(Size::Fixed(120)),
                                color: Some([255, 210, 0]),
                                align: Some(Align::Right),
                                valign: Some(VAlign::Bottom),
                                outline: Some(Outline {
                                    enabled: true,
                                    color: [0, 0, 0],
                                    size: 7,
                                    opacity: 100,
                                    edge: Default::default(),
                                }),
                                shadow: Some(Shadow {
                                    enabled: true,
                                    color: [0, 0, 0],
                                    angle: 135,
                                    offset: 20,
                                    blur: 8,
                                    opacity: 70,
                                }),
                                ..Default::default()
                            },
                        ),
                        formatted_section(
                            "Chorus",
                            "Italic underlined chorus line",
                            SlideFormat {
                                italic: Some(true),
                                underline: Some(true),
                                ..Default::default()
                            },
                        ),
                        formatted_section(
                            "Bridge",
                            "Arial installed line",
                            SlideFormat {
                                font: Some("Arial".into()),
                                bold: Some(true),
                                italic: Some(true),
                                ..Default::default()
                            },
                        ),
                    ],
                    master: None,
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
        return Ok(());
    }
    repository
        .save_song(
            None,
            Song {
                masters: Default::default(),
                title: "Signal Hymn".into(),
                authors: String::new(),
                copyright: String::new(),
                license: String::new(),
                administrator: String::new(),
                song_number: String::new(),
                variants: Vec::new(),
                sections: vec![
                    section("Verse 1", "First original line\nSecond original line"),
                    section("Chorus", "Original refrain"),
                    section("Bridge", "Original bridge\nthat ends the song"),
                ],
                master: None,
                looping: false,
            },
        )
        .map_err(|e| format!("{e:?}"))?;
    if themes {
        use sela::theme::Theme;
        let image = backdrop(path)?;
        for theme in [
            Theme {
                format: SlideFormat {
                    bold: Some(true),
                    color: Some(GOLD),
                    align: Some(Align::Left),
                    margins: Some(sela::format::Margins {
                        left: 160,
                        right: 160,
                        top: 90,
                        bottom: 90,
                    }),
                    ..Default::default()
                },
                background: Some(Background::color(NAVY)),
                show_copyright: false,
                ..Theme::new("Evening Navy")
            },
            Theme {
                format: SlideFormat {
                    color: Some([255, 255, 255]),
                    ..Default::default()
                },
                background: Some(Background::color([240, 240, 236])),
                ..Theme::new("Low Contrast")
            },
            Theme {
                format: SlideFormat {
                    font: Some("Sela Missing Face".into()),
                    ..Default::default()
                },
                ..Theme::new("Missing Face")
            },
            Theme {
                background: Some(Background {
                    aspect: Aspect::Stretch,
                    ..Background::image(image)
                }),
                ..Theme::new("Wide Picture")
            },
        ] {
            repository
                .save_theme(&theme)
                .map_err(|e| format!("{e:?}"))?;
        }
    }
    if second {
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: "Quiet Canticle".into(),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections: vec![section("Verse 1", "A quiet original canticle")],
                    master: None,
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
    }
    for k in 1..=extra {
        repository
            .save_song(
                None,
                Song {
                    masters: Default::default(),
                    title: format!("Study Hymn {k}"),
                    authors: String::new(),
                    copyright: String::new(),
                    license: String::new(),
                    administrator: String::new(),
                    song_number: String::new(),
                    variants: Vec::new(),
                    sections: vec![section("Verse 1", &format!("Study original line {k}"))],
                    master: None,
                    looping: false,
                },
            )
            .map_err(|e| format!("{e:?}"))?;
    }
    Ok(())
}
