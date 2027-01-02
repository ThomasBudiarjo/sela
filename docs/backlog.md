# Implementation backlog

This backlog tracks the [engineering baseline](plan.md) through release.
For the next action read [current state](work-log.md#current-state), then
the [ticket index](work-log.md#ticket-status-index). Audit baseline
2026-12-25, code `73bf9d7`.

The goal is comprehensive EasyWorship feature, layout, and operator-UX coverage
with original code/assets, Rust, GPUI, offline operation, and a separately paced
live compositor. Minimum viable Sunday is an intermediate gate, not the end of
the product. This backlog is not proof that every EasyWorship capability has
already been discovered: M0-02 owns the exhaustive reference audit and must add
tickets for gaps. Never silently shrink the target to the easiest subset.

## How to pick up work

1. Read `AGENTS.md`, `plan.md`, [the work log](work-log.md), and this document.
2. Check Git status and preserve unrelated work. Resume the current slice.
3. If its next check needs unavailable hardware or reference access, record
   that constraint and take an independent action from the queue below.
4. Read the ticket's dependencies, reference observations, and required test
   environments. Record scope and intended checks before implementing.
5. Make a coherent slice, run applicable checks, inspect UI changes, and update
   checkboxes only from evidence. Commit each completed ticket or partial slice.
6. Update the work log in that same commit: state, files/decisions, exact commands
   and results, unexecuted checks, blockers, and a concrete next action.

IDs are permanent. Add child IDs (for example `M1-05a`) if a ticket is too large;
retain the parent and its acceptance criteria. Do not renumber existing work.
Dependencies below are minimum prerequisites, not a demand for serial execution.
Cross-cutting reference evidence is also required for every parity-sensitive
workflow even when M0-02 is not repeated in its dependency line.

Sequencing exception approved by the owner on 2026-10-04: provisional operator
UI may proceed while physical renderer qualification is unavailable. M1-02a
starts the reversible shell ahead of M0-10; reference unknowns and hardware/
release gates remain open. This permission is not a feature-parity finding.

### Windows preview priorities

The [approved scope](plan.md#mission-2026-10-plan) defines current work.
The full compatibility inventory remains the release target. Use the
[Windows results](parity-pending.md#recorded-windows-results) before
scheduling a repeat. A recorded pass applies to the named build and options.

| Priority | Owner | Next evidence or decision |
| --- | --- | --- |
| 1. Prevent unexpected live changes | M1-10, M0-08 | The rules follow RUN-W08 (PP-W02-04, PP-MASK-01). Run the affected native scripts, then handover with audio (PP-OUT-01). |
| 2. Keep output predictable during failures | M0-09 → M0-10, M5-05 | Exercise loss and reconnect, record the selected monitor and frame timing, then verify handover with video and sound (PP-OUT-01). |
| 3. Rehearse a recoverable service | M1-09, M1-12, M1-13, M1-15, M1-16 | Extend S01 with a named theme, repeat S04 on a second machine, exercise a clean install and Narrator, then run the 90-minute projector rehearsal. |
| 4. Close feature gaps | M1-12b, M2-01–05, M3-01–02, M4-03–04, M4-06–07 | Use the EW session for Profiles and remaining rules. Test A/V sync, stage readability, scripture layout, PowerPoint edge cases and real library copies separately. |

The EW session can unblock several rows at once. Keep the Windows work moving
while it is unavailable. Full-gate dependencies still apply to qualification.
In particular, camera capture (M2-07) and NDI (M3-08) belong to full M2-08
and M3-07 coverage. They do not prevent testing local files or audience and
stage today.

Outside this mission per the owner, retain M2-07, M3-08, M4-01/02, M4-05,
M4-08–11 and M5-04 for later planning. Only the stage clock of M3-05 and
PowerPoint of M4-06 are in scope. Keep provider, source distribution,
signing and publication decisions explicit. No new deferral or release
exception is implied.

### Milestone navigation

Counts include separately headed children (M1-12b), excluding inline slices.

| Milestone | Tickets | Gate |
| --- | --- | --- |
| [M0: Output feasibility](#m0--establish-output-feasibility) | 10 | M0-10: independent output qualified on Windows |
| [M1: Minimum viable Sunday](#m1--minimum-viable-sunday-saved-and-recoverable) | 17 | M1-15: saved/reopened service and 90-minute rehearsal |
| [M2: Media](#m2--production-media-and-bounded-resource-usage) | 8 | M2-08: media/failure/performance qualification |
| [M3: Production outputs](#m3--production-outputs-messages-and-timing) | 8 | M3-07: multi-output soak |
| [M4: Authoring and interoperability](#m4--complete-authoring-interchange-and-control-coverage) | 12 | M5-06 audits complete workflow coverage |
| [M5: Qualification and release](#m5--optimization-platform-qualification-and-release) | 9 | M5-09: qualified candidate and authorized publication |
| [M6: Assistant](#m6--assistant-owner-request-2026-12-28) | 3 | M6-01: a song added and formatted by asking, on a real provider |

### Status and closure

Use the work log for current ticket states and the checklists below for acceptance.

- `planned`: not started; dependencies or resources may still be missing.
- `active`: implementation/checks in progress; exactly identify the current slice.
- `blocked`: record dependency, device, credentials, decision, or external access
  needed and the smallest unblock action. Preserve completed checkboxes.
- `implemented-unqualified`: code exists and available checks passed, but a
  required reference/native/hardware check has not run. This is **not done**.
- `done`: all checklist items and the common definition of done are satisfied.
- `deferred`: explicit user-approved scope decision, with reason and revisit
  condition. This does not count as feature parity or passing a release gate.

A feasibility ticket may finish with a documented negative finding, but its
downstream feature remains blocked/deferred, not implemented. Do not mark a
milestone complete while its required tickets are unqualified. A narrower
release needs an explicit scope decision and published limitations.

### Common definition of done (applies to every ticket)

- [ ] Ticket-specific checklist and acceptance behavior are satisfied.
- [ ] Relevant EasyWorship observation IDs are linked, or uncertainty/deviation
  is explicit and approved before claiming parity.
- [ ] Tests cover the likely wrong implementation and at least one meaningful
  failure/boundary case; expected results are not derived from the code tested.
- [ ] Exact test commands, decisive results, OS/toolchain/device where relevant,
  and evidence paths are in the work log. Do not invent passing commands.
- [ ] Visual UI changes were rendered and inspected; interaction changes have
  native action/focus/accessibility checks where available.
- [ ] Performance-sensitive code has bounded work/memory and appropriate timing
  evidence. No new blocking work on operator/live frame paths.
- [ ] Data/version compatibility, licenses, and privacy implications are resolved
  where applicable; operator-facing errors explain recovery.
- [ ] Work log and checklists updated; coherent local commit made. Push, PR,
  deployment, and release publication require separate user authorization.

These global boxes are a reusable checklist, not a global completion counter.
Record their per-ticket outcome in the work log rather than checking them once
for the entire project.

## Test boundaries and E2E policy

| Label | What can be established | What it cannot establish |
| --- | --- | --- |
| U | Pure Rust unit/property/state-machine tests; deterministic fake clocks and faults | Real GPU/native event behavior |
| I | Temporary SQLite/files, import/export, worker/protocol/process integration | Physical scanout, external device reliability |
| R | Offscreen render/readback and approved golden images on declared backend/fonts | Projector timing, all GPU drivers, human readability |
| N | Running native GPUI app: input, focus, resize, accessibility and visual inspection | Hardware not attached to the tested machine |
| E | Real app E2E driven through native inputs/accessibility, if the M0-03 spike works | A mock backend alone is not audience-output E2E |
| H | Physical target hardware: Windows first, later macOS/Linux/mobile; GPU, displays, audio/capture/control devices, hotplug and power events | Untested hardware/OS combinations |
| P | Repeatable performance/load/soak scenario on a named machine and build | Performance on unspecified machines |
| L | License/provider/API review and permission evidence | Legal availability inferred from a working parser or SDK |

The orb can execute U/I after toolchain setup. R/N depend on installed graphical
support and must be tried, not assumed unavailable. Linux orb success does not
qualify Windows. H requires an actual target machine. E is conditional: test the
native automation path first; do not add a web frontend or browser-driven mock
just to get an E2E badge. Browser E2E is appropriate for a real remote web client.
If native automation is unreliable/unavailable, use U/I/R plus reproducible N/H
scripts, document the limitation, and continue. A skipped E check does not waive
its underlying acceptance behavior. No requirement to build custom automation
infrastructure beyond what proves useful.

Fixture policy: synthetic/original lyrics, redistributable fonts/media, temporary
profiles, fixed seeds, non-sensitive failure logs. Never commit licensed songs,
Bible databases, tokens, or private service content as test fixtures.

### Repeatable end-to-end scenarios

These are scenario IDs, not claims that automation currently exists. Use E when
feasible and N otherwise; retain H checks for actual audience presentation.

| ID | Actions | Required assertion | Owner |
| --- | --- | --- | --- |
| S01 | Fresh offline profile → create song/theme → schedule → save → close/reopen → Go Live | Same revision/assets/layout; audience applies the intended cue; operator Live follows apply acknowledgment | M1-15 |
| S02 | Present A → edit/select B → next/previous → mask toggles → Go Live under mask | Editing never changes A; reference-observed mask restoration and focus rules hold | M1-15 |
| S03 | Commit revision → make newer edit → terminate process during autosave → reopen | Last committed revision recovers, no partially saved schedule, unsaved loss disclosed | M1-12 |
| S04 | Transfer bundle to clean offline machine with missing font/asset | Preflight explains missing dependencies; repair works; no silent substitute claimed exact | M1-13 |
| S05 | Video + lyrics live → search/import/edit → bad decoder/slow storage → mask | Current scene remains valid; bounded queues; measured frame/control responsiveness | M2-08 |
| S06 | Audience + stage + stream → output-specific message → disconnect/reconnect display | No private stage data on audience; unaffected outputs continue; explicit remap/recovery | M3-07 |
| S07 | Unpaired remote request → pair limited role → disconnect/reconnect → revoke | Unauthorized commands rejected; no replay/stale cue; local safety control retained | M4-09 |
| S08 | Install → create service → upgrade → reopen → uninstall preserving data → reinstall | No committed data loss; upgrade failure has documented recovery | M5-07 |

## Reference feature coverage

Sources checked 2026-10-04:

- [Official features](https://easyworship.com/software/features): feature-family
  inventory, **not** a build-specific behavioral specification.
- [Official landing page](https://www.easyworship.com/landing): editor/shape engine,
  alternate output, nursery alerts, media and control integrations.
- [Support/training](https://support.easyworship.com/support/home): discover
  workflow instructions; verify each article's version before using it.
- [Scripture guide](https://support.easyworship.com/support/solutions/articles/24000020401-scriptures):
  historical 2020 documentation only; not evidence of exact 8.0.49 behavior.
- [Pinned reference update listing](https://www.easyworship.com/software/update):
  EasyWorship 8.0.49 per the baseline. See [installed observations](reference-observations.md).

Marketing pages may describe newer features. M0-02 records whether each exists
in the pinned build. Use [pending observations](parity-pending.md) for
unverified shortcuts, masks, layout and drag behavior.

| Feature family / audit target | Implementation owners | Evidence still needed |
| --- | --- | --- |
| Schedule, Preview, Live, Resources, resizers, thumbnail sizing, contiguous/combined layout modes | M1-02–M1-04, M1-09, M1-10 | Geometry and every selection/focus/navigation mode |
| Songs, sections, arrangements, metadata, search, editing, usage reports | M1-05–M1-07, M4-05 | Exact editor and library workflows |
| Themes, typography, backgrounds, transitions, copyright positioning | M0-07, M1-08, M4-01 | Style inheritance and fit rules |
| Go Live, Black/Clear/Logo, media controls, keyboard/presenter remote | M0-06, M0-08, M1-10, M2-03, M4-11 | State-transition and output-target truth tables |
| Images, video, audio, playlists, resource collections/thumbnails | M1-11, M2-01–M2-07 | Supported formats, looping and continuation behavior |
| Scripture translations, reference/keyword search, continuous browsing, verse selection | M4-03, M4-04 | Build-specific UX, distribution licenses |
| Presentation/theme editor, shapes/layers, slide animation, announcements | M4-01, M4-02 | Full tool/inspector/animation inventory |
| PowerPoint, PDF, existing library/service import and portable interchange | M1-13, M1-14, M4-06, M4-07 | Fidelity and legal format support boundaries |
| Audience, confidence/stage, alternate/stream/house outputs, per-output themes | M3-01–M3-03 | Routing, content and control behavior |
| Messages, nursery alerts, clocks/countdowns/timers; stage chords/notes | M3-02, M3-04, M3-05 | Recipient, priority, dismissal, timer semantics |
| Live camera/capture, NDI input/output/HX, alpha/key-fill, OBS/vMix/Wirecast | M2-07, M3-06, M3-08 | SDK rights, actual device and receiver tests |
| One-click web display, online video | M4-08 | Sandboxing and supported playback rights |
| Mobile remote, pairing, permissions | M4-09, M4-10 | Native/mobile-web feasibility and real devices |
| MIDI send/receive/sync, Stream Deck, Companion, presenter remotes | M4-11 | Protocol mapping and actual controller tests |
| SongSelect/CCLI, reporting, premium media, online designer, Planning import | M4-05, M4-12 | Provider permission/API availability; separate services not automatically part of offline core |
| Profiles/settings, backup, recovery, help, installation, accessibility/localization | M1-12, M1-12b, M1-13, M1-16, M5-03–M5-08 | Full settings/dialog inventory and native behavior |

M0-02 expands this into individual observations. New discoveries must get an
owner ticket, not disappear into an unsupported-features footnote. Licensed
catalogs and hosted subscription services need permission/feasibility decisions;
aim for equivalent workflows without copying proprietary content or requiring
cloud accounts for the core application.

### Gaps found in the whole manual (2026-12-29)

All 205 pages of the [EasyWorship 8 manual](https://help.easyworship.com/) were compared
with Sela. Each row is a ticket of its own, in the order to build them. The behavior is
documented, not observed. The scope is the owner's order of 2026-12-29 (build all of it),
which replaces the limits of the October plan.

| Ticket | What EasyWorship has and Sela lacks | State |
| --- | --- | --- |
| M0-07e | Transitions between slides and for Black, Clear and Logo, with a duration, easing and "Lock background" | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-TRN-01); Preview Output is open |
| M1-09a | Edit Item… for the item in the Schedule only, Edit Title…, Edit Note…, Move Item Up and Down, Cut, Copy, Paste, Select All | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-SCH-06); Edit Item… for scripture is open and belongs to M1-09d |
| M1-09d | Edit Item… for a scripture item in the Schedule: its text, for that item only (its look comes from a drop) | implemented-unqualified (2026-12-30, Linux only). Compare with EW (PP-BIB-11) |
| M1-09b | A media file or a theme dropped on an item, or on one slide of it, changes its background or look; Compose | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-MED-10) |
| M1-09c | Items open into their slides; icon sizes and Summary; Add Item ▸ with Import Schedule File… and browsing for presentations, PowerPoint and media files; Check Schedule for changes… with Compare | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-SCH-07); Browse For Presentation File… belongs to M4-06a |
| M1-02f | Views: Preview and Live Combined, Live with Resource Preview, Contiguous; Light and Dark Interface | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-VIEW-02) |
| M1-03b | Number and Enter for a slide; Ctrl+M, Ctrl+F and Ctrl+N for alerts; Go Back | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-KEY-13) |
| M1-03c | Live output on a computer with one monitor, and Ctrl+Space between it and the operator window | implemented-unqualified (2027-01-01, Linux only). Compare with EW (PP-DSP-07) |
| M1-08c | Scripture and presentation themes with a default of each; Copy to Theme from Media | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-TH-09) |
| M4-04a | Scripture options: verse numbers, place and form of the reference, a slide for each verse, smallest size; phrases in quotes; references with spaces | implemented-unqualified (2026-12-30, Linux only). Compare with EW (PP-BIB-05) |
| M4-04b | Fonts of the words, the verse number and the reference in Options › Scripture; Enable Scripture Support; more free Bibles; a short name of the translation that can be changed | active: all but more free Bibles is done (2026-12-30, Linux only). Compare with EW (PP-BIB-12 to PP-BIB-14) |
| M1-16a | Options: default font with outline, shadow, margins and capitals; label text, colors and keys; screen margins; custom position; Live output at start | active: Default Font and Song Font with outline, shadow and margins, Show Verse/Chorus Label with its font, the Copyright Font, capitals with a list of words, the table of Slide Labels, screen margins, custom position and Live output at start are done (2027-01-01, Linux only), and superscript, opacity of the letters, Center and Inner outlines, joins and word wrap of the font menus (2027-01-02, Linux only). Open: the fonts of the Presentations tab; margins and custom position of the Foldback. Compare with EW (PP-OPT-02 to PP-OPT-04) |
| M4-01a | Slides made of elements: text boxes, pictures, videos, shapes, scripture; order, size, rotation, fill, border, shadow, reflection, opacity | active: text boxes, Bible verses, shapes, pictures and videos on the slides of songs and presentations, and on themes for every slide, are done (2026-12-31, Linux only). Open: Media as the fill of a shape, elements on the master of a song, several elements at once. Compare with EW (PP-ED-08, PP-ED-09) |
| M4-01b | Presentation Editor with Words, Slides and Masters; New Presentation; Title, Title and Content, Content Only, Blank and Scripture slides | active: the editor with Words, Slides, Masters, the five kinds, slide timing, Loop Slide, Loop Presentation, themes, New and Edit is done (2027-01-01, Linux only): implemented-unqualified. Compare with EW (PP-ED-10) |
| M4-01c | Editor extras: gradient fill, bullets and numbers, superscript, import of a text document, spell check | planned |
| M4-05a | Reports of what was used, and printing of songs and schedules | planned |
| M4-06a | PDF import (owner's order) and exchange of presentation files | planned |
| M2-04a | Audio files as items and as an element of a slide | planned |
| M2-03a | A video or a presentation as the logo | planned |
| M2-06a | Videos with transparency over a slide; Mark In and Mark Out | planned |
| M3-03 | Alternate output with its own themes, fonts, transitions and alerts | planned |
| M3-06a | Alpha channel on a second output; a picture stream for OBS and vMix | planned |
| M3-02a | Foldback fonts, colors, margins, labels, one or two lines of the next slide, scripture options, alerts | planned |
| M4-09 | Remote control: pairing, lock and rights | planned |
| M4-10 | Phone remote in the browser (EasyWorship has an app) | planned |
| M4-11a | MIDI in, out and sync | planned |
| M4-11b | Bitfocus Companion and Stream Deck | planned |
| M2-07 | Feeds: camera and capture card | planned |
| M3-08 | NDI in and out | planned |
| M4-08 | Web page as an item | planned |
| M4-05b | SongSelect: search, import, reporting. Needs a CCLI account | planned |
| M1-04a | Collections of scriptures, presentations and themes; My Collections | planned |
| M1-12c | Reset Songs to Default Theme, Rebuild Search Keys, Clear Thumbnail Cache | implemented-unqualified (2026-12-29, Linux only). Compare with EW (PP-PROF-03) |
| M1-12d | Add/Remove Demo Data…: needs songs, media and themes that Sela may ship | planned |
| M5-07a | Check for Updates…, Getting Started | planned |
| M1-08d | Import and Export Theme File…, Update Themes in Schedule (THO-1036) | planned |
| M2-06b | Small gaps in the Media tab and in collections: list view, sorting, Media Usage, the gear menu (THO-1037) | planned |
| M3-04a | Alerts: the two font menus in Options, dragging a token (THO-1038) | planned |
| M4-02a | Loop Slide, a time for slides with words, Preview Output, a transition for each slide (THO-1039) | active: Loop Slide and a time for slides with words are done with M4-01b (2026-12-31, Linux only). Open: "Always start slide from beginning", Preview Output, a transition for each slide |
| M2-09 | DVD clips. Playing a film disc needs libraries whose license Sela cannot ship | blocked |
| M4-12 | Media Store and Premium Media: EasyWorship's own paid service. Sela can only import the files | blocked |

### Reference observation record

M0-02 should create a durable observation ledger when observations begin. Use
stable IDs such as `EW8-OBS-001`, linked from tickets and tests. Each record needs:

- Build/OS/DPI/output layout and source provenance (installed observation versus
  version-qualified documentation); date and observer.
- Preconditions and original/synthetic fixture; exact input/action sequence.
- Observed selection, focus, Preview, Live, audience, media/audio and mask state.
- Expected assertion, implementation ticket and automated/manual test mapping.
- Screenshot/recording path when useful, with no licensed/private content leaked.
- Status: observed, documented-only, unverified, conflicting, or approved deviation.
  For a conflict, preserve both observations and specify the next discriminating test.

## M0 — Establish output feasibility

### M0-01 — Reproducible Rust/GPUI bootstrap

Depends on: none. Tests: U, N; Windows build required.

- [x] Inspect current Zed `crates/gpui` and relevant minimal window/action examples;
  record upstream commit/paths and license boundaries before adopting patterns.
- [x] Pin Rust toolchain and known-good GPUI revision; choose the smallest crate
  structure with clear ownership, not an empty crate for each future feature.
- [x] Add application entry point and a minimal operator window with clean exit.
- [x] Document Linux development and Windows build prerequisites and commands.
- [x] Add formatting, lint, unit-test and Windows build CI; keep GPU tests separate.
- [x] Document run/test commands from a clean checkout; smoke-open on Windows.

Acceptance: reproducible build and native window; no renderer-independence claim.
Orb setup can be a partial slice; a cross-compile alone does not satisfy Windows
native launch. No full pane design, database, or media stack in this ticket.

### M0-02 — Build-specific compatibility evidence and gap inventory

Depends on: none; reference installation/access required. Tests: N, H, L.

- [ ] Record actual EasyWorship version/build, OS, display geometry/DPI, and lawful
  observation method; keep private content out of screenshots.
- [ ] Audit all menus, settings, dialogs, panes, layout modes, editors, resource
  tabs, context menus, keyboard actions, focus transitions and drag/drop targets.
- [ ] Record observation IDs with setup, exact action sequence, resulting state,
  screenshot/recording where useful, and version-qualified source.
- [ ] Build a mask truth table: precedence, restore, audio/video continuation,
  Go Live under mask, per-output targeting, repeated toggles and startup state.
- [ ] Audit the feature families above, mark absent/newer-build features, and
  create child tickets for every uncovered workflow or approved deviation.
- [ ] Map observations to acceptance scenarios; mark all unknowns explicitly.

Progress: RUN-W07A (2026-10-08) added EW8-OBS-044–066 (W04 search, arrow/page
keys, Options inventory, schedule menus, song Info fields, Sort by, Delete,
Go Live under masks); label jump keys and Master edit reach stay UNOBSERVED.
All boxes stay open.

Acceptance: implementation has a traceable behavioral reference, not screenshots
alone. Partial observations unblock only the workflows they actually cover.

### M0-03 — Test harness and native E2E feasibility

Depends on: M0-01. Tests: U, I, N, E feasibility.

Bounded slice **implemented-unqualified**; see `docs/native-testing.md` and the
M0-03 work-log record. Windows UIA automation exists. Narrator and physical
qualification remain open.
Shared Linux X11 harness (2026-10-22, **implemented-unqualified**):
`scripts/native_x11.py` with private Xvfb or two-monitor Xorg displays, private
profiles and D-Bus sessions, AT-SPI control ids, portal file dialogs and tagged
cleanup; `live-output-x11.py`, `schedule-x11.py`, `song-editor-x11.py` pass. See
`docs/e2e-linux.md`; the owner's Windows/reference checklist is
`docs/parity-pending.md`. Fixed clocks and failure injection remain open.

- [ ] Add synthetic fixture conventions, isolated temporary profiles, fixed clocks
  and reproducible failure injection without production-only test shortcuts.
- [x] Inspect current GPUI test/action/focus patterns and Windows accessibility
  support; try a native open-window → focus → action → assert-state smoke test.
- [x] Evaluate stable element/action targeting; distinguish direct action tests
  from true input-driven E2E and offscreen output from physical presentation.
- [x] If viable, keep one minimal automated smoke test and bounded timeouts; if
  not, record the precise blocker and a reproducible manual equivalent.
- [x] Separate headless CI from native/GPU jobs with explicit skip reasons;
  prohibit a skipped job from appearing as hardware qualification.
- [x] Define evidence format: build, environment, fixture, command, result, artifact.

Acceptance: a useful layered test path exists; native E2E is optional, not a
reason to switch GPUI to a web implementation or postpone all other testing.

### M0-04 — Independent audience-output architecture spike

Depends on: M0-01. Tests: I, N, H, P.

- [x] Prototype a separately paced audience surface showing animated diagnostics
  while GPUI remains the operator frontend.
- [x] Compare feasible backend/window ownership and render-thread/process choices;
  inspect upstream patterns and record the chosen boundary and alternatives.
- [x] Inject deliberate UI stalls and slow preparation; measure output continuity
  separately from control responsiveness during the stall.
- [x] Test operator process termination according to the chosen architecture;
  state exactly which failures output can and cannot survive.
- [ ] Exercise mixed-DPI dual monitors, resize, fullscreen and hotplug on Windows.
- [ ] Record frame timing, hardware/driver, failure behavior and a go/no-go decision
  before committing to a production backend or full workspace UI.

Acceptance: real Windows evidence for independence, or a documented failing spike
and follow-up architecture work. A render thread alone is not crash isolation.

Linux partial evidence: [output-spike.md](output-spike.md), implemented-unqualified.
UI stalls, bounded delayed preparation, clean exit and SIGKILL measured.
Windows DX12 (2026-10-06) passed stalls, preparation, exit/kill, mixed-DPI moves
across three physical monitors, resize, borderless fullscreen and Intel/NVIDIA
selection. Hotplug, device loss, present-mode/refresh pacing and idle-machine
timing remain open, so both remaining boxes stay unchecked. Preparation is synthetic latency injection,
not production decoding or prepared-scene ownership.

### M0-05 — Framework-independent scene and preparation contracts

Depends on: M0-04. Tests: U, I.

CPU preparation slice: [preparation.md](preparation.md). Renderer integration,
shaping/upload and applied-state follow-through remain open; no gate is waived.

- [x] Define minimal immutable scene/cue types, stable identities, revisions,
  asset/font references and renderer capabilities without GPUI types.
- [ ] Separate selected/editing content, prepared cue and applied scene state.
- [ ] Move filesystem/decode/font preparation off UI and live frame paths.
- [x] Define ownership/lifetimes, cancellation, preparation timeout and budgets.
- [ ] Test missing asset, invalid scene and late completion after cancellation;
  preserve the prior valid scene in every failed preparation case.
- [x] Document versioning needs at the renderer boundary without inventing a
  public plugin API or unnecessary transport abstraction.

Acceptance: a cue is either ready to apply or rejected without changing live.

### M0-06 — Ordered cue delivery, acknowledgments and safety capacity

Depends on: M0-05. Tests: U, I.

CPU model and M0-06b/c native owned-resource IPC: [delivery.md](delivery.md).
Bounded font/text/image frames, worker preparation/upload, native submit/present
receipts, stale/failed/expired scene retention and fresh-epoch/no-replay checks
pass in the standalone diagnostic. Oracle regressions cover matched disconnected
receipts invalidating both lanes and bounded preparation backpressure preserving
FIFO/deadlines; consecutive native Cue/Safety receipts and final pixels pass.
Production preparation-intent coordination,
pre-resolved safety resources, supervision and reference mask semantics remain open.

- [x] Define sequence/epoch rules, accepted/applied/rejected acknowledgment meanings,
  stale rejection and restart behavior; distinguish submission from visibility.
- [ ] Implement a bounded command boundary with explicit overload policy and
  reserved safety-control capacity; retain ordering guarantees across lanes.
- [x] Model requested versus acknowledged state; never optimistically label a
  requested cue as live or replay old pending cues after reconnection.
- [ ] Test reorder, duplicate, delayed preparation, out-of-order acknowledgments,
  saturation, renderer disconnect and timeout with asymmetric cue revisions.
- [ ] Test safety commands under media-load saturation, including ordering when
  a mask and Go Live cross; use the M0-02 specification for operator semantics.
- [x] Expose actionable errors and counters without logging lyrics by default.

Acceptance: only a current prepared cue applies; failed/stale work cannot replace
live; safety delivery has an explicit bound and no unbounded queue.

### M0-07 — Minimal composition, transitions and decoder interop spike

Depends on: M0-05, M0-06. Tests: U, R, H, P.

Static diagnostic: [composition-spike.md](composition-spike.md), including actual
font/GPU readback. [Video diagnostic](video-spike.md) establishes a software
FFV1/RGBA copy path. M0-07d now renders worker-prepared explicit-font text over
asymmetric images on a native surface, with receipt-correlated retention checks.
Resized-output preparation, transitions, production budgets and hardware remain open.
Windows DX12 composition and video readback passed on Intel UHD and RTX 4060
(2026-10-06). See M0-08 for the subsequent Windows native cue checks.

- [x] Render text over solid color and still images with explicit logical/physical
  coordinates, aspect fit/crop, alpha and color-space assumptions.
- [x] Establish shaping/font fallback/line-break ownership and deterministic
  reference fonts; include non-ASCII and overflow fixtures.
- [ ] Implement cut/fade and interrupted-transition behavior from observations
  (built from the manual on 2026-12-29, M0-07e; observation open, PP-TRN-01);
  retain immutable source/destination scenes for the required lifetime.
- [x] Prototype text over a decoded video surface to settle decoder/GPU interop
  before M2; document copies, sync and licensing tradeoffs, not full video UX.
- [ ] Inspect rendered normal/overflow/transition frames; compare golden output
  within a documented backend tolerance rather than universal pixel identity.
- [ ] Measure composition cost and allocation behavior; record GPU evidence.

Acceptance: core composition is correct; video spike findings constrain M2 rather
than claiming production codecs/audio support.

### M0-08 — Black/Clear/Logo state machine

Depends on: M0-02, M0-06, M0-07. Tests: U, I, R, N, H.

Progress: M0-08a (mask layer on the Safety lane, logo slot, per-lane renderer
ordering) is **implemented-unqualified**; see [delivery](delivery.md#m0-08a--mask-layer-and-logo-slot).
Operator toggles, picture logo and native agreement checks are M1-10c
(**implemented-unqualified**, see [operator shell](operator-shell.md#m1-10c--masks-and-picture-logo)).

- [x] Translate observed mask behavior into explicit transitions and tests before UI.
- [x] Implement masks independently from editing/selection and apply via the
  ordered command boundary, including repeated toggles and Go Live under mask.
  (Boundary and coalescing in M0-08a; operator wiring in M1-10c.)
- [ ] Implement observed restoration, logo resolution, transition and output scope.
  (Restoration and picture logo done for single static items; the logo fills
  the output, PP-MASK-09. Transitions built from the manual, M0-07e. Multi-output
  open.)
- [x] Test all mask combinations, stale acknowledgments, failed logo preparation,
  and masks while a scene transition is pending (headless and fake audience).
- [x] Verify visible output and acknowledged operator indicators agree.
  (Windows DX12 only: `live-output-windows.py` and `native-cues.py`, M1-10c.)
- [ ] Record media/audio cases pending M2; do not invent their semantics now.

Acceptance: observed static-scene safety semantics hold, with explicit pending
media extensions and no UI-only indicator pretending to change audience output.

### M0-09 — Surface recovery and frame diagnostics

Depends on: M0-04, M0-06, M0-07. Tests: I, N, H, P.

Partial implementation in `src/audience.rs` handles resize, reconfigures
outdated surfaces, skips timeouts and occlusion, and exits on other acquisition
failures. `tests/output_process.rs` covers stale extents, deadlines and
session loss with subprocess fixtures. This leaves physical recovery open.

- [ ] Expose adapter/output IDs, frame intervals, missed frames, preparation and
  acknowledgment timings; bound buffers and separate CPU/GPU memory estimates.
  (Adapter, monitor, change-to-submit, preparation and video timing are in the
  renderer log and the support report, see
  [diagnostics](diagnostics.md#frame-timing-lines). Memory estimates are open.)
- [ ] Define lifecycle for resize, minimize, occlusion, output loss, device loss
  and renderer restart; identify recoverable versus fatal errors.
- [ ] Rebuild invalid surfaces/resources off the critical path where possible;
  never apply stale cues during recovery.
- [ ] Test injected loss and actual unplug/replug, DPI moves and sleep/resume.
  Separate simulated controller/renderer death from physical output loss.
  Capture target identity, last acknowledged slide, mask and frame intervals
  before loss and after reconnect. Inspect any fallback to the desktop.
- [ ] Define operator warnings and explicit reassign/retry controls; do not
  silently present to an unintended monitor after topology changes.
- [ ] Verify diagnostics exclude content and do not introduce measurable stalls.
  (Timing lines hold numbers only and are written off the event loop; their cost
  on Windows is not measured.)

Acceptance: recovery behavior and its limits are reproducible on named hardware.

### M0-10 — Output feasibility gate

Depends on: M0-02, M0-03, M0-08, M0-09. Tests: H, P.

- [ ] Run a Windows dual-display scenario: text/image, transition, mask, deliberate
  UI stall, overload, mixed DPI, unplug/replug and renderer failure.
- [ ] Record observed behavior, frame/control metrics, unresolved defects and
  decoder-interop findings using redistributable content.
- [ ] Decide backend/window/process design and pin relevant dependency revisions.
- [ ] Create corrective tickets for failures; do not waive independence to start UI.
- [ ] Publish the verified failure boundary and approve entry to M1.

Acceptance: the highest-risk output assumptions have executed evidence. Headless
success cannot close this gate.

## M1 — Minimum viable Sunday, saved and recoverable

### M1-01 — SQLite schema, migrations and repository boundary

Depends on: M0-05, M0-10. Tests: U, I.

M1-01a/b are locally merged as prerequisites to the UI-first exception:
[storage contract](storage.md). Songs/revisions/schedule snapshots and a bounded
worker exist. Verified online backup and fresh-profile restore include live WAL
and actual process-abort tests. M1-06b adds schema-2 section IDs/arrangements and
transactional schema-1 upgrade gated by verified backup, including actual aborted
migration rollback. The current schema is 14 (`src/storage/media.rs`, `SCHEMA14`),
including metadata, search labels, themes, the presentation discriminator, song and
media collections, alert templates and tokens, and titles and settings of media files.
Verify upgrade recovery on real volumes and power loss. M0-10 remains open.

- [ ] Define songs, revisions, arrangements, themes, schedules and asset references;
  document stable IDs and transaction boundaries; media bytes stay outside SQLite.
- [ ] Add versioned migrations, backups before destructive upgrade and recovery
  behavior for newer/unsupported schema versions.
- [x] Run database work on bounded background workers with cancellation rules.
- [x] Test fresh/old/corrupt database, locked database, disk full, failed migration
  and rollback using disposable fixtures.
- [x] Prove failed writes cannot leave half a committed schedule revision.

Acceptance: durable domain storage without blocking frame paths or losing the
original database on migration failure.

### M1-02 — Operator shell, pane geometry and layout modes

Depends on: M0-02, M0-03, M0-10. Tests: N, E if viable, H.

Early slice M1-02a is authorized by the sequencing exception above: separate-pane
empty shell, provisional geometry, splitters and resource tabs, now locally merged
and native-tested. M1-02b/c add contemporary chrome and official-image-directed
toolbar placement (D-UI-01), including New Song entry. M1-02d adds the observed
main menu bar (EW8-OBS-010/053: File, Edit, Live, Profiles, View, Help) with
Alt+mnemonic and mouse access, action-parity dispatch and disabled unbuilt items;
see the M1-02d section of operator-shell.md. M1-02e (owner request, 2026-12-28)
adds calmer colors, a button hierarchy, icons, dialogs over a dimmed window and
wait messages only when a wait is slow; its Windows run is open. Persisted layout
(splitters, Resources collapsed, window placement; `src/pane_layout.rs`) landed
as `layout-persistence`; other modes and installed-reference behavior remain
parent follow-through.

- [x] Inspect relevant current GPUI split-pane/list/focus code and record references.
- [ ] Implement Schedule/Preview/Live/Resources positions and observed pane sizing,
  minimum sizes, splitters and persisted geometry with original light-mode assets.
- [ ] Implement observed separate/combined/contiguous modes; add child tickets if
  any mode needs a materially different data model, without dropping that mode.
- [x] Persist splitter geometry, Resources collapsed state and window placement
  in `settings.txt`; offscreen/missing-monitor placement moves to the primary
  monitor; corrupt layout falls back to defaults (VAL-SHELL-008..010).
- [ ] Handle resize, small laptop viewport, mixed DPI and restored/offscreen windows
  (offscreen restore done; mixed-DPI placement and small laptop viewport open).
- [ ] Inspect screenshots of each layout, collapsed/minimum states and empty/error
  states; compare interaction sequences with the reference.

Acceptance: recognizable layout and behavior, not merely a similar screenshot.
No speculative redesign of control placement or default focus.

### M1-03 — Semantic actions, keyboard focus and selection rules

Depends on: M0-02, M1-02. Tests: U, N, E if viable.

M1-03a adds keyboard access to current shell controls only. Tab/Shift+Tab and
Enter/Space are explicitly provisional Sela accessibility policy, not installed
reference observations. Native checks now include text entry, modal scopes,
multi-selection and live commands (rows 10–13, 18–20, 25). M1-02d's menu bar
extends the same rule to menu commands: every menu item dispatches a GPUI action
in the `Sela`/`SelaMenuBar` key contexts or calls the same Operator method as
its toolbar/keyboard equivalent.

- [x] Map observed commands to GPUI actions/key contexts, not global key matching.
- [x] Modal scope: every dialog (and Options) sits in one centred backdrop; Tab/Shift+Tab wrap inside, pointer and Live shortcuts do not reach the window behind, Esc cancels and returns focus (focus-scopes-resource-browser). The song editor's close prompt is a modal in its window (song-metadata-fields) and blocks all operator pointer and key input while open (fix-sunday-focus-modality); native check open.
- [ ] Define focus traversal, text-input ownership and selection
  anchors for single, range and multi-selection where observed (Songs list done: Shift/Ctrl click, Shift+arrows/Home/End, Ctrl+A).
- [ ] Verify the existing Next/Previous, Go Live and safety action contexts
  against EW focus rules. Include PP-KEY-08/09 and PP-SC2-01.
  2026-12-28 (RUN-W08): slide keys, focus after each way of going live, Alt
  menus from text fields and the Songs row menu match EW (EW8-OBS-080 to -085).
  Native scripts
  passed the same day. Open: label keys on labelled songs, dialogs, the other
  menus.
- [ ] Test typing in search/editor, open modal, unfocused panes, repeat keys and
  boundary slides so navigation cannot accidentally fire while entering text.
  scrutiny-r2 (2026-10-22): an open Songs row menu now keeps every show key
  inert (SC2-FOCUS-01, GPUI test and `scenario-s02-x11.py`); review round 1
  did the same for the Schedule item, image and New ▾ menus, which now take
  the focus (right-click menus) and close with Esc (SC2-FOCUS-02, GPUI tests
  and `scenario-s02-x11.py` step 2b). EW behavior unobserved (PP-SC2-01).
  Review round 2: a press on New ▾ that closed its menu without completing a
  click no longer swallows the next Enter, and a right press no longer arms
  the swallow (SC2-FOCUS-03, GPUI test and `scenario-s02-x11.py` step 2c).
- [ ] Verify keyboard-only access, visible focus and disabled/unavailable actions.

Acceptance: focus and selection match observed workflows, with no typing-triggered
live change and no shortcut-only access to critical controls. Reference records:
EW8-OBS-044/045/047 (search focus, plain B/C/L and Ctrl+B/L/C in search: UNOBSERVED
with best guess), 048-052 (arrow, PageUp/PageDown and label-jump rules).

### M1-04 — Resource browser, collection organization and search UI

Depends on: M1-01, M1-02, M1-03. Tests: U, I, N, P.

Reference records: EW8-OBS-044-047 (search box, live filter, word-prefix match,
B/C/L-in-search best guess), 061, 064, 065 (context menu, sort, delete confirm).

- [ ] Implement observed resource tabs, list/grid sizing, sorting, context actions,
  collections/folders and selection behavior; audit any missing browser controls.
  (Songs: Sort by Title/Date modified with Ascending/Descending persisted, multi-select, Delete with Yes/No default No are done; Author, Copyright, Administrator and Song Number sort added by songs-browser 2026-10-22 (schema 7 sort keys, empty keys last, Song Number numeric; implemented-unqualified, EW order rules UNOBSERVED, parity-pending PP-SB-01..03). Media, Presentations, Scriptures and Themes have implementations. Song collections, folders and rules are built (2026-12-29, implemented-unqualified, PP-COL-01..03). Open: My Collections, the gear menu, collections in Presentations, Scriptures and Themes (Media has them, M2-06), per-tab controls and grid sizing.)
- [ ] Add asynchronous, cancellable search with result generations to reject
  stale queries; implement empty/loading/error states without list selection drift.
- [ ] Virtualize large lists and bound thumbnail requests/cache ownership.
  (Songs list virtualized and measured on 20k; Media and other lists and thumbnails remain.)
- [ ] Test a slow earlier query completing after a newer one, deletion of selected
  resource, large libraries and keyboard navigation through virtualized rows.
  (Done by songs-browser 2026-10-22, `src/tests/songs_browser.rs`: deleting
  the selected search hit selects the neighbour hit and keeps focus in the
  list; Down/Up/Page Up/End through a 300-row virtual list sorted by Song
  Number keep the cursor row built and focused; the generation guard drops
  a reply for an earlier query that is taken after a newer one was typed
  (on a 4-song library the worker answers fast, so the late reply comes from
  the poll timing, not a slow query) and a synthetic later generation-1
  `Results` handed to `Operator::search_results`. Open: no query was
  actually slow: a real slow storage-worker query raced against a newer one
  on a large library needs a delay hook or a 20k library in the GPUI test.
  Large libraries rely on earlier evidence not re-run here: the 400-row GPUI
  test, the focus-scopes-resource-browser 20k Windows run and the 20k
  database benchmark; songs-browser repeated only the benchmark, on this
  Linux VM.)

Decoder-specific thumbnail production belongs to M2-05. M1-04 owns browser behavior.

Acceptance: resource browsing remains responsive and cannot act on stale results.

### M1-05 — Song model and editor

Depends on: M1-01, M1-03. Tests: U, I, N.

M1-05a–d are **implemented-unqualified**: native fields, persistent song editing,
bounded chronological whole-document undo across section/metadata edits, and
documented-reference editor layout with receipt-gated OK. See
[use/check instructions](song-library.md). Native replay verifies save/undo,
structural undo, reopen and dirty-close retention against independent SQLite
bytes. Direct native-handler regressions verify pending operations reject late
commit/preedit before redraw and OK cannot close over a newer document snapshot.
Installed-reference workflow/field confirmation, Windows/IME/accessibility
and production qualification remain open.

M1-05e (EW Song Editor Words layout, EW8-OBS-021..026) is
**implemented-unqualified**: Title in the toolbar with EasyWorship's tool order
(unimplemented tools shown disabled), Words as one list of slides with inline
bold label and lyrics cells, label-kind group colors, Up/Down/Enter across
cells, Ctrl+Enter splitting into an unlabeled slide, Backspace joining an
unlabeled slide (provisional), `+` appending, the footer Apply/OK/Cancel, and a
real slide preview rendered off the UI thread with the audience text raster.
Native Windows replay: `scripts/song-editor-windows.py`. Open: drag
selection across cells (Ctrl+A whole-song selection landed in M1-05g3b), the
Apply-to-schedule option,
IME/accessibility, and installed-reference confirmation of unverified details.
Follow-ups:

- M1-05f Slides tab: rendered thumbnails with label-colored caption bars and
  "Slide N" for unlabeled slides (EW8-OBS-024). **Implemented-unqualified**:
  preview raster box-filtered to 320×180 off the UI thread, text-keyed cache
  pruned to the current slides (≤129 × 225 KiB), narrowed pane, selection
  frame; native replay in `scripts/song-editor-windows.py`. Open: full-theme
  thumbnails (M1-05g/h), Slides keyboard navigation, drag reorder,
  installed-reference confirmation.
- M1-05g Song text formatting (font, auto/fixed size, color, B/I/U,
  shadow, outline, alignment). Observed in RUN-W06G (EW8-OBS-027–033): Format
  inspector Text › Style/Layout controls, theme defaults, and **per-slide**
  scope in 8.0.49 (an "apply to all slides" path was not observed). Owner
  decision 2026-10-06: per slide; Ctrl+A selects all slides so one change
  formats the whole song (observed in RUN-W06H, EW8-OBS-034–036), and
  typing then replaces the whole text like EW (owner-reported, unobserved).
  **Implemented-unqualified** (2026-10-07), three slices:
  - [x] g1 per-slide `SlideFormat` model and schema 3 with a verified backup
    (implemented-unqualified, see [storage](storage.md)).
  - [x] g2 rendering core (g2a): installed-font catalog with bounds and LRU
    (`src/fonts.rs`, bundled DejaVu Sans + Bold), format-aware cue with
    1080-reference effect scaling, synth B/I margins and fixed-size
    refusal; transport text wire tag 2; audience fill/outline/shadow
    coverage layers (underline via decorations) blended in linear light on
    the GPU with an exact CPU twin; editor preview and thumbnails on the
    same path with `(text, format)` cache keys. **Implemented-unqualified**:
    native DX12 audience check passed in g2b below; negative-bearing ink
    clips at the area edge (EW parity unobserved, recorded in the work log).
  - [x] g2b operator/editor integration (M1-05g2, 2026-10-06): one shared
    font store (`fonts::shared()`), scanned off the UI thread by whichever
    window opens first; the operator resolves each previewed song's formats
    as one background job and gates Go Live/Next/Previous on it (the
    current scene stays, `Resolving fonts…`, retry on landing; a late scan
    re-resolves named-family items and refreshes the live cue); editor
    preview/thumbnails resolve the same way and the caption warns on
    bundled fallback; seed `--formatted-song`; native DX12 check extended and
    **PASS** (gold right/bottom, italic centered underlined, installed
    Arial; margins compared because auto-fit fills the area width, the
    gold slide uses a fixed size). Rendering is qualified for this
    machine; timing recorded in `docs/composition-text.md`.
  - [x] g3a Format pane (M1-05g3a, 2026-10-07): toolbar Format toggle docks
    a Text › Style pane with font list (samples, virtualized, waits for the
    scan), Auto/fixed size and A▾/A▴, swatch + hex colors, B/I/U, H/V
    alignment, Outer outline and shadow with sliders and an angle dial;
    applies to the caret slide as one undo step (a whole drag included).
    **Implemented-unqualified**: GPUI tests and the native script pass
    (see [song library](song-library.md#m1-05g3a--format-pane)).
  - [x] g3b whole-song selection (M1-05g3b, 2026-10-07): Ctrl+A in Words or
    Slides selects every slide (EW8-OBS-034) and every format change then
    applies to all of them as one undo step (EW8-OBS-035); typing, Paste,
    Backspace/Delete, Cut or Enter replaces the song with one unlabeled
    slide (slide 1's id and format, arrangements pruned, one undo step);
    Copy copies the whole text; caret keys, a click, another cell, Words
    tab (EW8-OBS-036), undo and structure edits end it.
    **Implemented-unqualified**: GPUI tests and the native script pass (see
    [song library](song-library.md#m1-05g3b--whole-song-selection)). Open:
    EW confirmation of the replace result, undo and Copy format; IME
    composition over the selection; EW's Slide-only pane while all slides
    are selected (Sela keeps the Text pane).
  - Open for the whole ticket: Linux/macOS native checks, IME and screen
    reader qualification, mixed-value display (unobserved).
- [x] M1-05 residual: song metadata fields (administrator, song number), schema 6 modified stamp, modal editor close prompt (implemented-unqualified).
- [x] M1-05 copyright display follow-up (songs-browser, 2026-10-22, implemented-unqualified): Options › Main Output › Song › Copyright Info with the observed Display Copyright Information (on), Show on first displayed slide only (off) and License Info (EW8-OBS-055/056), persisted in settings.txt; first-slide meaning and the "CCLI Song # N · License Info" third line are UNOBSERVED best guesses (PP-SB-05..07). Open: Copyright Font, Song Font and Show Verse/Chorus Label of the same tab (PP-SB-08, M1-05t below).
- M1-05t Options › Main Output › Song: Song Font, Show Verse/Chorus Label with Label Font, and the Copyright Font menu (EW8-OBS-056). Done with M1-16a (2027-01-01, implemented-unqualified).
- M1-05j Text › Style superscript/subscript and indent (EW8-OBS-028), and
  bullets (EW8-OBS-029). Planned. The renderer has superscript, subscript and the opacity of
  letters (M1-16a) for whole words of a slide, not for a part of them.
- M1-05k Text › Layout: margins, auto sizing with normalize, word wrap,
  capitalization and rotation (EW8-OBS-030). Planned. Capitals exist in Options
  (M1-16a, `src/capitals.rs`), and word wrap too; in slides and themes they need a library
  schema and a schedule version.
- M1-05l Center and Inner outline types and outline join (EW8-OBS-029).
  Planned. The renderer has them (M1-16a); the editors need the codec and the lists, and
  text boxes (`element::paint`) their own drawing.
- M1-05m Color popover Spectrum and Values tabs (EW8-OBS-028). Planned.
- M1-05n Format Style tab: element fill, border and reflection
  (EW8-OBS-031). Planned.
- M1-05o Format Arrange tab (EW8-OBS-031). Planned.
- M1-05h Slide backgrounds (color or Media image) saved with the revision.
  **Implemented-unqualified** (open: Linux/macOS, screen reader, EW
  confirmation of a Master edit reaching slides and of Ctrl+A keeping the
  Text tab, physical-display check of image backgrounds beyond the 2560×1600
  run). Observed in RUN-W06I (EW8-OBS-037–043): the background is per
  slide; a slide without its own falls back to the theme's Master layout,
  edited from Edit Slide Layouts; Ctrl+A applies a fill to every slide;
  Aspect Ratio Maintain/Stretch/Zoom. Owner decisions 2026-10-07: per slide
  with a song master (themes are M1-08, so the master stands in for the
  theme's Master layout until then), resolution slide → master → black; a
  new image defaults to Zoom (EW shows Auto + Stretch); Maintain bars are
  black; a missing or changed image renders black with a visible warning
  in Preview; color and image now, gradient and video later. Slices:
  - [x] h0 RUN-W06I observation (EW8-OBS-037–043).
  - [x] h1 background model and schema 4 with a verified backup
    (implemented-unqualified, see [storage](storage.md#m1-05h1--slide-backgrounds--backed-up-schema-4)).
  - [x] h2 fit/decode worker, operator preparation gate and substitution,
    editor preview and thumbnails (implemented-unqualified, see
    [song library](song-library.md#m1-05h2--slide-backgrounds-render)).
  - [x] h3 Slide pane Background section, Select Media… with Import…,
    aspect, Layouts tab for the master, Ctrl+A, undo, native script
    (implemented-unqualified, see
    [song library](song-library.md#m1-05h3--slide-pane-backgrounds)).
- M1-05p Gradient Fill backgrounds (listed but unavailable in Fill ▾,
  EW8-OBS-038); controls unobserved. Planned.
- M1-05q Background Opacity, Rotate, flip H/V, Repeating and Media Usage
  (EW8-OBS-032, 038). Planned.
- M1-05r Theme Elements show/hide list and Edit Slide Layouts beyond the
  Master: theme selector, other layouts, whether a Master edit changes the
  theme for other songs, how the Layouts tab closes (EW8-OBS-032, 037, 043);
  needs themes (M1-08). Planned.
- M1-05s EW's Auto aspect toggle (EW8-OBS-040: what Auto means beyond
  showing Stretch is unrecorded) and rendered image backgrounds in the
  operator's Preview/Live tiles. Planned.
- [x] M1-05i Library right-click New Song…/Edit Song…/Delete in the operator
  (EW8-OBS-021); Delete confirms and keeps schedule snapshots and Live,
  Refresh and editor saves reload Songs off the UI thread
  (implemented-unqualified, see
  [operator shell](operator-shell.md#m1-05i--operator-song-menu)); the
  Windows native `scripts/operator-menu-windows.py` passes. Open: EW
  observation of menu
  keyboard access and the Delete confirmation, Update items in Schedule
  and Sort by ▸ (shown disabled), multi-song delete.

- [ ] Implement title, authors, copyright/license identifiers, lyrics and labeled
  sections based on observed fields; keep identity separate from display title.
- [x] Support create/edit/duplicate/delete, validation, undo/redo and unsaved-close
  behavior without changing current live content.
- [x] Preserve intentional line breaks and Unicode; define empty-section behavior.
- [ ] Test duplicate titles, long lines, repeated sections, composed/decomposed
  Unicode, cancel versus save and deletion of a song used in a schedule.
- [x] Inspect actual editor, metadata, error and unsaved-change states.

Acceptance: editable songs persist losslessly and schedule snapshots survive
library changes. No licensed lyrics required for tests.

### M1-06 — Arrangements, pagination and text fitting

Depends on: M1-05, M0-07. Tests: U, R, N.

M1-06a/b [arrangement model and persistence](arrangement.md) are locally merged:
immutable exact-revision data, backed-up legacy migration and stable section/
variant/occurrence IDs. Editor save/load/duplicate/undo round trips preserve them;
native replay independently verifies section IDs in SQLite. M1-06d
(**implemented-unqualified**, [arrangement](arrangement.md#m1-06d--arrangement-editing-pagination-and-per-item-arrangement)):
editor Arrangement tab, per-schedule-item arrangement (`.selaschedule` v2),
overflow pagination with feedback. Explicit reference repair remains open.
M1-06c (**implemented-unqualified**, [arrangement](arrangement.md#m1-06c--better-slide-output)):
output follows the first arrangement, text up to 288px with optional
normalized size, and Ctrl+Enter section split with undo.

- [x] Model ordered section occurrences and arrangement variants without duplicating
  the underlying song or losing occurrence identity.
- [ ] Implement reference-observed slide splitting, manual breaks, text fitting,
  section labels, slide ordering and overflow feedback.
  (Documented split, fit/normalize and arrangement order done in M1-06c;
  deterministic overflow pagination with feedback in M1-06d; 8.0.49
  observation and manual breaks open.)
- [ ] Keep layout deterministic for a declared font set, theme and output size.
- [ ] Test asymmetric arrangement V1/C/V2/C/C, deleted sections, very long verse (M1-06d adds long-verse and combining-mark pagination tests),
  font fallback, right-to-left/combining text and output aspect changes.
- [x] Verify editing/re-pagination while live cannot change acknowledged content
  (M1-06d: Live keeps its own item copy; `tests::arrangements`).

Acceptance: correct content and ordering, readable output and explicit overflow;
do not silently truncate lyrics or hide missing sections.

### M1-07 — Indexed song search and large-library performance

Depends on: M1-01, M1-04, M1-05. Tests: U, I, P.

M1-07a (**implemented-unqualified**, [search](search.md)): schema 5 FTS5
index over title, lyrics and metadata behind a verified `.schema4-backup`,
maintained in the song save/delete transaction; quoted-term queries with a
last-term prefix; bm25 ranking with title weighted, deterministic ties;
generation-tagged `Command::Search`, repair and rebuild; 20k-song database
benchmark (pooled p50 18.1 ms, p95 75.9 ms; one-letter prefix p95 109 ms
misses the ceiling). The one-letter result measures database behavior.
The operator requires two characters. See M1-07b for end-to-end timings
and EW8-OBS-044..047 for the observed parts of W04.

Foundation / operator-module-split-tokens (**implemented-unqualified**,
2026-10-08): `src/operator.rs` is split into `src/operator/` modules with a
typed `Control` registry, and `src/ui/theme.rs` holds the chrome design tokens
(the song editor's Format pane now shares the operator `BORDER`). Behavior is
unchanged: GPUI tests plus the four native scripts pass, and the 13 live-output
operator captures are byte-identical before and after. Windows qualification
beyond those scripts stays open.

M1-07b (**implemented-unqualified**, [search](search.md#operator-search-box-m1-07b)):
operator library search box. Searching starts at 2 characters (owner decision),
typing never triggers live shortcuts, stale results are dropped by generation,
and Esc/clear restore the full list. Measured on a 20k library: keystroke to
painted list p95 81.5-83.8 ms (three runs of 30 two-letter queries, release).
Truncation hint added in focus-scopes-resource-browser.

<a id="m1-07-search-label-matching"></a>Slide-label matching (EW8-OBS-045)
is **implemented-unqualified**. Schema 7 indexed distinct labels behind
a verified schema-6 backup. Label-only hits sort last. Linux and Windows
(row 20a, PP-SB-09) passed. Verify EW ranking (PP-SB-04), Narrator and
reference-laptop timings (PP-SB-10).

- [x] Add indexed/FTS search for observed title/lyrics/metadata queries and filters.
  (Index in M1-07a, Songs search box in M1-07b; EW also matches slide labels,
  indexed since schema 7 (songs-browser), and no filter UI exists in EW 8.0.49.)
- [x] Define normalization, escaping, ranking and deterministic tie handling;
  keep display text unchanged.
- [x] Maintain indexes transactionally on edits/deletes/imports and support rebuild.
  (Edits, deletes and rebuild done in M1-07a; imports since
  import-framework 2026-10-22: `Repository::commit_import` writes every
  imported song through `write_song`, the `save_song` path, in one transaction;
  `storage::tests::an_import_commits_every_song_in_one_transaction_and_indexes_it`
  and the GPUI accented search after import prove it.)
- [x] Test punctuation, diacritics, Indonesian text, duplicate titles, empty queries,
  corrupt index recovery and canceled requests.
- [x] Benchmark a synthetic 20k-song corpus, separating database query latency
  from end-to-end rendered result latency; profile before optimizing.
  (Database latency in M1-07a, re-run in M1-07b; end-to-end p95 81.5-83.8 ms
  on one machine, not on older hardware.)

Acceptance: correct ranked results and reproducible measurements against the
provisional 30 ms target/100 ms p95 ceiling, not an unqualified speed claim.

### M1-08 — Basic themes and background resolution

Depends on: M1-06, M1-01. Tests: U, R, N.

Progress (stream "themes", 2026-10-22, **implemented-unqualified**; see
[themes](themes.md)): `sela::theme` model with field-by-field inheritance
(slide → song master → theme → built-in), schema 8 (developed as 7, renumbered at integration) behind a verified backup,
`.selaschedule` v4 item snapshots, margins carried to the audience as cue
insets, the operator Themes tab (thumbnails, warnings, default, apply to song
and to schedule items) and the Song Editor theme mode. GPUI tests and
`scripts/themes-x11.py` and Windows rows 17 and 27 passed. The EW
Themes tab observation and screen-reader checks are open
([parity pending](parity-pending.md#stream-themes)). Review round 1
(2026-10-23): substitutes are never frozen into schedule items, Apply to Song
is atomic, the native live-edit step edits the live theme; follow-ups M1-08a
and M1-08b below. Review round 2 (2026-10-23): thumbnails are released from
the operator window's sprite atlas, Apply to Song reaches a previewed
schedule item, a theme deleted elsewhere is named, a lock-blocked theme load
is retried, and a theme editor keeps its edits for a theme deleted meanwhile
(PP-TH-10).

- [x] Implement font, size, color, alignment, margins, shadow/outline, background
  color/image and copyright position where confirmed by the reference.
  (Copyright: shown/hidden at the bottom, the observed position; free
  placement is unobserved and not built. Margins live under the Text tab, EW's
  Text › Layout is M1-05k.)
- [x] Specify default/theme/item overrides and snapshot inheritance explicitly.
- [x] Preview changes without applying them live; implement reset/cancel/undo.
- [x] Validate missing fonts/assets, unsuitable aspect ratios and text contrast;
  make substitutions visible rather than claiming identical output.
- [ ] Render long/short text, landscape variants and override combinations.
  (Partial: raster/fit unit tests on five landscape sizes and GPUI checks.
  The R level this ticket lists is not done: no golden image and no physical
  display run, so this stays open.)

Follow-up tickets found in review (planned, not built; docs/themes.md,
"Divergences from EasyWorship and missing workflows"):

- [ ] **M1-08a** — Song Editor Layouts tab "Theme - name" selector and the
  Master-edit scope of EW8-OBS-057 (Master edit as a theme edit with
  copy-on-write). Sela currently keeps the song master song-local above the
  theme (TH-BG-09); decide after PP-TH-08. Depends on M1-05h. Tests: U, I, N.
- [ ] **M1-08b** (implemented-unqualified with M1-08c) — Media › Images "Copy to Theme ▸ Song Theme" (EW8-OBS-019):
  create a song theme from an image item. PP-TH-09. Depends on M1-10. Tests:
  U, I, N.

Acceptance: theme edits are predictable, serializable and isolated from live;
advanced shape/layer tooling remains tracked in M4-01.

### M1-09 — Schedule editing and versioned content snapshots

Depends on: M1-04, M1-06, M1-08. Tests: U, I, N.

Progress: M1-09a (song items pinned to revisions, add/remove/reorder by buttons
and drag, Save/Open with Ctrl+S/Ctrl+O, unsaved guard, stable live item
identity) is **implemented-unqualified**; see
[operator shell](operator-shell.md#m1-09a--basic-schedule). The remainder (duplicate,
Shift/Ctrl multi-select and group move, drag reorder with autoscroll and Esc
cancel, reviewable Update items in Schedule) is **implemented-unqualified**; see
the work-log record "schedule-remainder".

Schedule files (**implemented-unqualified**, owner decision 2026-10-13): the
user-facing schedule is a `.selaschedule` file with Save, Save As, Open, Open
Recent (10), Close Schedule, native dialogs, bounded reads, atomic writes and
hidden schedule-only song revisions; see
[storage](storage.md#schedule-files) and
[operator shell](operator-shell.md#schedule-files--native-evidence-and-open-points-2026-10-15).
`src/schedule_file.rs` writes v4 with theme snapshots, v5 for scripture
and v6 for video references. M1-13 owns standalone export. Check title and
default folder against EW8-OBS-067..069.
Sunday-core scrutiny fixes (2026-10-22, SC-SCHFILE-01..03, SC-SCHED-01,
SC-HARNESS-01): Open Recent keeps the chosen path across a guarded save, an
edit during a guarded save prompts again, New/Close/Open/Recent are refused
while a save runs, a late save never retitles a replaced document, Update items
shows full multiline slides, and Don't Save on quit still prompts for edits
made during the settings wait. Windows rows 12, 13 and 24 passed.

- [x] Schedule documents: Save/Save As/Open/Open Recent/Close, versioned JSON,
  limits, atomic worker writes, hidden revisions (VAL-SCHFILE-001..007).
- [x] Add/remove/reorder/duplicate items and observed context/drag-drop actions,
  including insertion target, autoscroll and canceled drag (GPUI and row 13).
- [ ] Verify song and theme revisions, pinned assets and font resolution after
  reopen on a fresh profile, including missing resources (S01 and S04).
- [x] Make library refresh explicit with a reviewable difference (Cancel leaves
  everything; no undo, the old revisions stay in the library).
- [x] Define stable selection/live identity when preceding items move or delete.
- [x] Test duplicate occurrences, multi-item reorder, delete-live-item, canceled
  edit and library update while the original revision is live.

Acceptance: editing the service cannot silently retarget the current live cue;
reopening resolves the intended revision, not today's library contents.

### M1-10 — Preview/Live controls and acknowledged state

Depends on: M1-03, M1-09, M0-08. Tests: U, I, N, H.

Progress: M1-10b (Live output, Go Live, acknowledged Live) and M1-10c (Black/
Clear/Logo toggles, Ctrl+B/L/C, Page Down, Live single/double-click, Media
Images and picture logo) are **implemented-unqualified**; see
[operator shell](operator-shell.md#m1-10c--masks-and-picture-logo).

- [x] Connect preview preparation, slide selection, Go Live, next/previous and
  safety controls. `CuePreparer` handles live preparation off the UI thread.
  Page Down from Live is Go Live (EW8-OBS-082);
  `navigation::previous_live_item` handles Page Up. Rows 10–12 and 25 passed
  before that change.
- [ ] Show preparing/failed/disconnected/requested states separately from Live.
- [ ] Implement observed double-click, boundary navigation, auto-follow and
  contiguous/combined mode behavior using reference observations.
  (Arrow navigation, Preview/Live double-click and end stops exist.
  2026-12-28: focus, auto-follow, the schedule advance and combined masks
  follow RUN-W08. Options › Advanced › "Advance Schedule after Go Live is
  pressed" turns the advance off; what EW does with it off is a best guess,
  PP-KEY-10. Open: layout modes.)
- [x] Slide tiles show the slide as the output does (owner report, 2026-12-28):
  drawn by the live cue's own builder at the output size, in the output's
  shape. `operator::slide_images`.
- [x] Slides or Text per pane, in the pane header and the View menu, saved in
  the settings. EW's own view-mode menus on Schedule, Preview, Live and Songs
  (EW8-OBS-010) were never opened: PP-VIEW-01. Tile size is not adjustable yet.
- [ ] Bound preview work and give audience rendering priority under overload.
- [ ] Test delayed/rejected apply, repeated Go Live, rapid navigation, live item
  removal and masked Go Live; inspect audience and operator state together.
  scrutiny-r2 (2026-10-22): a failed Go Live of another item no longer borrows
  the old slide index (footer, Next/Previous, surface refresh; SC2-LIVE-01), a
  Go Live on a duplicate entry drops the original's pending cues
  (SC2-LIVE-02), a library pick cancels a waiting Live Page Down
  (SC2-LIVE-03); masked Go Live and Page Up under Black checked natively by
  `scenario-s02-x11.py`. Review round 1: Normalize text size re-sends the
  newest requested slide, so a Go Live still in preparation lands normalized
  (SC2-LIVE-04, GPUI test). Review round 2: it rebuilds that request in
  place, so the old-sizing cue never reaches the audience and a pending
  double-click unmask survives (SC2-LIVE-05, GPUI tests). Windows S02
  passed on `12f54c7`. Physical display qualification remains open.
- [ ] Verify operator restart during live video with audio (PP-OUT-01).
  Row 34 verifies process handover. Check for a desktop flash, continued
  sound and stage behavior during the gap before a new output connects.
- [ ] Linux/X11: keep the operator's input focus when the audience window maps.
  winit 0.30's X11 backend ignores `with_active(false)`, so Openbox focuses the
  monitor-covering audience (found by `scripts/live-output-x11.py --kind dual`,
  2026-10-22; Windows is unaffected). Fix in the audience window setup (for
  example `_NET_WM_USER_TIME` 0 or a non-focus input hint) and drop
  `--tolerate-audience-focus` from the dual run.

- [x] **Pending library Go Live** (EW8-OBS-066b, PP-W02-04). Hold the load
  reply for B while A is live, click or step A and then release B. Trace
  `live_on_load` in `src/operator/preview_live.rs` and `polling.rs`.
  The older request can replace a newer Live selection. Add deterministic
  GPUI coverage for success, failure and a superseding request. Observe
  the pinned build before deciding which actions supersede a pending load.
  Verify both the cue order and acknowledged slide, including under Black.
  2026-12-28: `src/tests/pending_go_live.rs` covers late success under Black
  (today's order, not a parity claim) and failure. Fixed: a Songs Go Live or
  Live Page Down whose load failed went live by itself once a retry
  succeeded; the failure now ends the request. Observed later that day: the
  newest command wins, so a click on a Live slide ends a pending Go Live, also
  one held for a file check. Step keys do not: in EW they act on the new item.

Acceptance: Live reflects renderer acknowledgment. Selection alone cannot
reach the audience. Rapid input cannot apply an older scene last. Reference
records EW8-OBS-047..052 and EW8-OBS-066/066b apply.

### M1-11 — Still-image assets and missing-resource preflight

Depends on: M1-01, M1-04, M1-08. Tests: U, I, R, N.

Progress: M1-11a (import hardening, `preflight::check`/`Worker` and the
hash-checked relink API) is **implemented-unqualified**. See
[images](images.md#m1-11a--import-hardening-and-preflight-api). PNG/JPEG only,
managed copies, 8 MiB / 16384 px / 64 MiB decoded, Exif orientation applied,
ICC ignored (sRGB), APNG refused, identical re-import reused, cancellable
atomic copy. The shrink path can read up to 48 MiB and 48 MP of source
data. Managed files remain bounded at 8 MiB.

M1-11b (**implemented-unqualified**): operator preflight UI (missing-file
report on schedule open, Locate…, Go Live warning, Cancel import, import
notes) and downscaling at import. See
[images](images.md#m1-11b--preflight-ui-and-photo-downscale). Open: native
image import, resource thumbnails and EW media observation.

- [x] Import supported still-image formats on bounded workers; document supported
  dimensions, byte limits, orientation, color handling and animated-file policy.
  (PNG/JPEG; other formats unsupported and EW's format list unobserved.)
- [x] Store media outside SQLite with stable identity and managed/reference policy.
  (Managed copies only, pinned by name and SHA-256; no reference mode.)
- [ ] Finish lazy resource thumbnails. Preview and Live already request
  fitted thumbnails through `src/operator/preview_live.rs`.
- [ ] Align English and Indonesian guidance with `images::import_with`.
  Test the 48 MiB/48 MP shrink path and 8 MiB managed-file limit separately
  so a rejected photo gets the right recovery advice.
- [x] Preflight a schedule for missing/corrupt files and fonts; provide locate/repair
  actions without silently replacing unrelated assets.
  (Windows row 16 covers a missing image. Row 32 drives Locate… and
  verifies the repaired copy against the original. Video relinking still
  needs native coverage.)
- [x] Test moved files, same-name different bytes, decompression bombs, permission
  denied, metadata rotation and cancellation mid-import.
  (Permission denial ran on Windows through an ignored `icacls` test; the
  `chmod` variant is `cfg(unix)` and not yet run.)

Acceptance: failed imports/preflight preserve current library and live scene.

### M1-12 — Autosave, revision recovery and profile locking

Depends on: M1-01, M1-09. Tests: U, I, N, P; S03.

Progress (autosave-recovery, 2026-10-22): **implemented-unqualified**; see
[autosave](autosave.md). Checksummed revision files in `<profile>/Recovery/`
(temp + fsync + rename), 2 s quiet / 10 s maximum cadence on the worker
thread, close flush, OS profile lock with a second-instance notice, recovery
prompt with honest loss disclosure, 20-revision / 4 MiB retention. Linux U/I,
GPUI and `scripts/autosave-x11.py` pass. Windows row 26 passed (PP-AUTO-06).
EW recovery observations, real disk/ACL faults, power loss and the older
laptop hitch measurement remain open. Each library folder has an implicit
profile. M1-12b owns profile management and M1-13 owns backup and restore.

- [x] Define committed/dirty state, bounded autosave cadence, flush/close behavior,
  profile location and single-instance/concurrent-open policy.
  (docs/autosave.md; the editor-only `--library` mode takes no lock.)
- [x] Commit schedule revisions transactionally without UI-thread filesystem work.
  (Atomic file publication, not SQLite: revisions pin committed song revisions.)
- [x] Implement recovery prompt and backup rotation with documented retention.
  (Recovery folder copies only; portable backup/restore stays with M1-13.)
- [x] Inject termination before/during/after commit; recover the last committed
  revision and disclose newer unsaved work rather than claiming zero loss.
  (SIGKILL child-process tests, X11 script and Windows TerminateProcess.)
- [x] Test disk full, locked/read-only profile, corrupt latest revision, exhausted
  backup budget and autosave while output is active.
  (Injected faults and GPUI receipts; real volumes/ACLs on Windows: PP-AUTO-07.)

Acceptance: S03 passes and live rendering shows no autosave-induced sustained hitch.

### M1-12b — Local profile management (Profiles menu)

Depends on: M1-12, M0-02 (PP-AUTO-10). Tests: U, I, N.
**Active**: EW8-OBS-077 was observed on 2026-12-28 (RUN-W08, "Profiles").
The menu lists the profiles and switches between them (`src/profile/registry.rs`,
`src/operator/profiles.rs`, `scripts/profiles-x11.py`). Profiles Manager…
makes, renames, deletes and switches (`src/operator/profiles/manager.rs`), and
a restored backup goes on the list. Built and passing on Linux; a Windows run
is open.

- [x] Observe EW 8.0.49's Profiles menu and Profiles Manager… (create,
  rename, delete, switch, what is per profile: songs, media, schedules,
  settings, backups) on a disposable install (EW8-OBS-077, PP-AUTO-10).
- [x] Profile list and chooser behind Profiles > Default / Profiles Manager…,
  with the existing per-folder lock, `Recovery/` and settings reused per
  profile.
- [x] Follow observed switch behavior for unsaved work and Live output: ask to
  save, empty the Schedule, swap the library, keep Live and Preview as they are.
  Preserve the current profile and schedule if opening the target fails.
  Verify autosave flush and lock ownership during switching. A busy target
  is named in the Schedule pane (`src/tests/profiles.rs`); the M1-12 notice
  stays the answer to a second start.
- [x] Rename/delete never touch a profile another operator holds; failure
  paths (unwritable, locked, name collision) tested. A folder that is
  read-only by its Windows access rights waits for the run below.
- [ ] Native Windows run (`scripts/profiles-windows.py`, row 39, written but
  not run). It also covers a folder without write rights.

Acceptance: an operator can create, switch to and rename a local profile
without losing the current schedule or another profile's data.

### M1-13 — Portable bundle, backup and restore

Depends on: M1-09, M1-11, M1-12. Tests: U, I, N; S04.

Progress (bundle-backup-restore, 2026-10-23): **implemented-unqualified**;
see [bundle](bundle.md). Standalone schedules (`.selapackage`, File › Export
Standalone Schedule…, opened through File › Open Schedule) and profile
backups (`.selabackup`, Profiles › Back Up Profile… / Restore Profile…) as a
strict ZIP subset (manifest v1, v2 with video entries) on the `sela-bundle`
worker. Linux U/I/fuzz/GPUI and `scripts/bundle-x11.py` passed. Windows
row 32 passed the local round trip and collision checks. EW behavior remains
unobserved (PP-BUN-01..06 and PP-BUN-09). Restore creates a new profile
folder and puts it on the list of profiles (M1-12b).

- [x] Specify versioned manifest, snapshots, asset hashes, relative references,
  optional embedded assets and permitted font/content redistribution.
  (docs/bundle.md: manifests v1/v2, schedule snapshots, SHA-256 per file and
  image, profile-relative paths and recent schedules, images embedded by
  default or listed; fonts never embedded (license unknowable), restricted
  scripture left out and listed.)
- [x] Implement export/import/backup/restore with atomic publication and validation
  before mutation; explain missing/licensed assets and version incompatibility.
  (Temporary + rename for exports and backups, private staging + one rename
  for restore, whole-bundle validation before any profile change; preflight
  report with package notes; newer manifest/library/schedule refused with
  "update Sela".)
- [x] Reject traversal, absolute paths, symlink escape, duplicate/conflicting names,
  oversized/expanding archives, checksum mismatches and malformed manifests.
  (`src/bundle/tests.rs` hostile archives built byte by byte, fuzz
  `portable`, `bundle-x11.py` "../" package; backups never follow links.)
- [ ] Test round-trip on a fresh offline profile and transfer between machines with
  different paths, fonts and case-sensitivity; test interrupted restore.
  (Done on Linux: two profiles at different paths with different font
  catalogs (`tests/bundle_s04.rs`, `bundle-x11.py`), names that differ only
  in case never replace each other (platform-independent rule), aborted
  restore child process after 1 and 4 files. Windows case-insensitive
  collision verified (PP-BUN-08). A real second machine remains open.)
- [x] Document format and recovery steps; never overwrite original data on failure.
  (docs/bundle.md "Recovery steps"; exports replace only when complete,
  restore never writes into an existing place.)
- [ ] Operator export options: let the operator leave images out of a
  standalone schedule (list them only). The library supports it
  (`ExportOptions::embed_images`/`embed_videos`, tested); File › Export Standalone
  Schedule… always embeds. Shape the dialog (or its absence) after
  PP-BUN-01's record of EW's export options; found by review round 1.
- [x] Localize image errors: `images::Error`'s `Display` was English only.
  (video-assets, 2026-10-30: `images::Error::message()` with EN/ID `Msg`s
  for every variant, io kinds through `i18n::io_reason`; bundle, preflight,
  Locate…, logo and Media-tab paths all use it;
  `image_errors_are_shown_in_the_operators_language` covers every variant in
  both languages.)
- [x] Videos in bundles and backups. (video-assets, 2026-10-30: manifest
  version 2 with a `video` role and `videos` records — a video-less bundle
  stays version 1; packages stream each pinned video in (1 GiB per video,
  2 GiB of videos, 64 videos per package) and list missing/changed/left-out
  ones; import adopts them streamed, never replacing a different video (a
  conflict gets "name (n)" and the pins follow); backups carry
  `Resources/Videos/*` under the same per-video bound and a 2 GiB total with
  skipped reasons. Packaging vs listing and the budgets are Sela's choice
  until EW8-OBS-BUN-1/5 are observed — PP-BUN-09. Tests in
  `src/bundle/tests.rs`, lines in `operator/bundles.rs` EN/ID.)

Acceptance: S04 passes; portability does not imply permission to redistribute assets.

### M1-14 — OpenLyrics import

Depends on: M1-05, M1-06. Tests: U, I, N, L.

- [x] Pin supported OpenLyrics versions/fields and consult authoritative format docs.
  (0.8/0.9 parser core, `src/import/openlyrics.rs`; docs/import.md "OpenLyrics".)
- [x] Map sections, metadata, line breaks and arrangements with loss diagnostics.
  (Parser part done: `ParsedSong` and `import::song::to_song` onto `storage::Song`,
  with elements and repeated properties reported. import-framework 2026-10-22:
  dropped attributes (`lines/@repeat`, `verse/@lang`, ...) are reported as
  `Warning::IgnoredAttribute`, and songs are saved through the `save_song` path
  (`storage::write_song`); docs/import.md "Import framework".)
- [x] Disable external entity/network resolution; bound input size and nesting.
- [x] Stage import with preview, duplicates policy and transaction/cancel behavior.
  (import-framework 2026-10-22, implemented-unqualified: File › Import ▸ Songs… /
  Song Folder… (UNOBSERVED placement), bounded `sela-import` worker, staged
  preview with warnings and per-file errors, duplicate policy Skip / Import as
  copy / Replace (UNOBSERVED best guess), one-transaction commit, cancel in every
  phase. GPUI, `song-import-x11.py` and Windows row 23 passed.
  EW comparison and accessibility remain open, see PP-IMPF-01..09.)
- [x] Test malformed XML, unknown fields, repeated labels, Unicode and partial batch
  failure using redistributable fixtures; keep originals untouched.
  (Parser part done: malformed/hostile XML, unknown fields, repeated labels, Unicode
  and a bounded property test. import-framework 2026-10-22: partial batch with bad
  files, cancel mid-import, duplicate choices, rollback on an injected failing save,
  accented search after import and untouched source files (bytes and mtime) in
  `src/tests/song_import.rs`; fixtures `tests/fixtures/import/batch/`.)

Acceptance: supported data imports correctly and unsupported content is reported,
not silently discarded or guessed.

### M1-15 — Minimum viable Sunday rehearsal gate

Depends on: M1-07, M1-10, M1-11, M1-12, M1-13, M1-14, M1-16.
Tests: I, N, E if viable, H, P; S01–S04.

- [ ] Prepare a complete synthetic service with arrangements, image/color themes,
  saved snapshots, keyboard navigation and expected audience slides.
- [ ] Execute S01–S04, including failed preparation and safety controls under load.
  - [x] Windows script coverage of S01 (row 24, color fill), S02 (row 25),
    S03 (row 26, terminated process) and S04 (row 32, two local profiles).
    See [recorded Windows results](parity-pending.md#recorded-windows-results).
  - [ ] Extend S01 through save and restart with a named theme. Verify
    against the saved revision after changing the library default.
  - [ ] Complete S02 under load with observed mask semantics, S03 on the
    target hardware and S04 on a second offline machine.
- [ ] Run a 90-minute rehearsal on an older Windows integrated-GPU laptop with
  independent projector output while searching, editing and autosaving.
- [ ] Record frame/control timings, memory trend, recovery outcomes, manual visual
  observations and any automation limitations.
- [ ] Fix release-blocking failures and rerun affected cases; document remaining
  non-M1 features instead of claiming full EasyWorship parity.

Acceptance: a saved/reopened service is usable without internet, missing-resource
surprises or UI-workload stalls in the measured audience output.

### M1-16 — Early Windows installation, settings and accessibility basics

Depends on: M1-02, M1-03, M1-12. Tests: I, N, H.

M1-16a covers the Linux developer install only. The Windows installer,
settings and accessibility implementation below still need a clean offline
account, Narrator, upgrade and rehearsal checks. See [install](install.md).

- [x] Produce repeatable local Windows installer/package with required runtime
  dependencies and profile/data locations; no publishing/signing secret required.
  Slice **M1-16-installer** (2026-10-29, implemented-unqualified):
  `scripts/build-installer.ps1` + `installer/sela.iss` build an unsigned
  per-user Inno Setup installer (version from Cargo.toml, `+crt-static` so no
  VC++ runtime, pinned LGPL FFmpeg checked per file by SHA-256, LICENSE,
  LICENSE-GPUI-APACHE, THIRD-PARTY-NOTICES, SOURCE.txt and the FFmpeg
  LICENSE/GPL-3.0/README); `scripts/check_installer_files.py` (unit-checked)
  and `scripts/installer-smoke.ps1` (silent install, `sela --media-check`
  from the install folder, silent uninstall keeping the profile) pass on the
  developer machine. Data locations and uninstall rules: docs/install.md.
  Open: signing (M5-07), console window on Start-menu launch. (FFmpeg
  provenance confirmed 2026-10-30: the build folder was re-fetched with the
  pinned fetch script and its SELA-PIN.txt and per-file hashes match the
  manifest.)
- [ ] Add observed core settings and output selection, persistence, validation and
  cancel/reset behavior without exposing unsupported features as functional.
  Lifecycle fix (2026-10-08): quit waits (bounded 5 s) for accepted settings
  saves, the worker drains queued saves, and Options is inert until the initial
  load replies.
  Slice **M1-16-settings** (implemented-unqualified, 2026-10-08): versioned
  per-profile `settings.txt` (atomic temp+rename, corrupt file kept as
  `settings.txt.bad` with defaults and one note, worker thread), Options dialog
  (Options… button; EW section list with only Main Output › General built;
  Output monitor choice persists and drives `sela --audience name:DEVICE`;
  `SELA_AUDIENCE_MONITOR` still overrides). Slice **M1-16-language**
  (implemented-unqualified, 2026-10-08): `src/i18n.rs` compile-time `Msg`
  enum with exhaustive English + Indonesian tables, English fallback and
  `{name}` placeholders; every operator, menu, dialog and Song Editor string
  migrated; Options › Main Output › General language radio switches the UI
  at runtime and persists (`language=id` in settings.txt); song content and
  live output untouched (native check). Open: Song/Scripture/
  Presentations/Transitions/Alerts tabs, Alternate Output, Foldback, Service
  Intervals, Slide Labels, Advanced; menu-bar placement (EW Edit › Options);
  Reassign action on the output warning; reset-to-defaults.
- [ ] Verify clean install, offline launch, standard-user permissions and safe
  uninstall that preserves user data unless explicitly requested otherwise.
  2026-10-29: headless part done on the developer's own (non-admin install
  mode) account by `scripts/installer-smoke.ps1`: per-user install without
  elevation, files and hashes, shortcuts, HKCU entry, uninstall removes the
  install folder and keeps a sample profile and `%LOCALAPPDATA%\sela`.
  Open: a clean machine/VM, a separate standard-user account, an offline
  launch of the installed operator window (native run), upgrade (S08).
- [ ] Label controls, expose focus/state where GPUI/platform supports it, and test
  keyboard-only operation and readable high-DPI sizing.
  Slice **M1-16-a11y** (implemented-unqualified, 2026-10-08): stable element
  ids plus AccessKit roles and localized names on all main-window critical
  controls (toolbar incl. Go Live/Previous/Next, Black/Clear/Logo with
  ToggleState, Live output On/Off, Resources TabList/tabs, Songs/Schedule/
  saved-schedule/image Lists with ListItem rows reporting selected and
  position, Preview/Live slide tiles, menu bar/popups/items with MenuBar/
  Menu/MenuItem roles, Expanded and disabled state, the New/song/item/image
  popup Menus); documented 31-stop Tab order (25 tabs to the first song,
  unchanged); Songs-row Up/Down selection movement. Verified natively with
  `scripts/uia-names-windows.ps1` (UIA tree dump) and
  `scripts/a11y-windows.py` (names in EN/ID/restored EN, UIA toggles, list
  selection, full Tab walk with focus-fill probes and audience-verified
  Enter/Space activation) — see operator-shell.md M1-16-a11y. Open: high-DPI
  sizing sweep and Narrator on the existing library search field (PP-WIN-01).
- [ ] Record screen-reader/native accessibility gaps for M5-03 rather than hiding them.
  2026-10-08: recorded in operator-shell.md M1-16-a11y — GPUI rev `a846890`
  has no `aria_disabled` (worked around via synthetic node mutation), no
  WM_MOUSELEAVE on Windows (hover can stick after scripted pointer moves),
  and hover paint wins over the focus fill; Narrator qualification and the
  search-box gap stay with M5-03.
  scrutiny-r2 (2026-10-22): the operator dialogs, Options and the Song
  Editor close prompt are AccessKit Dialog nodes named with their question
  (SC2-A11Y-01); a title change now reaches the accessibility tree with the
  next frame instead of waiting for an unrelated redraw (SC2-A11Y-02); the
  idle and untitled window titles are localized (SC2-I18N-01). Checked on
  Linux over AT-SPI by `scenario-s01-x11.py`, which asserts role `dialog`
  and the name of the unsaved-schedule prompt, Options and the Song Editor
  close prompt ("Save changes before closing?", SC2-I18N-02). Delete song,
  file error, preflight, Go Live missing and Update items use the same
  `schedule-dialog` node as the unsaved prompt but their names and
  descriptions are not asserted natively; Narrator/UIA run open (PP-SC2-05).

Acceptance: another Windows operator can install and rehearse M1 from instructions.

## M2 — Production media and bounded resource usage

### M2-01 — Decoder/backend and codec licensing decision

Depends on: M0-07, M1-15. Tests: I, H, P, L.

See [media](media.md) for the FFmpeg 8.1 pin, locator, licensing decisions
and outstanding redistribution questions.

Progress (media-core, 2026-10-22; implemented-unqualified): pinned
`linux64` and `win64` LGPL builds with `scripts/fetch-ffmpeg` and
`scripts/fetch-ffmpeg.ps1` (size and SHA-256 checked, nothing unpacked on a
mismatch); the operator locates FFmpeg once on its own thread at startup,
logs the accepted version or every refusal, and shows a non-blocking
"Video and audio unavailable" status for a missing, GPL or nonfree build
(Ubuntu's GPL `/usr/bin/ffmpeg` is the negative case). Process isolation is
decided (FFmpeg as supervised children: process group on Unix, Job Object on
Windows; the Job Object and, on Linux, `PR_SET_PDEATHSIG` also end children
when Sela itself dies; macOS has no such mechanism yet) and
the CPU frames a decoder holds are bounded by count and by `frame_budget`
bytes (enforced; review round 1 fixed a reported-only bound); a
provisional software-decode matrix is in [media](media.md). Windows row
28 passed for accepted and missing FFmpeg. The GPL case was skipped
(PP-MC-03). Hardware decode and GPU/audio budgets remain open.

- [ ] Use the M0 interop findings to compare native/software decode options,
  codec/container coverage, GPU transfer paths and distribution obligations.
- [ ] Pin a supported format matrix, hardware/software fallback and failure policy.
- [x] Report skipped GPL and decoder variants explicitly in the Windows
  media check. Five reporting cases verified against `summary.json`.
  The optional native GPL run remains open in PP-MC-03.
- [ ] Test real Windows integrated-GPU decode, timestamp delivery and device loss.
- [ ] Define worker/process isolation and CPU/GPU frame/audio memory budgets.
- [ ] Record unsupported/proprietary formats and create feasibility follow-ups.

Acceptance: backend choice has hardware and licensing evidence, not just a sample
video playing once; no unsupported codec advertised.

### M2-02 — Bounded asynchronous video preparation and playback

Depends on: M2-01, M0-06. Tests: U, I, R, H.

Progress: `media::ffmpeg::input_args` (2026-10-22) builds the decoder input
arguments with `-nostdin -hide_banner -protocol_whitelist file` before `-i`
and accepts only absolute local file paths ([media](media.md)).

Progress (media-core, 2026-10-22; implemented-unqualified): framework-free
`media::decode::Decoder` (ffprobe metadata, then `ffmpeg` to raw RGBA over a
pipe with per-frame `showinfo` timestamps) delivers `Opened`, frames and one
terminal event through a bounded queue with backpressure, never blocking the
caller (`try_next`), with cancellation by drop, a stall watchdog, crash and
corrupt/unsupported/no-video classification, timestamp repair and
`VideoFrame::background()` as a `PreparedBackground` for cues
(`first_frame` for posters). `tests/media_decode.rs` decodes generated clips
(VFR, odd and 1x1 sizes, short clips, unknown codec, truncated and garbage
files) and checks VAL-MEDIA-038 (a crafted HLS/ffconcat playlist naming
`http://` fails with a protocol error and nothing connects).

Progress (video-playback, 2026-10-23; implemented-unqualified): video Media
Fill per slide or song master (`Fill::Video`, codec tag 4, Repeating),
managed profile videos (`src/videos.rs`: probe-checked import, fingerprint
pins), pin checks off the UI thread with the image substitution rule, a
video cue background (wire tag 2) that the renderer decodes itself, primed
on its first frame before the cue can be accepted (failure keeps the live
scene), presented at frame timestamps by a playback thread that writes a
texture (no decode or upload in the redraw), shared across slides of the
same video, looping with `-stream_loop`. Evidence: U/I/R tests
(`audience::video::tests` on a real adapter), GPUI `tests::video_playback`,
`scripts/video-x11.py` PASS (docs/media.md "Video backgrounds and
playback"). Windows row 33 passed. Required GPU tests (PP-VP-12),
hardware decode and EW observations remain open.

- [x] Implement open/probe/preload/decode/frame delivery outside UI/render paths.
  (Preparation worker primes; `audience-video` thread presents; video-playback.)
- [x] Bound packet/frame queues and decide drop/backpressure behavior by timestamps.
  (Four frames per playback; late frames skipped to the newest due one.)
- [ ] Handle cancellation, end-of-stream, bad timestamps, corrupt media and decoder
  stalls without replacing a valid scene with partially prepared content.
- [x] Recycle resources safely on cue switch and Restart. (A replaced
  playback drops its decoder; Restart reopens it.)
- [ ] Prevent stale frames after seek (seek is not built; M2-03).
- [x] Test variable frame rate, multiple resolutions, short clips, unsupported codecs
  and failed first-frame preparation; inspect text overlay on playing video.
  (media-core decode tests; `failures_before_the_first_frame_never_give_a_playback`;
  overlay captures in `.amp/in/artifacts/video-x11/`.)
- [x] Video slide backgrounds: a Media Fill video per slide or song master
  (EW8-OBS-039 Videos category), with the M1-05h resolution and the
  missing/changed-file black substitution with a warning, the pin checked
  again for every cue (review round 1). (Linux.)
- [x] Videos in the Go Live missing-file dialog and the schedule preflight
  report. (video-assets, 2026-10-30: the Go Live dialog lists image and
  video problems together and asks before a black substitution; preflight
  lists video rows for masters, slides and theme snapshots with Locate…
  repairing via `videos::relink`; a submitted Go Live check cancels a queued
  video relink. GPUI `tests::video_assets` (5).)
- [ ] Align `VideosEmptyHint` in both languages with `videos::extension`.
  M4V, MPG and MPEG are accepted but absent from the hint.
- [ ] EW8-OBS-032 Volume and Media Usage for a video fill (not built).
- [ ] FFmpeg children end when Sela itself crashes or is killed, on every
  platform (media-core review rounds 1-2). Linux: `PR_SET_PDEATHSIG(SIGKILL)`
  on the spawning thread, tested (`a_child_dies_when_its_parent_is_sigkilled`).
  Windows row 28 ran the decoder drop and external-kill tests. Explicitly
  check parent death with Job Object `KILL_ON_JOB_CLOSE` separately.
  macOS: open, no parent-death signal (needs a watchdog pipe or kqueue
  `NOTE_EXIT` helper); only matters if macOS becomes a target.

Acceptance: ready video is cue-addressable and failure leaves live stable.

### M2-03 — Media controls, looping and mask continuation

Depends on: M2-02, M1-10, M0-02. Tests: U, I, N, H.

Progress (video-playback, 2026-10-23; implemented-unqualified): Play, Pause
and Restart from a Live pane transport row (wire kind 8 MEDIA, on its own
Transport lane since safety-lane 2026-10-29), the renderer's reports (wire
kind 9 STATUS: state, presented frame time, length) shown in that row,
looping (Repeating, SRC-10) and play-once holding the last frame, masks never pausing a video (best guess). Rules are
UNOBSERVED best guesses (EW8-OBS-VP-4..10); a start position per file is
not built. Evidence: `playback::tests`, `tests/output_process.rs`,
GPUI `tests::video_playback`, `scripts/video-x11.py`.

- [x] Stop, a position slider and the time left for a video that plays once, moved on
  release (2026-12-29, Linux; best guesses, PP-VP-07).
- [ ] Compare play/pause/stop/seek, looping and replay with EW; a start and end position
  per file (EW8-OBS-098, with M2-06).
- [x] Specify preview versus live transport ownership and behavior on Go Live.
  (Only Live plays; Preview tiles show the first frame; a new video starts
  at its first frame when its cue applies; docs/media.md.)
- [ ] Complete M0-08 video cases and specify audio transport intent for
  Black/Clear/Logo continuation/restore; actual audio qualification belongs to M2-04.
- [ ] Test end-of-stream under a mask, rapid cue change and a seek that fails on a
  damaged file while the scene is active. (Seek and Pause while another place is being
  opened, repeated toggles, the loop boundary and a place behind the last frame are
  covered by `playback::tests` and `audience::video::tests`.)
- [x] Masks never wait behind a transport command. (safety-lane, 2026-10-29:
  a third `Lane::Transport`, lane byte 2, with its own slot at both ends;
  the renderer applies a mask ahead of earlier transport and refuses a
  kind on the wrong lane. U/I/GPUI fake-renderer tests and Windows
  row 33 passed. See [delivery](delivery.md).)
- [ ] Keyboard routes for Play/Pause and Restart once EW's media shortcuts
  are observed (PP-VP-07; buttons only today).
- [x] Inspect transport feedback against actual presented position, not only requests.
  (STATUS carries the presented frame's time; `video-x11.py` checks Paused
  holds the picture and Restart shows the first frames.)

Acceptance: media controls match observations and cannot leak preview playback
into audience/audio unexpectedly.

### M2-04 — Audio clock, routing and synchronization

Depends on: M2-02, M2-03. Tests: U, I, H, P.

Progress (video-playback, 2026-10-23; feasible part, implemented-unqualified):
the audio of a background video plays in the renderer process from a second
supervised FFmpeg decode into a bounded lock-free ring (500 ms); the video
is the master clock and the output callback (atomics and the ring only)
keeps within 40 ms of it, following Pause/Play/Restart, loop and the end;
masks never mute it (best guess, EW8-OBS-VP-13). Windows opens the default
device through `cpal` 0.18.2; elsewhere a null output consumes in real time.
The report's audio state shows in the Live transport row. Row 33 exercises
Windows video transport. Speaker output, capture measurement, volume per file,
fades, routing, device loss and audio-only items remain open (PP-VP-13).

- [x] Master clock, drift correction, volume and Mute of the output (2026-12-29, Linux;
  not heard on a speaker, PP-VP-07, PP-VP-13).
- [ ] Fades, volume per file and output-device routing.
- [ ] Implement audio-only resources and observed playlist/background-audio behavior.
- [ ] Keep real-time callbacks free of blocking allocation/I/O and bound buffering.
- [ ] Test audio-device unplug, sample-rate changes, silence, drift, clipping policy,
  seek, pause/resume and masks with actual speakers/capture measurement.
- [ ] Document mute and failure defaults; separate operator preview audio if supported.

Acceptance: measured A/V synchronization and safe routing on declared devices;
silent/headless tests alone do not qualify audio.

### M2-05 — Thumbnails, preload scheduler and cache budgets

Depends on: M2-02, M1-04, M1-11. Tests: U, I, P.

Progress (video-playback, 2026-10-23; basic slice, implemented-unqualified):
video posters and pin checks run on latest-wins worker threads with
in-flight deduplication (`videos::Lookups`), cached in a byte- and
entry-bounded LRU (32 MiB / 256 pictures) keyed by content identity, so a
changed file gets new keys and a rescan drops stale posters and their GPUI
atlas sprites. The live video never waits for them (it decodes in the
renderer process). Videos-list posters follow the rows scrolled into
view (at most 64 wanted at once); slide posters follow their pin checks.
Since 2026-12-29 images have pictures too, and the Media tab draws only the rows in
view. Open: next-cue preload, the shared preparation scheduler, GPU and disk
budgets, scrolling/import storm and allocation profiling.

- [ ] Share bounded preparation ownership where appropriate; prioritize live-ready
  cues over visible previews and background thumbnails.
- [ ] Define CPU/GPU/disk cache budgets, eviction, in-flight deduplication and
  generation-based invalidation when assets/themes change.
- [ ] Add cancelable next-cue preload without evicting assets used by live scenes.
- [ ] Test scrolling/import storms, oversized frames, budget exhaustion and stale
  thumbnails; verify both cache hits and invalidations, not only total memory.
- [ ] Profile allocation/copy hot spots and optimize measured bottlenecks only.

Acceptance: bounded steady-state resources under load with audience priority.

### M2-06 — Media library batch workflows and sequences

Depends on: M2-03, M2-04, M2-05. Tests: U, I, N.

Progress (2026-12-29, Linux, implemented-unqualified): an image or a video is an
item of its own. The Media tab previews it, sends it live and adds it to the Schedule
([media](media.md#images-and-videos-as-items-m2-06)). Several files are imported at once,
from the file dialog or dropped on the list, and a file can be deleted. Files are tiles
with pictures, a search field and arrow keys, and can be grouped in collections. A file can
have a title and settings of its own; a video also a start and an end, and a volume.

- [x] Images and videos in Preview, on Live and in the Schedule (EW8-OBS-098).
- [ ] Clear hides a picture or video that is an item (EW8-OBS-099, PP-MED-03).
- [x] Title, Repeating and Aspect Ratio per file (EW8-OBS-103, PP-MED-07).
- [x] Start and End Position, Volume and Mute per video (EW8-OBS-104, PP-MED-08).
- [ ] Mark In and Mark Out while the video plays in its properties (EW8-OBS-104).
- [ ] Media Usage and the Info tab per file, and Update items in Schedule for a file
  (EW8-OBS-098/103).
- [x] Import of several files with progress, cancellation and the reason for each file
  that was refused; delete, after naming what shows the file (EW8-OBS-100, PP-MED-04).
- [x] Tiles with pictures of images and videos, search by name, arrow keys (EW8-OBS-101,
  PP-MED-05).
- [x] Folders and collections of images and videos, filled by dragging or by rules
  (EW8-OBS-102, PP-MED-06).
- [x] Playlists: media items combined into a presentation with timed slides
  (EW8-OBS-105/106, PP-MED-09, with M4-02).
- [x] A media file dropped on a song in the Schedule becomes its background (EW8-OBS-109,
  PP-MED-10, with M1-09b).
- [ ] Add media metadata/unsupported-format diagnostics and relink actions.
- [ ] Preserve ordering and live ownership when a playing item moves or is deleted.
  (Deleting the file that is live is refused.)
- [x] Test mixed good/bad batches, interrupted import and deleting referenced assets
  (`tests::media_items`, `storage::media::tests`, `media-files-x11.py`).
- [ ] Test duplicate names/content in one batch and next-item preparation failure.
- [ ] Inspect loading, partial-success and empty-collection UI states.

Acceptance: partial batch failure is recoverable and cannot invalidate live resources.

### M2-07 — Live camera/capture input feasibility and implementation

Depends on: M2-01, M2-02. Tests: I, N, H, L.

- [ ] Audit reference feed setup and define supported capture APIs/devices, formats,
  latency, hotplug and permission behavior; avoid promising every capture card.
- [ ] Prototype bounded timestamped input, then implement prepare/apply integration.
- [ ] Handle disconnected/blocked device, changed format and stalled producer while
  preserving other output layers and exposing a clear recovery state.
- [ ] Validate at least one named physical device before marking its support done.
- [ ] Track Blackmagic/Magewell/AJA-specific paths separately when SDKs are needed;
  network video input remains gated by M3-08.

Acceptance: only tested capture paths are supported; simulators prove protocol
handling, not device interoperability.

### M2-08 — Media performance and failure qualification

Depends on: M2-03, M2-04, M2-05, M2-06, M2-07. Tests: H, P; S05.

- [ ] Run S05 with declared codec/resolution and named integrated-GPU hardware.
- [ ] Measure 1080p60 frame pacing, preloaded startup, safety-control latency,
  A/V drift, memory plateaus and CPU/GPU load during edit/import storms.
- [ ] Test decode stall, corrupt/missing media, resource pressure and device recovery.
- [ ] Optimize measured bottlenecks and compare before/after distributions with
  identical fixtures; retain correctness/failure tests through each optimization.
- [ ] Publish supported media matrix and unresolved driver/codec restrictions.

Acceptance: qualified media paths meet declared budgets; 4K60 remains a separately
measured configuration, not inferred from 1080p success.

## M3 — Production outputs, messages and timing

### M3-01 — Multi-output routing and per-output composition

Depends on: M2-08. Tests: U, I, R, N, H.

Progress (stage-display, 2026-10-22, **implemented-unqualified**; see
`docs/stage-display.md`): a second renderer process `sela --stage` with its
own supervisor, epoch and receipts; explicit routing by cue kind (wire kind 7
STAGE; each renderer refuses the other kind; masks and logo audience-only);
Options › Foldback (enable, monitor, clock, next) whose Automatic monitor is
never the audience's and which refuses to start without a free monitor;
failure isolation both ways tested (GPUI + X11 kill). Audience and stage only:
alternate/stream/house outputs (M3-03), per-output themes, mixed DPI/refresh,
hotplug/topology reorder and physical qualification remain open. Row 30
passed on Windows for audience and stage only, so no box
below is ticked yet (the isolation/bounds box is done for audience+stage only).

- [ ] Model audience, stage, alternate/stream and house outputs with stable identity,
  independent geometry/themes and explicit routing.
- [ ] Define which cue/control state is shared versus output-specific from observations.
- [ ] Bound per-output resources and specify failure isolation and synchronization.
- [ ] Test mixed aspect/DPI/refresh rates, one output failing, topology reorder and
  safety targeting; never silently map a stage feed onto audience.
- [ ] Inspect output configuration and representative rendered compositions.

Acceptance: shared content does not require identical appearance or leak private
stage information; each physical route is qualified explicitly.

### M3-02 — Stage/confidence view and performer information

Depends on: M3-01, M1-06. Tests: U, R, N, H.

Progress (stage-display, 2026-10-22, **implemented-unqualified**; see
`docs/stage-display.md`): stage composition with current slide, deterministic
next slide/next item/end, header label, renderer-drawn clock and a private
stage message line; Options switches for clock and next area. EW content and
layout are UNOBSERVED best guesses (EW8-OBS-STG-1..7, PP-STG-01..09). Open:
EW audit, safe-area/font/size settings (only Sela's fixed layout exists),
chords/notes (later scope, not started), physical viewing-distance check.

- [ ] Audit observed current/next content, labels, notes, clock and stage layout controls.
- [ ] Implement stage-specific composition and safe-area/font/readability settings.
- [ ] Add tracked Sela requirements for chords/notes as explicit extensions where
  not established in the pinned reference, with stable arrangement association.
- [x] Test last slide, repeated chorus, empty next item and rapid arrangement change.
  (`stage::tests`, GPUI `the_last_slide_points_at_the_next_schedule_item` and
  `arrangement_changes_and_repeated_choruses_keep_next_deterministic`, 2026-10-22;
  the latter switches the live entry's arrangement seven times in a row,
  six of them before the previous rebuild settled, review round 2026-10-23.)
- [ ] Verify stage-only information never enters audience/stream renders or bundles
  intended to exclude private notes; inspect at actual stage viewing distance.

Acceptance: stage content stays useful and private with deterministic next-item logic.

### M3-03 — Alternate/stream/house compositions

Depends on: M3-01, M1-08. Tests: U, R, N, H.

- [ ] Implement per-output themes, lower-thirds, safe areas and output enable/disable.
- [ ] Apply observed alternate-output layout and content overrides without changing
  the primary audience theme or playback state.
- [ ] Define fallback when an output-specific asset is missing or a sink is slow.
- [ ] Test long text at different aspect ratios, masked output independence and
  output-specific overrides while shared content advances.
- [ ] Inspect audience/full-frame, lower-third and house-display representative states.

Acceptance: all selected outputs show the intended shared cue with their own layout.

### M3-04 — Messages, nursery alerts and overlays

Depends on: M3-01, M0-08. Tests: U, I, R, N, H.

The private stage message exists in `src/operator/stage.rs`. Row 30
exercised stage and audience placement. Keep public alerts, timed overlays
and the full recipient isolation matrix separate (PP-STG-07).

The first slice of public alerts is **implemented-unqualified** (2026-12-29):
nursery calls, messages, alert templates and Options › Main Output › Alerts, on
the audience output (`src/alerts.rs`, `src/operator/alerts.rs`,
[delivery](delivery.md#alerts-lane-m3-04)).

- [ ] Observe compose/show/hide, presets, recipients, priority, duration and mask
  interaction for message and nursery alerts. (From the manual only,
  EW8-OBS-092..095; open with 8.0.49: PP-ALERT-01..03, PP-MASK-05.)
- [x] Implement bounded overlay commands with explicit output targeting and acknowledgment.
- [x] Define interruption/dismissal/replacement rules and keep typing private until sent.
- [x] Test simultaneous alerts, long text, rapid replacement, output loss, mask
  transitions and timeout/expiry while operator UI stalls.
- [x] Verify private speaker alerts cannot appear on public outputs by default.
  Include a regression test that an active private stage message stays
  out of saved reports.
- [x] Alert templates with formatting, display methods, count and alignment
  (EW8-OBS-094, 2026-12-29), kept in the profile library
  ([storage](storage.md#alert-templates-schema-11-m3-04)).
- [x] Tokens in a template (text, clock, countdowns) and "until a token expires"
  (EW8-OBS-096, with M3-05, 2026-12-29).
- [ ] Font menus of the Options page; alerts now use the bundled bold face.
- [ ] Alerts on the stage (Foldback › Alerts and Clocks) and on the alternate
  output (M3-03).
- [ ] Windows run (`alerts-windows.py`, not written) and a look on a projector:
  text size at a distance, smoothness of a moving message at 60 Hz.

Acceptance: only intended recipients see an applied alert; stale alerts do not reappear.

### M3-05 — Clocks, countdowns and service timers

Depends on: M3-02 for the stage clock, additionally M3-04 for overlays. Tests: U, R, N, H.

Scope: the owner's October mission had only the stage clock. On 2026-12-29 he
asked to go on with the suggested order, which puts countdowns after alerts.

Progress (2026-12-29): alert tokens show a clock, a countdown to a time of day or
a countdown of a given length on the audience (`src/clocks.rs`,
`src/alerts/token.rs`, [delivery](delivery.md#alerts-lane-m3-04)). Options ›
Service Intervals keeps the services of the week, and a token counts to the start,
the end or either of the nearest one (`src/services.rs`). The stage has a clock and
a service interval, each with a corner and a format, in Options › Foldback › Alerts
and Clocks ([stage display](stage-display.md)).

Progress (stage-display,
2026-10-22): the stage process draws local time of day ("HH:MM", chrono
`Local`) on its own clock worker, redrawn when it changes and independent of the
operator UI (it keeps running when the operator stalls or exits). The clock
worker's tick (`clock_step`) takes the clock source and upload as parameters
and has fake-clock unit tests (minute change, full-slot retry, new frame,
stale redraw dropped, upload failure ends the stage process; 2026-10-23).
Suspension and the EW clock audit (PP-STG-04) are not tested.

- [ ] Audit timer modes/start/pause/reset/expiry and output visibility against reference.
- [x] Use monotonic elapsed time and explicit wall-clock/timezone conversion where needed.
- [x] Implement countdown/count-up/time-of-day composition without frame-path polling I/O.
  (Counting up is a countdown that overruns.)
- [x] Service intervals: Options page, and tokens that count to the start, the end
  or either (EW8-OBS-097, 2026-12-29).
- [x] Service interval on the stage, with its format and place; stage clock formats
  and place (EW8-OBS-097, 2026-12-29).
- [ ] Font and background color of both stage times; message alerts on the stage
  (EW8-OBS-095/097).
- [ ] Test pause/resume, midnight, wall-clock correction, sleep/wake, negative/expired
  durations and restart policy with fake clocks and actual suspension.
- [ ] Inspect audience/stage expiry and warning states without leaking stage-only timers.

Acceptance: timers do not drift merely because UI updates are delayed.

### M3-06 — Alpha/key-fill and streaming interoperability

Depends on: M3-03. Tests: R, H, P, L.

- [ ] Choose supported alpha output paths and document straight/premultiplied alpha,
  color-space, frame sync and SDK/license obligations.
- [ ] Implement only feasible sinks after a small interoperability spike.
- [ ] Test edge halos, shadows, transparent backgrounds and key/fill alignment over
  asymmetric checker/color footage, including disconnect and slow consumer.
- [ ] Verify named supported OBS/vMix/Wirecast paths and hardware key/fill separately.
- [ ] Record unsupported receivers/devices and latency/copy costs.

Acceptance: actual receiver/capture evidence, not a transparent PNG or SDK build alone.

### M3-07 — Multi-output production soak gate

Depends on: M3-02, M3-03, M3-04, M3-05, M3-06, M3-08.
Tests: H, P; S06.

- [ ] Run S06 and a 2–4 hour service loop with video, audio, messages, timers,
  preparation, library editing and each supported output path active.
- [ ] Measure per-output frame distributions, memory growth, drift and control latency.
- [ ] Exercise individual sink loss, reconnect, UI stall and device pressure.
- [ ] Fix cross-output starvation/leaks and rerun the failing scenario plus baseline.
- [ ] Publish the supported simultaneous-output/hardware matrix and limits.

Acceptance: production claims apply only to the measured output combinations.

### M3-08 — NDI input/output and HX feasibility

Depends on: M2-07, M3-01. Tests: I, H, P, L.

- [ ] Review current NDI/HX SDK terms, distribution, platform and codec requirements;
  separate input, output and HX capability decisions.
- [ ] Prototype discovery/connect/frame delivery/alpha where available and record
  end-to-end latency and memory/copy cost.
- [ ] Implement bounded networking off render paths with timeout/reconnect behavior.
- [ ] Test producer/receiver loss, slow network, changing format and permission/firewall
  failures with named real peers; retain live stability on disconnect.
- [ ] If blocked by rights or feasibility, leave the feature blocked with an explicit
  release scope decision rather than marking NDI parity achieved.

Acceptance: tested and legally distributable paths only; HX is not implied by NDI.

## M4 — Complete authoring, interchange and control coverage

M4 is a grouping, not a requirement to wait for all of M3: tickets can start when
their stated dependencies are ready. In particular scripture and presentation
authoring can proceed after M1 while media/output qualification is underway.

### M4-01 — Full presentation/theme editor

Depends on: M1-08, M1-09, M0-02. Tests: U, I, R, N.

- [ ] Inventory observed Format/Animate/Presentation tools, text boxes, images,
  shapes, layers, inspector fields, masters/defaults and theme inheritance.
- [ ] Implement object selection, move/resize, ordering, alignment and supported
  styling with undo/redo and keyboard access; preserve logical coordinates.
- [ ] Add presentation slide CRUD/reorder/duplicate and schedule/library workflows.
- [ ] Implement observed animation/transition controls using prepared runtime data;
  split large editor tools into child tickets with individual acceptance fixtures.
- [ ] Test multi-object edits, nested undo, deleted assets, cancel/save, overflow and
  editing a presentation already live; inspect each tool's non-default states.

Acceptance: each inventoried editor capability has implementation/test coverage
or an explicit outstanding gap. One text-box demo does not close this ticket.

### M4-02 — Announcement loops and timed presentation playback

Depends on: M4-01, M2-03, M3-05. Tests: U, I, N, H.

Progress (2026-12-29, Linux, implemented-unqualified): slides that are images or videos
can be timed and loop ([media](media.md#playlists)). Slides with words need the
presentation editor (M4-01).

- [ ] Audit auto-advance, loop, per-slide duration, media completion and interruption.
  (Documented, EW8-OBS-105; not observed, PP-MED-09.)
- [x] Implement timing through the ordered cue pipeline. (It counts from the
  renderer's acknowledgment; the operator's poll sends the next cue.)
- [ ] Define manual takeover/resume and schedule transitions using observed behavior.
- [x] Test zero/long durations, missing slide media, loop boundary and operator
  override at the same instant as an automatic advance (`timing::tests`,
  `tests::playlist`, `playlist-x11.py`).
- [x] Verify no orphaned timer can advance a later manually selected live item
  (`tests::playlist`, `playlist-x11.py` step 5).
- [x] Loop Slide (EW8-OBS-105), with M4-01b.
- [ ] "Always start slide from beginning" (EW8-OBS-105).
- [x] Timing for songs and slides with words, with M4-01b.
- [ ] Timing for verses that are an item of their own.

Acceptance: timed announcements remain predictable under edit/prepare load.

### M4-03 — Scripture providers and licensed local storage

Depends on: M1-01, M1-13. Tests: U, I, L.

- [x] Define translation metadata, canon/book/verse identity, versification and
  provider capabilities without assuming all translations share verse numbering.
  (scripture stream 2026-10-22: `TranslationInfo`, `VerseId`, per-translation
  `Inventory` built from the verses present; docs/scripture.md.)
- [x] Establish a lawful bundled test translation or synthetic corpus and a
  rights-aware import/provider mechanism; no scraped proprietary Bible databases.
  (Public-domain KJV and WEB from seven1m/open-bibles at a pinned commit with
  SHA-256s; OSIS/USFX/Zefania import marked restricted; synthetic test texts.)
- [x] Support offline installed texts, integrity/version checks and index rebuild.
  (One SQLite file per translation: application id, format version,
  quick_check, verse count and content hash; damaged FTS index rebuilt;
  damaged bundled files rebuilt from the bundle; worker thread.)
- [x] Test missing books, differing versification, Unicode, corrupt provider files
  and restricted export/redistribution flags. (Unit and GPUI tests; the
  restricted flag travels with schedule snapshots; M1-13 (2026-10-23) leaves
  restricted items out of standalone schedules and lists them.)
- [x] Document translation availability and permissions independently from UI parity.
  (docs/scripture.md "Bundled translations and provenance".) State:
  implemented-unqualified (Windows row 29, PP-BIB-09).

Acceptance: a functional offline provider path; "90+ translations" cannot be
claimed from a generic provider interface without licensed content.

### M4-04 — Scripture search, continuous browsing and presentation

Depends on: M4-03, M1-04, M1-08, M1-10. Tests: U, I, R, N.

- [ ] Observe reference/keyword search, book aliases/autocomplete, continuous verse
  scrolling, consecutive/nonconsecutive selection and direct Go Live.
- [x] Implement reference parser with localized aliases and unambiguous range errors.
  Parser core only (`src/scripture/`, docs/scripture.md): EN/ID names and aliases,
  ranges, cross-chapter ranges, chapter checks, completion; implemented-unqualified
  until the Scriptures tab uses it and EW completion is observed (VAL-BIBLE-010).
  The Scriptures tab uses it since 2026-10-22 (EN/ID error wording); EW
  completion is still unobserved (PP-BIB-01).
- [ ] Add translation selection, verse/reference labels, theme/pagination and
  schedule snapshots respecting content permissions. Progress (scripture
  stream 2026-10-22): translation picker, per-slide reference footer,
  readable pagination (by the options of M4-04a since 2026-12-30), pinned schedule
  snapshots with the redistribution flag (`.selaschedule` version 5,
  renumbered from 4 at integration) and in autosave revisions (recovery
  version 3) are
  implemented-unqualified; a scripture theme (EW Scripture Theme) is open.
- [x] Test cross-chapter ranges, nonconsecutive verses, translation switches,
  mismatched canon, empty search and long passages with readable splitting.
  (`tests::scripture` GPUI tests and scripture unit tests.)
- [ ] Inspect browser/editor/output, including malformed reference recovery.
  Progress: Linux X11 captures inspected (`scripture-x11.py` PASS, including
  `.selaschedule` v5 (then v4) save/reopen through the portal dialogs since review
  round 2); the 1080p reference strip is checked natively on Linux by
  `scripture-x11.py --kind dual` (strip at [748, 988, 1170, 1042]); the
  Windows run and 1080p reference strip were checked (PP-BIB-09).
  Keep the editor and malformed reference visual checks open.

Acceptance: selected verses appear in intended order with correct translation
and references; historical support documentation alone is not UX verification.

### M4-05 — Usage reporting and SongSelect/CCLI feasibility

Depends on: M1-05, M1-10, M1-14. Tests: U, I, N, L.

- [ ] Define local usage events from applied content rather than preview selections;
  specify deduplication, retry/restart and privacy/retention behavior.
- [ ] Implement local review/export reports using song/license metadata.
- [ ] Verify current provider API/access terms and reporting permissions before
  implementing optional SongSelect authentication, search and import.
- [ ] Keep credentials in platform secure storage; implement offline/token-expiry,
  cancellation, rate-limit and duplicate-import handling without blocking live.
- [ ] Test with mocks for failures and a permissioned real sandbox/account for
  integration; never claim automatic compliance from an unverified report format.

Acceptance: local reporting works offline; external integration is separately
permissioned and can remain blocked without disabling the core application.

### M4-06 — PowerPoint still-slide import and fidelity

Depends on: M1-01, M1-11, M1-13. Tests: U, I, R, N, H, L.

Progress (2026-11-07, **implemented-unqualified**; see
[presentations](presentations.md)): PowerPoint files as still slides through the
installed PowerPoint, schema 9 `songs.kind`, the Presentations tab. This
path uses exported images. It requires neither the M4-01 editor nor FFmpeg
decoding. Retain PDF in the compatibility inventory for a future scope
decision. It is outside Mission 2026-10.

- [x] Evaluate installed PowerPoint export, Office availability and
  limitations for animations, embedded media and fonts ([presentations](presentations.md)).
- [x] Choose/document supported fidelity and platform matrix; never label a static
  slide conversion as full PowerPoint animation/media compatibility.
- [x] Isolate untrusted document processing with bounded work, no macro execution
  or unattended external-link fetching; stage import before applying.
- [ ] Test malformed/password-protected/huge documents, missing fonts, mixed slide
  sizes, embedded media and interrupted conversion with original fixtures.
  (Renamed, protected, empty, over-limit, hung and canceled are tested, the real
  protected file by hand; a real huge deck, missing fonts and mixed sizes are not.)
- [ ] Inspect resulting slides and expose unsupported-feature warnings before service.
  (Review counts hidden, animated and media slides. Windows row 35
  included a rendered fixture slide. Check the remaining decks and
  operator-owned open presentation in PP-PRES-02/03.)
- [ ] Verify cleanup after a failed database save. Track newly copied
  slide images separately from reused images and never delete a slide
  still referenced by a schedule or another presentation.

Acceptance: supported paths are usable offline with honest fidelity diagnostics.

### M4-07 — Additional importers and migration from existing libraries

Depends on: M1-13, M1-14. Tests: U, I, N, L.
Song and library importers share the song import framework and have no
PowerPoint dependency.

- [ ] Audit needed EasyWorship/library/schedule and other interchange formats,
  public specifications, lawful access and available user-owned fixtures.
- [ ] Create one child ticket per feasible format/version, with supported field
  mapping, duplicate policy, preservation guarantees and unsupported data report.
  - [ ] OpenSong (`import::opensong`, VAL-IMPORT-005). Parser, staged
    preview and commit implemented, including extensionless XML.
    Linux and Windows row 23 passed. EW comparison PP-IMPF-02 is open.
  - [ ] ChordPro (`import::chordpro`, VAL-IMPORT-006). Parser, staged
    preview and commit implemented. Linux and Windows row 23 passed.
    EW comparison PP-IMPF-02 is open. See [import](import.md) for mapping.
- [ ] Implement read-only source access, staged preview and transactional import;
  do not bypass encryption/DRM or mutate the original installation's database.
- [ ] Test cross-version, malformed, partially missing assets and duplicate IDs;
  verify semantic content/arrangement/theme differences, not just item counts.
- [ ] Document blocked formats and provide permitted interchange alternatives.
- [ ] EasyWorship 6-8 library (mission feature `easyworship-library-import`,
  VAL-IMPORT-008..011, 017). Song words RTF parser `import::ew_rtf`:
  implemented-unqualified (2026-10-22, both dialects, docs/import.md).
  ew-library-import 2026-10-23: library importer `import::ew_library`
  implemented-unqualified: File › Import ▸ EasyWorship Library… (folder
  chooser, UNOBSERVED placement), private copies of `Songs.db`/`SongWords.db`
  (plus `-wal`/`-journal`) opened `query_only` with `UTF8_U_CI` registered,
  metadata mapping (title, author, copyright, administrator, CCLI from
  `vendor_id`; description/tags reported as not imported), `ew_rtf::parse`
  per newest `word` row, missing `word` row as a failed row, `song_uid`
  duplicates inside an import, re-import as library duplicates, the
  framework's staged preview and one-transaction commit. Source fingerprints
  were compared before and after import. Linux `ew-import-x11.py` and
  Windows row 31 passed on synthetic libraries.
  Check the schema and non-ASCII words on an authorized copy of a real
  EW 8.0.49 library (PP-EWL-01..08, PP-IMP-01).
  - [ ] Libraries over 500 songs: implemented-unqualified (review round
    2026-10-23). At most 500 songs per import, songs whose titles are not
    in Sela's library first, so importing again continues with the rest
    (tested on a synthetic 503-song library); word rows read in one pass
    (no `word.song_id` index assumed; 500 of 20,000 songs staged in 0.88 s,
    Linux dev profile). Open: a run on the owner's real library over 500
    songs (PP-EWL-08); a single preview of more than 500 rows (a larger
    virtualized preview and commit) is not offered.
  - [ ] Song description and tags/keywords: Sela songs have no fields for
    them, so they are reported, not imported.

Acceptance: each claimed importer has a versioned corpus and fidelity report;
the parent is not closed by one generic parser.

### M4-08 — Sandboxed webpage/online-video display

Depends on: M2-08, M3-01. Tests: I, N, H, L.

- [ ] Audit observed one-click web display; evaluate embedded browser process,
  compositor integration, media rights and supported platforms.
- [ ] Define allowed schemes, navigation/download/file/device permissions, cookies
  and profile isolation; no arbitrary page code in the main renderer process.
- [ ] Prepare/apply a web surface with explicit loading/offline/failure states and
  operator control over audio/focus/navigation.
- [ ] Test malicious navigation, popup/download, browser crash, infinite script,
  network loss and masked display without blocking local lyric presentation.
- [ ] State which sites/media are supported; DRM or service terms may block playback.

Acceptance: optional web content cannot compromise offline core availability;
failure has an explicit safe presentation behavior.

### M4-09 — Authenticated remote-control boundary

Depends on: M1-10, M0-06. Tests: U, I; S07.

- [ ] Define an opt-in local control protocol, versioning, explicit pairing and
  role-scoped commands; listen nowhere by default until enabled.
- [ ] Protect transport/session credentials, rate limits, revocation and replay;
  do not equate being on the local Wi-Fi with authorization.
- [ ] Route remote actions through the same ordering/safety model with acknowledged
  state and explicit local operator ownership/override behavior.
- [ ] Test unpaired/wrong-role/replayed/out-of-order requests, disconnect/reconnect,
  revoked clients and command floods; keep queues bounded.
- [ ] Document threat model, firewall/discovery behavior and private-state exposure.

Acceptance: S07 protocol checks pass; no second unsynchronized control path.

### M4-10 — Mobile remote operator experience

Depends on: M4-09, M3-02. Tests: I, N, E where supported, H.

- [ ] Choose mobile-web/native client scope after a pairing/control prototype;
  preserve core GPUI frontend and record reference mobile UX observations.
- [ ] Implement pair/unpair, schedule/slide navigation, current live feedback and
  role-appropriate stage/control views with clear disconnected state.
- [ ] Bound thumbnails/state updates and handle slow/reconnected clients without
  replaying stale commands or optimistic false-live indicators.
- [ ] Test touch, orientation, background/resume and accessibility on real iOS and
  Android devices; browser emulation is supplementary, not device qualification.
- [ ] Use browser E2E if the actual client is web; otherwise document native coverage.

Acceptance: permissioned remote use on named devices; pairing/revocation is usable
without exposing stage/private content to other clients.

### M4-11 — MIDI, synchronization, Stream Deck, Companion and presenter remotes

Depends on: M4-09, M1-03. Tests: U, I, N, H, L.

- [ ] Inventory observed MIDI send/receive/sync and controller command mapping;
  inspect public APIs/SDK licenses before adapter implementation.
- [ ] Create child tickets for MIDI, multi-instance sync, Stream Deck, Companion
  and keyboard-like remotes with declared supported versions/devices.
- [ ] Translate inputs into semantic actions and acknowledged feedback; add explicit
  arming/mapping settings, reconnect rules, rate limiting and loop prevention.
- [ ] Test simultaneous local/remote commands, duplicate messages, feedback loops,
  disconnected devices and sync peers at different schedule revisions.
- [ ] Qualify actual hardware and named integrations; measure sync skew rather than
  promising perfectly simultaneous output from protocol messages alone.

Acceptance: each advertised controller path has input and failure evidence;
unimplemented adapters remain open rather than closing the family ticket early.

### M4-12 — Provider ecosystem, hosted features and extension gate

Depends on: M1-13, M4-05, M4-09. Tests: I, N, L.

- [ ] Audit premium media browsing/download, online media designer and Planning
  import against the pinned build; separate hosted services from desktop behavior.
- [ ] Investigate permitted APIs/content rights and define equivalent local/import
  workflows where proprietary services cannot be integrated.
- [ ] Create implementation child tickets for approved integrations, including
  authentication, offline fallback, cancellation, checksums and rights metadata.
- [ ] Require user scope decisions for building any new hosted planning/designer
  service; do not silently expand the offline desktop project into a SaaS product.
- [ ] Assess plugin need only after core contracts stabilize; if approved, design
  sandboxed/versioned capabilities, never arbitrary in-process native libraries.

Acceptance: every discovered ecosystem feature has a permissioned implementation
path or an explicit blocked/deferred decision; this gate alone is not parity.

## M5 — Optimization, platform qualification and release

### M5-01 — Performance baselines and targeted optimization

Depends on: M1-15; repeat after M2-08 and M3-07. Tests: P, H.

Progress (2026-12-28): Preview and Live draw only the slide tiles near the
viewport. With a 200-slide item in both panes the operator's CPU time per
render while scrolling went from about 17 ms to about 7 ms on Windows
(`scripts/slide-tiles-windows.py`). Both versions keep 60 Hz on the developer
laptop, so the gain is headroom there; older hardware is not measured.
Broad song searches in a 20k library take about half the database time
([search.md](search.md#titles-read-only-for-kept-rows-m5-01-2026-12-28)).
Warm startup on the same laptop reaches the first render in about 0.44-0.49 s,
above the 350 ms target and below the 800 ms ceiling, nearly all of it in GPUI's
own start; the idle operator uses about 76 MB working set and 109 MB private
(`scripts/startup-windows.py`, which does not take the desktop). Cold start,
GPU memory and the audience process are not measured.

- [ ] Specify baseline machines, OS/drivers, release build settings, cold/warm
  definitions, dataset, sample count and percentile methodology.
- [ ] Measure startup, idle CPU/CPU RAM/GPU memory, 20k search, prepare/accept/apply/
  visible Go Live, video start and per-output frame times independently.
- [ ] Compare provisional targets: cold 700 ms (1.5 s ceiling), warm 350 ms (800 ms),
  idle RAM 150 MB (250 MB), search 30 ms (100 ms p95), non-video Go Live 33 ms
  (100 ms p95), preloaded video 100 ms (300 ms), 60 Hz frame interval 16.67 ms.
- [ ] Clarify percentile and observation boundary for every target before gating;
  frame submission timestamps alone cannot establish visible Go Live latency.
- [ ] Profile real bottlenecks, optimize one coherent change at a time, and compare
  identical workloads; preserve rendering, ordering and failure semantics.
- [ ] Add stable regression checks with tolerances to avoid flaky microbench gates;
  publish 1080p60 and any 4K60 claims separately by hardware/output count.

Acceptance: evidence-backed budgets and improvements, no hard-coded benchmark
shortcuts, unbounded caches, or skipped work masquerading as optimization.

### M5-02 — Data safety, fuzzing and dependency/security audit

Depends on: M1-13, M4-06, M4-07 for local data. Tests: U, I, L.
Add M4-08 and M4-09 coverage when those features exist.

- [x] Threat-model archives, documents, media, network clients, browser surfaces,
  provider credentials, diagnostics and update/install paths.
  (fuzz-audit, 2026-10-22: docs/security.md entry-point table; surfaces not
  built yet are recorded as requirements for their tickets.)
- [ ] Fuzz real parsers and state-machine sequences with useful seeded corpora,
  resource limits and invariants; retain minimized regression cases.
  (fuzz-audit, 2026-10-22: every parser and decoder of untrusted input has a
  seeded suite in src/fuzz/ with a retained corpus in tests/fixtures/fuzz/;
  review round 1, 2026-10-23: extended to the merged integration code:
  OSIS/USFX/Zefania modules, bundles and translation files (`bibles`),
  autosave revisions (`recovery`), themes, v5 schedules, ffprobe reports and
  showinfo lines, stage frames and settings; review round 3 (fuzz-state,
  2026-10-27, Windows): state-machine sequence suites `autosave_state`
  (policy+store over a faulting in-memory fs with process kills),
  `delivery_state` (adversarial command/ack wire) and `schedule_state`
  (Vec model), each 100k-case campaigns green; found and fixed SEC-15/16.
  Remaining coverage includes the existing EW database importer and the
  PowerPoint export report parser. Use synthetic inputs only.)
- [ ] Audit dependency advisories/licenses, unsafe boundaries, secret storage and
  export permissions; remove unused capabilities and unresolved high-risk paths.
  (fuzz-audit, 2026-10-22: deny.toml + scripts/audit.sh pass with six
  documented unmaintained notices; unsafe limited to justified sites under
  `deny(unsafe_code)` (U-01..U-04 after merging the FFmpeg supervisor, review
  round 1); SQLite hardened on every connection incl. scripture translation
  files. Export permissions and secret storage wait for M5-05 and the
  providers.)
- [x] Test interruption/disk-full/corruption across each durable write boundary,
  including imports, migrations, backup restore and cache publication.
  (fuzz-state, 2026-10-27: docs/security.md "Durable writes" audits every
  durable write path (settings, schedule files, autosave revisions/session,
  library SQLite and migration backups, image/logo/video import, scripture
  install, bundle export/backup/restore, EW import staging, profile lock,
  frame log) with per-step interruption and ENOSPC behavior, previous-copy
  survival and the covering test per path; SEC-14 fixed (folder-sync failure
  after the autosave rename). Open items recorded there: no mid-write fault
  seam on `settings.txt`, crash-left `.sela-backup-*` staging folders are
  never cleaned, inert `.tmp` leftovers from a crash mid-import.)
- [x] Document findings, fixes and explicitly accepted residual risks.
  (fuzz-audit, 2026-10-22: docs/security.md SEC-01..08 and residual risks;
  review round 1, 2026-10-23: SEC-09..13; fuzz-state, 2026-10-27: SEC-14..16
  and the durable-writes table.)

Acceptance: meaningful malformed/adversarial inputs exercise behavior beyond
input rejection; no high-risk unresolved issue hidden by green happy-path tests.

### M5-03 — Accessibility, localization and layout qualification

Depends on: M1-16, M4-04. Tests: U, R, N, H.
Include M4-01 in the full editor audit once available.

- [ ] Audit all panes/dialogs/editors for keyboard-only operation, focus order,
  accessible names/roles/states and screen-reader behavior on Windows.
- [ ] Verify high DPI, large text, contrast, reduced motion and small-screen layouts;
  classify GPUI/platform limitations and implement feasible remedies.
- [ ] Externalize operator strings; confirm the initial language set (proposed:
  Indonesian/English) with plural/date/number handling and fallback.
  (Strings externalized with English + Indonesian tables in the M1-16
  language slice, 2026-10-08; plural/date/number rules and the fallback
  review remain.)
- [ ] Test long translated labels, Unicode input/IME, font fallback and RTL content;
  ensure localization does not alter semantic action bindings unexpectedly.
- [ ] Inspect each affected non-default UI state and rerun reference workflow checks.

Acceptance: published accessibility/language coverage is based on actual native
checks, not only the presence of labels or translation files.

### M5-04 — macOS and Linux portability qualification

Depends on: M3-07, M5-01. Tests: U, I, R, N, H, L.

- [ ] Audit platform seams for display ownership, decode/audio, font resolution,
  filesystem paths/case, shortcuts, accessibility and installer/runtime dependencies.
- [ ] Implement and qualify macOS Apple Silicon first, then Linux Wayland/X11;
  keep Windows first-class and use child tickets per platform/backend.
- [ ] Test saved bundles across platforms, mixed DPI, fullscreen, hotplug,
  sleep/resume, permission prompts, media fallback and multi-output recovery.
- [ ] Record platform-specific unsupported integrations instead of claiming identical
  SDK availability; add build/native test coverage where runners are available.
- [ ] Publish platform hardware/driver matrices; do not infer macOS success from Linux.

Acceptance: each advertised OS has native evidence. An earlier Windows-only
release is possible only with an explicit release-scope decision.

### M5-05 — Diagnostics, crash reports and support workflow

Depends on: M0-09, M1-12. Tests: U, I, N, H.
Repeat for all supported outputs at M3-07.

Progress (2026-11-07, **implemented-unqualified**; see
[diagnostics](diagnostics.md)): bounded rotating log, renderer logs, panic note,
Help › Troubleshooting Logs preview and Save Report…, redaction, the unclean
mark in the report. Row 34 passed and the runbook exists. Open below
are cache numbers, DPI inspection and real fault cases.

- [ ] Add bounded logs and diagnostics UI for adapters, outputs, decoders, frame
  timing, queues/cache memory and recovery failures.
  (Logs, adapter and frame timing through the renderer log, outputs, FFmpeg and
  autosave are done; queue/cache memory is not.)
- [x] Create opt-in support export with preview/redaction; omit lyrics, private
  notes, paths identifying users and secrets by default; no mandatory telemetry.
- [ ] Define crash artifacts and detect/recover unclean shutdown without reapplying
  an unintended cue or leaking content into reports.
  (Panic note and the unclean mark are done; a native fault leaves no artifact.)
- [ ] Test log rotation, export failure, disk full and redaction using planted
  synthetic secrets/content; verify excluded bytes are actually absent.
  (Rotation, failed writes and export, and planted bytes pass; a real full disk
  has not been tried.)
- [x] Document troubleshooting and how to collect hardware qualification evidence.
  ([Operator guide](operator-guide.md), [diagnostics](diagnostics.md#collecting-hardware-evidence).)

Acceptance: actionable support evidence without content disclosure or frame stalls.

### M5-06 — Final parity audit and volunteer usability rehearsal

Depends on: M0-02, M3-07, M4-02, M4-04, M4-05, M4-06, M4-07,
M4-08, M4-09, M4-10, M4-11, M4-12, M5-03. Tests: N, H, L.

- [ ] Walk every reference observation and feature-family entry; link implemented
  behavior to its tests or record exact remaining difference and owner ticket.
- [ ] Recheck pane geometry, all layout modes, context menus, focus, selection,
  drag/drop, editor tools, media, safety controls and output targeting.
- [ ] Have representative volunteer operators prepare/run/recover a service from
  written tasks; record mistakes and surprising behavior, not only completion time.
- [ ] Fix workflow blockers and rerun the affected sequences; retain original assets
  and branding instead of copying EasyWorship proprietary material.
- [ ] Obtain explicit decisions for inaccessible/licensed/provider gaps; publish the
  compatibility matrix without claiming unrestricted or complete parity.

Acceptance: comprehensive audit completed and gaps visible; approval of a known
gap changes release scope, not the factual implementation status of that feature.

### M5-07 — Install, upgrade, signing and release artifacts

Depends on: M1-16, M5-02 for Windows, plus M5-04 for other platforms.
Tests: I, N, H, L. S08 applies to each supported installer.

- [ ] Produce reproducible versioned packages for the declared release platforms,
  checksums, dependency notices and AGPL source/build availability.
  (fuzz-audit, 2026-10-22: reproducible THIRD-PARTY-NOTICES generated by
  scripts/third_party_notices.py and checked by scripts/audit.sh, which also
  runs scripts/test_third_party_notices.py; packages, checksums and the FFmpeg
  source offer remain.) (M1-16 installer, 2026-10-29: local unsigned Windows
  installer with its SHA-256 and staged file list, FFmpeg LGPL-3.0-or-later
  entry corrected, notices identical on Windows checkouts; the FFmpeg source
  offer, the notices of libraries inside the FFmpeg DLLs and other platforms
  remain.)
- [ ] Test clean standard-user install, offline launch, upgrade from supported
  versions, rollback/failure recovery, reinstall and safe uninstall via S08.
- [ ] Establish signing/notarization and secure credentials for applicable platforms;
  never commit credentials or depend on them for local debug builds.
- [ ] Specify update notification/download/verification/rollback if updates are
  included; updates must not interrupt a live service or require online startup.
- [ ] Stage artifacts and release checklist locally; ask before publication,
  infrastructure changes, workflow dispatch that changes shared state or deployment.

Acceptance: installation and upgrade are reproducible; locally staged or unsigned
artifacts are not described as published, signed releases.

### M5-08 — Operator documentation and recovery runbooks

Depends on: M1-15, M3-07, M5-05, M5-06. Tests: N, H.

Progress (2026-11-07, **implemented-unqualified**): [operator guide](operator-guide.md),
written from the code. No step in it has been executed, and its last section
lists what could not be verified. Screenshots and the second operator's run are
open.

- [x] Draft instructions for first run, display setup, library/import, schedule,
  themes, safety controls, keyboard, media/audio, stage and backup transfer.
- [x] Draft runbooks for projector loss, failed media, disk full, corrupt
  profiles and unexpected shutdown.
- [ ] Add stream guidance when M3-03 ships and lost-remote recovery when
  M4-09 ships. Neither workflow is available in the Windows preview.
- [x] Explain rights/licensing and supported formats/providers/platforms accurately.
- [ ] Include readable original screenshots and synthetic tutorial service fixtures.
- [ ] Have a second operator execute install/rehearsal/recovery using only the docs;
  correct instructions that depend on unstated knowledge.

Acceptance: documented tasks are executable by an operator, not just API descriptions.

### M5-09 — Final release-candidate qualification and publication gate

Depends on: M5-01, M5-02, M5-03, M5-04, M5-05, M5-06, M5-07, M5-08.
Tests: U, I, R, N, E where viable, H, P; S01–S08.

- [ ] Freeze declared release scope/support matrix and dependency versions;
  explicitly list blocked/deferred features and any approved narrower milestone.
- [ ] Run full automated suites, available native E2E, manual reference workflows,
  clean install/upgrade and failure-injection scenarios on the release candidate.
- [ ] Run 2–4 hour soak per supported critical hardware/output combination;
  measure frame timing, memory, A/V synchronization and safety response.
- [ ] Triage every failure/flaky check, fix blockers and rerun affected/full gates
  as needed; no blanket skips to manufacture a passing release.
- [ ] Prepare release notes, known limitations, checksums, source/notices and rollback
  instructions; record candidate commit and qualified artifact identities.
- [ ] Obtain explicit authorization before publishing; after publication verify
  downloadable artifacts and clean install match the qualified candidate.

Acceptance: a traceable qualified release, with actual delivery state recorded.
"Done locally", "published" and "installed successfully" are distinct outcomes.

## M6 — Assistant (owner request, 2026-12-28)

Not an EasyWorship feature. Design, tools and limits: [assistant](assistant.md).

### M6-01 — Chat agent with the operator's own key

Depends on: M1-04, M1-08, M1-09, M1-10. Tests: U, I, N.

- [x] Any provider over two protocols; keys in the credential store.
- [x] Agent loop after Zed's: tools, retries, continue, stop, queue, summary.
- [x] Song, format, theme, lyrics and web tools; Schedule, Preview, Live,
  scripture and every menu command, without permission prompts.
- [x] Docked panel in Sela's style, EN/ID, settings, saved chats.
- [ ] A real session with a paid provider for each protocol: add, format and
  schedule a song, then Live. Check the instructions and tool descriptions.
- [ ] Keyboard and Narrator pass of the panel; Enter on the real keyboard.
- [ ] Bring back a deleted song, so that a wrong delete is not final.

Acceptance: a volunteer adds and formats a song by asking, on a real provider.

### M6-02 — Agents and tools from outside

Depends on: M6-01. Planned.

- [ ] External agents over ACP, as in Zed (Claude Code, Codex, Gemini CLI),
  with Sela's tools offered to them.
- [ ] MCP servers as extra tools.

### M6-03 — Richer input and media

Depends on: M6-01. Planned.

- [ ] Pictures in messages (a photographed song sheet).
- [ ] Choose, import and generate image backgrounds by a tool.

## Completion means evidence, not a checkbox sweep

The first useful implementation slice is M0-01. The first architectural go/no-go
is M0-10. The first usable service gate is M1-15. Comprehensive functionality,
optimization, platform support and release readiness continue through M5-09.
No ticket can turn unknown reference behavior, unavailable hardware or restricted
provider access into a passing result merely by documenting that limitation.
