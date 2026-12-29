//! Bounded local log, panic note and the support report (M5-05). Policy and
//! the redaction rules: docs/diagnostics.md.
//!
//! [`init`] starts one `sela-log` thread for the operator's profile. [`note`]
//! never blocks: a full queue drops the line and counts it, and a failed write
//! is counted, so neither disk trouble nor a flood can reach the UI thread or
//! the live frame path. Renderer children write to their own `Logs/` file
//! ([`child_log`]) and not to a pipe: a pipe would break when the operator
//! dies, and the renderer has to outlive it.
//!
//! Nothing here sends anything anywhere. [`support_text`] builds the one text
//! the operator previews and may save; the same bytes go to the file.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, SyncSender, TrySendError},
    },
};

pub const LOG_DIR: &str = "Logs";
pub const LOG_FILE: &str = "sela.log";
pub const PANIC_FILE: &str = "last-panic.txt";
/// One log file's size. Three files bound the operator log at 1.5 MiB.
pub const FILE_LIMIT: u64 = 512 * 1024;
const KEPT_FILES: usize = 3;
const QUEUE_LINES: usize = 256;
/// Longest logged line in bytes; the rest is cut.
pub const LINE_LIMIT: usize = 2048;
/// Log bytes a support report carries, newest last.
pub const TAIL_LIMIT: usize = 64 * 1024;
/// Bytes of each renderer's log a support report carries.
pub const CHILD_TAIL_LIMIT: usize = 16 * 1024;
/// Of those, the start of the log: the monitor and adapter lines, which
/// hours of timing lines would push out.
const CHILD_HEAD: usize = 2 * 1024;
const PANIC_LIMIT: usize = 32 * 1024;
/// Renderer children with a log of their own.
pub const CHILD_LOGS: [&str; 2] = ["audience", "stage"];

struct Log {
    dir: PathBuf,
    sender: SyncSender<String>,
    health: Arc<Health>,
}

#[derive(Default)]
struct Health {
    dropped: AtomicU64,
    failed: AtomicU64,
}

/// Lines lost since start: dropped at a full queue, or failed to write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LogHealth {
    pub dropped: u64,
    pub failed: u64,
}

static LOG: OnceLock<Log> = OnceLock::new();

/// Starts the log for this process, once. The folder is created on the log
/// thread, so this never touches the disk. A panic after this leaves
/// [`PANIC_FILE`] behind, whichever thread it was on.
pub fn init(profile: &Path) {
    let dir = profile.join(LOG_DIR);
    let (sender, receiver) = mpsc::sync_channel(QUEUE_LINES);
    let health = Arc::new(Health::default());
    let log = Log {
        dir: dir.clone(),
        sender,
        health: health.clone(),
    };
    if LOG.set(log).is_err() {
        return;
    }
    install_panic_note(dir.clone());
    let started = std::thread::Builder::new()
        .name("sela-log".into())
        .spawn(move || {
            let mut file = Rotating::new(dir, FILE_LIMIT);
            for line in receiver {
                if file.write_line(&line).is_err() {
                    health.failed.fetch_add(1, Ordering::Relaxed);
                }
            }
        });
    if let Err(error) = started {
        stderr_line(&format!("log thread unavailable: {error}"));
    }
}

/// One line for stderr and the log. Never blocks and never panics, unlike
/// `eprintln!`, which panics when stderr is gone.
pub fn note(line: impl AsRef<str>) {
    let line = line.as_ref();
    stderr_line(line);
    if let Some(log) = LOG.get() {
        submit(&log.sender, &log.health, stamped(line));
    }
}

/// For a renderer: a panic prints where it happened and not its message, which
/// could quote the slide's text, because stderr is a log the report carries.
pub fn quiet_panics() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let location = info.location().map(ToString::to_string);
        stderr_line(&format!(
            "panic on {} at {}",
            thread.name().unwrap_or("unnamed"),
            location.as_deref().unwrap_or("unknown")
        ));
    }));
}

/// `eprintln!` for a renderer, whose stderr may fail while it must keep
/// showing the scene (a full disk under its log file, a closed console).
pub fn stderr_line(line: &str) {
    let _ = writeln!(io::stderr(), "{line}");
}

fn submit(sender: &SyncSender<String>, health: &Health, line: String) {
    match sender.try_send(line) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            health.dropped.fetch_add(1, Ordering::Relaxed);
        }
        Err(TrySendError::Disconnected(_)) => {
            health.failed.fetch_add(1, Ordering::Relaxed);
        }
    }
}

fn stamped(line: &str) -> String {
    let flat = line.replace(['\r', '\n'], " ");
    format!(
        "{} {}",
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z"),
        cut(&flat, LINE_LIMIT)
    )
}

/// The longest prefix of `text` within `limit` bytes on a character boundary.
fn cut(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

pub fn health() -> LogHealth {
    LOG.get().map_or(LogHealth::default(), |log| LogHealth {
        dropped: log.health.dropped.load(Ordering::Relaxed),
        failed: log.health.failed.load(Ordering::Relaxed),
    })
}

/// The stderr file for a renderer child starting now. The file of its last
/// run is kept as `<name>.1.log`, since a restart follows a crash and the
/// crash is what that file explains. `None` without a log: the child then
/// inherits stderr. Blocking: call it off the UI thread, as the output
/// supervisor's launch closure runs.
pub fn child_log(name: &str) -> Option<File> {
    let dir = &LOG.get()?.dir;
    open_child_log(dir, name)
        .inspect_err(|error| note(format!("{name} log unavailable: {error}")))
        .ok()
}

/// The folder of this process's log, once it was started.
pub fn log_dir() -> Option<PathBuf> {
    LOG.get().map(|log| log.dir.clone())
}

/// Where the id of a renderer child is kept between runs, while there is a
/// log folder for it (`output::previous`).
pub fn child_pid_file(name: &str) -> Option<PathBuf> {
    LOG.get().map(|log| log.dir.join(format!("{name}.pid")))
}

fn open_child_log(dir: &Path, name: &str) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let current = dir.join(format!("{name}.log"));
    if current.exists() {
        fs::rename(&current, dir.join(format!("{name}.1.log")))?;
    }
    File::create(current)
}

/// Size-rotated log: `sela.log`, then `sela.1.log`, `sela.2.log`. A failed
/// write closes the file, so the next line tries again from a fresh open.
struct Rotating {
    dir: PathBuf,
    limit: u64,
    file: Option<File>,
    written: u64,
}

impl Rotating {
    fn new(dir: PathBuf, limit: u64) -> Self {
        Self {
            dir,
            limit,
            file: None,
            written: 0,
        }
    }

    fn write_line(&mut self, line: &str) -> io::Result<()> {
        let result = self.append(line);
        if result.is_err() {
            self.file = None;
        }
        result
    }

    fn append(&mut self, line: &str) -> io::Result<()> {
        let bytes = line.len() as u64 + 1;
        if self.file.is_none() {
            fs::create_dir_all(&self.dir)?;
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.dir.join(LOG_FILE))?;
            self.written = file.metadata()?.len();
            self.file = Some(file);
        }
        if self.written > 0 && self.written + bytes > self.limit {
            self.rotate()?;
        }
        let file = self.file.as_mut().ok_or(io::ErrorKind::NotConnected)?;
        writeln!(file, "{line}")?;
        self.written += bytes;
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file = None;
        for index in (1..KEPT_FILES).rev() {
            let from = log_file(&self.dir, index - 1);
            if from.exists() {
                fs::rename(from, log_file(&self.dir, index))?;
            }
        }
        self.file = Some(File::create(self.dir.join(LOG_FILE))?);
        self.written = 0;
        Ok(())
    }
}

/// `sela.log` for 0, then `sela.<index>.log`.
fn log_file(dir: &Path, index: usize) -> PathBuf {
    match index {
        0 => dir.join(LOG_FILE),
        index => dir.join(format!("sela.{index}.log")),
    }
}

/// The last `limit` bytes of the rotated log, oldest line first, without a
/// partial first line. Missing files are simply left out.
pub fn read_tail(dir: &Path, limit: usize) -> io::Result<String> {
    let mut parts = Vec::new();
    let mut left = limit;
    for index in 0..KEPT_FILES {
        if left == 0 {
            break;
        }
        let Some(bytes) = read_end(&log_file(dir, index), left)? else {
            continue;
        };
        left -= bytes.len();
        parts.push(bytes);
    }
    let joined: Vec<u8> = parts.into_iter().rev().flatten().collect();
    let text = String::from_utf8_lossy(&joined);
    Ok(whole_lines(&text, left == 0).to_owned())
}

/// A bounded file read for the report: its last `limit` bytes, or `None`
/// when it does not exist.
pub fn read_file_end(path: &Path, limit: usize) -> io::Result<Option<String>> {
    Ok(read_end(path, limit)?.map(|bytes| {
        let text = String::from_utf8_lossy(&bytes);
        whole_lines(&text, bytes.len() == limit).to_owned()
    }))
}

/// A renderer log within [`CHILD_TAIL_LIMIT`]: whole, or its start and end.
fn read_child_log(path: &Path) -> io::Result<Option<String>> {
    let length = match fs::metadata(path) {
        Ok(metadata) => metadata.len(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if length < CHILD_TAIL_LIMIT as u64 {
        return read_file_end(path, CHILD_TAIL_LIMIT);
    }
    let mut head = Vec::new();
    File::open(path)?
        .take(CHILD_HEAD as u64)
        .read_to_end(&mut head)?;
    let head = String::from_utf8_lossy(&head);
    let head = &head[..head.rfind('\n').map_or(0, |end| end + 1)];
    let end = read_file_end(path, CHILD_TAIL_LIMIT - CHILD_HEAD)?;
    Ok(end.map(|end| format!("{head}…\n{end}")))
}

fn whole_lines(text: &str, cut_at_start: bool) -> &str {
    match text.find('\n') {
        Some(end) if cut_at_start => &text[end + 1..],
        _ => text,
    }
}

fn read_end(path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(limit as u64)))?;
    let mut bytes = Vec::new();
    file.take(limit as u64).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

fn install_panic_note(dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let text = panic_note(
            thread.name().unwrap_or("unnamed"),
            info.location().map(ToString::to_string).as_deref(),
            &std::backtrace::Backtrace::force_capture().to_string(),
        );
        let _ = fs::create_dir_all(&dir).and_then(|()| fs::write(dir.join(PANIC_FILE), text));
        previous(info);
    }));
}

/// What a panic leaves behind. The payload is left out: a panic message can
/// quote the text being handled, and these files must never hold lyrics.
fn panic_note(thread: &str, location: Option<&str>, backtrace: &str) -> String {
    let text = format!(
        "{}\nthread: {thread}\nlocation: {}\n{backtrace}\n",
        chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z"),
        location.unwrap_or("unknown"),
    );
    cut(&text, PANIC_LIMIT).to_owned()
}

/// What must not leave this computer by default: the profile and home
/// folders, the account and computer names, and every other absolute path.
#[derive(Clone, Debug, Default)]
pub struct Redaction {
    folders: Vec<(String, &'static str)>,
    names: Vec<(String, &'static str)>,
}

const PROFILE: &str = "<profile>";
const HOME: &str = "<home>";
const PATH: &str = "<path>";
/// Shorter names would match inside ordinary words.
const MIN_NAME: usize = 3;

impl Redaction {
    /// From this process's environment.
    pub fn system(profile: Option<&Path>) -> Self {
        let var = |names: &[&str]| {
            names
                .iter()
                .find_map(std::env::var_os)
                .map(|value| value.to_string_lossy().into_owned())
        };
        let mut redaction = Self::default();
        if let Some(profile) = profile {
            redaction.folder(&profile.to_string_lossy(), PROFILE);
        }
        if let Some(home) = var(&["USERPROFILE", "HOME"]) {
            redaction.folder(&home, HOME);
        }
        if let Some(user) = var(&["USERNAME", "USER"]) {
            redaction.name(&user, "<user>");
        }
        if let Some(host) = var(&["COMPUTERNAME", "HOSTNAME"]) {
            redaction.name(&host, "<computer>");
        }
        redaction
    }

    /// Adds a folder in the spellings logs use: as is, with forward slashes
    /// and with the doubled backslashes of `{:?}`.
    pub fn folder(&mut self, folder: &str, tag: &'static str) {
        let folder = folder.trim_end_matches(['\\', '/']);
        if folder.is_empty() {
            return;
        }
        for spelling in [
            folder.to_owned(),
            folder.replace('\\', "/"),
            folder.replace('\\', "\\\\"),
        ] {
            if !self.folders.iter().any(|(known, _)| *known == spelling) {
                self.folders.push((spelling, tag));
            }
        }
        // The profile usually sits inside the home folder: longest first.
        self.folders
            .sort_by_key(|(known, _)| usize::MAX - known.len());
    }

    pub fn name(&mut self, name: &str, tag: &'static str) {
        if name.chars().count() >= MIN_NAME {
            self.names.push((name.to_owned(), tag));
        }
    }

    pub fn apply(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (folder, tag) in &self.folders {
            text = replace_ignoring_case(&text, folder, tag, Bound::Folder);
        }
        let mut lines: Vec<String> = text.split('\n').map(scrub_paths).collect();
        for (name, tag) in &self.names {
            for line in &mut lines {
                *line = replace_ignoring_case(line, name, tag, Bound::Word);
            }
        }
        lines.join("\n")
    }
}

/// What has to surround a match for it to count.
#[derive(Clone, Copy)]
enum Bound {
    /// Not inside a longer word.
    Word,
    /// The folder ends here. `C:\\Users\\Rina2` is not `C:\\Users\\Rina`: it is
    /// left for `scrub_paths`, which takes the whole path.
    Folder,
}

impl Bound {
    fn holds(self, before: Option<char>, after: Option<char>) -> bool {
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        match self {
            Self::Word => !word(before) && !word(after),
            Self::Folder => after.is_none_or(|c| "\\/\"':|)],".contains(c)),
        }
    }
}

/// ASCII-case-insensitive replacement of the matches `bound` allows.
fn replace_ignoring_case(text: &str, needle: &str, with: &str, bound: Bound) -> String {
    let (haystack, needle) = (text.to_ascii_lowercase(), needle.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = haystack[at..].find(&needle) {
        let start = at + found;
        let end = start + needle.len();
        let bounded = bound.holds(
            text[..start].chars().next_back(),
            text[end..].chars().next(),
        );
        out.push_str(&text[at..start]);
        out.push_str(if bounded { with } else { &text[start..end] });
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

/// Replaces absolute paths in one line. A path may hold spaces, so it runs to
/// a delimiter or the end of the line; losing the rest of a line is the safe
/// side of the trade. What follows a folder tag is a path as well.
fn scrub_paths(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    while at < line.len() {
        let rest = &line[at..];
        let previous = line[..at].chars().next_back();
        let tag = [PROFILE, HOME].into_iter().find(|tag| {
            rest.strip_prefix(tag)
                .is_some_and(|tail| tail.starts_with(['\\', '/']))
        });
        if let Some(tag) = tag {
            out.push_str(tag);
            out.push_str("/…");
            at += path_end(rest, previous);
        } else if starts_path(rest, previous) {
            out.push_str(PATH);
            at += path_end(rest, previous);
        } else {
            let next = rest.chars().next().map_or(1, char::len_utf8);
            out.push_str(&rest[..next]);
            at += next;
        }
    }
    out
}

fn starts_path(rest: &str, previous: Option<char>) -> bool {
    let bytes = rest.as_bytes();
    let drive = bytes.len() > 2
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
        && !previous.is_some_and(char::is_alphanumeric);
    let unc = rest.starts_with(r"\\");
    let opens = previous.is_none_or(|c| c.is_whitespace() || "\"'(=[".contains(c));
    let unix = opens
        && bytes.first() == Some(&b'/')
        && rest
            .split(|c: char| c.is_whitespace() || c == '"' || c == '\'')
            .next()
            .is_some_and(|token| token[1..].contains('/') && token.len() > 2);
    drive || unc || unix
}

/// Byte length of the path `rest` starts with. Ends at a double quote, a
/// pipe, a `: ` that starts the error text, or the single quote that closes a
/// path opened by one (`opened_by`); any other apostrophe is part of a name.
fn path_end(rest: &str, opened_by: Option<char>) -> usize {
    let mut chars = rest.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        let next = chars.peek().map(|(_, c)| *c);
        let closes_quote = c == '\'' && opened_by == Some('\'');
        if c == '"' || c == '|' || closes_quote || (c == ':' && next == Some(' ')) {
            return index;
        }
    }
    rest.len()
}

/// One renderer's state for the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputState {
    pub name: &'static str,
    pub state: String,
}

/// What the report says besides the logs. It holds no song, schedule or
/// scripture content by construction: there is no field for any.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub version: String,
    pub os: String,
    pub displays: Vec<String>,
    pub outputs: Vec<OutputState>,
    pub media: String,
    pub autosave: String,
    pub previous_run: String,
    pub log: LogHealth,
}

impl Snapshot {
    fn render(&self) -> String {
        let mut text = format!(
            "version: {}\nos: {}\nvideo and audio: {}\nautosave: {}\nprevious run: {}\n\
             log lines dropped: {}\nlog lines failed: {}\n",
            self.version,
            self.os,
            self.media,
            self.autosave,
            self.previous_run,
            self.log.dropped,
            self.log.failed,
        );
        for display in &self.displays {
            text.push_str(&format!("display: {display}\n"));
        }
        for output in &self.outputs {
            text.push_str(&format!("output {}: {}\n", output.name, output.state));
        }
        text
    }
}

/// The logs a report carries, read off the UI thread.
#[derive(Clone, Debug, Default)]
pub struct Evidence {
    pub log: String,
    pub panic: Option<String>,
    pub children: Vec<(String, String)>,
}

impl Evidence {
    /// A report needs to open even from a profile that cannot be read, so a
    /// failure becomes a line of the report.
    pub fn read(dir: &Path) -> Self {
        let unreadable = |error: io::Error| format!("(could not be read: {})", error.kind());
        let mut children = Vec::new();
        for name in CHILD_LOGS {
            for file in [format!("{name}.log"), format!("{name}.1.log")] {
                match read_child_log(&dir.join(&file)) {
                    Ok(Some(text)) => children.push((file, text)),
                    Ok(None) => {}
                    Err(error) => children.push((file, unreadable(error))),
                }
            }
        }
        Self {
            log: read_tail(dir, TAIL_LIMIT).unwrap_or_else(unreadable),
            panic: read_file_end(&dir.join(PANIC_FILE), PANIC_LIMIT)
                .unwrap_or_else(|error| Some(unreadable(error))),
            children,
        }
    }
}

/// The exact text of a support report: previewed, then saved as it is.
pub fn support_text(snapshot: &Snapshot, evidence: &Evidence, redaction: &Redaction) -> String {
    let mut text = format!("Sela support report\n\n{}", snapshot.render());
    if let Some(panic) = &evidence.panic {
        text.push_str(&format!("\n== Last panic ==\n{panic}\n"));
    }
    for (name, log) in &evidence.children {
        text.push_str(&format!("\n== {name} ==\n{log}\n"));
    }
    text.push_str(&format!("\n== Log, newest last ==\n{}\n", evidence.log));
    redaction.apply(&text)
}

/// Writes the report whole or not at all: a temporary file beside `path`,
/// synced, then renamed. A failure removes the temporary file.
pub fn save_report(path: &Path, text: &str) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".part");
    let temporary = PathBuf::from(temporary);
    let written = File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path));
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    const LYRIC: &str = "PLANTED-LYRIC amazing grace how sweet";

    fn redaction() -> Redaction {
        let mut redaction = Redaction::default();
        redaction.folder(r"C:\Users\Rina Putri\AppData\Local\sela", PROFILE);
        redaction.folder(r"C:\Users\Rina Putri", HOME);
        redaction.name("Rina Putri", "<user>");
        redaction.name("GEREJA-PC", "<computer>");
        redaction
    }

    #[test]
    fn a_line_is_cut_on_a_character_boundary_and_kept_on_one_line() {
        let long = "é".repeat(LINE_LIMIT);
        let line = stamped(&long);
        assert!(line.len() <= LINE_LIMIT + 40, "{}", line.len());
        assert!(!stamped("first\r\nsecond").contains('\n'));
    }

    #[test]
    fn a_full_queue_drops_and_counts_without_blocking() {
        let (sender, receiver) = mpsc::sync_channel(2);
        let health = Health::default();
        for _ in 0..5 {
            submit(&sender, &health, "line".into());
        }
        assert_eq!(health.dropped.load(Ordering::Relaxed), 3);
        drop(receiver);
        submit(&sender, &health, "line".into());
        assert_eq!(health.failed.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn rotation_keeps_three_files_within_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = Rotating::new(dir.path().to_path_buf(), 100);
        for index in 0..200 {
            log.write_line(&format!("line {index:04} {}", "x".repeat(20)))
                .unwrap();
        }
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap())
            .collect();
        assert_eq!(names.len(), KEPT_FILES, "{names:?}");
        for entry in names {
            assert!(entry.metadata().unwrap().len() <= 100);
        }
        let tail = read_tail(dir.path(), 10_000).unwrap();
        assert!(tail.trim_end().ends_with(&"x".repeat(20)));
        assert!(tail.contains("line 0199"), "newest line kept");
        assert!(!tail.contains("line 0000"), "oldest line rotated away");
        let order: Vec<_> = tail.lines().collect();
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{order:?}");
    }

    #[test]
    fn an_existing_log_is_appended_to_and_its_size_counted() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(LOG_FILE), "x".repeat(90) + "\n").unwrap();
        let mut log = Rotating::new(dir.path().to_path_buf(), 100);
        log.write_line("0123456789").unwrap();
        assert!(
            dir.path().join("sela.1.log").exists(),
            "rotated at the limit"
        );
    }

    #[test]
    fn a_failed_write_reports_and_a_later_line_recovers() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(LOG_DIR);
        fs::write(&dir, "a file where the folder goes").unwrap();
        let mut log = Rotating::new(dir.clone(), 100);
        assert!(log.write_line("lost").is_err());
        fs::remove_file(&dir).unwrap();
        log.write_line("kept").unwrap();
        assert_eq!(read_tail(&dir, 100).unwrap(), "kept\n");
    }

    #[test]
    fn the_tail_is_bounded_and_starts_on_a_whole_line() {
        let dir = tempfile::tempdir().unwrap();
        let lines: String = (0..100).map(|index| format!("line {index:03}\n")).collect();
        fs::write(dir.path().join(LOG_FILE), lines).unwrap();
        let tail = read_tail(dir.path(), 50).unwrap();
        assert!(tail.len() <= 50);
        assert!(tail.starts_with("line "), "{tail}");
        assert!(tail.ends_with("line 099\n"));
    }

    #[test]
    fn a_missing_log_reads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_tail(dir.path(), 100).unwrap(), "");
        let evidence = Evidence::read(&dir.path().join("never-made"));
        assert_eq!(evidence.log, "");
        assert_eq!(evidence.panic, None);
        assert!(evidence.children.is_empty());
    }

    #[test]
    fn a_child_log_keeps_the_previous_run() {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join(LOG_DIR);
        writeln!(open_child_log(&logs, "audience").unwrap(), "first run").unwrap();
        writeln!(open_child_log(&logs, "audience").unwrap(), "second run").unwrap();
        writeln!(open_child_log(&logs, "audience").unwrap(), "third run").unwrap();
        let evidence = Evidence::read(&logs);
        assert_eq!(
            evidence.children,
            [
                ("audience.log".to_owned(), "third run\n".to_owned()),
                ("audience.1.log".to_owned(), "second run\n".to_owned()),
            ]
        );
    }

    #[test]
    fn known_folders_and_names_are_replaced_in_every_spelling() {
        let redacted = redaction().apply(concat!(
            r"opened C:\Users\Rina Putri\AppData\Local\sela\library.sqlite",
            "\n",
            r#"failed: "C:\\Users\\Rina Putri\\Videos\\Pernikahan Budi.mp4": denied"#,
            "\n",
            "c:/users/rina putri/AppData/Local/sela/Resources/a b.png: gone\n",
            "signed in as rina putri on gereja-pc\n",
            "Rina Putrina stays a word\n",
        ));
        assert_eq!(
            redacted,
            concat!(
                "opened <profile>/…\n",
                r#"failed: "<home>/…": denied"#,
                "\n",
                "<profile>/…: gone\n",
                "signed in as <user> on <computer>\n",
                "Rina Putrina stays a word\n",
            )
        );
    }

    #[test]
    fn every_other_absolute_path_is_replaced_up_to_its_end() {
        for (line, want) in [
            (r"D:\Ibadah Minggu\Lagu Baru.mp4", "<path>"),
            (
                r"read D:\Ibadah Minggu\a.png: no access",
                "read <path>: no access",
            ),
            (r"\\server\share\doc.txt", "<path>"),
            ("/home/rina/Musik/a b.mp3", "<path>"),
            ("('/home/rina/x.mp4') failed", "('<path>') failed"),
            (r"D:\Don't Stop.mp4", "<path>"),
            (r"D:\Lagu\Jesus' Love\Rahasia.mp4", "<path>"),
            ("file:///D:/Ibadah Minggu/a.png", "file:///<path>"),
        ] {
            assert_eq!(Redaction::default().apply(line), want, "{line}");
        }
    }

    #[test]
    fn a_sibling_of_a_known_folder_is_a_path_of_its_own() {
        let redacted = redaction().apply(concat!(
            r"C:\Users\Rina Putri2\Videos\Rahasia.mp4",
            "\n",
            r"C:\Users\Rina Putri\AppData\Local\sela-old\Rahasia.png",
        ));
        assert!(!redacted.contains("Rahasia"), "{redacted}");
        assert!(!redacted.contains("sela-old"), "{redacted}");
    }

    #[test]
    fn ordinary_text_survives_redaction() {
        for line in [
            "audience monitor \"DISPLAY6\" 1920x1080 at 2560,355",
            "ratio 16/9 and 1/2 and n/a",
            "src/operator/mod.rs:12:3",
            "AdapterInfo { name: \"Intel(R) UHD\", backend: Dx12 }",
            "time 12:30: done é",
            "",
        ] {
            assert_eq!(Redaction::default().apply(line), line);
        }
    }

    #[test]
    fn a_short_account_name_is_not_replaced_inside_the_report() {
        let mut redaction = Redaction::default();
        redaction.name("ab", "<user>");
        assert_eq!(redaction.apply("ab cab"), "ab cab");
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            version: "0.1.0".into(),
            os: "windows x86_64".into(),
            displays: vec!["1920x1080 at 0,0".into()],
            outputs: vec![OutputState {
                name: "audience",
                state: "connected 1920x1080".into(),
            }],
            media: "ready".into(),
            autosave: "ready".into(),
            previous_run: "ended cleanly".into(),
            log: LogHealth {
                dropped: 2,
                failed: 1,
            },
        }
    }

    #[test]
    fn the_report_holds_the_system_lines_and_every_log_section() {
        let evidence = Evidence {
            log: "newest log line\n".into(),
            panic: Some("panicked at src/x.rs:1\n".into()),
            children: vec![("audience.log".into(), "audience monitor\n".into())],
        };
        let text = support_text(&snapshot(), &evidence, &Redaction::default());
        for wanted in [
            "version: 0.1.0",
            "display: 1920x1080 at 0,0",
            "output audience: connected 1920x1080",
            "log lines dropped: 2",
            "== Last panic ==",
            "== audience.log ==",
            "newest log line",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
    }

    #[test]
    fn a_long_renderer_log_keeps_its_adapter_and_its_newest_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audience.log");
        let mut log = String::from("audience adapter Fixture\n");
        fs::write(&path, &log).unwrap();
        let read = || Evidence::read(dir.path()).children.remove(0).1;
        assert_eq!(read(), log, "a short log is whole");
        for n in 0..2000 {
            log += &format!("audience timing line {n:04}\n");
        }
        fs::write(&path, &log).unwrap();
        let text = read();
        assert!(text.starts_with("audience adapter Fixture\naudience timing line 0000\n"));
        assert!(text.ends_with("audience timing line 1999\n"));
        assert!(text.len() <= CHILD_TAIL_LIMIT + 4, "{}", text.len());
        for line in text.lines().filter(|line| *line != "…") {
            assert!(log.contains(&format!("{line}\n")) && line.starts_with("audience "));
        }
    }

    /// The acceptance check of the ticket: planted identifying bytes in real
    /// log files are absent from the saved file.
    #[test]
    fn planted_paths_and_names_are_absent_from_the_saved_report() {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join(LOG_DIR);
        fs::create_dir_all(&logs).unwrap();
        let planted = concat!(
            r#"audience: video cue rejected: "C:\\Users\\Rina Putri\\Videos\\Rahasia Keluarga.mp4""#,
            "\n",
            r"autosave: D:\Pelayanan Rina Putri\Jadwal Rahasia.selaschedule: denied",
            "\n",
            "user Rina Putri on GEREJA-PC\n",
        );
        fs::write(logs.join(LOG_FILE), planted).unwrap();
        fs::write(logs.join("audience.log"), planted).unwrap();
        fs::write(logs.join(PANIC_FILE), planted).unwrap();
        let evidence = Evidence::read(&logs);
        let text = support_text(&snapshot(), &evidence, &redaction());
        let saved = dir.path().join("report.txt");
        save_report(&saved, &text).unwrap();
        let bytes = fs::read(&saved).unwrap();
        let lower = String::from_utf8(bytes).unwrap().to_lowercase();
        for secret in [
            "rina",
            "putri",
            "rahasia",
            "pelayanan",
            "gereja-pc",
            "users",
        ] {
            assert!(!lower.contains(secret), "{secret}\n{lower}");
        }
        assert!(
            lower.contains("video cue rejected"),
            "the event itself stays"
        );
    }

    #[test]
    fn a_report_that_cannot_be_written_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("report.txt");
        fs::create_dir(&blocked).unwrap();
        assert!(save_report(&blocked, "text").is_err());
        assert!(!dir.path().join("report.txt.part").exists());
        let missing = dir.path().join("no-such-folder").join("report.txt");
        assert!(save_report(&missing, "text").is_err());
    }

    #[test]
    fn a_saved_report_replaces_the_old_one_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report.txt");
        fs::write(&path, "an older and longer report").unwrap();
        save_report(&path, "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert!(!dir.path().join("report.txt.part").exists());
    }

    fn in_child() -> Option<PathBuf> {
        std::env::var_os("SELA_DIAGNOSTICS_CHILD").map(PathBuf::from)
    }

    /// Run by `a_panic_leaves_a_note_without_its_message` in a child process:
    /// the hook is process-wide.
    #[test]
    fn child_panics() {
        if let Some(profile) = in_child() {
            init(&profile);
            panic!("{LYRIC}");
        }
    }

    #[test]
    fn a_panic_leaves_a_note_without_its_message() {
        let dir = tempfile::tempdir().unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "diagnostics::tests::child_panics", "--nocapture"])
            .env("SELA_DIAGNOSTICS_CHILD", dir.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success(), "the child panicked");
        let note = fs::read_to_string(dir.path().join(LOG_DIR).join(PANIC_FILE)).unwrap();
        assert!(note.contains("diagnostics.rs"), "{note}");
        assert!(!note.contains("PLANTED-LYRIC"), "{note}");
    }

    /// Run by `a_renderer_panic_keeps_its_message_out_of_stderr`.
    #[test]
    fn child_panics_as_a_renderer() {
        if in_child().is_some() {
            quiet_panics();
            panic!("{LYRIC}");
        }
    }

    #[test]
    fn a_renderer_panic_keeps_its_message_out_of_stderr() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "diagnostics::tests::child_panics_as_a_renderer",
                "--nocapture",
            ])
            .env("SELA_DIAGNOSTICS_CHILD", "unused")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(!output.status.success(), "the child panicked");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("diagnostics.rs"), "{stderr}");
        assert!(!stderr.contains("PLANTED-LYRIC"), "{stderr}");
    }

    #[test]
    fn a_panic_note_is_bounded() {
        let note = panic_note("main", None, &"frame\n".repeat(PANIC_LIMIT));
        assert!(note.len() <= PANIC_LIMIT);
        assert!(note.contains("location: unknown"));
    }
}
