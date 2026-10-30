//! Autosave health while a failed marker waits for its retry (M5-02,
//! found by `fuzz::autosave_state`): a commit that lands meanwhile covers
//! only the schedule it was given, so the next unsaved edit has neither a
//! commit nor a marker, and autosave must keep saying so.
use super::*;
use crate::operator::AutosaveSetup;
use sela::autosave::{self as save, Budget, Cadence, Config, RECOVERY_DIR, SESSION_FILE};
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

/// Real files; `session.json` writes fail with a full disk while
/// `session_full` is set (a locked or full session file while revision
/// files still land).
#[derive(Default)]
struct SessionFs {
    session_full: AtomicBool,
}

impl save::Fs for SessionFs {
    fn create_dir_all(&self, dir: &Path) -> io::Result<()> {
        save::RealFs.create_dir_all(dir)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<(String, u64)>> {
        save::RealFs.list(dir)
    }
    fn read(&self, path: &Path, max: u64) -> io::Result<Vec<u8>> {
        save::RealFs.read(path, max)
    }
    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let session = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with(SESSION_FILE));
        if session && self.session_full.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::StorageFull.into());
        }
        save::RealFs.write_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        save::RealFs.rename(from, to)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        save::RealFs.remove(path)
    }
    fn sync_dir(&self, dir: &Path) -> io::Result<()> {
        save::RealFs.sync_dir(dir)
    }
    fn modified(&self, path: &Path) -> io::Result<u64> {
        save::RealFs.modified(path)
    }
}

fn advance(cx: &mut VisualTestContext, operator: &Entity<Operator>, by: Duration) {
    cx.executor().advance_clock(by);
    operator.update(cx, |o, cx| o.poll(cx));
    cx.run_until_parked();
}

fn problem(o: &Operator) -> bool {
    o.autosave_note().is_some_and(|(_, problem)| problem)
}

fn marker_on_disk(profile: &Path) -> bool {
    let bytes = std::fs::read(profile.join(RECOVERY_DIR).join(SESSION_FILE)).unwrap();
    let session: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    !session["uncommitted"].is_null()
}

#[gpui::test]
fn a_commit_landing_while_a_marker_retry_waits_keeps_reporting_the_failure(
    cx: &mut TestAppContext,
) {
    let dir = tempfile::tempdir().unwrap();
    let library = library_with_songs(&dir);
    let fs = Arc::new(SessionFs::default());
    cx.update(|cx| {
        cx.set_global(AutosaveSetup(Config {
            fs: fs.clone(),
            clock: Arc::new(|| 1_700_000_000_000),
            budget: Budget::default(),
            cadence: Cadence::default(),
        }))
    });
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 2);
    settle(&mut cx, &operator, "autosave ready", |o| o.autosave_ready());

    fs.session_full.store(true, Ordering::SeqCst);
    add_song(&mut cx, &operator, "Signal Hymn");
    advance(&mut cx, &operator, Duration::ZERO);
    settle(&mut cx, &operator, "the marker failure", problem);
    // The quiet period ends: the marker retry fails again, the commit lands.
    advance(&mut cx, &operator, Duration::from_secs(2));
    settle(&mut cx, &operator, "the commit", |o| {
        o.autosave.last.is_some()
    });
    assert!(!marker_on_disk(dir.path()));

    add_song(&mut cx, &operator, SECOND_SONG);
    advance(&mut cx, &operator, Duration::ZERO);
    let note = operator.read_with(&cx, |o, _| o.autosave_note());
    assert!(
        note.as_ref().is_some_and(|(_, problem)| *problem),
        "the newer edit has no marker and no commit, but autosave says {note:?}"
    );

    // Once the session file can be written, the retried marker ends it.
    fs.session_full.store(false, Ordering::SeqCst);
    advance(&mut cx, &operator, Duration::from_secs(2));
    settle(&mut cx, &operator, "the retried marker", |o| {
        !problem(o) && marker_on_disk(dir.path())
    });
}
