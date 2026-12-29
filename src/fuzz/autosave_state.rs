//! Command-sequence fuzzing of the autosave state machines (M5-02).
//!
//! `autosave::Policy` is driven the way the operator's poll loop drives it
//! (`src/operator/autosave.rs`: replies first, then one cadence step, a
//! bounded job queue, the recovery answer and the close flush), and its jobs
//! run on a real `autosave::Store` through `Store::execute`, the worker's own
//! dispatch. The store's files live on an in-memory filesystem that injects
//! disk-full, read-only, locked and other errors on any operation (a full
//! disk may leave half a file behind) and can kill the process at any
//! filesystem operation, leaving a torn write.
//!
//! Model and invariants, checked at every start after a crash or close:
//! - an offered revision is exactly a schedule that was sent to a commit
//!   (never partial, never invented);
//! - zero loss is never claimed: when the run had settled with autosave
//!   reporting no problem and the schedule had unsaved work, the next start
//!   offers exactly that schedule or discloses lost work;
//! - an unanswered recovery prompt is offered again, unchanged, after a
//!   crash or a close;
//! - a clean close that succeeded leaves nothing to offer.
use super::config;
use crate::autosave::{
    Budget, Cadence, Config, Entry, Fs, Job, Offer, Policy, Reply, Revision, Snapshot, Step, Store,
    encode_revision,
};
use crate::schedule::Pin;
use crate::storage::{Id, MAX_ITEMS, Version};
use proptest::prelude::*;
use proptest::sample::Index;
use std::collections::{BTreeMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

/// The worker's bounded job queue (`autosave::QUEUE`).
const QUEUE: usize = 4;
/// Replies the operator handles per poll.
const REPLIES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    CreateDir,
    List,
    Read,
    Write,
    Rename,
    Remove,
    SyncDir,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Full,
    Denied,
    Busy,
    Other,
}

impl Kind {
    fn error(self) -> io::Error {
        io::Error::from(match self {
            Kind::Full => io::ErrorKind::StorageFull,
            Kind::Denied => io::ErrorKind::PermissionDenied,
            Kind::Busy => io::ErrorKind::ResourceBusy,
            Kind::Other => io::ErrorKind::Other,
        })
    }
}

/// Fails the `skip + 1`-th next `op`, and the `times - 1` after it. A failed
/// write leaves half its bytes behind when `torn`.
#[derive(Clone, Copy, Debug)]
struct Fault {
    op: Op,
    skip: u8,
    times: u8,
    kind: Kind,
    torn: bool,
}

#[derive(Default)]
struct Disk {
    files: BTreeMap<PathBuf, Vec<u8>>,
    faults: Vec<Fault>,
    /// Operations left before the process is killed.
    halt: Option<u32>,
    dead: bool,
}

impl Disk {
    /// The error `op` fails with, and whether a write leaves half a file.
    fn check(&mut self, op: Op) -> Result<(), (io::Error, bool)> {
        if self.dead {
            return Err((io::Error::other("killed"), false));
        }
        if let Some(left) = self.halt.as_mut() {
            if *left == 0 {
                self.dead = true;
                return Err((io::Error::other("killed"), true));
            }
            *left -= 1;
        }
        let mut hit = None;
        for (i, fault) in self.faults.iter_mut().enumerate() {
            if fault.op != op {
                continue;
            }
            if fault.skip > 0 {
                fault.skip -= 1;
                continue;
            }
            hit = Some(i);
            break;
        }
        let Some(i) = hit else { return Ok(()) };
        let fault = self.faults[i];
        if fault.times <= 1 {
            self.faults.remove(i);
        } else {
            self.faults[i].times -= 1;
        }
        Err((fault.kind.error(), fault.torn))
    }
}

/// One profile folder in memory, shared by every run of the "process".
#[derive(Default)]
struct MemFs(Mutex<Disk>);

impl MemFs {
    fn disk(&self) -> std::sync::MutexGuard<'_, Disk> {
        self.0.lock().unwrap()
    }
}

fn plain(op: Op, disk: &mut Disk) -> io::Result<()> {
    disk.check(op).map_err(|(error, _)| error)
}

impl Fs for MemFs {
    fn create_dir_all(&self, _dir: &Path) -> io::Result<()> {
        plain(Op::CreateDir, &mut self.disk())
    }

    fn list(&self, dir: &Path) -> io::Result<Vec<(String, u64)>> {
        let mut disk = self.disk();
        plain(Op::List, &mut disk)?;
        Ok(disk
            .files
            .iter()
            .filter(|(path, _)| path.parent() == Some(dir))
            .map(|(path, bytes)| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name, bytes.len() as u64)
            })
            .collect())
    }

    fn read(&self, path: &Path, max: u64) -> io::Result<Vec<u8>> {
        let mut disk = self.disk();
        plain(Op::Read, &mut disk)?;
        let bytes = disk.files.get(path).ok_or(io::ErrorKind::NotFound)?;
        Ok(bytes[..bytes.len().min(max as usize + 1)].to_vec())
    }

    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut disk = self.disk();
        if let Err((error, torn)) = disk.check(Op::Write) {
            if torn && !disk.files.contains_key(path) {
                disk.files
                    .insert(path.to_path_buf(), bytes[..bytes.len() / 2].to_vec());
            }
            return Err(error);
        }
        if disk.files.contains_key(path) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        disk.files.insert(path.to_path_buf(), bytes.to_vec());
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut disk = self.disk();
        plain(Op::Rename, &mut disk)?;
        let bytes = disk.files.remove(from).ok_or(io::ErrorKind::NotFound)?;
        disk.files.insert(to.to_path_buf(), bytes);
        Ok(())
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        let mut disk = self.disk();
        plain(Op::Remove, &mut disk)?;
        disk.files
            .remove(path)
            .map(drop)
            .ok_or(io::ErrorKind::NotFound.into())
    }

    fn sync_dir(&self, _dir: &Path) -> io::Result<()> {
        plain(Op::SyncDir, &mut self.disk())
    }

    fn modified(&self, _path: &Path) -> io::Result<u64> {
        // No schedule file exists on this disk.
        Err(io::ErrorKind::NotFound.into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Health {
    Off,
    Ready,
    Failed,
}

#[derive(Clone, Debug)]
enum Cmd {
    Push(u8),
    Remove(Index),
    Swap(Index, Index),
    /// Pin a newer song revision.
    Repin(Index),
    /// Save the schedule to its file.
    Save,
    Advance(u16),
    Poll,
    /// The worker runs up to this many queued jobs.
    Work(u8),
    Fault(Fault),
    /// The recovery prompt's Restore (`true`) or Don't Restore.
    Answer(bool),
    /// The process dies. `settle` first lets queued jobs and replies drain
    /// without time passing; `kill` dies after that many filesystem
    /// operations of the queued jobs.
    Crash {
        settle: bool,
        kill: Option<u8>,
    },
    Close,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        1 => Just(Op::CreateDir),
        1 => Just(Op::List),
        1 => Just(Op::Read),
        4 => Just(Op::Write),
        3 => Just(Op::Rename),
        2 => Just(Op::Remove),
        3 => Just(Op::SyncDir),
    ]
}

fn fault() -> impl Strategy<Value = Fault> {
    let kind = prop_oneof![
        Just(Kind::Full),
        Just(Kind::Denied),
        Just(Kind::Busy),
        Just(Kind::Other)
    ];
    (op(), 0u8..4, 1u8..4, kind, any::<bool>()).prop_map(|(op, skip, times, kind, torn)| Fault {
        op,
        skip,
        times,
        kind,
        torn,
    })
}

fn command() -> impl Strategy<Value = Cmd> {
    prop_oneof![
        5 => (1u8..=40).prop_map(Cmd::Push),
        2 => any::<Index>().prop_map(Cmd::Remove),
        1 => (any::<Index>(), any::<Index>()).prop_map(|(a, b)| Cmd::Swap(a, b)),
        1 => any::<Index>().prop_map(Cmd::Repin),
        1 => Just(Cmd::Save),
        4 => (0u16..12_000).prop_map(Cmd::Advance),
        6 => Just(Cmd::Poll),
        5 => (1u8..4).prop_map(Cmd::Work),
        3 => fault().prop_map(Cmd::Fault),
        2 => any::<bool>().prop_map(Cmd::Answer),
        2 => (any::<bool>(), proptest::option::of(0u8..16))
            .prop_map(|(settle, kill)| Cmd::Crash { settle, kill }),
        1 => Just(Cmd::Close),
    ]
}

fn entry(n: u8, revision: i64) -> Entry {
    Entry {
        pin: Pin {
            version: Version {
                id: Id([n; 16]),
                revision,
            },
            arrangement: None,
            theme: None,
            remarks: None,
        },
        title: format!("Song {n}"),
        theme: None,
        scripture: None,
        remarks: None,
    }
}

/// Equal schedules give equal values, like `autosave::fingerprint`.
fn fingerprint(snapshot: &Snapshot) -> u64 {
    let bytes = encode_revision(&Revision {
        sequence: 1,
        saved_at: 0,
        snapshot: snapshot.clone(),
    });
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// One run of the operator: its autosave state as `operator::autosave`
/// keeps it, and the worker's queues.
struct Run {
    store: Option<Store>,
    health: Health,
    policy: Policy,
    offer: Option<Offer>,
    schedule: Snapshot,
    jobs: VecDeque<Job>,
    replies: VecDeque<Reply>,
    close_sent: bool,
    closed: Option<bool>,
}

struct World {
    fs: Arc<MemFs>,
    wall: Arc<AtomicU64>,
    base: Instant,
    elapsed: Duration,
    config: Config,
    profile: PathBuf,
    /// Every schedule sent to a commit, in any run.
    attempted: Vec<Snapshot>,
    run: Run,
    /// Steps taken, for failure messages.
    log: Vec<String>,
}

impl World {
    fn new() -> Self {
        let fs = Arc::new(MemFs::default());
        let wall = Arc::new(AtomicU64::new(1_700_000_000_000));
        let clock = wall.clone();
        let config = Config {
            fs: fs.clone(),
            clock: Arc::new(move || clock.load(Ordering::SeqCst)),
            // Small enough that rotation runs every few commits.
            budget: Budget {
                max_revisions: 3,
                max_bytes: 64 * 1024,
            },
            cadence: Cadence::default(),
        };
        let mut world = Self {
            fs,
            wall,
            base: Instant::now(),
            elapsed: Duration::ZERO,
            config,
            profile: PathBuf::from("/profile"),
            attempted: Vec::new(),
            run: Run {
                store: None,
                health: Health::Off,
                policy: Policy::new(Cadence::default(), 0),
                offer: None,
                schedule: Snapshot::default(),
                jobs: VecDeque::new(),
                replies: VecDeque::new(),
                close_sent: false,
                closed: None,
            },
            log: Vec::new(),
        };
        let (unclean, offer) = world.start();
        assert!(!unclean && offer.is_none(), "a first start offers nothing");
        world
    }

    fn now(&self) -> Instant {
        self.base + self.elapsed
    }

    /// A new process: the store scans the folder and the window starts with
    /// an empty schedule. Returns what the start found.
    fn start(&mut self) -> (bool, Option<Offer>) {
        let empty = Snapshot::default();
        let mut run = Run {
            store: None,
            health: Health::Off,
            policy: Policy::new(self.config.cadence, fingerprint(&empty)),
            offer: None,
            schedule: empty,
            jobs: VecDeque::new(),
            replies: VecDeque::new(),
            close_sent: false,
            closed: None,
        };
        let found = match Store::open_keeping_offer(&self.profile, &self.config) {
            Ok((store, startup)) => {
                run.store = Some(store);
                run.health = Health::Ready;
                run.offer = startup.offer.clone();
                (startup.unclean, startup.offer)
            }
            Err(failure) => {
                run.offer = failure.offer.map(|o| *o);
                (true, run.offer.clone())
            }
        };
        if let Some(revision) = found.1.as_ref().and_then(|o| o.revision.as_ref()) {
            assert!(
                self.attempted.contains(&revision.snapshot),
                "offered a schedule that was never committed: {revision:?}\n{}",
                self.log.join("\n")
            );
        }
        self.run = run;
        found
    }

    fn submit(&mut self, job: Job) -> bool {
        if self.run.store.is_none() || self.run.jobs.len() >= QUEUE {
            return false;
        }
        self.run.jobs.push_back(job);
        true
    }

    fn work(&mut self, count: usize) {
        for _ in 0..count {
            let Some(job) = self.run.jobs.pop_front() else {
                return;
            };
            let store = self.run.store.as_mut().expect("jobs need a store");
            self.run.replies.push_back(store.execute(job));
        }
    }

    fn reply(&mut self, reply: Reply) {
        let now = self.now();
        let run = &mut self.run;
        match reply {
            Reply::Opened(_) => unreachable!("the store opens synchronously"),
            Reply::Committed(fingerprint, result) => {
                run.policy.finished(fingerprint, result.is_ok(), now);
                if result.is_err() {
                    run.health = Health::Failed;
                } else if !run.policy.failing() {
                    run.health = Health::Ready;
                }
            }
            Reply::Marked(Ok(())) | Reply::Unmarked(Ok(())) => {
                if run.health == Health::Failed && !run.policy.failing() {
                    run.health = Health::Ready;
                }
            }
            Reply::Marked(Err(_)) => {
                let seen = run.policy.seen();
                run.policy.marker_failed(Step::Mark(seen), now);
                run.health = Health::Failed;
            }
            Reply::Unmarked(Err(_)) => {
                run.policy.marker_failed(Step::Unmark, now);
                run.health = Health::Failed;
            }
            Reply::Resolved(fingerprint, result) => {
                if let Some(f) = fingerprint {
                    run.policy.finished(f, result.is_ok(), now);
                }
                if result.is_err() {
                    run.health = Health::Failed;
                } else if !run.policy.failing() {
                    run.health = Health::Ready;
                }
            }
            Reply::Closed(fingerprint, result) => {
                if let Some(f) = fingerprint {
                    run.policy.flushed(f);
                }
                run.closed = Some(result.is_ok());
                run.close_sent = false;
            }
        }
    }

    fn poll(&mut self) {
        for _ in 0..REPLIES {
            let Some(reply) = self.run.replies.pop_front() else {
                break;
            };
            self.reply(reply);
        }
        let run = &self.run;
        let working = matches!(run.health, Health::Ready | Health::Failed);
        if !working || run.offer.is_some() || run.close_sent || run.closed.is_some() {
            return;
        }
        let now = self.now();
        let fingerprint = fingerprint(&run.schedule);
        let unsaved = run.schedule.unsaved();
        let step = self.run.policy.step(fingerprint, unsaved, now);
        let job = match step {
            Step::Idle => return,
            Step::Mark(f) => Job::Mark(f, self.run.schedule.entries.len()),
            Step::Unmark => Job::Unmark,
            Step::Commit(f) => {
                self.attempted.push(self.run.schedule.clone());
                Job::Commit(f, Box::new(self.run.schedule.clone()))
            }
        };
        if !self.submit(job) {
            self.run.policy.unqueued(step);
        }
    }

    fn editable(&self) -> bool {
        // The recovery prompt is modal; a close ends the run.
        self.run.offer.is_none() && self.run.closed.is_none()
    }

    fn answer(&mut self, restore: bool) {
        let Some(offer) = self.run.offer.take() else {
            return;
        };
        match offer.revision.filter(|_| restore) {
            Some(revision) => {
                self.run.schedule = revision.snapshot;
                let f = fingerprint(&self.run.schedule);
                self.attempted.push(self.run.schedule.clone());
                let job = Job::Resolve(Some((f, Box::new(self.run.schedule.clone()))));
                if self.submit(job) {
                    self.run.policy.restoring(f);
                }
            }
            None => {
                let _ = self.submit(Job::Resolve(None));
            }
        }
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.poll();
            self.work(usize::MAX);
        }
        self.poll();
    }

    fn crash(&mut self, settle: bool, kill: Option<u8>) {
        if settle {
            self.settle();
        }
        let run = &self.run;
        let protected = settle
            && run.health == Health::Ready
            && run.store.is_some()
            && run.offer.is_none()
            && run.closed.is_none();
        let unanswered = run.offer.clone();
        let crashed = run.schedule.clone();
        if let Some(kill) = kill {
            self.fs.disk().halt = Some(u32::from(kill));
            self.work(usize::MAX);
        }
        self.restart();
        let (unclean, offer) = self.start();
        let context = || self.log.join("\n");
        if let Some(previous) = unanswered {
            let offer = offer
                .as_ref()
                .unwrap_or_else(|| panic!("an unanswered offer was dropped\n{}", context()));
            assert_eq!(
                offer.revision,
                previous.revision,
                "an unanswered offer changed\n{}",
                context()
            );
        }
        if protected && crashed.unsaved() {
            assert!(unclean, "a crash is unclean\n{}", context());
            let offer = offer.unwrap_or_else(|| {
                panic!(
                    "unsaved work vanished without an offer: {crashed:?}\n{}",
                    context()
                )
            });
            let exact = offer.revision.as_ref().map(|r| &r.snapshot) == Some(&crashed);
            assert!(
                exact || offer.lost.is_some(),
                "zero loss claimed, but the crashed schedule {crashed:?} is not {:?}\n{}",
                offer.revision,
                context()
            );
        }
    }

    fn close(&mut self) {
        let working = matches!(self.run.health, Health::Ready | Health::Failed);
        let unanswered = self.run.offer.clone();
        if !working || self.run.store.is_none() {
            // Nothing to flush: the window just goes.
            self.restart();
            self.start();
            return;
        }
        for _ in 0..4 {
            if self.run.closed.is_some() {
                break;
            }
            if !self.run.close_sent {
                let f = fingerprint(&self.run.schedule);
                let last = (f != self.run.policy.committed()).then(|| {
                    self.attempted.push(self.run.schedule.clone());
                    (f, Box::new(self.run.schedule.clone()))
                });
                self.run.close_sent = self.submit(Job::Close(last));
            }
            self.work(usize::MAX);
            while !self.run.replies.is_empty() {
                self.poll();
            }
        }
        let clean = self.run.closed == Some(true);
        self.restart();
        let (unclean, offer) = self.start();
        if !clean {
            return;
        }
        let context = || self.log.join("\n");
        match unanswered {
            Some(previous) => {
                let offer = offer
                    .unwrap_or_else(|| panic!("an unanswered offer was dropped\n{}", context()));
                assert!(offer.unanswered, "said unanswered\n{}", context());
                assert_eq!(offer.revision, previous.revision, "{}", context());
            }
            None => assert!(
                !unclean && offer.is_none(),
                "a clean close left {offer:?}\n{}",
                context()
            ),
        }
    }

    /// The process is gone: the disk stays, its faults go.
    fn restart(&mut self) {
        let mut disk = self.fs.disk();
        disk.faults.clear();
        disk.halt = None;
        disk.dead = false;
    }

    fn apply(&mut self, cmd: &Cmd) {
        self.log.push(format!("{cmd:?}"));
        let entries = self.run.schedule.entries.len();
        match cmd {
            Cmd::Push(n) if self.editable() && entries < MAX_ITEMS => {
                self.run.schedule.entries.push(entry(*n, 1));
            }
            Cmd::Remove(i) if self.editable() && entries > 0 => {
                self.run.schedule.entries.remove(i.index(entries));
            }
            Cmd::Swap(a, b) if self.editable() && entries > 0 => {
                self.run
                    .schedule
                    .entries
                    .swap(a.index(entries), b.index(entries));
            }
            Cmd::Repin(i) if self.editable() && entries > 0 => {
                let entry = &mut self.run.schedule.entries[i.index(entries)];
                entry.pin.version.revision += 1;
            }
            Cmd::Save if self.editable() => {
                let schedule = &mut self.run.schedule;
                schedule.path = Some(PathBuf::from("/services/Sunday.selaschedule"));
                schedule.baseline = schedule.entries.iter().map(|e| e.pin).collect();
            }
            Cmd::Advance(ms) => {
                self.elapsed += Duration::from_millis(u64::from(*ms));
                self.wall.fetch_add(u64::from(*ms), Ordering::SeqCst);
            }
            Cmd::Poll => self.poll(),
            Cmd::Work(n) => self.work(usize::from(*n)),
            Cmd::Fault(fault) => self.fs.disk().faults.push(*fault),
            Cmd::Answer(restore) => self.answer(*restore),
            Cmd::Crash { settle, kill } => self.crash(*settle, *kill),
            Cmd::Close => self.close(),
            _ => {}
        }
    }
}

proptest! {
    #![proptest_config(config(
        0x5e1a_0c21,
        256,
        "tests/fixtures/fuzz/autosave_state.proptest-regressions",
    ))]

    #[test]
    fn autosave_never_claims_zero_loss_or_offers_a_partial_schedule(
        commands in proptest::collection::vec(command(), 1..160),
    ) {
        let mut world = World::new();
        for cmd in &commands {
            world.apply(cmd);
        }
        // Every sequence ends in a settled crash, so each case checks the
        // recovery invariants at least once.
        world.apply(&Cmd::Crash { settle: true, kill: None });
    }
}
