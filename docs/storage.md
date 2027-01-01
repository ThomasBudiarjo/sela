# M1-01a durable storage contract

Schedule autosave and crash recovery (M1-12) live outside SQLite, in the
profile's `Recovery/` folder; see [autosave](autosave.md).

Implemented-unqualified prerequisite under the approved UI-first exception;
not completion of M1-01, M1-05, M1-09 or the physical-output gate.

## Integration

`sela::storage` is framework-independent. Create `Worker::open(PathBuf)` once
per operator profile. It starts opening on a dedicated thread; poll for `Opened`
before submission. No connection, filesystem inspection or migration runs on
the caller. `Repository` is public for non-UI integrations/tests but **worker-only**:
every synchronous method may perform blocking I/O. No live contracts changed.

`submit(Command)` is nonblocking and returns a cancellation handle, or `Busy`,
`Invalid`, `Closed`. One request may be outstanding, including its unconsumed
completion; rejected submissions never replace it. `poll()` returns at most one
completion without waiting. Keep polling from the UI's normal scheduling loop;
do not spin. Because there is only one outstanding request, its result identifies
the submitted command without a separate generation. UI owners must still track
their editing intent and must not apply a late reply to a different editor.

Commands: `SaveSong`, `SaveSchedule`, `Song`, `Schedule`, `DeleteSong`, `Heads`,
`Catalog`. The worker creates missing profile parent directories before opening;
an unusable parent reports `Io` without replacing existing files.
Saves with `None` create independent stable 128-bit SQLite random IDs (collision
fails, never overwrites). `Some(Version)` is an exact expected-head update;
stale/deleted identities yield `Conflict`, not last-write-wins. Success returns
the committed ID/revision. Display titles need not be unique. `Heads` returns
up to 128 versions, sorted by ID, with exclusive last-ID cursor. Fetch individual
content through `Song`/`Schedule`; `Catalog` returns current nondeleted versions
and titles with the same page bound/cursor. It decodes one bounded payload at a
time on the worker; no search/sort-by-title feature promised.
New songs can be duplicated by saving a fetched Song with `None`.

For the original read/write commands, cancellation is sampled once immediately
before command execution (copy-command exceptions are documented below). If it wins,
`Canceled` means no command I/O began. Once execution starts, cancellation does
not interrupt transactions and the actual commit/failure is reported. Handle
cancellation is advisory, not acknowledgment. Worker Drop marks the pending
command canceled and detaches, never joins; already-running commits can finish.
Drop discards their result, so **poll saves before closing when their outcome
matters**; reconcile durable heads after unexpected close. No false canceled
success is emitted. Opening itself is not interruptible. Error enums contain
neither paths nor SQLite messages nor lyric payloads; don't log Commands/Replies
(their Debug includes content).

## Schema and durable meaning

Current schema 19 uses `application_id=0x53454c41`, `user_version=19`, foreign keys on,
default rollback journal and synchronous FULL. `songs` tracks head/tombstone;
`song_revisions` stores immutable original UTF-8 payloads. Encoding is repeated
little-endian u32 byte-length + UTF-8: title, authors, copyright, license, then
label/lyrics pairs until EOF. No normalization, line-break conversion, splitting,
wrapping or provider assumptions. Empty sections and zero sections are preserved;
blank title is invalid. The original schema-1 text codec remains unchanged in
schemas 2 to 5; explicit identities, arrangements (schema 2), per-slide
formats (schema 3, `section_formats`) and backgrounds (schema 4,
`song_backgrounds`, `section_backgrounds`) live in revision-keyed tables.

`schedules` tracks head; `schedule_revisions` stores title; `items` records ordered
positions and exact immutable song revisions. Repeated occurrences are retained.
Saving the head, revision and every item is one IMMEDIATE transaction. A failure
on any later item rolls everything back, including the head. Song edit/delete
does not modify old revisions; delete is a tombstone and snapshots still resolve.
Historical deleted revisions can intentionally be reused in another snapshot.
No automatic garbage collection, library-refresh or cascade deletion exists.
Snapshot occurrence identity currently is `(schedule ID, revision, position)`;
stable cross-edit/live selection identity belongs to M1-09, not this storage slice.

Fresh schema 0 initializes schema 23. Existing schema 1 to 22 upgrades only after
the verified backup gate documented below, straight to schema 23 behind exactly
one `<profile>.schema{N}-backup` (`schema1-backup` to `schema22-backup`, N = the
version found on open). Schema 9 adds `songs.kind`: 1 marks a presentation
(M4-06, [presentations](presentations.md)), which the Songs list, search,
import duplicates and `heads` leave out; every existing row is a song. Schema 10
adds [song collections](#song-collections-schema-10-m1-04) in three new tables
and changes no existing row. Schema 11 adds
[alert templates](#alert-templates-schema-11-m3-04) in one new table, and schema 12
their [tokens](#alert-tokens-schema-12-m3-05) in another, with one new column in the
first. Schema 13 adds [media collections](#media-collections-schema-13-m2-06): one new
table, and two new columns in `collections`. Schema 14 adds
[media properties](#media-properties-schema-14-and-15-m2-06) in one new table, and
schema 15 one new column in it. Schema 16 adds `song_loops`: a row for each song revision
that starts over after its last slide. Schema 17 gives
`theme_default` a row for each kind of theme ([themes](themes.md)). Schema 18 adds
[elements of slides](#elements-of-slides-schema-18-m4-01a) in one new table. Schema 20 gives a
theme room for elements, schema 21 marks slides of a kind, schema 22 adds masters, and schema 23 marks slides that loop and masters
with a time. None of them changes what an existing row means. A schema-0 database
with user objects is foreign and rejected. Migration and validation share one
transaction; failed migration drops/rolls back it. Nonmatching application IDs,
newer/unsupported versions, SQLite quick-check/foreign-key failures and malformed
payload reads are rejected. No reset, overwrite, rename or recovery mutation.
Required column checks run at open; payload semantic validation runs on bounded
reads. This is not an adversarial SQLite sandbox or exhaustive schema attestation.
Backup verification never invokes upgrading open. Versions above 21 remain
`Unsupported`; no migration resets, overwrites or replaces those profiles.

## Song collections (schema 10, M1-04)

Types and matching: `src/collections.rs`. Tables and queries:
`src/storage/collections.rs`.

| Table | Holds |
| --- | --- |
| `collections` | One row per folder or collection: its folder, name, and whether rules fill it (off, all, any). Deleting a folder deletes what is in it |
| `collection_rules` | Field, condition and text of each rule, in order. Kept while Match is off |
| `collection_songs` | Songs put in by hand. They follow the song's ID, so an edited song stays in. A deleted song keeps its row and is skipped |

The songs of a rule-filled collection are worked out on the storage worker each
time the row is selected or the library changes, and are never stored. Rules
compare without capitals, punctuation or line breaks. A folder answers with the
songs of every collection under it.

Limits: 512 folders and collections, 80 characters a name, 16 rules each, 400
bytes a rule text. A profile backup copies the library, so collections are in it.
A standalone schedule does not carry them.

## Media collections (schema 13, M2-06)

Media collections use the tables above. `collections.shelf` says which tab a row
belongs to (Songs, which every older row gets, or Media), and `collections.types` which
files its rules look at (all, images, videos). A folder holds only rows of its own tab.

`collection_media` holds the files put in by hand, by kind and file name: a file has no
row or ID of its own in the library. A name that is not in the profile's folder is not
shown. Deleting a file in Sela also takes it out of its collections. The files of a rule-filled collection are worked out in the operator from the
listed names, without the storage worker.

The limits of song collections hold for both tabs together. A profile backup copies the
library, so media collections are in it.

## Media properties (schema 14 and 15, M2-06)

Types, table and queries: `src/storage/media.rs`. `media_files` holds the title, Repeating
and Aspect Ratio of a file, by kind and file name. A file without a row has the name of
the file as its title and Auto for the rest; setting everything back removes the row.
Deleting a file in Sela removes it too, so a later file of that name starts afresh. A
file that disappears by itself keeps its row, and has its title again when it returns.

`clip` (schema 15) holds what plays of a video and how loud, in the 10 bytes of
`playback::Clip::to_bytes`: start and end in milliseconds, volume, muted. NULL is the
whole video at full volume. An item made from the file carries the same bytes in its
background (codec tag 5); a background without them is still tag 4, byte for byte.

The library answers every change with the whole list, which the operator keeps. A title is
at most 200 characters. A profile backup copies the library, so the properties are in it.

## Timed slides and loops (schema 16, M4-02)

When the next slide follows by itself is field 11 of a slide's format
(`timing::Timing::to_bytes`: how it advances and the delay in milliseconds, 5 bytes), so
it lives in `section_formats` and needs no table. A slide without it waits for the
operator, and its bytes are what they were. An older Sela refuses the field, which is why
the schema number moves with it.

## Elements of slides (schema 18, M4-01a)

`section_elements(song, revision, position, elements)` has a row for each slide with text
boxes or shapes, at most 32 KiB (`Elements::encode`: the number of them, how many are behind
the slide's words, then the elements from back to front). A slide without any has no row. Its
place is in `section_ids`, as for formats and backgrounds. Damaged bytes, or an element this
Sela does not know, make the read fail as corrupt; nothing is dropped. In a `.selaschedule`
they are the field `elements` of a section and make it version 11, which is written only when
a slide has some.

Schema 19 changes no table. It is the first whose elements may be pictures or videos (name and
hash of the file, for a video also Repeating, its part and its volume), which a Sela of schema 18
would call damaged. A schedule with one is version 12.

Schema 20 makes the `themes` table again with room for a theme's elements (a payload of up to
33,792 bytes instead of 1,024) and copies its rows as they are. It is also the first whose slides may say
something of their theme's elements: that they do without them, or that one came with a theme
for this one slide (`Elements::says_theme`, the second codec of the elements; the bytes of every
other slide stay as they were). A schedule with either is version 13, and an autosave with
elements in a theme version 6; both are written only when needed, so an older Sela opens the
rest.

Schema 21 changes no table. It is the first whose slides may be of a kind and whose text boxes may
have a role (M4-01b, `Elements::says_kind`, the third codec of the elements). The words of such a
slide are in its boxes and `lyrics` is empty, so an older Sela would show a slide without words in
its lists; it refuses the library instead. A schedule with one is version 14, written only then. Themes have neither.

Schema 22 adds `song_masters`: the masters of a presentation (M4-01b, `element::Masters::encode`), a
row for each revision that changed one. It holds the elements of the Master and the background and
elements of the master of each kind; what is Sela's own is empty. The background of the Master stays
in `song_backgrounds`. A schedule with masters is version 15 (`masters` of a song), written only
then.

Schema 23 changes no table. It is the first whose slides may loop (the highest bit of the first byte
of a timing; 2 in the others is On Click, which is stored only with a loop) and whose masters may
have a timing (the second codec of `Masters`: a zero, or a one and the timing, for the Master and each
kind, behind what the first codec has). Masters without one keep the first codec. A schedule with
either is version 16, written only then.

Schema 24 gives a theme room for its masters (`themes.payload` up to 201024 bytes, `theme::MAX_ENCODED`)
and is the first whose presentations may have a theme in them: its id, its name, whether it shows the
copyright, and the size, vertical place and margins of words in no box, in the third codec of `Masters`. Masters without one keep the codec they had. `set_song_themes` takes such a theme out of
the presentations it is given, as a new revision, in the same transaction. A schedule with a theme
that has masters, or with a theme in a presentation, is version 17, and an autosave with the former
version 7, both written only then.

## Alert templates (schema 11, M3-04)

Type: `src/alerts/template.rs`. Table `alert_templates` and queries:
`src/storage/alerts.rs`. A row holds the name, the message and its style: font
family, color, bold, italic, underline, shadow, outline, display method, count
(none means until removed) and alignment.

A message that is up is a copy, so changing or deleting its template leaves it
alone. The font is stored by name. On a computer without that font the message
shows in DejaVu Sans, and the panel says so.

Limits: 200 templates, 100 characters a name, 200 a message. A profile backup
copies the library, so templates are in it.

## Alert tokens (schema 12, M3-05)

Type: `src/alerts/token.rs`. Table: `alert_tokens`, with the type's own columns
empty for the others. A countdown to a service keeps no time of its own: the
services are `service=` lines in `settings.txt`. A message mentions a token as `{Name}` in its text; capitals
do not matter, so two names may not differ in them alone.

- A new name goes into every message that has the old one, in the same
  transaction. If a message would become too long, nothing changes.
- Deleting a token leaves its name in the messages. A message that waited for it
  then stays until it is removed.

Limits: 100 tokens, 30 characters a name, 32 a clock format.

## Bounds and remaining parent work

- Song: 1024 title bytes, 4096 bytes per metadata field, 128 sections, 256 label
  bytes, 256KiB total encoded payload. Limits are UTF-8 bytes, not graphemes.
  Validation sums lengths before encoding, including oversized rejection.
- Schedule: 1024 title bytes, 32 ordered items; completion at most 8MiB encoded
  song data plus owned UTF-8/vector overhead, including repeated items.
- One capacity-one request and completion channel, one worker/connection per
  Worker; 4096-byte path; SQLite length limit 260KiB and 2MiB page-cache target.
  Caller-owned content, SQLite/OS transient allocations and thread creation are
  not hard RSS bounds. Do not create a worker per keystroke.
- Busy timeout explicitly 100ms. Kernel I/O, integrity scanning, scheduler and
  SQLite non-lock work have no hard wall-clock deadline; all stay off UI/frame.
- Total historical disk growth, retention/backups, crash/power-loss injection,
  autosave/close protocols, search and large-library performance remain open.
- Themes, fonts and asset schemas are deliberately **not** invented;
  parent M1-01/M1-06/M1-08/M1-09/M1-11 own their concrete snapshot contracts.
- GPUI editor integration, native/Windows, installed reference and physical
  qualification were not executed for this framework-independent slice.

## Dependency evidence and checks

Authoritative rusqlite rustdoc inspected on 2026-10-04:
[crate 0.40.2](https://docs.rs/rusqlite/0.40.2/rusqlite/) and
[Connection API](https://docs.rs/rusqlite/0.40.2/rusqlite/struct.Connection.html).
Reviewed open flags (omit URI interpretation), IMMEDIATE transaction rollback,
busy timeout and limits. Pin `=0.40.2`, bundled SQLite, limits; rusqlite is MIT,
SQLite public domain (dependency source notices retained, no copied application
code). Earlier API inspection of 0.38.0 was superseded by Cargo's available
maintained 0.40.2; no existing dependency versions were upgraded.

Disposable fixture tests live alongside the implementation. Reproduce:

```sh
export CARGO_TARGET_DIR=/home/user/workspace/repo/target
cargo test --locked --all-targets -j4
cargo clippy --locked --all-targets -j4 -- -D warnings
cargo fmt --all -- --check
git diff --check
```

Tests cover reopen, original Unicode and intentional CRLF/LF/trailing breaks,
duplicate titles, snapshots after edit/delete, stale heads, FK and injected
second-item trigger rollback, migration transaction rollback, byte-preserved
newer/foreign/corrupt files, real competing connection lock timeout, actual SQLite
`max_page_count` disk-full rollback/reopen, pre-start cancel, race-legal cancel
outcome, queue saturation and nonjoining Drop. SQLite disk-full simulation is
not host-volume exhaustion or hardware power-loss evidence.

## M1-01b — backup / restore-to-new-profile prerequisite

State: **implemented-unqualified**, LOCAL main `2b62c77` prerequisite, not full
M1-01 or M1-13 portable bundles. No destructive schema migration was invented.

### API and safety contract

Submit `Command::BackupNew(destination)` or
`Command::RestoreNew { source, destination }` on the existing Worker and poll
`Reply::Copied`. Restore does not switch the worker's current profile: open a
new Worker at the restored path after acknowledgment. Synchronous
`Repository::backup_new` / `restore_new` are background-only. All filesystem and
SQLite work stays off the submit/poll caller. Both paths are capped at 4096 bytes;
one outstanding command/completion remains the bound, including backup/restore.

Parent must already exist and be a trusted, local profile directory, not a
hostile writable directory or network share. Source is never replaced. Existing
destination (including symlinks, source aliases/hardlinks) or destination SQLite
`-wal`, `-shm`, `-journal` yields `Exists`. Final no-replace hard-link publication
also protects against a racing destination file creation. Sidecar/directory
races by hostile actors are outside this contract. Filesystems lacking hard
links fail with `Io`, no copy/rename fallback that could overwrite a file.
Unix staging is 0700 and published database 0600; Windows inherits directory ACLs
and remains unqualified. No paths/SQLite messages/content added to Error or logs.

Online Backup copies SQLite's committed view, including WAL content, into a
random exclusively-created sibling staging directory. It copies 64 pages/step,
fails `Locked` on BUSY/LOCKED instead of retrying indefinitely, and checks a
256MiB logical database budget before copying and after each step. Concurrent
external commits may restart the copy; completion is a consistent snapshot,
**not** necessarily the head at submission time. Worker commands cannot mutate
its source connection during copying. Restore opens the input read-only without
CREATE/URI/migration. Missing/corrupt/foreign/newer inputs fail without reset;
read-only SQLite may use/create WAL shared-memory auxiliary files, so this is
not a promise of zero filesystem auxiliary activity. Unrecoverable hot-journal
inputs fail; restore is not a repair engine.

Hardening (M5-02, [security.md](security.md)): every connection Sela opens
(the library, a restore input, the private copy a backup or restore writes,
the library read again for its pre-migration backup, and each installed
scripture translation) sets SQLite's
`SQLITE_DBCONFIG_DEFENSIVE` and turns `SQLITE_DBCONFIG_TRUSTED_SCHEMA` off, so
a hostile file cannot corrupt itself through schema tricks or run functions
with side effects from its schema. A backup or restore whose copy contains any
trigger or view (Sela creates none) fails as `Unsupported` before
publication, because a foreign trigger would run on every later save
(`restore_refuses_a_library_with_triggers_or_views`). The connection helpers
are checked by `connections_to_untrusted_files_are_hardened`, and their use by
backup, restore and the pre-migration backup (both the source and the private
copy `copy_new` sees) by
`every_copy_reads_and_writes_through_hardened_connections`.

Private output is converted to rollback-journal mode, explicitly closed, reopened
through existing supported-schema/quick-check/FK validation, then every historical
song payload and schedule snapshot is bounded-decoded. Head resolution,
tombstones and contiguous occurrence positions are checked. Verification is not
an adversarial SQLite sandbox or exhaustive schema attestation. The output is
closed and file `sync_all` succeeds **before** publication. Success requires all
these checks; malformed history never becomes a published backup.

The five-second cooperative budget is sampled between copy steps and historical
rows; `Budget` also means oversize. Busy timeout is 100ms; queries, integrity
scans, OS I/O/sync, allocation, close and scheduling are not hard deadlines.
Two connections use 2MiB cache targets; semantic validation holds one <=256KiB
song or <=32-item/8MiB schedule at a time. These are not hard RSS or physical disk
quotas; staging/journal/transient overhead and a final size-check step can exceed
logical budget, and abandoned staging can accumulate. No measured large-library
performance, rotation or retention policy is claimed.

Unlike writes, copy cancellation is sampled during steps/validation and once
immediately before publication. `Canceled` means no destination published by
this operation (private I/O may have occurred). Cancellation after the final
sample loses: report actual `Copied`/failure, never false canceled success.
Worker Drop detaches; publication can win a concurrent Drop. Always consume the
completion when outcome matters. Ordinary failures best-effort remove staging;
process abort can leave `.sela-backup-*` private directories. They are not backups
and are never auto-restored; remove only known abandoned staging with no active
worker. A process dying after publication but before acknowledgment leaves an
unknown-to-caller outcome: inspect/reopen the chosen destination, do not overwrite.

Hard-link creation is the publication boundary; no subsequent fallible cleanup
changes its outcome. Parent-directory metadata is not synced: **no power-loss,
reboot durability or hardware/fsync guarantee**. This deliberately avoids
returning an ambiguous generic failure after publishing. SQLite FULL/file sync
is not qualification for faulty hardware, volume exhaustion or Windows behavior.

### Scoped checklist and executed evidence

- [x] Worker-owned online backup, bounded commands, verified fresh publication.
- [x] Validated read-only-input restore to a fresh profile; no in-place recovery.
- [x] Disposable Unicode/revision/tombstone and asymmetric `B,A,B` snapshot
  backup/reopen/restore including a live WAL source.
- [x] Real exclusive lock rejection and uncommitted competing-writer exclusion;
  corrupt/newer input byte retention, destination/source collision and pre-copy
  cancellation; corrupt historical payload fails after private copy, no publish.
- [x] Child process abort after first partial backup step leaves no destination
  and unchanged source. Child process abort with spilled uncommitted transaction
  restores committed head/content and removes uncommitted revision on reopen.
  These are actual process termination tests, not transaction-Drop simulations.
- [ ] Real destructive migration backup/upgrade/rollback gate: schema 1 has only
  fresh initialization. Future migrations must gate mutation on acknowledged
  verified backup and test the actual migration, not hypothetical destructive SQL.
- [ ] Windows/local-filesystem qualification, power-loss/volume failure injection,
  measured large-library budgets, continuous writer restart/starvation stress,
  UI recovery chooser/rotation and portable asset bundle integration.

Authoritative provenance inspected 2026-10-04: SQLite
[Online Backup](https://www.sqlite.org/backup.html),
[C backup API](https://www.sqlite.org/c3ref/backup_finish.html) (step locks,
automatic restart, DONE, finish rollback), and
[WAL](https://www.sqlite.org/wal.html) sections 2–4 (WAL is persistent state,
FULL sync and checkpoint semantics). Pinned rusqlite **0.40.2** local registry
`src/backup.rs` inspected (`Backup::new`, `step`, `progress`, `Drop` finish;
Drop ignores finish return, so explicit DONE + close/reopen validation required),
corresponding [versioned module](https://docs.rs/rusqlite/0.40.2/rusqlite/backup/index.html).
Only its existing `backup` feature enabled; Cargo.lock unchanged, no new crate or
upgrade, original implementation, existing MIT/public-domain notices retained.

Executed on Linux x64 orb with shared target and `-j2`:
`cargo test --locked --lib storage::tests -j2` (14 pass, zero ignored),
`cargo test --locked --all-targets -j2` (74 pass, zero failed/ignored),
`cargo clippy --locked --all-targets -j2 -- -D warnings`,
`cargo fmt --all -- --check`, `git diff --check`.

## M1-06b — stable IDs / persisted arrangements / backed-up schema 2

State: **implemented-unqualified**, from LOCAL main `f161dc3`, branch
`ticket/m1-06-persistence`. This section supersedes M1-01b's historical
"future migration" checklist above. No dependency, operator geometry, live
scene, renderer, or output-control change; all exercised profiles are disposable.

`Section` now carries `arrangement::SectionId`; `Song` also carries bounded
`Vec<Variant>`. Existing SaveSong/Song/Schedule replies round-trip the complete
document. `Repository::arrangement(Version)` and worker `Command::Arrangement`
return `Reply::Arrangement` for exactly that stored immutable revision, never
the head. The pure `Song::arrangement(version)` adapter validates caller-provided
pairing; use the repository/worker adapter when provenance matters. SaveSong
persists text, section-position/ID mappings, ordered named variants and ordered
occurrences in the same IMMEDIATE transaction as head advancement. Foreign keys
and uniqueness supplement domain validation. Missing references reject the
whole save/read; no variant truncation, implicit retargeting or lyric refresh.

`section_ids`, `variants`, `occurrences` are keyed by immutable song ID/revision.
Positions only store order; identity is the persisted opaque ID. Old payloads,
schedule titles/items/order and tombstones are untouched. Each legacy immutable
revision receives fresh SQLite random section IDs once, even when its labels,
indices or text equal another revision. No ambiguous old cross-revision
continuity is invented. Legacy has no variants, so migration invents none.
New edits/whole-document undo retain IDs and variants. Duplicate creates a new
song ID, retaining document-local IDs; identity remains scoped to the song.

Opening schema 1 on the worker reserves the writer with BEGIN IMMEDIATE, then
copies through a separate read-only connection to `<profile>.schema1-backup`.
The verified, synced, no-overwrite publication must succeed before migration
DDL or mappings begin. The reservation excludes competing commits between the
backup snapshot and migration, including WAL writers. Copy verification opens
with migration **disabled**, checks schema 1 history as legacy text, and leaves
the published backup schema 1. RestoreNew similarly preserves schema 1 or 2;
only a later explicit Repository/Worker open upgrades a restored schema-1 file.
DDL/mappings/user_version commit atomically. Error or process death before
commit rolls them back; a published backup remains for recovery. Fresh empty
initialization does not need a backup because no legacy history exists.

An existing backup/alias/sidecar, permission/full/budget/lock/integrity failure
blocks opening/mutation, not just backup notification. Backup is never reused,
upgraded, overwritten, rotated or removed automatically. After failed migration,
the retained deterministic backup can make retry return `Exists`: preserve both
files, inspect/recover via RestoreNew to a fresh profile (whose migration backup
path is fresh), rather than delete/overwrite the backup blindly. Recovery UI and
profile switching remain parent work. Online backup preserves content/schema,
not identical SQLite file header/page bytes; historical payload bytes are exact.

Original text codec limits still apply, including a full 256KiB legacy payload.
Unarranged songs are validated for text and unique section IDs without tightening
their legacy byte budget. Creating a SourceSnapshot/arranged song additionally
requires the existing 256KiB text-plus-24-bytes-per-section domain budget;
oversized legacy text remains readable/editable but arrangement creation can
fail atomically until explicitly shortened. Variants retain the existing 16 /
512 occurrences each / 64KiB aggregate domain budgets. Bounded SQL reads include
one overflow row and check contiguous positions, full mapping count and IDs.
Schedule completion can additionally own up to 32 arrangement payloads (2MiB
structural accounting plus vectors). Transient validation clones and SQL row
strings are not hard RSS guarantees; no measured latency claim. Migration loops
one bounded revision at a time; the backup's 256MiB/five-second cooperative budget
does not impose a hard migration deadline or post-upgrade database disk quota.

Editor allocation is CPU-only SHA-256 truncated to 128 bits over nanosecond
wall-clock/PID/process atomic counter, not labels/indices/content and not a
cryptographic random/identity guarantee. Counter separates concurrent allocations;
duplicate IDs within a song fail validation/constraints rather than overwrite.
Undo restores old IDs rather than calling the allocator. Imported/caller-provided
IDs still require truthful provenance. Clock/PID reuse or adversarial collision
qualification is not claimed; SQLite random IDs remain migration's allocator.

Scoped evidence: six new storage tests plus one GPUI test cover legacy WAL and
revision-local IDs, old schedule 2/1/2 bytes/order, schema-1 backup/restore and
schema-2 arrangement backup/restore, conflict/corrupt backup gate/real writer lock,
DDL rollback, actual SIGABRT after mapping insertion with rollback and retained
backup, maximum legacy codec boundary, duplicate IDs/labels, V1/C/V2/C/C exact
revision, reordering, late missing reference/corrupt order no partial read/copy,
late occurrence insert rollback, worker round trips and editor save/duplicate/
undo/redo/rejected Remove. Existing historical schedule, capacity-one worker,
disk-full and process-abort backup/write contracts also run unchanged in intent.

Verification: serialized shared target, source timestamps refreshed before each
Cargo batch; actual root compilation and new test names observed. Commands:
`flock /tmp/sela-cargo-continuation.lock bash -c 'touch src/*.rs; export CARGO_TARGET_DIR=/home/user/workspace/repo/target; cargo test --locked --all-targets -j4'`
(104 passed, 1 ignored subprocess fixture invoked by three process tests);
same lock/touch/export with `cargo clippy --locked --all-targets -j4 -- -D warnings`
and `cargo fmt --all -- --check`; `uvx ruff check scripts/song-library.py`,
Python AST parse and `git diff --check` passed. Native replay is parent-owned
and was not run on shared :99. Windows/hard-link/ACL/physical GPU, installed
reference, real volume/power-loss failure and performance remain unqualified.

## M1-05g1 — per-slide formats / backed-up schema 3

State: **implemented-unqualified** (slice 1 of M1-05g; rendering and the
editor Format pane follow). Source: EW8-OBS-028–030 and EW8-OBS-033
(formatting is per slide in EasyWorship 8.0.49).

`storage::Section` carries a `format::SlideFormat`: optional overrides for font
family, bold, italic, underline, size (Auto or Fixed 1–288), color, horizontal
and vertical alignment, outline (enabled, color, size 1–50, opacity 0–100) and
shadow (enabled, color, angle 0–359, offset 0–100, blur 0–50, opacity 0–100).
`None` keeps the default look; an explicit `enabled: false` stays distinct from
`None`. These bounds are Sela's, not observed EW ranges.

`section_formats(song, revision, position, format)` holds a row only for slides
with a non-default format, keyed to `section_ids` by a foreign key. The blob is
a versioned canonical codec (codec byte, presence mask, present fields; at most
256 bytes). Reads reject unknown codecs/fields, truncation, trailing bytes,
out-of-range values, a stored default and rows past the revision's slides as
`Corrupt`; nothing is silently dropped. Saving writes the rows in the same
IMMEDIATE transaction as the revision; old revisions keep their formats.

Opening schema 2 publishes the verified `<profile>.schema2-backup` (schema 2,
checked with migration disabled) before the DDL, then creates the table and
sets `user_version=3` in one transaction. Schema 1 migrates to 3 in one
transaction behind its existing single backup. Backup conflict, writer lock,
DDL conflict and process abort after the DDL (`SELA_ABORT_MIGRATION_SCHEMA3`
test hook) leave the profile at schema 2 with identical bytes. RestoreNew
preserves schema 1, 2 or 3.

Tests: `format::tests::*` (round trip per field, strict decode, bounds) and
storage `schema2_migrates_with_a_verified_backup_and_keeps_ids`,
`schema2_migration_gates_leave_the_library_unchanged`,
`schema2_migration_abort_keeps_schema2_and_the_verified_backup`,
`slide_formats_round_trip_per_revision_and_default_stores_nothing`,
`invalid_or_corrupt_formats_are_rejected_not_dropped`; the schema 1 migration
test now also checks the live profile reaches schema 3 with one backup.

## M1-05h1 — slide backgrounds / backed-up schema 4

State: **implemented-unqualified** (slice h1 of M1-05h; rendering is h2 and
the editor Slide pane h3, see [song library](song-library.md#m1-05h2--slide-backgrounds-render)). Source: EW8-OBS-037–043 (RUN-W06I) and the owner
decisions recorded in the work log.

`background::Background` is a fill plus an aspect. Fills are EW's None, Color
Fill (RGB) and Media Fill: no image yet, or a profile image by bare file name
(`images::valid_name`) pinned to the SHA-256 of the bytes chosen. Aspects
are Maintain, Stretch and Zoom (Sela default Zoom; EW shows Auto + Stretch).
Gradient Fill, opacity, rotate and flip are not stored yet.
`storage::Section.background` is the slide's own background (`None` follows
the master); `storage::Song.master` is the song's master (`None` is black).
`slides::Slide.background` carries the resolved value.

`song_backgrounds(song, revision, background)` and
`section_backgrounds(song, revision, position, background)` hold rows only
for a master and for slides with their own background; the section table is
keyed to `section_ids`. The blob is a versioned canonical codec (codec byte,
fill tag and payload, aspect; at most 320 bytes). Reads reject unknown codecs,
tags or aspects, truncation, trailing bytes, unusable image names and rows
past the revision's slides as `Corrupt`. Saving writes the rows in the
revision's transaction; old revisions keep their backgrounds and schedule
snapshots resolve them.

Opening schema 3 publishes the verified `<profile>.schema3-backup` before the
DDL, then creates both tables and sets `user_version=4` in one transaction.
Schemas 1 and 2 reach 4 in one transaction behind their single backup.
Backup conflict, writer lock, DDL conflict and process abort after the DDL
(`SELA_ABORT_MIGRATION_SCHEMA4` test hook) leave the profile at schema 3 with
identical bytes.

Tests: `background::tests::*` (round trip, strict decode, resolution) and
storage `schema3_migrates_with_a_verified_backup_and_keeps_formats`,
`schema3_migration_gates_leave_the_library_unchanged`,
`schema3_migration_abort_keeps_schema3_and_the_verified_backup`,
`backgrounds_round_trip_per_revision_and_none_stores_nothing`,
`invalid_or_corrupt_backgrounds_are_rejected_not_dropped`; the schema 1 and 2
migration tests now check the live profile reaches schema 4 with one backup;
`slides::tests::slides_resolve_their_own_background_else_the_master`.

## M1-07a — search index / backed-up schema 5

State: **implemented-unqualified** (backend slice of M1-07; query rules,
ranking and measurements are in [search](search.md)).

Schema 5 adds `search_rows(row INTEGER PRIMARY KEY, song UNIQUE REFERENCES
songs(id))` and the FTS5 table `song_search(title, lyrics, metadata)` with
`tokenize='unicode61 remove_diacritics 2'`. Both are derived data: they hold
the nondeleted songs at their head revision and can always be rebuilt from
`song_revisions`. `save_song` and `delete_song` update them in the song
write's immediate transaction (`delete_song` now opens one).

Opening schema 4 publishes the verified `<profile>.schema4-backup` before the
DDL, then creates the tables, fills them from the head revisions and sets
`user_version=6` in one transaction. Schemas 1–3 reach 5 in one transaction
behind their single backup, and a fresh profile is created at 5. Backup
conflict, writer lock, DDL conflict (a pre-existing `search_rows`) and
process abort after the DDL (`SELA_ABORT_MIGRATION_SCHEMA5` test hook) leave
the profile at schema 4 with identical bytes and no search tables. Newer or
unknown versions are still refused as `Unsupported`.

Open-time integrity: `quick_check` includes the FTS5 check. At schema 5 a
failure drops the derived index and rechecks. A file that passes then is
rebuilt and opened; anything else rolls the drop back and stays `Corrupt`.
Structural disagreement between the index and the songs also rebuilds on
open. `Command::RepairSearch` and `Command::RebuildSearch` cover damage only
the full check finds.

Tests: storage `fts5_is_compiled_into_the_bundled_sqlite`,
`schema4_migrates_with_a_verified_backup_and_builds_the_search_index`,
`schema4_migration_gates_leave_the_library_unchanged`,
`schema4_migration_abort_keeps_schema4_and_the_verified_backup`,
`search_index_follows_save_edit_delete_in_the_same_transaction`,
`damaged_or_missing_search_index_is_rebuilt_without_touching_songs`,
`damage_outside_the_search_index_keeps_the_library_closed`, and the search
behavior tests listed in [search](search.md). The earlier migration tests
that asserted schema 4 now expect schema 5, and the newer-version refusal
tests use version 6.

## Schedule files

The user-facing schedule is a `.selaschedule` document (owner decision
2026-10-13); `src/schedule_file.rs` is framework-free. The library database
keeps song revisions only; the `schedules`/`items` tables and
`Command::SaveSchedule/Schedule/ScheduleCatalog` remain for old data but the
operator no longer writes them.

- **Format v2** (v1 files still open; written since M1-06d): UTF-8 JSON
  `{"format":"sela-schedule","version":2,"title":..,
  "items":[{"kind":"song","song_id":hex,"revision":n,"arrangement":hex?,"song":{title,authors,
  copyright,license,master?,sections:[{id,label,lyrics,format?,background?}],
  variants:[..]}}]}`. Formats and backgrounds are hex of their library codecs.
  `arrangement` is the item's own chosen variant ID and is written only when
  set; a v2 reader drops an ID the embedded song does not contain (falls back
  to the song's first arrangement), a v1 file has none and a non-string value
  is corrupt. Later item kinds, themes or asset snapshots bump `version`; a newer file is
  rejected with its version number, version 0 and unknown kinds are corrupt.
- **Limits**: 8 MiB file (checked from metadata, read capped at limit + 1), 32
  items, 1024-byte title, same as the old storage limits. Violations return
  `ReadError::{TooLarge,TooManyItems,TitleTooLong,Corrupt,Newer}` and change no
  state.
- **Worker**: `schedule_file::Worker` (queue 2, reads and writes on its own
  thread, replies polled). A save first asks the storage worker for the pinned
  revisions (`Command::Songs`), then the file worker writes. An open reads the
  file, then `Command::ImportSongs` resolves each item.
- **Atomic write**: `write_atomic_with` writes `<name>.tmp` beside the target,
  syncs, then renames over it; any failure removes the temp file and leaves the
  previous file byte-identical (read-only targets are refused first). Tests
  inject a partial write, a failed rename and a read-only target. Last writer
  wins; there is no lock.
- **Hidden revisions**: `Repository::import_hidden` returns the source version
  when an identical revision exists, otherwise stores the embedded content as a
  tombstoned song (`deleted=1`, revision 1) whose id is the first 16 bytes of
  SHA-256 over a prefix, the source id and revision and the song JSON. It never
  appears in the catalog or search, opening the same file again reuses it, and
  opening never changes the visible library.
- **Recent files**: `recent=<path>` lines in the settings file (max 10, newest
  first, deduplicated). The settings format version stays 1: the key is
  additive, older builds ignore it, and a v1 file without the key loads empty
  (covered by a settings test).

## M1-05 residual — schema 6 (song metadata, modified stamp)

Schema 6 (backup schema5-backup, abort hook SELA_ABORT_MIGRATION_SCHEMA6) adds songs.modified INTEGER NOT NULL DEFAULT 0 with index songs_modified, filled from the search_rows.row order so existing libraries keep their Date modified order, and a song_metadata side table (administrator, song number) keyed by song revision. Saves stamp MAX(now_ms, MAX(modified)+1). Sort by Date modified uses the column and survives an FTS rebuild. Limits: administrator 256 chars, song number digits only, up to 12. Schedule files are v3 and carry the copyright footer on prepared cues.

## songs-browser — schema 7 (label index, Sort by keys)

Schema 7 (backup `schema6-backup` or the older `schema{N}-backup`, abort hook
`SELA_ABORT_MIGRATION_SCHEMA7`) only reshapes the derived search index:
`song_search` gains a fourth FTS5 column `labels` (each distinct section
label of the head revision, in section order, newline separated) and
`search_rows` gains `author`, `copyright`, `administrator` and `song_number`
(the Sort by keys of EW8-OBS-064, whitespace collapsed). FTS5 has no ALTER
for columns, so a schema 5 or 6 file is migrated by dropping and rebuilding
both tables from the song payloads inside the migration transaction (song
tables are only read; `songs.modified` stamps are untouched, so Date
modified keeps its order). A schema 1 to 4 file gets the new shape directly
in its schema 5 step. `check_search` compares labels and sort keys with the
head revision as well, so stale keys are found and `repair_search` rebuilds
them.

Open-time integrity for older files (review fix, 2026-10-23): schema 5 and 6
files hold the derived index too, so a `quick_check` failure there drops
`song_search` and rechecks exactly like a schema 7 file. When only the index
was damaged, the upgrade continues: the verified `.schema{N}-backup` is taken
from the committed file as it was (damaged index included) and the schema 7
step rebuilds the index. Verifying that backup copy (an open without upgrade)
rolls the drop back, so the copy keeps the original bytes, and it skips the
`song_search` shape check. Schema 1 to 4 files have no index to blame and a
`quick_check` failure stays `Corrupt`, as does any damage outside the index
(nothing is backed up or changed). The drop happens while the migration's
write transaction is open, before the backup reads the committed file; if a
cache spill made the reader wait, the backup fails as `Locked` and the open
is rolled back (not observed; the drop frees pages to the freelist and
dirties only a few). Test:
`schema5_and_6_libraries_with_only_a_damaged_index_still_migrate`.

Tests: `schema6_migration_indexes_labels_and_sort_keys_and_keeps_the_stamps`,
`schema6_migration_abort_keeps_schema6_and_the_verified_backup` (child
process aborts after the rebuild, before commit: the file stays schema 6
without the new columns and the verified backup opens),
`stale_labels_or_sort_keys_fail_the_check_and_are_repaired`,
`library_sorts_by_author_copyright_administrator_and_song_number`.
## M1-08 — schema 8 (themes)

Schema 8 (backup `.schema7-backup` or the older `.schema{N}-backup`, abort
hook `SELA_ABORT_MIGRATION_SCHEMA8`) adds three tables and changes no existing row: `themes` (id, save revision,
`Theme::encode` payload of at most 1024 bytes), `song_themes` (a song's theme
by song id, so applying a theme creates no song revision) and `theme_default`
(one row: the default song theme). At most 256 themes; deleting the default
returns to the built-in theme; a song naming a deleted theme falls back to the
default with a visible note. Schedule files are version 4: each item carries
its theme snapshot. Design and inheritance rules: [themes](themes.md).
Version 5 (scripture integration, 2026-10-23) adds scripture items
(`"kind":"scripture"` with the pinned verses; developed as version 4 on the
scripture stream and renumbered because version 4 is the theme snapshot);
a schedule without scripture items is still written as version 4. Versions 6
to 8 add videos, their part and volume, and timed slides ([media](media.md)).
Version 9 (M1-09a, 2026-12-29) adds an item's own title and note (`own_title`,
`note`, at most 1024 bytes each, longer is corrupt), written only when an item
has one; an older file that names them is read without. See
[scripture](scripture.md).

Integration note (2026-10-23): the themes stream developed this as schema 7;
the integration branch already used schema 7 for the songs-browser search
index reshape, so the themes tables were renumbered to schema 8 when
`wave/themes` merged. Because no step after schema 7 rebuilds the search
index, a schema 7 file being upgraded (like a current file) rebuilds a
damaged or inconsistent index itself (`SEARCH_SHAPE`). Tests:
`schema7_migration_adds_empty_themes_behind_a_verified_backup`,
`schema7_migration_abort_keeps_schema7_and_the_verified_backup`; a schema 1
to 6 file migrates through both steps behind one backup.
