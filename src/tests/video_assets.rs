//! video-assets: pinned videos in the schedule preflight and the Go Live
//! missing-file prompt, video Locate…, and localized file errors (M2-02,
//! M1-13). Theme snapshot backgrounds are checked like song masters. The
//! files are fingerprinted, never decoded, so no FFmpeg is needed here.
use super::video_playback::{
    MOTION, STILL, library_with_video_song, live_version, located, open_with, open_with_renderer,
    preview, ready,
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

pub(super) fn song(
    title: &str,
    background: Option<Background>,
    master: Option<Background>,
) -> Song {
    Song {
        masters: Default::default(),
        title: title.into(),
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        variants: Vec::new(),
        sections: vec![Section {
            elements: Default::default(),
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
            item(themed, Some(ItemTheme::new(theme, true))),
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

/// Slides with pictures on them (M4-01a): one of a picture that is there, one of
/// a picture that is not, and one of both a picture and a missing video behind it.
fn pictured(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
) -> (VisualTestContext, Entity<Operator>) {
    use sela::element::{Element, Frame};
    let (library, video) = library_with_video_song(dir);
    let folder = sela::images::images_dir(dir.path());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("sun.png"), png(64, 36, [30, 110, 210, 255])).unwrap();
    let sun = sela::images::image_ref(dir.path(), "sun.png").unwrap();
    let gone = ImageRef {
        name: "lost.png".into(),
        ..sun.clone()
    };
    let lost_video = VideoRef {
        name: "gone.mp4".into(),
        ..video
    };
    let mut song = song("A Pictured Hymn", None, None);
    let first = song.sections[0].clone();
    song.sections = [(&sun, None), (&gone, None), (&sun, Some(lost_video))]
        .into_iter()
        .map(|(image, behind)| {
            let frame = Frame {
                left: 0,
                top: 0,
                width: 640,
                height: 360,
            };
            let mut section = first.clone();
            section.id = SectionId::allocate();
            section.elements.list = vec![Element::picture(image.clone(), frame)];
            section.background = behind.map(Background::video);
            section
        })
        .collect();
    let mut repository = Repository::open(&library).unwrap();
    repository.save_song(None, song).unwrap();
    drop(repository);
    let (mut cx, operator) = open_with(cx, library, Arc::new(|| Ok(located())));
    settle(&mut cx, &operator, "located", ready);
    preview(&mut cx, &operator, "A Pictured Hymn");
    (cx, operator)
}

#[gpui::test]
fn go_live_checks_the_pictures_on_a_slide_and_then_its_video(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = pictured(cx, &dir);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "a slide with its picture", |o| {
        o.live_slide == Some(0) && live_version(o).is_some()
    });
    assert_eq!(operator.read_with(&cx, |o, _| o.live_message.clone()), None);

    // Preview says it before that slide goes live.
    operator.update(&mut cx, |o, cx| {
        o.slide_images.enabled = true;
        cx.notify();
    });
    assert_eq!(operator.read_with(&cx, |o, _| o.preview_warning()), None);
    click(&mut cx, "preview-slide-1");
    settle(&mut cx, &operator, "a warning in Preview", |o| {
        o.preview_warning()
            .is_some_and(|w| w.contains("‘lost.png’"))
    });
    operator.update(&mut cx, |o, _| o.slide_images.enabled = false);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the lost picture", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    operator.read_with(&cx, |o, _| {
        let problems = o.assets.held_problems.iter();
        let names: Vec<_> = problems.map(|(image, _)| image.name.as_str()).collect();
        assert_eq!(names, ["lost.png"]);
        assert_eq!(o.live_slide, Some(0), "the audience scene is unchanged");
    });
    // Anyway: the slide without it, and a note that says so.
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "live without it", |o| {
        o.live_slide == Some(1) && o.live_message.is_some()
    });
    let message = operator.read_with(&cx, |o, _| o.live_message.clone());
    assert!(message.unwrap().contains("‘lost.png’"));

    // The file is back: Preview has nothing to say any more. Without it, it has.
    operator.update(&mut cx, |o, _| o.slide_images.enabled = true);
    let folder = sela::images::images_dir(dir.path());
    let scan = |cx: &mut VisualTestContext, warns: bool| {
        operator.update(cx, |o, cx| {
            o.submit_image_job(sela::images::Job::Scan);
            cx.notify();
        });
        settle(cx, &operator, "looked at again", |o| {
            o.preview_warning().is_some() == warns
        });
    };
    std::fs::copy(folder.join("sun.png"), folder.join("lost.png")).unwrap();
    scan(&mut cx, false);
    std::fs::remove_file(folder.join("lost.png")).unwrap();
    scan(&mut cx, true);
    operator.update(&mut cx, |o, _| o.slide_images.enabled = false);

    // Its picture is fine, the video behind it is not.
    click(&mut cx, "preview-slide-2");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the lost video", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    operator.read_with(&cx, |o, _| {
        assert!(o.assets.held_problems.is_empty());
        assert_eq!(o.assets.held_video_problems[0].0.name, "gone.mp4");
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

#[gpui::test]
fn go_live_asks_about_each_lost_file_once_and_then_about_the_video(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = pictured(cx, &dir);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| {
        o.live_slide == Some(0) && live_version(o).is_some()
    });
    // The lost picture three times, and the lost video behind it.
    operator.update(&mut cx, |o, _| {
        let item = o.preview.as_mut().unwrap();
        let mut slides = item.slides.to_vec();
        slides[1].background = slides[2].background.clone();
        let lost = slides[1].elements.list[0].clone();
        slides[1].elements.list.extend([lost.clone(), lost]);
        item.slides = slides.into();
    });
    click(&mut cx, "preview-slide-1");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the picture", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.assets.held_problems.len(), 1);
        assert!(o.assets.held_video_problems.is_empty());
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "the video", |o| {
        o.dialog == Some(Dialog::GoLiveMissing) && !o.assets.held_video_problems.is_empty()
    });
    operator.read_with(&cx, |o, _| {
        assert!(o.assets.held_problems.is_empty());
        assert_eq!(o.live_slide, Some(0), "the audience scene is unchanged");
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "live anyway", |o| {
        o.live_slide == Some(1) && o.dialog.is_none()
    });
}

#[gpui::test]
fn a_picture_on_a_live_slide_is_not_deleted(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = pictured(cx, &dir);
    let delete = |cx: &mut VisualTestContext| {
        operator.update(cx, |o, _| {
            o.video.category = crate::operator::Category::Images;
            o.selected_image = Some("sun.png".into());
        });
        cx.update(|w, cx| operator.update(cx, |o, cx| o.delete_media(w, cx)));
        operator.read_with(cx, |o, _| o.dialog.clone())
    };
    click(&mut cx, "Media");
    settle(&mut cx, &operator, "listed", |o| o.images.len() == 1);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| {
        o.live_slide == Some(0) && live_version(o).is_some()
    });
    assert_eq!(delete(&mut cx), None);
    let message = operator.read_with(&cx, |o, _| o.media_message.clone());
    assert!(message.unwrap().contains("is live"));
}

/// "A Filmed Hymn": `motion.mp4` on its first slide, `gone.mp4` on the second,
/// which also has it behind it, and nothing on the third.
fn filmed(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
) -> (VisualTestContext, Entity<Operator>) {
    filmed_on(cx, dir, "apply")
}

/// `filmed` with a fake renderer in `mode`.
fn filmed_on(
    cx: &mut TestAppContext,
    dir: &tempfile::TempDir,
    mode: &'static str,
) -> (VisualTestContext, Entity<Operator>) {
    use sela::element::{Element, Frame};
    let (library, video) = library_with_video_song(dir);
    let gone = VideoRef {
        name: "gone.mp4".into(),
        ..video.clone()
    };
    let mut song = song("A Filmed Hymn", None, None);
    let first = song.sections[0].clone();
    let frame = Frame {
        left: 0,
        top: 0,
        width: 640,
        height: 360,
    };
    let slides = [
        (Some(&video), None),
        (Some(&gone), Some(gone.clone())),
        (None, None),
    ];
    song.sections = slides
        .into_iter()
        .map(|(film, behind)| {
            let mut section = first.clone();
            section.id = SectionId::allocate();
            let film = film.map(|film| Element::film(film.clone(), frame));
            section.elements.list = film.into_iter().collect();
            section.background = behind.map(Background::video);
            section
        })
        .collect();
    let mut repository = Repository::open(&library).unwrap();
    repository.save_song(None, song).unwrap();
    drop(repository);
    let (mut cx, operator) = open_with_renderer(cx, library, Arc::new(|| Ok(located())), mode);
    settle(&mut cx, &operator, "located", ready);
    preview(&mut cx, &operator, "A Filmed Hymn");
    (cx, operator)
}

#[gpui::test]
fn a_video_on_a_slide_plays_has_the_transport_and_is_not_deleted(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    click(&mut cx, "Media");
    settle(&mut cx, &operator, "listed", |o| o.video.listed.len() == 1);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "playing", |o| {
        o.live_slide == Some(0) && media_state(o) == Some(PlayState::Playing)
    });
    let live = operator.read_with(&cx, |o, _| o.live_video());
    let (video, _, repeat, _) = live.expect("Live has its controls");
    assert_eq!((video.name.as_str(), repeat), ("motion.mp4", false));
    click(&mut cx, "video-play-pause");
    settle(&mut cx, &operator, "paused", |o| {
        media_state(o) == Some(PlayState::Paused)
    });
    operator.update(&mut cx, |o, _| {
        o.video.category = crate::operator::Category::Videos;
        o.video.selected = Some("motion.mp4".into());
    });
    cx.update(|w, cx| operator.update(cx, |o, cx| o.delete_media(w, cx)));
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert!(o.media_message.as_ref().unwrap().contains("is live"));
    });
    // The next slide with none has no controls.
    click(&mut cx, "preview-slide-2");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "without a video", |o| {
        o.live_slide == Some(2) && o.live_video().is_none() && media_state(o).is_none()
    });
}

#[gpui::test]
fn a_lost_video_on_a_slide_is_asked_about_once_and_left_out(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| {
        o.live_slide == Some(0) && live_version(o).is_some()
    });
    // Preview says so before.
    operator.update(&mut cx, |o, cx| {
        o.slide_images.enabled = true;
        let item = o.preview.as_mut().unwrap();
        let mut slides = item.slides.to_vec();
        slides[2] = slides[1].clone();
        slides[2].background = None;
        item.slides = slides.into();
        cx.notify();
    });
    click(&mut cx, "preview-slide-2");
    settle(&mut cx, &operator, "a warning in Preview", |o| {
        o.preview_warning()
            .is_some_and(|w| w.contains("‘gone.mp4’"))
    });
    operator.update(&mut cx, |o, _| o.slide_images.enabled = false);
    // Behind the slide and on it: one question about the one file.
    click(&mut cx, "preview-slide-1");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the lost video", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    operator.read_with(&cx, |o, _| {
        let problems = o.assets.held_video_problems.iter();
        let names: Vec<_> = problems.map(|(video, _)| video.name.as_str()).collect();
        assert_eq!(names, ["gone.mp4"]);
        assert_eq!(o.live_slide, Some(0), "the audience scene is unchanged");
    });
    click(&mut cx, "dialog-cancel");
    click(&mut cx, "preview-slide-2");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the lost video again", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "live without it", |o| {
        o.live_slide == Some(2) && o.live_message.is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert!(o.live_message.as_ref().unwrap().contains("‘gone.mp4’"));
        assert_eq!(o.live_video(), None);
    });
}

/// Changes the slides of the previewed item as the editor would.
fn edit(
    cx: &mut VisualTestContext,
    operator: &Entity<Operator>,
    change: impl FnOnce(&mut Vec<sela::slides::Slide>),
) {
    operator.update(cx, |o, _| {
        let item = o.preview.as_mut().unwrap();
        let mut slides = item.slides.to_vec();
        change(&mut slides);
        item.slides = slides.into();
    });
}

#[gpui::test]
fn a_video_the_renderer_cannot_open_does_not_hold_back_its_slide(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    let file = sela::videos::videos_dir(dir.path()).join("damaged.mp4");
    std::fs::write(&file, b"damaged clip").unwrap();
    let damaged = sela::videos::video_ref(dir.path(), "damaged.mp4").unwrap();
    edit(&mut cx, &operator, |slides| {
        let film = &mut slides[2].elements;
        film.list = vec![sela::element::Element::film(
            damaged.clone(),
            sela::element::Frame {
                left: 0,
                top: 0,
                width: 640,
                height: 360,
            },
        )];
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live", |o| o.live_video().is_some());
    click(&mut cx, "preview-slide-2");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "live without it", |o| {
        let version = o.on_air.as_ref().map(|item| item.version);
        let shown = version.and_then(|v| sela::slides::slide_version(v, 2));
        shown.is_some() && live_version(o) == shown
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!((o.live_slide, o.dialog.clone()), (Some(2), None));
        let message = o.live_message.as_ref().expect("a message names it");
        assert!(message.contains("‘damaged.mp4’"), "{message}");
        assert_eq!(o.live_video(), None);
        assert!(o.output.as_ref().unwrap().rejected().is_none());
    });
    // One that is behind the slide is no reason to try again, and with a good
    // one on the slide too that one is not blamed.
    for (film, attempts) in [(false, 1), (true, 2)] {
        edit(&mut cx, &operator, |slides| {
            slides[1].elements = Default::default();
            if film {
                slides[1].elements = slides[0].elements.clone();
            }
            slides[1].background = Some(Background::video(damaged.clone()));
        });
        let before = operator.read_with(&cx, |o, _| o.request_generation);
        click(&mut cx, "preview-slide-1");
        click(&mut cx, "go-live");
        settle(&mut cx, &operator, "refused", |o| {
            o.request_generation == before + attempts
                && o.output.as_ref().unwrap().rejected().is_some()
        });
        for _ in 0..80 {
            operator.update(&mut cx, |o, cx| o.poll(cx));
            std::thread::sleep(Duration::from_millis(5));
        }
        operator.read_with(&cx, |o, _| {
            assert_eq!(o.request_generation, before + attempts);
            assert!(o.output.as_ref().unwrap().rejected().is_some());
            assert_eq!(o.live_message, None);
        });
    }
}

#[gpui::test]
fn a_new_surface_brings_back_a_video_refused_for_the_old_one(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed_on(cx, &dir, "reject-scene:1");
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "without it", |o| {
        o.live_message.is_some() && live_version(o).is_some()
    });
    operator.update(&mut cx, |o, _| o.resurface());
    settle(&mut cx, &operator, "with it", |o| {
        o.live_message.is_none() && o.live_video().is_some()
    });
}

#[gpui::test]
fn the_controls_are_for_the_video_that_plays(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    use sela::timing::{Advance, Timing};
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    let automatic = Some(Timing {
        advance: Advance::Automatic,
        delay: 0,
        looped: false,
    });
    edit(&mut cx, &operator, |slides| {
        // The lost video over the one that is there, then the latter beside
        // the slide, where nobody sees it.
        let there = slides[0].elements.film().cloned();
        slides[1].background = there;
        slides[1].format.timing = automatic;
        slides[0].elements.list[0].frame.left = 1950;
        slides[0].format.timing = automatic;
        slides.swap(0, 1);
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the lost video", |o| {
        o.dialog == Some(Dialog::GoLiveMissing)
    });
    click(&mut cx, "dialog-confirm");
    settle(&mut cx, &operator, "the background", |o| {
        media_state(o) == Some(PlayState::Playing)
    });
    operator.read_with(&cx, |o, _| {
        let name = o.live_video().map(|(video, ..)| video.name);
        assert_eq!(name.as_deref(), Some("motion.mp4"));
    });
    // It is not over, so the next slide does not come by itself.
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(operator.read_with(&cx, |o, _| o.live_slide), Some(0));
    // Ended, it does; and a video that is not on the slide holds nothing up.
    operator.update(&mut cx, |o, _| o.live_message = None);
    cx.update(|_, cx| {
        operator.update(cx, |o, _| {
            o.send_media(sela::playback::MediaAction::Seek(Duration::from_secs(20)))
        })
    });
    settle(&mut cx, &operator, "the slide with nothing to see", |o| {
        o.live_slide == Some(1) && live_version(o).is_some()
    });
    settle(&mut cx, &operator, "the last slide", |o| {
        o.live_slide == Some(2)
    });
}

#[gpui::test]
fn a_video_that_ended_begins_again_when_its_slide_comes_again(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "playing", |o| {
        media_state(o) == Some(PlayState::Playing)
    });
    operator.update(&mut cx, |o, _| {
        o.send_media(sela::playback::MediaAction::Seek(Duration::from_secs(20)))
    });
    settle(&mut cx, &operator, "ended", |o| {
        media_state(o) == Some(PlayState::Ended)
    });
    operator.update(&mut cx, |o, _| o.send_from_start(0));
    settle(&mut cx, &operator, "playing again", |o| {
        media_state(o) == Some(PlayState::Playing)
    });
}

#[gpui::test]
fn a_slide_chosen_while_one_goes_out_again_stays_chosen(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed_on(cx, &dir, "reject-scene:1");
    let combined = sela::settings::WindowView::Combined;
    cx.update(|w, cx| operator.update(cx, |o, cx| o.set_view(combined, w, cx)));
    operator.update(&mut cx, |o, cx| {
        o.start_go_live(false);
        cx.notify();
    });
    let end = Instant::now() + Duration::from_secs(10);
    while operator.read_with(&cx, |o, _| o.presented_footers.is_empty()) {
        assert!(Instant::now() < end, "bounded wait for the first cue");
        operator.update(&mut cx, |o, cx| o.poll(cx));
        cx.run_until_parked();
    }
    operator.update(&mut cx, |o, cx| {
        o.choose_in_preview(2);
        cx.notify();
    });
    settle(&mut cx, &operator, "without its video", |o| {
        o.live_message.is_some() && live_version(o).is_some()
    });
    cx.run_until_parked();
    let slides = operator.read_with(&cx, |o, _| (o.live_slide, o.preview_slide));
    assert_eq!(slides, (Some(0), 2));
}

/// The slides as a theme with the repeating `video` has them.
fn repeating(slides: &mut [sela::slides::Slide], video: VideoRef) {
    let frame = sela::element::Frame {
        left: 0,
        top: 0,
        width: 640,
        height: 360,
    };
    let mut film = sela::element::Element::film(video, frame);
    if let sela::background::Fill::Video { repeat, .. } = &mut film.fill.as_mut().unwrap().with.fill
    {
        *repeat = true;
    }
    for slide in slides {
        slide.background = None;
        slide.elements.list = vec![film.clone()];
    }
}

#[gpui::test]
fn a_timed_slide_does_not_wait_for_the_end_of_a_video_that_repeats(cx: &mut TestAppContext) {
    use super::video_playback::media_state;
    use sela::playback::PlayState;
    use sela::timing::{Advance, Timing};
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    let video = sela::videos::video_ref(dir.path(), "motion.mp4").unwrap();
    edit(&mut cx, &operator, |slides| {
        repeating(slides, video);
        for slide in slides {
            slide.format.timing = Some(Timing {
                advance: Advance::Automatic,
                delay: 100,
                looped: false,
            });
        }
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "the slide after it", |o| {
        o.live_slide == Some(1) && o.live_video().is_some()
    });
    // Paused, it holds the slide it is on.
    settle(&mut cx, &operator, "playing", |o| {
        media_state(o) == Some(PlayState::Playing)
    });
    operator.update(&mut cx, |o, _| {
        o.send_media(sela::playback::MediaAction::Pause)
    });
    settle(&mut cx, &operator, "paused", |o| {
        media_state(o) == Some(PlayState::Paused)
    });
    let held = operator.read_with(&cx, |o, _| o.request_generation);
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        operator.update(&mut cx, |o, cx| o.poll(cx));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(operator.read_with(&cx, |o, _| o.request_generation), held);
}

/// Two slides say that the renderer cannot open it; the third does not wait.
#[gpui::test]
fn a_video_refused_on_two_slides_is_left_out_of_the_next(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    let file = sela::videos::videos_dir(dir.path()).join("damaged.mp4");
    std::fs::write(&file, b"damaged clip").unwrap();
    let damaged = sela::videos::video_ref(dir.path(), "damaged.mp4").unwrap();
    edit(&mut cx, &operator, |slides| repeating(slides, damaged));
    let sent = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.request_generation);
    let mut attempts = Vec::new();
    for at in 0..3 {
        let before = sent(&cx);
        click(&mut cx, if at == 0 { "go-live" } else { "live-next" });
        settle(&mut cx, &operator, "live without it", |o| {
            let version = o.on_air.as_ref().map(|item| item.version);
            let shown = version.and_then(|v| sela::slides::slide_version(v, at));
            shown.is_some() && live_version(o) == shown && o.live_message.is_some()
        });
        attempts.push(sent(&cx) - before);
    }
    assert_eq!(attempts, [2, 2, 1]);
}

/// The background was at fault, and the next slide was asked for before the
/// renderer could say so.
#[gpui::test]
fn a_video_is_not_blamed_for_a_background_that_is_passed_quickly(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, operator) = filmed(cx, &dir);
    let file = sela::videos::videos_dir(dir.path()).join("damaged.mp4");
    std::fs::write(&file, b"damaged clip").unwrap();
    let damaged = sela::videos::video_ref(dir.path(), "damaged.mp4").unwrap();
    let good = sela::videos::video_ref(dir.path(), "motion.mp4").unwrap();
    edit(&mut cx, &operator, |slides| {
        repeating(slides, good);
        for slide in &mut slides[..2] {
            slide.background = Some(Background::video(damaged.clone()));
        }
    });
    let sent = |cx: &VisualTestContext| operator.read_with(cx, |o, _| o.request_generation);
    let mut before = sent(&cx);
    click(&mut cx, "go-live");
    for next in 1..3 {
        settle(&mut cx, &operator, "sent once more", |o| {
            o.request_generation == before + 2
        });
        before = sent(&cx);
        operator.update(&mut cx, |o, _| o.send(next));
    }
    settle(&mut cx, &operator, "the slide with its video", |o| {
        o.live_slide == Some(2) && o.live_video().is_some()
    });
}
