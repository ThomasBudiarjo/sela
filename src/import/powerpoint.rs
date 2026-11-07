//! Slides of a PowerPoint file as images, through the installed PowerPoint
//! (M4-06). Policy and fidelity limits: docs/presentations.md.
//!
//! PowerPoint runs in a child PowerShell, hidden and with macros off. A
//! presentation is untrusted, and PowerPoint is what parses it, so Sela reads
//! only the first bytes itself. [`drive`] bounds the child: a quiet child, a
//! cancel or a report it cannot read ends it. Blocking: call it on a worker
//! thread, never on the UI thread or the live frame path.

use crate::media::process::Supervised;
use std::{
    fs::File,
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
pub const SLIDE_LIMIT: usize = 500;
/// Width of an exported slide; the height follows the slide's own shape.
pub const EXPORT_WIDTH: u32 = 1920;
/// Longest silence from the child. The first start of PowerPoint on a slow
/// machine is the longest honest wait, as one slide takes well under this.
pub const QUIET_LIMIT: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_millis(100);
const SCRIPT: &str = include_str!("powerpoint-export.ps1");
const SCRIPT_FILE: &str = "sela-export.ps1";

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
    let script = out.join(SCRIPT_FILE);
    std::fs::write(&script, SCRIPT).map_err(|error| Error::Failed(error.to_string()))?;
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
        .env("SELA_PPT_SOURCE", source)
        .env("SELA_PPT_OUT", out)
        .env("SELA_PPT_WIDTH", EXPORT_WIDTH.to_string())
        .env("SELA_PPT_SLIDE_LIMIT", SLIDE_LIMIT.to_string());
    let result = drive(command, out, QUIET_LIMIT, cancel);
    let _ = std::fs::remove_file(&script);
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
    if result.is_ok() {
        // Quitting PowerPoint takes a moment; the slides are already out.
        if child.wait_timeout(Duration::from_secs(20)).is_none() {
            child.kill_and_wait();
        }
    } else {
        child.kill_and_wait();
        end_powerpoint(powerpoint, &result);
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
/// PowerPoint the operator opened was never reported, so it is never ended.
fn end_powerpoint(started: Option<u32>, result: &Result<(), Error>) {
    let hung = matches!(result, Err(Error::TimedOut | Error::Canceled));
    if let (Some(id), true, true) = (started, hung, cfg!(windows)) {
        let _ = Command::new("taskkill")
            .args(["/PID", &id.to_string(), "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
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
        let out = dir.path().join("out");
        fs::create_dir(&out).unwrap();
        let export = export(&deck, &out, &NO_CANCEL).unwrap();
        assert_eq!(export.slides.len(), 2);
        assert!(export.slides[1].hidden);
        assert!(fs::metadata(&export.slides[0].file).unwrap().len() > 1000);
        assert!(!out.join(SCRIPT_FILE).exists());
    }
}
