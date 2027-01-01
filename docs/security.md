# Security and data safety (M5-02)

This note is Sela's threat model, the list of its unsafe code, and the record
of the fuzzing, dependency and license audits (M5-02, with the notices part of
M5-07). It states what was checked and how, what was fixed, and which risks
are accepted. It is not a qualification: Windows runs, physical hardware and
the installer remain open (see "Open items").

Last audit: 2026-10-22, stream `fuzz-audit`, Linux container, Rust 1.98.1,
cargo-deny 0.20.2, RustSec advisory database fetched that day. Review round 1
(2026-10-23) merged the integration branch (`ccr-5e192d6c-emgkai`: scripture,
media decode, autosave, themes, stage output, song import framework) into the
stream and extended the entry points, unsafe list and suites below to it.

## Assets and attackers

What must stay safe, in order:

1. **The live output.** A hostile or damaged file must never blank, freeze or
   replace what the audience sees, and must never stall the operator UI.
2. **The library and schedules.** No accepted input may corrupt the song
   library, make a committed revision unrecoverable, or plant content that
   changes later saves.
3. **The operator's machine.** No input may run code, read files outside what
   the operator chose, or reach the network.
4. **Licensing.** What Sela ships must be redistributable under
   AGPL-3.0-or-later with correct notices.

Attackers and accidents considered: a song, schedule, image or library file
from another church, a download or a USB stick; a damaged profile after a
crash, disk error or hand edit; a crashed or mismatched audience process; a
malicious or broken program placed where FFmpeg is expected; a dependency
update that adds a vulnerable, unmaintained or incompatibly licensed crate.
Out of scope: an attacker who already runs code as the operator's user, and
physical access to the machine.

Sela has **no network listener**. It has one network client, `ureq` with
`rustls` and the system's certificates (`src/assistant/http.rs`), used only by
the [assistant](assistant.md) and only after the operator set up a provider.
GPUI carries an `http_client` trait and `url`, but Sela never installs an HTTP
client for it, so GPUI cannot fetch anything. `deny.toml` bans `openssl-sys`,
`native-tls`, `reqwest` and `hyper`, so a second stack cannot arrive silently.

## Entry points

Every place untrusted bytes enter Sela, with its controls and tests.
"Fuzz" names the suite in `src/fuzz/` (see [Fuzzing](#fuzzing)).

| Entry point | Code | Controls | Tests |
| --- | --- | --- | --- |
| OpenLyrics, OpenSong, ChordPro song files | `import::{openlyrics,opensong,chordpro}` | 1 MiB file cap before parsing; UTF-8 only; XML with DTDs refused (`Entities`, no entity is ever resolved, no XXE), a linear depth scan before roxmltree (its parser recurses), node limits; section, slide, order and warning caps; text budget and field limits so every accepted song stores (`ParsedSong::fit_to_model`) | Module tests and proptests; fuzz `songs` (mutated fixtures, token soups, written-song round trips, 32 worst-case 1 MiB inputs with a time bound) |
| Song import files and folders (File › Import) | `import::{batch,worker}` (the `sela-import` thread) | Regular files only, opened non-blocking and checked again after opening; 1 MiB per file checked before and while reading; 500 files, 20,000 directory entries and 32 MiB of staged text per import; format by extension and root element; a missing title becomes the file name | Module tests ([import.md](import.md)); fuzz `songs` (staging of mutated files under several names) |
| EasyWorship song words (RTF) | `import::ew_rtf` | 1 MiB cap; group depth 64; `\binN` bounded by the input; raw high bytes refused; same caps and text budget | Module tests; fuzz `songs` |
| EasyWorship library databases | not built yet (stream `ew-library-import`) | Required: open read-only on a private copy with the SQLite hardening below; bound row counts and blob sizes; never run its schema | To add with the importer |
| Scripture references | `scripture::parse`, `scripture::complete` | Linear tokenizer, saturating numbers, chapter checks per book | Module tests; fuzz `scripture` (any text, token soup, every spelling round trip, 1 MiB inputs) |
| Scripture modules (OSIS, Zefania, USFX) | `scripture::import::parse` (on the scripture worker) | 48 MiB cap read with `take` before parsing; UTF-8 only; DTDs refused (`Entities`), linear depth scan (64), 3,000,000-node limit; 40,000 verses, 4 KiB per verse (cut at a character, trimmed), 64 warnings, 4 KiB metadata; only the 66-book canon | Module tests; fuzz `bibles` (mutated modules, token soups, generated USFX read back exactly, accepted files installed and read back, 8 MiB worst cases) |
| Bundled translations (KJV, WEB) | `scripture::bundled::decode` | Compiled into the binary; SHA-256 checked before inflate; inflate capped at 16 MiB (miniz_oxide); strict line format; the store's verse and metadata checks | Module tests; fuzz `bibles` (edited bundle text and deflate streams with a matching hash) |
| Installed translation files | `scripture::store::open` (`<profile>/Scripture/*.selabible`) | Hardened SQLite connection; triggers and views refused; application id and version, `quick_check`, metadata, verse count and a SHA-256 over every verse before use; only the FTS index is ever rebuilt; 1 MiB value limit | Module tests incl. `foreign_schema_objects_are_refused_and_connections_hardened`; fuzz `bibles` (byte-damaged files open exactly as written or not at all) |
| AI provider, web pages, lyrics and search answers | `assistant::{wire,web,http}` (the `sela-assistant` thread) | TLS by the system's certificates; no redirects with a key, none over plain http to a public host; 16 MiB per stream line, 4 MiB per page, 60 kB per tool result; `fetch_url` refuses local addresses; songs from it pass `Song::validate`. The model may use every tool without asking (owner decision), so hostile text could steer it: see docs/assistant.md "Safety without prompts" | Module tests, a real socket, `tests::assistant` |
| Autosave revisions and session (`<profile>/Recovery/`) | `autosave::decode_revision`, `decode_session` | 512 KiB cap; a SHA-256 line over the body; format and version checks; item caps; every theme and scripture snapshot validated, verses must match their pin | Module tests; fuzz `recovery` (committed revisions read back, edits with a recomputed checksum, worst cases) |
| `.selaschedule` files | `schedule_file::decode` | 8 MiB cap before parsing; serde_json recursion limit (128); version, item (32) and title (1 KiB) caps; every embedded song passes `Song::validate`, every theme snapshot `Theme::is_valid` and every scripture item `Snapshot::valid` (version 5); strict hex and binary codecs | Module tests; fuzz `schedule` (generated files with themes and scripture items round trip, mutated files reopen identically, worst cases) |
| Slide format, background, theme and song payload codecs (schedule files, autosave revisions and the library) | `format::SlideFormat::decode`, `background::Background::decode`, `theme::Theme::decode`, `storage::Song::decode` | Size caps checked first; strict decoding (no trailing bytes, no unknown tags) | Fuzz `codecs` (anything that decodes re-encodes to the same bytes) |
| Library database and backups | `storage` | Defensive SQLite and an untrusted schema on every connection; backup and restore refuse foreign triggers and views; verified copy before publication; 256 MiB budget; blob length limit | `storage` tests incl. `restore_refuses_a_library_with_triggers_or_views` |
| `settings.txt` | `settings::{load,parse,peek,peek_layout}` (also read by the "already running" notice) | 1 MiB read cap on every read; a damaged file gives defaults and is renamed aside; LF, CRLF and bare CR end lines; monitor names (audience and stage) and paths with control characters are ignored on load and left out on save | Module tests; fuzz `settings` (saved settings incl. copyright and stage options load back unchanged, mutated files, worst cases) |
| Images (PNG, JPEG) | `images::inspect`, `scene::decode_image`, `images::downscale` | 8 MiB file cap (48 MiB for photos that are shrunk); header-only preflight before any pixel buffer: 16,384 px edges, 64 MiB decoded budget, decoder `total_bytes` check for 16-bit PNG, APNG refused; decoder allocation limits; Exif orientation; ICC ignored | Module tests; fuzz `images` (mutated PNG/JPEG with CRCs repaired, declared-dimension bombs) |
| Fonts | `fonts` (installed fonts), `ttf-parser` | 8 MiB per file, 64 faces per collection, 8,192 faces, 32 MiB cache; scanning on workers only; family names with control characters skipped | Module tests; fuzz `fonts` (synthetic fonts with arbitrary name records, mutated font files); ttf-parser is also fuzzed upstream |
| FFmpeg subprocess | `media::{ffmpeg,process,probe,decode}` | Runs `ffmpeg`/`ffprobe` as supervised child processes in their own process group or Job Object, never linked; absolute paths only; refuses a GPL or nonfree build; probe timeout (10 s) and 1 MiB report bound with kill; input must be an absolute local path, URL schemes, UNC shares and device paths refused; `-protocol_whitelist file`; `-nostdin`; the ffprobe report and `showinfo` lines are parsed as untrusted text (sizes, rates, rotations and times out of range are refused or saturated) | Module tests; fuzz `media` (input paths, build output, mutated and generated probe reports, generated `showinfo` frames) |
| Audience and stage process pipes | `transport::Frame` | Local anonymous pipes to child Sela processes (`--audience`, `--stage`), no listener; fixed header, version and kind checks; resource bodies capped at 64 MiB + 160 B and checked before allocation; strict payload decoding; renderer capabilities re-checked | Module and process tests; fuzz `transport` (mutated frames, arbitrary streams) |
| Archives and portable bundles (`.selapackage`, `.selabackup`) | `bundle::{archive,manifest}`, `bundle::{import_schedule,restore_profile}` (the `sela-bundle` thread) | Strict ZIP subset ([bundle.md](bundle.md)): names checked for absolute and drive paths, `..`, `.`, backslashes, colons, Windows-reserved characters and device names, depth and length; case-insensitive duplicates and file/folder conflicts refused; links, folders, encryption, ZIP64, data descriptors and other methods refused; local and central headers must agree, entries may not overlap; entry count, entry size and total size capped from the central directory, inflating stops past the declared size (no ratio cap, see bundle.md); CRC-32 and the manifest's SHA-256 per entry; versioned manifest that must list every entry with its role at a fixed place; whole bundle validated before the profile changes; restore only into a new folder through private staging; backups never follow links; embedded files are never executed or opened, images are only header-checked and stored byte for byte | `bundle::tests` (hostile archives built byte by byte, deflate bomb, tampered manifests, aborted restore); fuzz `portable` |
| Documents (PowerPoint through installed PowerPoint) | not built yet (M4) | Required: automate PowerPoint in its own process with a timeout, macros disabled, local files only; PDF and web pages are out of scope | With the feature |
| Browser surfaces and web content | none | Sela embeds no web view and renders no HTML; web pages are out of scope (plan.md). A future web surface must be sandboxed (plan.md, later scope) | n/a |
| Provider credentials and secrets | none | Sela stores no account, token or key today (offline, no providers). A scripture or licensing provider must keep credentials in the OS store, never in the profile, settings or support exports | With the provider |
| Diagnostics and support export | `src/diagnostics.rs`, `src/operator/diagnostics.rs` ([diagnostics.md](diagnostics.md)) | Opt-in: nothing is sent, and the operator saves a file only after previewing its exact text. Paths, account and computer names are redacted; the report has no field for content, and log lines must carry none. Panic notes leave out the panic message. No telemetry | `diagnostics::tests::planted_paths_and_names_are_absent_from_the_saved_report`, `a_panic_leaves_a_note_without_its_message`; GPUI `tests::diagnostics::*` |
| Install and update | `installer/sela.iss`, `scripts/build-installer.ps1` (M1-16, [install.md](install.md)) | Unsigned per-user Inno Setup installer built locally (`PrivilegesRequired=lowest`, `%LOCALAPPDATA%\Programs\Sela`, HKCU uninstall entry); no auto-update and no network at start; FFmpeg found by absolute path under the install folder (no PATH or DLL search order lookup); FFmpeg files pinned by SHA-256; uninstall removes only installed files (no `[UninstallDelete]`); notices and source pointer shipped (below) | `scripts/check_installer_files.py` and its unit checks; `scripts/installer-smoke.ps1` (silent install/uninstall); S08 with M5-07 |

## Unsafe code

`#![deny(unsafe_code)]` is set on the library and the binary crate, so new
unsafe code fails to compile without an explicit `#[allow(unsafe_code)]` and
an entry here.

| ID | Location | What | Why it is sound |
| --- | --- | --- | --- |
| U-01 | `src/timer.rs` (`raise_resolution`, Windows only) | One call to `timeBeginPeriod(1)` from `winmm` | Takes a plain integer, no pointers or memory preconditions; the 1 ms timer request lasts until the process exits. Needed so Black/Clear/Logo receipts are not delayed by the 15.6 ms default tick. |
| U-02 | `src/media/process.rs` (`Supervised::spawn`, Linux only) | `Command::pre_exec` hook calling `prctl(PR_SET_PDEATHSIG, SIGKILL)` and `getppid` | The hook runs in the forked child before `exec` and only makes async-signal-safe calls with integer arguments; it builds its error from a raw code without allocating. It makes FFmpeg die with a crashed Sela. |
| U-03 | `src/media/process.rs` (`mod unix`, `Supervised::kill`, tests) | `extern "C"` declarations of `kill`, `prctl`, `getppid`; `kill(-pgid, SIGKILL)` | Integer arguments only. The group is killed only while its leader is not yet reaped, so the id cannot have been reused. Tests use `kill(pid, 0)` to probe existence. |
| U-04 | `src/media/process.rs` (`mod job`, Windows only) | `kernel32` Job Object calls (`CreateJobObjectW`, `SetInformationJobObject`, `AssignProcessToJobObject`, `TerminateJobObject`, `CloseHandle`) and `unsafe impl Send for Job` | Null attributes and name; the limit block is a live, correctly sized `repr(C)` struct; the process handle is borrowed from a live `Child`; the owned job handle is closed once on drop. A kernel handle may be used from any thread. |
| U-05 | `src/audience/front.rs` (`show`, `refuse_activation`, Windows only) | `SetWindowPos`, `GetWindowLongW` and `SetWindowLongW` from `user32` | Integer arguments only; the handle is of the live window this thread owns. Needed because winit activates a window that it shows a second time, and has no style against activation by a click; either would take the keyboard from the operator window. |

Each site carries `#[allow(unsafe_code)]` on the narrowest item (function or
module) and a `SAFETY` comment. `Cargo.toml` sets `[lints.rust] unsafe_code =
"deny"` for every target of the package (library, binary, examples and the
integration tests in `tests/`; review round 2: the crate-root
`#![deny(unsafe_code)]` alone left examples and integration tests open), so
`cargo check --all-targets` and the Windows cross check fail on any other
unsafe code.

Dependencies contain unsafe code (GPUI, wgpu, the windows crates, image
codecs, SQLite through rusqlite, cosmic-text). They are not audited line by
line here; they are pinned exactly (Cargo.lock, `=` versions, git `rev`s),
checked against RustSec on every audit, and their input-facing parts are
exercised through Sela's own fuzz suites.

## Fuzzing

`src/fuzz/` (a `#[cfg(test)]` module of the library, so it runs with
`cargo test`) holds seeded property and fuzz suites for every parser and
decoder of untrusted input listed above:

| Suite | Targets | Invariants |
| --- | --- | --- |
| `songs` | the four song parsers and File › Import staging (`import::batch::stage`) | same result twice; size, section, slide, order and warning caps; no empty slide or CR; an empty title is always reported, also when a long grapheme is cut away; every accepted song converts and passes `Song::validate`; every staged file is a valid song with a title; generated OpenLyrics, OpenSong and ChordPro files read back exactly; 1 MiB worst cases within 20 s (debug build); oversized files refused within 0.5 s |
| `bibles` | OSIS, USFX and Zefania importers; bundle decoder; installed translation files | same result twice; verses ordered, unique, non-empty, trimmed, collapsed, without controls, within the verse and count caps; metadata and warning caps; every accepted file installs and reads back exactly; generated USFX reads back exactly; a decoded bundle installs; a byte-damaged translation file opens exactly as written or is refused; 8 MiB worst cases within 20 s; oversized files refused within 0.5 s |
| `recovery` | autosave revisions and the session file | committed revisions read back exactly; with a recomputed checksum, edited revisions read back valid (themes, snapshots matching their pins, caps) and re-commit identically; without one nothing is read; 512 KiB worst cases; a session file is read exactly as written (its format and version, a known state, its times and a complete `uncommitted` block or null, nothing defaulted) and written back identically, or not read at all |
| `scripture` | reference parser, completion | valid reference or typed error; accepted references re-parse from their canonical spelling; every name and abbreviation in both languages reads back; completion bounded and unique |
| `schedule` | `.selaschedule` decoding (versions 1-5) | opened files hold only valid songs, known arrangements, valid themes and valid scripture items at ascending positions, save again and reopen identically; generated files with themes and scripture items round trip; refusals are typed |
| `codecs` | slide format (with margins), background, theme, song payload | whatever decodes is valid and re-encodes to the same bytes; valid values round trip |
| `settings` | `settings.txt` | load, save and load gives the same settings (all sorts, copyright and stage options); no duplicates; at most 10 recent files; names with control characters (audience and stage monitors, paths) never saved as another name |
| `images` | header preflight and bounded decode | declared dimensions bounded before any pixel buffer; decoded size matches the buffer and stays in budget; typed errors only |
| `media` | FFmpeg input arguments, build output, ffprobe reports, `showinfo` lines | only absolute local paths without a URL scheme reach `-i`, after the protocol whitelist; GPL and nonfree builds refused; a parsed report has a positive picture size, a quarter-turn rotation and an output extent within 8,192 px, anything else is a typed error; frame times never panic and never go back |
| `fonts` | installed-font catalog and resolution | every listed family can be chosen (its slide format is valid) and resolves; mutated font and collection files never break the scan |
| `portable` | bundle archives, manifests, standalone schedule import, profile restore | the reader never panics and never writes past an entry's declared size; a mutated package imports with only images and one schedule file inside the profile, or fails leaving the profile empty and nothing beside it; a mutated backup restores to an openable library or leaves nothing; an accepted manifest re-encodes and decodes to the same value |
| `transport` | audience and stage pipe frames | every byte stream gives frames or typed errors; accepted commands stay within renderer capabilities and accepted stage panels within their bounds; a body size past the limit is refused by the bound itself (`InvalidData`), before allocation |

State-machine sequences (M5-02, review round 3):

| Suite | Targets | Invariants |
| --- | --- | --- |
| `autosave_state` | `autosave::Policy` driven as the operator drives it, jobs executed on a real `autosave::Store` over an in-memory filesystem that fails or tears any operation (disk full, read-only, locked, half-written files) and kills the process mid-operation | at every start after a crash or close: an offered revision is exactly a schedule once sent to a commit (never partial, never invented); zero loss is never claimed (settled unsaved work is offered exactly or disclosed as lost); an unanswered recovery prompt is re-offered unchanged; a successful clean close offers nothing |
| `delivery_state` | `delivery::Delivery` and `delivery::RendererSession` over a wire that duplicates, reorders, drops and forges commands and acknowledgments, expires deadlines and fails frame submission | never claim unconfirmed output (a live scene, logo or mask was actually applied; a forged valid `Applied` is a Byzantine renderer, out of model); disconnected means unknown, no claims and `Disconnected` on submit; one outstanding command per lane; the renderer applies each command once and never an older sequence; drained wires mean the delivery state matches the renderer exactly |
| `schedule_state` | `schedule::Schedule` editing against a `Vec` model | order and pins match the model after every command; entry IDs unique and never reused across open/clear/restore; the 32-entry cap refuses growth without changing anything; `is_dirty` is exactly pins-not-baseline; `document` bumps only on open/clear/restore; `neighbor` never wraps |

How they run:

- Each suite has a fixed RNG seed (so a run is reproducible) and 128-512
  cases by default; `PROPTEST_RNG_SEED` and `PROPTEST_CASES` change them.
- A failure is minimized by proptest and saved in
  `tests/fixtures/fuzz/<suite>.proptest-regressions`, which replays first on
  every run. Those files are committed.
- `tests/fixtures/fuzz/<target>/` is the retained corpus: hand-written
  adversarial files and minimized cases of real findings. Each suite replays
  it, and the song, schedule, settings and image suites also mutate it (the
  song suite with the importer fixtures too) as seeds. Add a file there for
  every new finding.
- A longer campaign: `scripts/audit.sh --fuzz 20000`, or
  `PROPTEST_CASES=20000 PROPTEST_RNG_SEED=<n> cargo test --lib fuzz::`.

Campaign on 2026-10-22: the default run, 8,192 cases with the fixed seeds,
and 20,000 cases each with seeds 11, 22 and 33 all pass after the fixes below
(about 30 s per 20,000-case run on the 4-CPU container). Review round 1
(2026-10-23, 70 suite tests after the merge): the same four runs pass
(8,192 cases 30.7 s; 20,000 cases 62.7 s, 63.5 s and 63.6 s).

Review round 3 (2026-10-27, `fuzz-state`, Windows 11): the three
state-machine suites above run 256 cases by default; long campaigns pass:
`autosave_state` 100,000 cases (seed 9001, 2 min 27 s), `delivery_state`
100,000 cases (seed 31337, 31 s), `schedule_state` 100,000 cases (seed
5150, 2 min 23 s). `autosave_state` found SEC-15 and SEC-16; SEC-14 comes
from the durable-write audit below (the suite does not reach it: the
failure note shows `Failed` throughout the window, so no false "protected"
claim is ever made). Each finding is a retained, minimized regression in
`tests/fixtures/fuzz/autosave_state.proptest-regressions` or a unit test,
and every one fails with its fix reverted.

**cargo-fuzz** (libFuzzer, coverage guided) needs a nightly toolchain, which
this project does not use. It is a later option: the suite functions take
`&[u8]`, so each can become a `fuzz_target!` without changes, seeded from
`tests/fixtures/fuzz/`. Until then the suites above are the fuzzing.

## Durable writes

Every write that must survive a crash or a full disk (M5-02). "Temp + sync +
rename" means: write a temporary file beside the target, `sync_all` it, then
rename over the target; a failure before the rename keeps the previous file
and removes the temporary. Per-file renames are not followed by a folder
sync except where noted (a power loss can then still undo the rename; the
readers below treat a missing or damaged new file as "the old state", never
as corruption of live data).

| Write path | Mechanism | Interruption mid-write / at rename | Disk full (ENOSPC) | Previous good copy survives | Covered by |
| --- | --- | --- | --- | --- | --- |
| `settings.txt` (`settings::save_with`) | temp `settings.tmp`, sync, rename; temp removed on any error; a damaged file on load is renamed aside to `.badN` | old file intact; a leftover temp is overwritten by the next save | write fails, old file intact | yes | `settings::tests::save_interrupted_before_rename_keeps_the_previous_file`, `save_replaces_an_existing_file`, worker failure tests. Open: no mid-write fault seam (the write is a bare `write_all`), so disk-full is covered only at the operator level |
| `.selaschedule` (`schedule_file::write_atomic_with`) | read-only target refused untouched; temp `<name>.tmp`, sync, rename; temp removed on error | old file intact | injected: a half-written temp is removed, old file intact | yes | `schedule_file::tests::{partial_write_keeps_previous_file, failed_rename_keeps_previous_file, read_only_target_is_refused_untouched, missing_folder_fails_without_creating_anything, worker_reports_write_failure}` |
| Autosave revisions and `session.json` (`autosave::Store::publish`) | `create_new` temp, sync, rename, folder sync (Unix); the next open removes a leftover temp and discloses the interruption; a commit whose folder sync fails after the rename removes the renamed revision (SEC-14) | a partial revision is never read (SHA-256 line); an interrupted commit is removed and disclosed | no partial file; the next commit reuses the sequence number | yes (older revisions stay until rotation) | `autosave::tests::{a_full_disk_leaves_no_partial_file_and_the_next_commit_reuses_the_number, a_read_only_or_locked_profile_reports_why, an_interrupted_commit_is_removed_and_disclosed, a_folder_sync_failure_rolls_the_revision_back, a_folder_sync_failure_after_a_session_rename_keeps_the_change, kill_at::*}` (process aborts before/during/after a commit); fuzz `autosave_state` (crashes at any filesystem operation) |
| Library `library.sqlite` (`storage`) | rollback journal (DELETE), `synchronous=FULL`, `BEGIN IMMEDIATE`; a migration runs only after a verified `.schemaN-backup` (`copy_new`: staging dir, Backup API pages, integrity check, sync, hard-link no-replace) | an interrupted transaction rolls back on the next open; an interrupted backup leaves only staging | `Error::Full`, transaction rolled back, library unchanged | yes; the pre-migration backup is verified before use | `storage::tests` (disk-full via `max_page_count`, `SELA_ABORT_MIGRATION_*` and `SELA_ABORT_BACKUP_STEP` process aborts, backup retention). Open: crash-left `.sela-backup-<nonce>` staging folders are inert but never cleaned |
| Image import (`images::write_temporary` + `link_new`) | temp `.sela-import-<pid>-<n>.tmp` (create-new), chunked bounded write, sync; publish is an atomic no-replace hard link, on volumes without hard links a reserved empty name then a rename over it (the placeholder is removed if the rename fails) | cancel or crash mid-copy: the temp is removed on cancel; a crash leaves a hidden `.tmp` (inert, a fresh nonce next time) | mapped to `Error::DiskFull`; the image store is untouched | yes (content-addressed name is reserved no-replace) | `images::tests` (`cancelled_import_leaves_no_file_even_mid_copy`, permission/disk-full mapping without partial files) |
| Logo (`images::write_logo`) | temp `.logo.txt.tmp`, sync, rename | old logo intact | write fails, old logo intact | yes | `images::tests::worker_imports_persists_and_reloads_the_logo` (interruption shares the schedule-file pattern; no dedicated fault test) |
| Video import (`videos::copy_temporary` + `images::link_new`) | as image import, temp `.sela-video-<pid>-<n>.tmp` | as image import | mapped to `Error::DiskFull` | yes | `videos::tests` (cancel and error mapping; same publish helper as images) |
| Scripture install (`scripture::store::write`) | `<profile>/Scripture/*.selabible.partial` SQLite (journal DELETE, `synchronous=FULL`, one transaction), closed, synced, renamed; any error removes the partial; the rename does not replace an existing file on Windows | partial removed; an installed translation is verified on open (application id, `quick_check`, per-verse SHA-256) | transaction fails, partial removed | yes | `scripture::store::tests`, fuzz `bibles` (byte-damaged translation files open exactly as written or not at all) |
| Bundle export/backup (`bundle::TempFile`, `Staging`) | `<prefix><nonce>.partial` beside the destination, synced (archive end syncs, the manifest syncs, the staging folder syncs), then one rename; an unpublished temp is removed on drop; restore stages into a private `.sela-restore-*` folder and swaps it into place last | at most a `.partial` file or the private staging folder remains; the destination is touched last, by one rename | write fails, destination untouched | yes | `bundle::tests::an_interrupted_restore_never_damages_existing_data` (`SELA_ABORT_RESTORE_DIR`/`SELA_ABORT_RESTORE_AFTER` process aborts), fuzz `portable` (mutated backups restore or leave nothing) |
| EasyWorship library import staging (`import::ew_library`) | copies the source databases into a fresh temporary folder only; the import itself is library transactions | the temporary folder is discarded | reported before the library changes | yes (nothing else is written) | `import::ew_library` tests |
| Profile lock (`profile::ProfileLock`) | OS file lock on `sela.lock`; no content is written and the lock dies with the process (crash, SIGKILL, power loss) | not applicable | not applicable | not applicable | `profile::tests` (a stale lock never blocks) |
| Frame log (`operator::frame_log`) | best-effort diagnostics (`let _ =`), never read back | loss is acceptable by design | ignored | not applicable | none needed |

## Findings and fixes

Each fix has a regression test that fails without it (checked by reverting
the fix, 2026-10-22).

| ID | Finding | Fix | Regression tests |
| --- | --- | --- | --- |
| SEC-01 | OpenSong, ChordPro and EasyWorship words had no text budget: a large file (up to 1 MiB of lyrics) parsed fine but could never be stored, so the import would fail after the operator reviewed it. | Shared `ParsedSong::fit_to_model` (240 KiB budget, `LimitReached`, `TooLarge` for one oversized slide) | `import::tests::large_files_are_cut_to_the_text_budget_and_stay_storable`; fuzz `songs` worst cases |
| SEC-02 | OpenSong and ChordPro kept titles, authors, copyrights and section labels of any length, which `Song::validate` refuses. | Same function cuts them at a grapheme boundary with `Truncated(field)` | `import::tests::long_metadata_is_cut_at_a_grapheme_boundary_and_reported` |
| SEC-03 | An OpenSong or ChordPro order could expand to more than 512 slides, which no arrangement can hold. | Same function drops order entries past the cap with `LimitReached` | `import::tests::the_order_is_cut_at_the_arrangement_slide_limit` |
| SEC-04 | With 64 other warnings, OpenSong and ChordPro dropped `MissingTitle`, so the file name was never substituted and the song could not be stored. | `ParsedSong::warn_missing_title` puts it first in every parser | `import::tests::missing_title_survives_a_full_warning_list`; corpus `full-warning-list-no-title.*` |
| SEC-05 | `settings.txt` with a bare CR (old line ends, an editor's stray CR) put the CR into a recent path, which then never opened; saving silently rewrote paths and monitor names that contained control characters into other names. | Bare CR ends a line; such values are ignored on load and left out on save | `settings::tests::a_bare_cr_ends_a_line_and_never_joins_a_path`, `values_with_control_characters_are_left_out_not_rewritten`; fuzz `settings` |
| SEC-06 | `settings.txt` was read whole, so a damaged multi-gigabyte file stalled or exhausted startup (`peek_layout` runs before the window opens). | 1 MiB read cap; larger files are unreadable and renamed aside | `settings::tests::an_oversized_file_is_unreadable_and_kept_aside` |
| SEC-07 | A restored backup is an untrusted SQLite file; one with a trigger or view was accepted, and its trigger would run on every later save. Connections ran with SQLite's default trusted schema. | Defensive mode and untrusted schema on every connection; backup and restore refuse triggers and views | `storage::tests::restore_refuses_a_library_with_triggers_or_views` |
| SEC-08 | A font whose family name holds control characters was listed in the font list, but the slide format naming it is invalid, so choosing it could never be saved. | Such name records are skipped (another usable name still lists the face) | `fuzz::fonts::a_family_name_with_control_characters_is_not_listed`, `listed_font_families_can_always_be_chosen` |
| SEC-09 | (Review round 1.) A title of one grapheme longer than 1,024 bytes (a letter with hundreds of combining marks) was cut to "" by SEC-02's grapheme cut, after the `MissingTitle` check: the parsers accepted a song with an empty title and no `MissingTitle`, which `to_song` refuses (ChordPro, OpenSong, OpenLyrics). | A title cut to nothing or blank is cleared and reported as `MissingTitle` (first) next to `Truncated("title")` (`ParsedSong::keep_title_usable`) | `import::tests::a_title_cut_to_nothing_is_reported_missing`; fuzz `songs` `grapheme_heavy_titles_keep_the_import_invariants`; corpus `title-one-long-grapheme.*` |
| SEC-10 | (Merged media code.) A duration or frame time past `Duration::MAX` (finite, from a crafted time base: `"duration": "1e300"` in the ffprobe report, or a `showinfo` gap that large) panicked the probing or decoding thread in `Duration::from_secs_f64`. | Report durations out of range are unknown (`try_from_secs_f64`); frame times saturate at `Duration::MAX` | `media::probe::tests::a_duration_past_the_duration_range_is_unknown_not_a_panic`, `media::decode::tests::huge_frame_times_saturate_instead_of_panicking`; fuzz `media` generated reports and frames (`media-reports.proptest-regressions`) |
| SEC-11 | (Merged scripture code.) A Bible verse cut at 4 KiB right after a space kept the trailing space, so the stored text was not trimmed as documented. | The verse and metadata cut drops trailing whitespace | `scripture::import::tests::a_verse_cut_at_the_limit_ends_without_a_space`; fuzz `bibles` worst case "long verse" (its 4-byte "and " unit makes the cut end right after a space; review round 2) |
| SEC-12 | (Merged scripture code.) Installed translation files were opened without the library's SQLite hardening, and a file with a trigger or view was accepted. | Every scripture connection is hardened (`storage::harden`); triggers and views make the file `Corrupt` | `scripture::store::tests::foreign_schema_objects_are_refused_and_connections_hardened` |
| SEC-13 | (Merged profile lock.) The "Sela is already running" notice read `settings.txt` whole for its language, bypassing SEC-06's 1 MiB bound. | It reads through `settings::peek`, which has the bound | `instance::tests::the_notice_reads_the_language_within_the_settings_bound`, `settings::tests::an_oversized_file_is_unreadable_and_kept_aside` |
| SEC-14 | (Durable-write audit.) An autosave commit whose folder sync failed after the rename was reported as failed but left the renamed revision on disk: the store's newest sequence and the disk disagreed, the next commit's rename onto the leftover revision fails again on Windows until a restart, and a marker recorded before that commit could be read at the next start as covered by it. | `Store::publish` reports where a failure left the file; a commit reported as failed removes its renamed revision, while a session file already in place counts as written (rolling back the session would make the policy believe a withdrawn marker still stands) | `autosave::tests::a_folder_sync_failure_rolls_the_revision_back`, `a_folder_sync_failure_after_a_session_rename_keeps_the_change` (both fail without the fix) |
| SEC-15 | (Fuzz `autosave_state`.) A failed marker write waiting for its retry stopped being reported the moment any other reply landed — a commit covering only the earlier schedule, or a marker withdrawal queued behind the failed write — so the footer showed autosave as healthy while the newest unsaved edit had neither a commit nor a marker, and a crash then disclosed no loss. | `Policy::failing` also holds while a failed marker change has not been taken again; a landing commit or resolve no longer clears the failure state while it holds | `autosave::tests::a_late_marker_reply_does_not_hide_a_failed_marker`; GPUI `tests::autosave_health::a_commit_landing_while_a_marker_retry_waits_keeps_reporting_the_failure`; fuzz regression seed (fails with the fix reverted) |
| SEC-16 | (Fuzz `autosave_state`.) A marker retried while the commit of that same schedule was running was queued behind it; the store drops a marker for the just-committed schedule as late, so once the commit landed the retried marker vanished — but the policy counted the schedule as marked, edits made after the commit were never marked, and a crash disclosed no loss. | A marker queued behind the commit of its own schedule is treated as not covering later edits (`flight_marked` only when the in-flight commit is another schedule), so the next edit is marked again | `autosave::tests::a_marker_retried_during_its_own_commit_does_not_cover_later_edits`; fuzz regression seed (fails with the fix reverted) |

Review round 1 also hardened the two connections SEC-07 had missed (the
private copy a backup or restore writes the source's pages into, and the
library read again for its pre-migration backup;
`storage::tests::connections_to_untrusted_files_are_hardened`), kept the stage
monitor name under SEC-05's rule after merging the stage settings, and made
the notices generator fail when a crate without license files names a
`WITH` exception that has no standard text (`scripts/test_third_party_notices.py`).

Review round 2 made those checks reach the call sites:
`storage::tests::every_copy_reads_and_writes_through_hardened_connections`
records the hardening of the source and private copy inside `copy_new` for a
backup, a restore and a pre-migration backup, and fails if any goes back to a
plain connection. The notices generator now evaluates the SPDX expression
(`AND` needs every term's text, `OR` one alternative) instead of accepting any
one known text, and `scripts/audit.sh` prints the unit check report when it
fails.

No hang, stack overflow or memory-safety issue was found in any parser.
SEC-10 was a panic (a crashed worker thread, not memory corruption); every
other finding is a data-safety defect (a file accepted but not storable, a
setting changed on save, an unbounded read, a missing SQLite hardening).

## Dependency audit

`deny.toml` holds the policy and `scripts/audit.sh` runs it with a pinned
cargo-deny (0.20.2, release binary checked against its SHA-256) for the
Windows, Linux and macOS targets. The audit fails on any advisory not listed
with a reason, a yanked crate, a license outside the list, a banned crate, an
unknown registry or git source, an unpinned direct dependency (every registry
dependency must be an exact `=` version and every git dependency a `rev`),
or out-of-date notices.

Result on 2026-10-22: `advisories ok, bans ok, licenses ok, sources ok`,
pin check and notices check pass (`audit: PASS`).

- **Licenses.** Allowed: 0BSD, AGPL-3.0-or-later (Sela), Apache-2.0
  (with and without the LLVM exception), BSD-2-Clause, BSD-3-Clause, BSL-1.0,
  CC0-1.0, ISC, MIT, MIT-0, MPL-2.0, Unicode-3.0, Unlicense, Zlib, plus
  `bzip2-1.0.6` for `libbz2-rs-sys` only. All are compatible with
  distributing the whole under AGPL-3.0-or-later. GPL-2.0-only is not
  allowed; `self_cell` offers it only as an alternative to Apache-2.0, which
  applies. MPL-2.0 crates (`cbindgen` at build time, `dwrote`, `option-ext`)
  stay under MPL for their own files.
- **Advisories.** No vulnerability. Six "unmaintained" notices are accepted
  in `deny.toml`, each with a reason: `paste` (RUSTSEC-2024-0436, build-time
  proc-macro), `rustybuzz` (RUSTSEC-2026-0206, SVG text in GPUI's usvg),
  `ttf-parser` (RUSTSEC-2026-0192, required by GPUI and cosmic-text, also used
  directly by `fonts`), and the zbus split crates `zvariant`, `zbus_names`,
  `zvariant_derive` (RUSTSEC-2026-0370/0371/0372, Linux desktop integration
  only). None has a safe upgrade inside the pinned GPUI revision. Revisit them
  on every GPUI bump; migrating Sela's own font checks to `skrifa` only helps
  once GPUI and cosmic-text move.
- **Duplicates.** 41 crates appear in two to four versions (warnings, for
  example `hashbrown`, `windows-sys`, `syn`), all through GPUI, wgpu and image.
  Accepted; they cost build time, not safety.
- **Sources.** crates.io, the `zed-industries` GitHub organization (GPUI and
  its forks of font-kit, scap and xim-rs) and proptest's pinned git revision.

## Third-party notices

`THIRD-PARTY-NOTICES` (repository root) is generated by
`scripts/third_party_notices.py` from Cargo.lock for `x86_64-pc-windows-msvc`
(the installer's target): 429 crates compiled into the binary (normal
dependencies; build-only and dev-only crates are not distributed), each with
its license expression, source and the license files from its package, copied
verbatim and deduplicated (240 distinct texts). The 21 crates that ship no
license file get the standard SPDX texts (`scripts/notices/spdx/`, SPDX
license list 3.27.0) with their authors named. The file also reproduces the
GPUI/Zed Apache-2.0 notice (`LICENSE-GPUI-APACHE`), the DejaVu fonts license
for the embedded fonts, and the FFmpeg LGPL entry with its source pointer.

The output depends only on Cargo.lock, the pinned crate sources and this
repository (no dates, sorted), so it is reproducible; `scripts/audit.sh`
fails when it is out of date. Regenerate after any dependency change and
review the diff. The installer ships it next to `LICENSE` (M1-16,
[install.md](install.md)). On a Windows checkout without symlinks Zed's
`crates/*/LICENSE-APACHE` links are plain files holding the link target;
the generator follows them, so the output is the same on Linux and Windows.

Open license item (L): the installer ships FFmpeg's own `LICENSE.txt`, the
GPLv3 text and `README-FFmpeg.txt` with the exact source pointer, but neither
the corresponding source nor a written offer; decide with M5-07.

## Accepted residual risks

- **Schedule file memory.** An 8 MiB `.selaschedule` of tiny JSON values
  (for example `[0,0,0,...]`) expands to roughly 16-32 times its size in
  serde_json values (up to about 270 MB) before the item cap rejects it. It
  happens on the schedule worker, never on the UI thread, and is bounded.
  Revisit if low-memory machines are declared (M5-01).
- **FFmpeg demuxers.** FFmpeg parses media files with C code. Sela runs it as
  a separate process with local files only, so a crash ends that process and
  the live scene stays; a memory-safety exploit inside FFmpeg would run as the
  operator. A media file's own playlist may still name other local files
  (`-protocol_whitelist file`). Keep FFmpeg updated with the pinned release.
- **SQLite C code.** The bundled SQLite parses the library and restored
  backups. Hardened as above and kept current through rusqlite pins.
- **Unmaintained crates** listed under Dependency audit.
- **Bible module memory.** A 48 MiB module is parsed into a roxmltree DOM
  (at most 3,000,000 nodes) on the scripture worker, never on the UI thread.
  The worst cases are measured at 8 MiB in the debug suite; a 48 MiB DOM may
  take a few hundred MB for the duration of one import. Revisit with M5-01.
- **Installed fonts** are parsed by ttf-parser (and the system shaper in
  GPUI); a hostile font installed system-wide is outside Sela's control.

## Open items

- Windows: run the fuzz suites (`cargo test --lib fuzz::`, which also
  covers the Windows-only UNC and device path refusals in `media::ffmpeg`)
  and `scripts/audit.sh` under Git Bash (parity-pending PP-FUZZ-01).
- Interruption and disk-full tests across every durable write boundary
  (imports, migrations, backup restore, cache publication): partly covered by
  existing storage process-abort tests; not audited as a whole yet.
- Secret storage and export permissions: Sela stores no secrets today;
  revisit with provider credentials (scripture providers, M4).
- A fuzz target for the EasyWorship library importer when it lands (see
  Entry points).
- Installer: `THIRD-PARTY-NOTICES` and the FFmpeg license files are shipped
  and checked in the installed folder (M1-16); still open are signing, the
  FFmpeg source offer, the notices of the libraries inside the FFmpeg DLLs and
  the S08 install/upgrade checks (M5-07, PP-FUZZ-02).
