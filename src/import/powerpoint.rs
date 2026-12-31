//! Slides of a PowerPoint file as images, through the installed PowerPoint
//! (M4-06). Policy and fidelity limits: docs/presentations.md.
//!
//! PowerPoint runs in a child PowerShell, hidden and with macros off. A
//! presentation is untrusted, and PowerPoint is what parses it, so Sela reads
//! only the first bytes itself. [`drive`] bounds the child: a quiet child, a
//! cancel or a report it cannot read ends it. Blocking: call it on a worker
//! thread, never on the UI thread or the live frame path.

use crate::{
    arrangement::{MAX_SECTIONS, SectionId},
    background::{Aspect, Background, Fill},
    images::{self, SLIDE_PREFIX},
    media::process::Supervised,
    scene::Extent,
    storage::{Section, Song},
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    time::{Duration, Instant},
};

pub const EXTENSIONS: [&str; 4] = ["pptx", "ppsx", "ppt", "pps"];
pub const FILE_LIMIT: u64 = 1024 * 1024 * 1024;
/// Slides a file may hold, hidden ones included.
pub const SLIDE_LIMIT: usize = 500;
/// Slides a presentation may show: it is stored as a song's sections.
pub const SHOWN_LIMIT: usize = MAX_SECTIONS;
const TITLE_LIMIT: usize = 200;
/// Width of an exported slide; the height follows the slide's own shape.
pub const EXPORT_WIDTH: u32 = 1920;
/// Longest silence from the child. The first start of PowerPoint on a slow
/// machine is the longest honest wait, as one slide takes well under this.
pub const QUIET_LIMIT: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_millis(100);
const SCRIPT: &str = include_str!("powerpoint-export.ps1");
const SCRIPT_FILE: &str = "sela-export.ps1";
const COPY_STEM: &str = "sela-presentation";
/// How long the script gets to close the deck and quit PowerPoint once it has
/// said its last word.
const EXIT_GRACE: Duration = Duration::from_secs(20);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Not on Windows, or no PowerPoint installed.
    Unavailable,
    NotAPresentation,
    PasswordProtected,
    /// PowerPoint could not open it; a protected `.ppt` lands here as well.
    CouldNotOpen,
    TooLarge,
    TooManySlides(usize),
    Empty,
    /// The child went quiet for [`QUIET_LIMIT`].
    TimedOut,
    Canceled,
    Failed(String),
}

/// One exported slide. The counts say what a still image cannot show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slide {
    pub index: usize,
    pub file: PathBuf,
    pub hidden: bool,
    pub effects: u32,
    pub media: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Export {
    /// Slide shape in PowerPoint's points.
    pub size: (u32, u32),
    pub slides: Vec<Slide>,
}

/// A presentation exported into a private folder, not yet in the profile: a
/// Cancel at the review leaves nothing behind.
#[derive(Debug)]
pub struct Prepared {
    pub title: String,
    /// The slides that will show; hidden ones are left out.
    pub slides: Vec<Slide>,
    pub hidden: usize,
    staging: tempfile::TempDir,
}

impl Prepared {
    pub fn with_effects(&self) -> usize {
        self.slides.iter().filter(|s| s.effects > 0).count()
    }

    pub fn with_media(&self) -> usize {
        self.slides.iter().filter(|s| s.media > 0).count()
    }
}

/// Exports `source` into a new private folder. `export` is [`export`] outside
/// tests. Blocking: worker threads only.
pub fn prepare(
    source: &Path,
    cancel: &AtomicBool,
    export: impl FnOnce(&Path, &Path, &AtomicBool) -> Result<Export, Error>,
) -> Result<Prepared, Error> {
    let staging = tempfile::Builder::new()
        .prefix("sela-presentation-")
        .tempdir()
        .map_err(|error| Error::Failed(error.kind().to_string()))?;
    let exported = export(source, staging.path(), cancel)?;
    let total = exported.slides.len();
    let slides: Vec<Slide> = exported.slides.into_iter().filter(|s| !s.hidden).collect();
    if slides.is_empty() {
        return Err(Error::Empty);
    }
    if slides.len() > SHOWN_LIMIT {
        return Err(Error::TooManySlides(slides.len()));
    }
    Ok(Prepared {
        title: title_of(source),
        hidden: total - slides.len(),
        slides,
        staging,
    })
}

/// The file's name without its extension, as a song title has to be.
fn title_of(source: &Path) -> String {
    let stem = source
        .file_stem()
        .map(|stem| stem.to_string_lossy().trim().to_owned())
        .unwrap_or_default();
    let mut end = stem.len().min(TITLE_LIMIT);
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    match &stem[..end] {
        "" => "Presentation".into(),
        title => title.into(),
    }
}

/// Copies the slides into the profile and makes the document to save: one
/// section per slide, its picture kept whole on a black background. Names
/// come from the content, so importing the same slides again reuses them and
/// two decks never collide. Blocking: worker threads only.
pub fn store(
    prepared: Prepared,
    profile: &Path,
    fit: Extent,
    cancel: &AtomicBool,
) -> Result<Song, Error> {
    let failed = |error: io::Error| Error::Failed(error.kind().to_string());
    let mut digest = Sha256::new();
    for slide in &prepared.slides {
        digest.update(fs::read(&slide.file).map_err(failed)?);
    }
    let digest: String = digest.finalize()[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let mut created = Vec::new();
    let sections = copy_slides(&prepared, &digest, profile, fit, cancel, &mut created);
    let sections = sections.inspect_err(|_| {
        for picture in &created {
            let _ = fs::remove_file(picture);
        }
    })?;
    Ok(Song {
        masters: Default::default(),
        title: prepared.title,
        authors: String::new(),
        copyright: String::new(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        sections,
        variants: Vec::new(),
        master: None,
        looping: false,
    })
}

/// One section per slide. `created` collects the pictures that were not in the
/// profile before, the ones a failure may take back: a file that was already
/// there belongs to an earlier import of the same deck.
fn copy_slides(
    prepared: &Prepared,
    digest: &str,
    profile: &Path,
    fit: Extent,
    cancel: &AtomicBool,
    created: &mut Vec<PathBuf>,
) -> Result<Vec<Section>, Error> {
    let folder = images::images_dir(profile);
    let mut sections = Vec::with_capacity(prepared.slides.len());
    for (index, slide) in prepared.slides.iter().enumerate() {
        let number = index + 1;
        let name = format!("{SLIDE_PREFIX}{digest}-{number:04}.png");
        let named = prepared.staging.path().join(&name);
        fs::rename(&slide.file, &named).map_err(|error| Error::Failed(error.kind().to_string()))?;
        let fresh = !folder.join(&name).exists();
        let image =
            images::import_fitted(profile, &named, fit, cancel).map_err(|error| match error {
                images::Error::Cancelled => Error::Canceled,
                other => Error::Failed(format!("slide {number}: {other}")),
            })?;
        if fresh {
            created.push(folder.join(&image.name));
        }
        sections.push(Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: format!("Slide {number}"),
            lyrics: String::new(),
            format: Default::default(),
            background: Some(Background {
                fill: Fill::Media(Some(image.image_ref())),
                aspect: Aspect::Maintain,
            }),
        });
    }
    Ok(sections)
}

/// The two bytes-level facts about a file, before PowerPoint touches it. A
/// `.pptx` is a ZIP; one in an OLE container is an encrypted package.
pub fn check_file(path: &Path) -> Result<(), Error> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !EXTENSIONS.contains(&extension.as_str()) {
        return Err(Error::NotAPresentation);
    }
    let read = |error: io::Error| Error::Failed(error.kind().to_string());
    let mut file = File::open(path).map_err(read)?;
    if file.metadata().map_err(read)?.len() > FILE_LIMIT {
        return Err(Error::TooLarge);
    }
    let mut header = [0; 4];
    file.read_exact(&mut header)
        .map_err(|_| Error::NotAPresentation)?;
    let zip = header == *b"PK\x03\x04";
    let ole = header == [0xd0, 0xcf, 0x11, 0xe0];
    match extension.as_str() {
        "pptx" | "ppsx" if ole => Err(Error::PasswordProtected),
        "pptx" | "ppsx" if zip => Ok(()),
        "ppt" | "pps" if ole => Ok(()),
        _ => Err(Error::NotAPresentation),
    }
}

/// A line of the export script.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Report {
    Started(u32),
    Deck {
        slides: usize,
        size: (u32, u32),
    },
    Slide {
        index: usize,
        hidden: bool,
        effects: u32,
        media: u32,
    },
    Done,
    Fail(String),
}

fn parse(line: &str) -> Option<Report> {
    let mut words = line.split_whitespace();
    let word = words.next()?;
    let mut number = || words.next()?.parse::<u32>().ok();
    let report = match word {
        "started" => Report::Started(number()?),
        "deck" => Report::Deck {
            slides: number()? as usize,
            size: (number()?, number()?),
        },
        "slide" => Report::Slide {
            index: number()? as usize,
            hidden: number()? != 0,
            effects: number()?,
            media: number()?,
        },
        "done" => Report::Done,
        "fail" => Report::Fail(words.next()?.to_owned()),
        _ => return None,
    };
    Some(report)
}

fn failure(code: &str, slides: usize) -> Error {
    match code {
        "missing" => Error::Unavailable,
        "open" => Error::CouldNotOpen,
        "too-many" => Error::TooManySlides(slides),
        other => Error::Failed(format!("PowerPoint stopped ({other})")),
    }
}

/// The file a slide's report promises.
fn slide_file(dir: &Path, index: usize) -> PathBuf {
    dir.join(format!("slide-{index:04}.png"))
}

/// Exports `source` into the empty folder `out`. The script goes in `out` as
/// well, so nothing is left outside the caller's staging folder.
pub fn export(source: &Path, out: &Path, cancel: &AtomicBool) -> Result<Export, Error> {
    if !cfg!(windows) {
        return Err(Error::Unavailable);
    }
    check_file(source)?;
    let failed = |error: io::Error| Error::Failed(error.kind().to_string());
    let script = out.join(SCRIPT_FILE);
    fs::write(&script, SCRIPT).map_err(failed)?;
    // PowerPoint hands back a deck it already has open under that path, and
    // closing that one would throw away the operator's unsaved edits.
    let mut copy = out.join(COPY_STEM);
    if let Some(extension) = source.extension() {
        copy.set_extension(extension);
    }
    fs::copy(source, &copy).map_err(failed)?;
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
        ])
        .arg("-File")
        .arg(&script)
        .env("SELA_PPT_SOURCE", &copy)
        .env("SELA_PPT_OUT", out)
        .env("SELA_PPT_WIDTH", EXPORT_WIDTH.to_string())
        .env("SELA_PPT_SLIDE_LIMIT", SLIDE_LIMIT.to_string());
    let result = drive(command, out, QUIET_LIMIT, cancel);
    let _ = fs::remove_file(&script);
    let _ = fs::remove_file(&copy);
    result
}

/// Reads the child's reports until `done`, ending it on any other outcome.
fn drive(
    mut command: Command,
    out: &Path,
    quiet: Duration,
    cancel: &AtomicBool,
) -> Result<Export, Error> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = Supervised::spawn(command).map_err(|error| Error::Failed(error.to_string()))?;
    let stdout = child
        .take_stdout()
        .ok_or_else(|| Error::Failed("no output from the child".into()))?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if sender.send(line).is_err() {
                break;
            }
        }
    });
    let mut powerpoint = None;
    let mut export = Export::default();
    let mut declared = 0;
    let mut heard = Instant::now();
    let result = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err(Error::Canceled);
        }
        if heard.elapsed() > quiet {
            break Err(Error::TimedOut);
        }
        let line = match receiver.recv_timeout(POLL) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                break Err(Error::Failed("PowerPoint stopped early".into()));
            }
        };
        heard = Instant::now();
        match parse(&line) {
            // PowerShell's own notices are not reports.
            None => {}
            Some(Report::Started(id)) => powerpoint = Some(id),
            Some(Report::Deck { slides, size }) => {
                declared = slides;
                export.size = size;
                if slides == 0 {
                    break Err(Error::Empty);
                }
            }
            Some(Report::Slide {
                index,
                hidden,
                effects,
                media,
            }) => export.slides.push(Slide {
                index,
                file: slide_file(out, index),
                hidden,
                effects,
                media,
            }),
            Some(Report::Fail(code)) => break Err(failure(&code, declared)),
            Some(Report::Done) if export.slides.len() == declared && declared > 0 => {
                break Ok(());
            }
            Some(Report::Done) => {
                break Err(Error::Failed("PowerPoint skipped slides".into()));
            }
        }
    };
    // Only a child that hung or was canceled is cut short: otherwise the
    // script's cleanup is what closes the deck and quits PowerPoint.
    let hung = matches!(result, Err(Error::TimedOut | Error::Canceled));
    if hung || child.wait_timeout(quiet.min(EXIT_GRACE)).is_none() {
        child.kill_and_wait();
        end_powerpoint(powerpoint);
    }
    let missing = export
        .slides
        .iter()
        .find(|slide| !slide.file.is_file())
        .map(|slide| slide.index);
    result.and_then(|()| match missing {
        Some(index) => Err(Error::Failed(format!("slide {index} is missing"))),
        None => Ok(export),
    })
}

/// Ending the child leaves a PowerPoint it started without a client. A
/// PowerPoint the operator had open was never reported, and one they opened
/// since joins this process and has a window: neither is ever ended.
fn end_powerpoint(started: Option<u32>) {
    let Some(id) = started.filter(|_| cfg!(windows)) else {
        return;
    };
    let hidden = format!(
        "$p = Get-Process -Id {id} -ErrorAction Stop; \
         if ($p.ProcessName -ne 'POWERPNT' -or $p.MainWindowHandle -ne 0) {{ exit 1 }}"
    );
    let quiet = |command: &mut Command| {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    let is_ours = quiet(Command::new("powershell.exe").args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        &hidden,
    ]));
    if is_ours {
        quiet(Command::new("taskkill").args(["/PID", &id.to_string(), "/F"]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    static NO_CANCEL: AtomicBool = AtomicBool::new(false);

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn the_header_tells_a_package_from_a_protected_file_and_a_renamed_one() {
        let dir = tempfile::tempdir().unwrap();
        let zip = b"PK\x03\x04 rest";
        let ole = b"\xd0\xcf\x11\xe0 rest";
        let check = |name, bytes: &[u8]| check_file(&write(dir.path(), name, bytes));
        assert_eq!(check("a.pptx", zip), Ok(()));
        assert_eq!(check("b.PPSX", zip), Ok(()));
        assert_eq!(check("c.ppt", ole), Ok(()));
        assert_eq!(check("d.pptx", ole), Err(Error::PasswordProtected));
        assert_eq!(check("e.ppt", zip), Err(Error::NotAPresentation));
        assert_eq!(check("f.pptx", b"plain text"), Err(Error::NotAPresentation));
        assert_eq!(check("g.pptx", b"PK"), Err(Error::NotAPresentation));
        assert_eq!(check("h.pdf", zip), Err(Error::NotAPresentation));
        assert!(matches!(
            check_file(&dir.path().join("gone.pptx")),
            Err(Error::Failed(_))
        ));
    }

    fn png(color: u8) -> Vec<u8> {
        let mut bytes = io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(32, 18, image::Rgba([color, 0, 0, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    /// A stand-in for PowerPoint: `flags` is (hidden, effects, media) per slide.
    fn fake(
        flags: &[(bool, u32, u32)],
    ) -> impl FnOnce(&Path, &Path, &AtomicBool) -> Result<Export, Error> {
        let flags = flags.to_vec();
        move |_, out, _| {
            let slides = flags
                .iter()
                .enumerate()
                .map(|(index, &(hidden, effects, media))| {
                    let file = slide_file(out, index + 1);
                    fs::write(&file, png(index as u8)).unwrap();
                    Slide {
                        index: index + 1,
                        file,
                        hidden,
                        effects,
                        media,
                    }
                })
                .collect();
            Ok(Export {
                size: (960, 540),
                slides,
            })
        }
    }

    const FIT: Extent = Extent {
        width: 1920,
        height: 1080,
    };

    #[test]
    fn hidden_slides_are_left_out_and_counted_with_what_stills_lose() {
        let flags = [(false, 2, 0), (true, 0, 0), (false, 0, 1), (false, 0, 0)];
        let prepared = prepare(Path::new("Sunday Notices.pptx"), &NO_CANCEL, fake(&flags)).unwrap();
        assert_eq!(prepared.title, "Sunday Notices");
        assert_eq!(prepared.slides.len(), 3);
        assert_eq!(prepared.hidden, 1);
        assert_eq!(prepared.with_effects(), 1);
        assert_eq!(prepared.with_media(), 1);
    }

    #[test]
    fn a_deck_with_only_hidden_slides_or_too_many_is_refused() {
        let all_hidden = prepare(Path::new("a.pptx"), &NO_CANCEL, fake(&[(true, 0, 0)]));
        assert_eq!(all_hidden.unwrap_err(), Error::Empty);
        let many = vec![(false, 0, 0); SHOWN_LIMIT + 1];
        let error = prepare(Path::new("a.pptx"), &NO_CANCEL, fake(&many)).unwrap_err();
        assert_eq!(error, Error::TooManySlides(SHOWN_LIMIT + 1));
        // Hidden slides do not count against what can show.
        let mut fits = vec![(false, 0, 0); SHOWN_LIMIT];
        fits.push((true, 0, 0));
        assert!(prepare(Path::new("a.pptx"), &NO_CANCEL, fake(&fits)).is_ok());
    }

    #[test]
    fn a_canceled_review_leaves_no_staging_folder() {
        let prepared = prepare(Path::new("a.pptx"), &NO_CANCEL, fake(&[(false, 0, 0)])).unwrap();
        let folder = prepared.staging.path().to_path_buf();
        assert!(folder.is_dir());
        drop(prepared);
        assert!(!folder.exists());
    }

    #[test]
    fn stored_slides_become_sections_with_whole_pictures_out_of_the_image_list() {
        let profile = tempfile::tempdir().unwrap();
        let prepared = prepare(
            Path::new("Deck.pptx"),
            &NO_CANCEL,
            fake(&[(false, 0, 0), (false, 0, 0)]),
        )
        .unwrap();
        let song = store(prepared, profile.path(), FIT, &NO_CANCEL).unwrap();
        song.validate().unwrap();
        assert_eq!(song.title, "Deck");
        assert_eq!(song.sections.len(), 2);
        assert_eq!(song.sections[1].label, "Slide 2");
        assert_eq!(song.sections[0].lyrics, "");
        let background = song.sections[0].background.as_ref().unwrap();
        assert_eq!(background.aspect, Aspect::Maintain);
        let Fill::Media(Some(image)) = &background.fill else {
            panic!("{background:?}");
        };
        assert!(image.name.starts_with(SLIDE_PREFIX), "{}", image.name);
        assert!(images::list(profile.path()).unwrap().is_empty());
    }

    #[test]
    fn the_same_slides_imported_twice_share_their_files() {
        let profile = tempfile::tempdir().unwrap();
        let names = |song: Song| -> Vec<_> {
            song.sections
                .iter()
                .map(|section| format!("{:?}", section.background))
                .collect()
        };
        let once = || {
            let prepared =
                prepare(Path::new("D.pptx"), &NO_CANCEL, fake(&[(false, 0, 0)])).unwrap();
            store(prepared, profile.path(), FIT, &NO_CANCEL).unwrap()
        };
        assert_eq!(names(once()), names(once()));
        let folder = profile.path().join("Resources").join("Images");
        assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
    }

    #[test]
    fn a_cancel_during_the_copy_is_reported_as_one() {
        let profile = tempfile::tempdir().unwrap();
        let prepared = prepare(Path::new("D.pptx"), &NO_CANCEL, fake(&[(false, 0, 0)])).unwrap();
        let cancel = AtomicBool::new(true);
        let error = store(prepared, profile.path(), FIT, &cancel).unwrap_err();
        assert_eq!(error, Error::Canceled);
    }

    #[test]
    fn a_slide_the_image_rules_refuse_names_its_number() {
        let profile = tempfile::tempdir().unwrap();
        let prepared = prepare(
            Path::new("D.pptx"),
            &NO_CANCEL,
            |_: &Path, out: &Path, _: &AtomicBool| {
                let file = slide_file(out, 1);
                fs::write(&file, b"not a picture").unwrap();
                Ok(Export {
                    size: (960, 540),
                    slides: vec![Slide {
                        index: 1,
                        file,
                        hidden: false,
                        effects: 0,
                        media: 0,
                    }],
                })
            },
        )
        .unwrap();
        let error = store(prepared, profile.path(), FIT, &NO_CANCEL).unwrap_err();
        let Error::Failed(reason) = error else {
            panic!("{error:?}");
        };
        assert!(reason.starts_with("slide 1: "), "{reason}");
    }

    #[test]
    fn a_failed_copy_takes_back_the_pictures_it_added() {
        let profile = tempfile::tempdir().unwrap();
        let prepared = prepare(
            Path::new("D.pptx"),
            &NO_CANCEL,
            |_: &Path, out: &Path, _: &AtomicBool| {
                let slide = |index, bytes: &[u8]| {
                    let file = slide_file(out, index);
                    fs::write(&file, bytes).unwrap();
                    Slide {
                        index,
                        file,
                        hidden: false,
                        effects: 0,
                        media: 0,
                    }
                };
                Ok(Export {
                    size: (960, 540),
                    slides: vec![slide(1, &png(1)), slide(2, b"not a picture")],
                })
            },
        )
        .unwrap();
        assert!(store(prepared, profile.path(), FIT, &NO_CANCEL).is_err());
        let folder = images::images_dir(profile.path());
        assert_eq!(fs::read_dir(folder).unwrap().count(), 0);
    }

    #[test]
    fn a_failure_keeps_the_pictures_of_an_earlier_import() {
        let profile = tempfile::tempdir().unwrap();
        let once = || prepare(Path::new("D.pptx"), &NO_CANCEL, fake(&[(false, 0, 0)])).unwrap();
        store(once(), profile.path(), FIT, &NO_CANCEL).unwrap();
        let cancel = AtomicBool::new(true);
        assert!(store(once(), profile.path(), FIT, &cancel).is_err());
        let folder = images::images_dir(profile.path());
        assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
    }

    #[test]
    fn a_title_fits_the_song_rules() {
        assert_eq!(title_of(Path::new("  .pptx")), "Presentation");
        let long = "é".repeat(400) + ".pptx";
        assert!(title_of(Path::new(&long)).len() <= TITLE_LIMIT);
    }

    #[test]
    fn reports_parse_and_noise_does_not() {
        assert_eq!(parse("started 42"), Some(Report::Started(42)));
        assert_eq!(
            parse("deck 3 960 540"),
            Some(Report::Deck {
                slides: 3,
                size: (960, 540)
            })
        );
        assert_eq!(
            parse("slide 2 1 4 1"),
            Some(Report::Slide {
                index: 2,
                hidden: true,
                effects: 4,
                media: 1
            })
        );
        assert_eq!(parse("done"), Some(Report::Done));
        assert_eq!(parse("fail open"), Some(Report::Fail("open".into())));
        for noise in ["", "slide two", "deck 1", "WARNING: something", "fail"] {
            assert_eq!(parse(noise), None, "{noise}");
        }
    }

    fn child(test: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", &format!("import::powerpoint::tests::{test}")])
            .args(["--nocapture", "--test-threads=1"])
            .env("SELA_PPT_TEST_CHILD", "1");
        command
    }

    fn in_child() -> bool {
        std::env::var_os("SELA_PPT_TEST_CHILD").is_some()
    }

    /// The test harness leaves its own line open, so reports start a new one.
    fn report(lines: &str) {
        if in_child() {
            println!("\n{lines}");
        }
    }

    #[test]
    fn child_fails_and_cleans_up_slowly() {
        report("fail open");
        if in_child() {
            std::thread::sleep(Duration::from_secs(1));
            let done = std::env::var_os("SELA_PPT_TEST_DONE").unwrap();
            fs::write(done, "quit").unwrap();
        }
    }

    /// `fail` comes first and the script's `finally` after it, so ending the
    /// child at once would leave a hidden PowerPoint behind.
    #[test]
    fn the_script_finishes_its_cleanup_after_a_failure() {
        let dir = tempfile::tempdir().unwrap();
        let done = dir.path().join("quit");
        let mut command = child("child_fails_and_cleans_up_slowly");
        command.env("SELA_PPT_TEST_DONE", &done);
        let error = drive(command, dir.path(), Duration::from_secs(20), &NO_CANCEL).unwrap_err();
        assert_eq!(error, Error::CouldNotOpen);
        assert!(done.exists(), "the cleanup ran");
    }

    #[test]
    fn child_exports_two_slides() {
        report("started 7\ndeck 2 960 540\nslide 1 0 3 0\nslide 2 1 0 1\ndone");
    }

    #[test]
    fn child_goes_quiet() {
        report("deck 2 960 540");
        if in_child() {
            std::thread::sleep(Duration::from_secs(30));
        }
    }

    #[test]
    fn child_cannot_open() {
        report("fail open");
    }

    #[test]
    fn child_stops_without_a_word() {}

    #[test]
    fn child_skips_a_slide() {
        report("deck 2 960 540\nslide 1 0 0 0\ndone");
    }

    #[test]
    fn child_has_an_empty_deck() {
        report("deck 0 960 540");
    }

    #[test]
    fn a_full_export_is_read_with_its_warnings() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "slide-0001.png", b"png");
        write(dir.path(), "slide-0002.png", b"png");
        let export = drive(
            child("child_exports_two_slides"),
            dir.path(),
            Duration::from_secs(20),
            &NO_CANCEL,
        )
        .unwrap();
        assert_eq!(export.size, (960, 540));
        assert_eq!(export.slides.len(), 2);
        assert_eq!(export.slides[0].effects, 3);
        assert!(export.slides[1].hidden);
        assert_eq!(export.slides[1].media, 1);
    }

    #[test]
    fn a_reported_slide_without_its_file_fails_the_export() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "slide-0001.png", b"png");
        let error = drive(
            child("child_exports_two_slides"),
            dir.path(),
            Duration::from_secs(20),
            &NO_CANCEL,
        )
        .unwrap_err();
        assert_eq!(error, Error::Failed("slide 2 is missing".into()));
    }

    #[test]
    fn a_quiet_child_is_ended_at_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let started = Instant::now();
        let error = drive(
            child("child_goes_quiet"),
            dir.path(),
            Duration::from_secs(2),
            &NO_CANCEL,
        )
        .unwrap_err();
        assert_eq!(error, Error::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn a_cancel_ends_the_child_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(true);
        let started = Instant::now();
        let error = drive(
            child("child_goes_quiet"),
            dir.path(),
            Duration::from_secs(60),
            &cancel,
        )
        .unwrap_err();
        assert_eq!(error, Error::Canceled);
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn the_script_failures_map_to_their_errors() {
        let dir = tempfile::tempdir().unwrap();
        let run = |test| drive(child(test), dir.path(), Duration::from_secs(20), &NO_CANCEL);
        assert_eq!(run("child_cannot_open"), Err(Error::CouldNotOpen));
        assert_eq!(run("child_has_an_empty_deck"), Err(Error::Empty));
        assert!(matches!(run("child_skips_a_slide"), Err(Error::Failed(_))));
        assert!(matches!(
            run("child_stops_without_a_word"),
            Err(Error::Failed(_))
        ));
        assert_eq!(failure("missing", 0), Error::Unavailable);
        assert_eq!(failure("too-many", 600), Error::TooManySlides(600));
    }

    /// The real PowerPoint: run by hand on a host that has one
    /// (`cargo test --lib -- --ignored powerpoint`). It makes its own deck,
    /// so no Office-made file sits in the repository.
    #[test]
    #[ignore = "needs an installed PowerPoint"]
    fn the_installed_powerpoint_exports_a_deck_it_made() {
        let dir = tempfile::tempdir().unwrap();
        let deck = dir.path().join("made.pptx");
        let make = format!(
            "$a = New-Object -ComObject PowerPoint.Application; $d = $a.Presentations.Add(0); \
             $s = $d.Slides.Add(1, 1); $s.Shapes.Title.TextFrame.TextRange.Text = 'Original'; \
             $h = $d.Slides.Add(2, 2); $h.SlideShowTransition.Hidden = -1; \
             $d.SaveAs('{}'); $d.Close(); $a.Quit()",
            deck.display()
        );
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &make])
            .status()
            .unwrap();
        assert!(status.success());
        let prepared = prepare(&deck, &NO_CANCEL, export).unwrap();
        assert_eq!(prepared.slides.len(), 1);
        assert_eq!(prepared.hidden, 1);
        assert!(fs::metadata(&prepared.slides[0].file).unwrap().len() > 1000);
        assert!(!prepared.staging.path().join(SCRIPT_FILE).exists());
        let profile = tempfile::tempdir().unwrap();
        let song = store(prepared, profile.path(), FIT, &NO_CANCEL).unwrap();
        song.validate().unwrap();
        assert_eq!(song.title, "made");
    }
}
