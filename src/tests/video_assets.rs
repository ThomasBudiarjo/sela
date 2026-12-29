//! video-assets: pinned videos in the schedule preflight and the Go Live
//! missing-file prompt, video Locate…, and localized file errors (M2-02,
//! M1-13). Theme snapshot backgrounds are checked like song masters. The
//! files are fingerprinted, never decoded, so no FFmpeg is needed here.
use super::video_playback::{
    MOTION, STILL, library_with_video_song, live_version, located, open_with, preview, ready,
};
use super::*;
use crate::operator::Dialog;
use sela::background::{Background, ImageRef, VideoRef};
use sela::i18n::Language;
use sela::media::backend::Availability;
use sela::media::ffmpeg::NotFound;
use sela::schedule::ItemTheme;
use sela::theme::Theme;
use sela::videos::Substitute;
use sha2::Digest;
use std::path::{Path, PathBuf};

struct Fixture {
    library: PathBuf,
    schedule: PathBuf,
    /// The original bytes of `gone.mp4`, the Motion Hymn master.
    gone: PathBuf,
    /// The original bytes of `backdrop.mp4`, the item theme's background.
    backdrop: PathBuf,
    /// The original bytes of `pinned.png`, a Themed Hymn slide.
    image: PathBuf,
}

fn pin(name: &str, original: &Path) -> VideoRef {
    let (bytes, fingerprint) = sela::videos::fingerprint(original).unwrap();
    VideoRef {
        name: name.into(),
        bytes,
        fingerprint,
    }
}

fn song(title: &str, background: Option<Background>, master: Option<Background>) -> Song {
    Song {
        title: title.into(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        variants: Vec::new(),
        sections: vec![Section {
            id: SectionId::allocate(),
            label: "Verse 1".into(),
            lyrics: "Line one".into(),
            format: Default::default(),
            background,
        }],
        master,
        looping: false,
    }
}

/// A saved schedule of "Motion Hymn" (master video `gone.mp4`) and "Themed
/// Hymn" (a slide image `pinned.png`, no master, and an item theme whose
/// background is the video `backdrop.mp4`). None of the three files is in
/// the profile; their original bytes are kept outside it.
fn missing_media(dir: &tempfile::TempDir) -> Fixture {
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let gone = elsewhere.join("gone.mp4");
    std::fs::write(&gone, b"motion clip that was moved away").unwrap();
    let backdrop = elsewhere.join("backdrop.mp4");
    std::fs::write(&backdrop, b"theme backdrop clip").unwrap();
    let image = elsewhere.join("pinned.png");
    let png_bytes = png(64, 36, [30, 110, 210, 255]);
    std::fs::write(&image, &png_bytes).unwrap();
    let library = dir.path().join("library.sqlite");
    let mut repository = Repository::open(&library).unwrap();
    let motion = repository
        .save_song(
            None,
            song(
                "Motion Hymn",
                None,
                Some(Background::video(pin("gone.mp4", &gone))),
            ),
        )
        .unwrap();
    let pinned = ImageRef {
        name: "pinned.png".into(),
        sha256: sha2::Sha256::digest(&png_bytes).into(),
    };
    let themed = repository
        .save_song(
            None,
            song("Themed Hymn", Some(Background::image(pinned)), None),
        )
        .unwrap();
    let theme = Theme {
        background: Some(Background::video(pin("backdrop.mp4", &backdrop))),
        ..Theme::new("Backdrop")
    };
    let item = |version, theme| sela::schedule_file::Item {
        source: version,
        song: repository.song(version).unwrap(),
        arrangement: None,
        theme,
        remarks: None,
    };
    let file = sela::schedule_file::ScheduleFile {
        title: "Sunday".into(),
        scripture: Vec::new(),
        items: vec![
            item(motion, None),
            item(
                themed,
                Some(ItemTheme {
                    theme,
                    explicit: true,
                }),
            ),
        ],
    };
    let schedule = dir.path().join("Sunday.selaschedule");
    std::fs::write(&schedule, sela::schedule_file::encode(&file).unwrap()).unwrap();
    Fixture {
        library,
        schedule,
        gone,
        backdrop,
        image,
    }
}

fn report_shown(o: &Operator) -> bool {
    o.dialog == Some(Dialog::Preflight)
        && o.assets
            .report
            .as_ref()
            .is_some_and(|r| !r.items.is_empty())
}

/// (title, image names, video names and problems) per reported item.
type Reported = Vec<(String, Vec<String>, Vec<(String, Substitute)>)>;

fn reported(o: &Operator) -> Reported {
    o.assets
        .report
        .iter()
        .flat_map(|report| &report.items)
        .map(|item| {
            (
                item.title.clone(),
                item.images.iter().map(|i| i.image.name.clone()).collect(),
                item.videos
                    .iter()
                    .map(|v| (v.video.name.clone(), v.problem))
                    .collect(),
            )
        })
        .collect()
}

fn opened(cx: &mut TestAppContext, fixture: &Fixture) -> (VisualTestContext, Entity<Operator>) {
    let (mut cx, operator, _) = with_library(cx, Some(fixture.library.clone()), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    open_file(&mut cx, &operator, &fixture.schedule);
    settle(&mut cx, &operator, "report", report_shown);
    cx.run_until_parked();
    (cx, operator)
}

fn locate(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    row: &'static str,
    file: &Path,
) -> (String, bool) {
    // Clear the old outcome first, with a notify, so the note row is gone
    // from the rendered frame before the click's bounds are read.
    operator.update(cx, |o, cx| {
        o.assets.note = None;
        cx.notify();
    });
    cx.run_until_parked();
    click(cx, row);
    assert!(cx.did_prompt_for_paths(), "Locate… asks for the file");
    let file = file.to_path_buf();
    cx.simulate_path_prompt_response(move |_| Some(vec![file.clone()]));
    settle(cx, operator, "locate outcome", |o| o.assets.note.is_some());
    operator.read_with(cx, |o, _| o.assets.note.clone().unwrap())
}

#[gpui::test]
fn preflight_lists_missing_videos_of_masters_and_theme_snapshots_and_locate_restores_them(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let fixture = missing_media(&dir);
    let (mut cx, operator) = opened(cx, &fixture);
    assert_eq!(
        operator.read_with(&cx, |o, _| reported(o)),
        [
            (
                "Motion Hymn".to_owned(),
                vec![],
                vec![("gone.mp4".to_owned(), Substitute::Missing)]
            ),
            (
                "Themed Hymn".to_owned(),
                vec!["pinned.png".to_owned()],
                vec![("backdrop.mp4".to_owned(), Substitute::Missing)]
            ),
        ]
    );
    // One row with its own Locate… per file: video, image, theme video.
    for n in 0..3 {
        assert!(
            cx.debug_bounds(format!("preflight-row-{n}").leak())
                .is_some()
        );
        assert!(cx.debug_bounds(format!("locate-{n}").leak()).is_some());
    }
    assert!(cx.debug_bounds("preflight-row-3").is_none());
    let videos = sela::videos::videos_dir(dir.path());

    // Another clip under the right name is refused; nothing is written.
    let wrong = dir.path().join("gone.mp4");
    std::fs::write(&wrong, b"a different clip").unwrap();
    let (note, failed) = locate(&mut cx, &operator, "locate-0", &wrong);
    assert!(failed, "{note}");
    assert!(note.contains("different video"), "{note}");
    assert!(!videos.join("gone.mp4").exists());

    // The original comes back under its pinned name and the report drops it.
    let (note, failed) = locate(&mut cx, &operator, "locate-0", &fixture.gone);
    assert_eq!((note.as_str(), failed), ("Restored gone.mp4", false));
    settle(&mut cx, &operator, "rechecked", |o| {
        reported(o).len() == 1 && reported(o)[0].0 == "Themed Hymn"
    });
    assert_eq!(
        std::fs::read(videos.join("gone.mp4")).unwrap(),
        std::fs::read(&fixture.gone).unwrap()
    );

    // The theme snapshot's video: now row 1, after the image.
    cx.run_until_parked();
    let (_, failed) = locate(&mut cx, &operator, "locate-1", &fixture.backdrop);
    assert!(!failed);
    settle(&mut cx, &operator, "theme video restored", |o| {
        reported(o)
            == [(
                "Themed Hymn".to_owned(),
                vec!["pinned.png".to_owned()],
                vec![],
            )]
    });
    assert!(videos.join("backdrop.mp4").exists());
    // No copy temporaries are left in the Videos folder.
    let hidden = std::fs::read_dir(&videos)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with('.')
        })
        .count();
    assert_eq!(hidden, 0);
    // The image row still relinks as before.
    cx.run_until_parked();
    let (_, failed) = locate(&mut cx, &operator, "locate-0", &fixture.image);
    assert!(!failed);
    settle(&mut cx, &operator, "all restored", |o| {
        o.assets.report.as_ref().is_some_and(|r| r.items.is_empty())
    });
}

/// Resets the thread's language even when an assertion fails.
struct English;

impl Drop for English {
    fn drop(&mut self) {
        sela::i18n::set_language(Language::English);
    }
}

#[gpui::test]
fn locate_refusals_reach_an_indonesian_operator_in_indonesian(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let fixture = missing_media(&dir);
    let (mut cx, operator) = opened(cx, &fixture);
    let _english = English;
    sela::i18n::set_language(Language::Indonesian);
    // Row 1 is the image: other image bytes are refused, in Indonesian.
    let wrong_image = dir.path().join("pinned.png");
    std::fs::write(&wrong_image, png(64, 36, [1, 2, 3, 255])).unwrap();
    let (note, failed) = locate(&mut cx, &operator, "locate-1", &wrong_image);
    assert!(failed);
    assert_eq!(
        note,
        "Tidak dapat memulihkan pinned.png: File yang dipilih adalah gambar lain (isinya tidak \
         cocok); tidak ada yang diubah. Pilih file aslinya"
    );
    // A file that is not an image at all is refused the same way, never
    // with Rust's English error text.
    let (note, _) = locate(
        &mut cx,
        &operator,
        "locate-1",
        &dir.path().join("absent.png"),
    );
    assert!(
        note.starts_with("Tidak dapat memulihkan pinned.png: "),
        "{note}"
    );
    assert!(
        !note.contains("The chosen") && !note.contains("not found"),
        "{note}"
    );
    // Row 0 is a video.
    let wrong_video = dir.path().join("gone.mp4");
    std::fs::write(&wrong_video, b"a different clip").unwrap();
    let (note, failed) = locate(&mut cx, &operator, "locate-0", &wrong_video);
    assert!(failed);
    assert!(note.contains("video lain"), "{note}");
    assert!(!note.contains("different"), "{note}");
}

/// Live output on, Motion Hymn's Bridge (own background: the missing
/// `gone.mp4`) previewed.
fn bridge_previewed(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
) -> (VisualTestContext, Entity<Operator>, VideoRef) {
    let (library, video) = library_with_video_song(dir);
    let (mut cx, operator) = open_with(cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "preview-slide-3");
    let gone = VideoRef {
        name: "gone.mp4".into(),
        ..video
    };
    (cx, operator, gone)
}

#[gpui::test]
fn go_live_on_a_missing_video_asks_and_cancel_keeps_the_scene(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, gone) = bridge_previewed(cx, &dir);
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "warning", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("go-live-missing").is_some());
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.assets.held_video_problems,
            [(gone.clone(), Substitute::Missing)]
        );
        assert_eq!(submitted(o), sent, "nothing was sent while asking");
        assert_eq!(live_version(o), None);
    });
    click(&mut cx, "dialog-cancel");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert_eq!(submitted(o), sent);
        assert_eq!(live_version(o), None, "the audience scene is unchanged");
        assert_eq!(
            o.live_message.as_deref(),
            Some("Go Live cancelled; the current scene is unchanged")
        );
    });
    // Asked again; going live anyway shows black with the warning.
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "warning again", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "black live", |o| {
        o.live_slide == Some(3) && live_version(o).is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(
            o.live_message.as_deref(),
            Some("Background video ‘gone’ is missing; showing black")
        );
        assert_eq!(o.live_video(), None);
    });
}

#[gpui::test]
fn without_ffmpeg_go_live_on_a_video_asks_before_showing_black(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (library, video) = library_with_video_song(&dir);
    let (mut cx, operator) = open_with(
        &mut *cx,
        library,
        Arc::new(|| Err(NotFound { tried: Vec::new() })),
    );
    settle(&mut cx, &operator, "refused", |o| {
        matches!(o.media_backend.availability, Availability::Unavailable(_))
    });
    preview(&mut cx, &operator, STILL);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "still live", |o| {
        live_version(o).is_some()
    });
    let still = operator.read_with(&cx, |o, _| live_version(o));
    preview(&mut cx, &operator, MOTION);
    click(&mut cx, "go-live");
    // The file itself is fine; it simply cannot play.
    settle(&mut cx, &operator, "warning", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| o.assets.held_video_problems.clone()),
        [(video, Substitute::Unavailable)]
    );
    click(&mut cx, "dialog-cancel");
    assert_eq!(operator.read_with(&cx, |o, _| live_version(o)), still);
}

#[gpui::test]
fn a_full_check_queue_holds_a_video_go_live_until_the_check_answers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator, gone) = bridge_previewed(cx, &dir);
    let gate = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let mut worker = sela::preflight::Worker::start_gated(
        dir.path().to_path_buf(),
        Vec::new(),
        sela::fonts::shared(),
        Some(gate.clone()),
    )
    .unwrap();
    // The thread takes one request before it stalls; two refusals around a
    // pause mean the queue is full.
    let mut refused = 0;
    for _ in 0..50 {
        if matches!(
            worker.check_videos(Vec::new()),
            Err(sela::images::Error::Busy)
        ) {
            refused += 1;
            if refused == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        } else {
            refused = 0;
        }
    }
    assert_eq!(refused, 2, "the queue filled up");
    operator.update(&mut cx, |o, _| o.assets.worker = Some(worker));
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    click(&mut cx, "go-live");
    for _ in 0..10 {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
    }
    operator.read_with(&cx, |o, _| {
        assert!(o.assets.is_held(), "the Go Live waits for its check");
        assert_eq!(o.dialog, None);
        assert_eq!(submitted(o), sent, "nothing goes black unasked");
    });
    gate.store(false, std::sync::atomic::Ordering::Release);
    settle(&mut cx, &operator, "warning", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    assert_eq!(
        operator.read_with(&cx, |o, _| o.assets.held_video_problems.clone()),
        [(gone, Substitute::Missing)]
    );
}
