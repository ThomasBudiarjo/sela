# M0-06 bounded delivery model

State: **implemented-unqualified**, CPU contract slice. `delivery` is a
single-owner Rust state machine, not an IPC implementation. No live GPU renderer
or operator indicator is wired to it yet. Tests exercise both sides with an
injected submission callback; that is not audience-output E2E.

## Sequence, acknowledgment and uncertainty

The supervisor supplies a fresh, never-reused 128-bit epoch per renderer session.
One monotonically increasing sequence covers both lanes. Content revisions are
not sequences: deliberately presenting an older saved revision remains possible.
Only successful queue admission consumes a sequence. Sequence exhaustion requires
a new session instead of wrapping. Constructors do not generate/persist epochs;
that belongs to the eventual process supervisor.

- Submission records requested content, not live content.
- `Accepted` means the renderer queued the command. It does not mean upload,
  composition or presentation succeeded, and does not free admission capacity.
- `Applied` means the compositor callback successfully submitted the scene. It
  does not establish physical scanout. The controller advances its confirmed
  version only on an applied receipt, never backwards on a reordered receipt.
- `Rejected` means the command did not replace applied content, except an ambiguous
  stale receipt: that can describe a duplicate of previously applied work. Without
  newer confirmation the controller invalidates the session rather than guessing.
- Pending and currently applied duplicates return their original status without
  another presentation. Older sequences and foreign epochs cannot enter the
  renderer queue. A wrong-epoch receipt for a current command invalidates the
  controller session; receipts carrying an old epoch are simply ignored.

The renderer checks deadlines at admission and immediately before invoking the
submission callback. The callback must use prepared resources, avoid blocking
I/O, and leave actual live resources intact on failure. `now` measures the start
of that commit attempt; it is not the completion/scanout timestamp. Missing the
controller acknowledgment deadline means output is **unknown**, because the
renderer may have applied a frame whose receipt was lost. Timeout/disconnect
clears all queued requests, retains last-confirmed history for diagnostics only,
and disables submission. Fresh sessions start unknown and empty; no automatic
replay. A supervisor must also retire the old transport/renderer before reconnect.

## Capacity and ordering

There is one outstanding normal slot and one reserved safety slot, including
sent-but-unacknowledged work. Saturation returns `Busy` without eviction or an
unbounded retry queue. Both ends enforce lane limits. FIFO preserves order across
lanes: a safety command has at most one normal command ahead of it. The renderer
can therefore reach it on the next commit attempt after that command; this is a
count bound, not a measured wall-clock safety-latency guarantee.

Since M0-08a the Safety lane carries mask changes and the renderer orders each
lane independently (see the M0-08a section below). Before that the lane carried
a prepared replacement snapshot and established capacity/ordering only. M0-02/M0-08 must determine
mask precedence, restoration, media continuation and Go Live under mask. Safety
resources must be pre-resolved outside the media worker. The future operator
coordinator must cancel/reject superseded preparation before submission; blindly
submitting a delayed result after a newer operator intent would give it a new
sequence and incorrectly make it current. No automatic Go Live or selection
policy is introduced by this model.

Moving a command transfers its `Arc`; pending controller metadata keeps no extra
payload copy. Two outstanding cues plus a prior applied snapshot can retain up
to 192 MiB of decoded payload at the M0-05 per-cue limit, excluding preparation,
GPU memory and external caller references. No cache, socket buffers or unbounded
ack queue are added. Transport sizing/GPU budgets remain integration work.

## Verification and remaining integration

`cargo test --locked --all-targets -j 8` exercises all 24 permutations of two
accepted/applied receipt pairs, both cross-lane orders, 1000 overload attempts per
lane order, duplicate/reordered commands, render failure, exact expiry, unknown
state, old epochs, disconnect and real-worker missing-resource recovery. Expected
revisions differ (for example 3 versus 23), exposing stale-state regressions.
Counters are saturating and diagnostics contain no cue text, paths or pixels.

Next integration: M0-07 layout/upload/composition, a bounded versioned IPC adapter
in the existing two-process spike, fresh-epoch supervision, preparation-intent
coordination and native receipt-to-frame checks. `Arc` and `Instant` are not wire
types; IPC must explicitly translate resource handles and deadline clocks. Run
real Windows/reference checks before closing the parent or M0-10 gate.

## M0-06b — Native static-color pipe integration

State: **implemented-unqualified**, bounded diagnostic subticket, based on local
main `2b62c77`. The CPU model above remains framework-independent. New
`transport` workers and `examples/native_cues.rs` connect it to a real separate
winit/wgpu audience process. No operator controls, GPUI layout, Painter,
Black/Clear/Logo policy, production transport or automatic replay is introduced.
This is deliberately the useful static-color fallback, **not text/image IPC**.

### Scoped checklist

- [x] Versioned, owned, allocation-bounded local pipe color protocol; capability
  readiness originates in the renderer after native surface/device setup.
- [x] Reconstruct validated immutable CPU snapshots; enforce renderer epochs,
  sequence ordering, independent lane capacity and FIFO across lanes.
- [x] Submit a real native GPU clear pass before Applied; keep prior scene on
  invalid resources, mismatched extent, stale commands or failed submission.
- [x] Worker-only pipe I/O, bounded inbound/outbound queues, nonblocking native
  polling/receipt enqueue, bounded startup and child lifetime, explicit retirement.
- [x] Real child exchange, saturation, rejection, disconnect and injected-clock
  timeout tests; native receipt-correlated capture/restart driver on own display.
- [x] Transfer font/text/image resources with per-field/total size validation,
  renderer-worker shaping/upload, GPU-ready ownership and failure tests. The
  existing offscreen composition/readback helper is **not** a live-frame API.
- [ ] Preparation-intent coordinator, production controller/supervisor, durable
  never-reused epoch registry, hard end-to-end expiration protocol, measured
  latency/memory budgets, asynchronous device-loss/recovery qualification.
- [ ] Windows/DX12, macOS/Metal, physical GPU/display/scanout and reference mask
  semantics. Parent M0-06/M0-07/M0-10 gates remain open.

### Wire schema and bounds

All fields are explicitly little-endian, with no Rust `Arc`, `Instant`, enum
layout, pointer, path or mutable file handle serialized. Eight-byte header:
`SCUE` (4 bytes), version `1` (u8), kind (u8), exact body length (u16).
Unknown version/kind/length, short header/body and oversized declarations fail
before allocating payload memory. Reader uses a fixed 73-byte array; it never
allocates according to an untrusted length. Version 1 supports only these kinds:

| Kind | Body bytes | Fields, in order |
| --- | --- | --- |
| 1 command | 65 | epoch u128, sequence u64, lane u8, remaining budget milliseconds u32, content ID u128, revision u64, width u32, height u32, opaque sRGB RGBA8 (4 bytes) |
| 2 receipt | 25 | epoch u128, sequence u64, outcome u8 |
| 3 Ready | 20 | renderer epoch u128, max texture dimension u32 |

Lane 0 is Cue; 1 is reserved Safety (replacement only, no mask semantics).
Lane 2 (Transport) and the per-kind lane rule were added in M2-03; see
[the transport lane](#m2-03--transport-lane-safety-lane-2026-10-29).
Receipt codes: 0 Accepted, 1 Applied, 2 Busy, 3 Disconnected, 4 TimedOut,
5 WrongEpoch, 6 Stale, 7 RenderFailed, 8 SequenceExhausted. Other codes fail.
Sequence zero, invalid lane/budget, zero/over-capability/over-pixel-budget extent
and non-opaque alpha cannot become a native cue. Structurally valid commands
whose resources fail validation consume their ordering identity and return a
rejection without changing prior live resources; invalid framing/direction
retires the pipe. A sender attempting text/images gets `Unsupported`, never a
silently simplified scene. If it already took a Delivery command, it must either
record a local RenderFailed receipt before sending anything or disconnect; it
must not leave that slot outstanding or retry automatically.

Budgets are 1–5000ms. A receiver-local timestamp captured by the pipe reader
includes inbound channel delay; it is metadata, not serialized. Sender retains
its original acknowledgment deadline. **OS pipe transit/writer queue time is not
a shared-clock expiration guarantee**: controller expiry means Unknown and the
owner must retire/reap the child, not infer that it cannot subsequently submit.
This conservative uncertainty is intentional; no wall-clock synchronization or
unsafe cross-process `Instant` conversion is claimed.

Two workers per endpoint: inbound capacity 2, outbound 4, plus one executing
frame each. All frame values are inline. Kernel pipe capacity, worker stacks,
Rust/channel overhead and GPU surface buffers are additional, not measured RSS.
Delivery still admits one normal and one safety command; workers are not an
alternative unbounded command-admission API. Native polls at most two incoming
frames/tick, performs at most one commit attempt/redraw and uses ~16.667ms pacing
without catch-up bursts. Full receipt queue or writer/reader failure exits the
native session rather than blocking, dropping Applied and claiming health.
No decode, raster, readback, GPU wait, pipe/file/log work occurs in the frame
callback. GPU initialization and adapter provenance logging happen only before
Ready. Surface configure/driver calls can still stall; no hard frame-time or
GPU completion claim is made.

Ready means device/surface configured, **not an applied startup scene**. Exact
output extent is checked again at submission. Applied follows command encoding,
`Queue::submit`, `pre_present_notify` and native `SurfaceTexture::present` calls;
it does not certify asynchronous GPU completion, compositor visibility or physical
scanout. The driver independently checks visible color afterward. Invalid cue
releases an acquired texture without presenting it; previous output remains.
Ordinary redraws and resize retention produce no new receipts. Surface fatal
errors/panics terminate the child; missing receipts mean Unknown. Device-loss
recovery is not implemented or qualified.

Child normally expires at 24s, with a 25s independent process-exit watchdog that
also bounds stuck startup calls. Driver startup is capped at 10s, each receipt
at 3s, each external capture command at 5s, retirement at 3s then owned-child
terminate/kill escalation. It reaps the old child and closes pipes before a new
epoch, starts unknown with no retained command, and sends a new explicit cue.
Random 128-bit initial epochs plus a distinct second epoch are diagnostic run
IDs, not a persistent production guarantee. Dropping PipeWorkers never joins
possibly stuck I/O; ownership requires retiring those pipes/processes, not
repeatedly constructing workers to bypass backpressure.

### Provenance, replay and executed checks

Consulted authoritative pinned source/rustdoc: winit **0.30.12**
`src/window.rs::pre_present_notify` and existing `examples/window.rs` lifecycle
provenance in [output-spike.md](output-spike.md); wgpu **29.0.4**
`src/api/{queue,surface_texture,render_pass}.rs` (`Queue::submit`, discard on
unpresented texture drop and surface status handling). Lockfile is unchanged.
winit Apache-2.0; wgpu MIT/Apache-2.0. No upstream application code/assets copied,
no new GPUI patterns, and existing supplied-font license notices remain intact.

```sh
export CARGO_TARGET_DIR=/home/user/workspace/repo/target
cargo test --locked --all-targets -j2
cargo clippy --locked --all-targets -j2 -- -D warnings
cargo fmt --all -- --check
cargo build --locked --example native_cues -j2
# Parent's reserved :99 can be used only once merges/native runs are serialized:
DISPLAY=:99 VK_DRIVER_FILES=/dev/null python3 scripts/native-cues.py \
  --backend gl --out .amp/in/artifacts/native-cues
git diff --check
```

Driver uses existing authorized X11 only, never starts a display or sends focus
events. Requires xdotool and ImageMagick `import`/`convert`; keep other windows
away from the child's capture region. Backend is explicit, with no fallback;
do not disable Vulkan when requesting Vulkan. `--binary` overrides target path.
The same audience can run natively on another platform, but this capture driver
is X11-specific, not Windows qualification.

Executed in this worktree on 2026-10-04: all-target tests **79 passed, one ignored
subprocess fixture** (that fixture is executed by three real-child tests), strict
all-target clippy, example build, rustfmt/Cargo fmt and diff checks. Six transport
unit tests exercise truncation/oversize/schema/resource rejection, round trips,
inbound queue expiry and 1000 nonblocking overload attempts. The child fixtures
never emit fake Applied: their compositor callback rejects; model success tests
remain explicitly model tests. Native driver passed twice on dedicated supervised
Xvfb **:101**, 1024×768, no WM/compositor, Mesa22.3.6 GL llvmpipe LLVM15.0.6 CPU
adapter. Shared :99 was not used. Final ignored artifacts:
`.amp/in/artifacts/native-cues-final/` (8 client-only PNGs, receipt/capture
timestamps and checked RGB values in summary.json, startup adapter logs).
Asymmetric red/green, invalid-alpha and extent-failure retention, old sequence,
current duplicate, retired epoch, unconfirmed restart and explicit fresh cue all
passed. These are virtual native capture checks, **not physical scanout or a
performance qualification**. Missing DISPLAY/binary, invalid backend and missing
audience arguments returned nonzero; idle standalone child cleanly expired near
24s. Hard watchdog's stuck-driver path was not fault-injected. No operator/native
focus regression rerun here; parent owns that serialized post-merge check.

Next bounded slice: explicit owned text/font/image wire schema with total budgets,
renderer preparation worker and nonblocking GPU-ready commit. Reuse composition
policies/tests but separate its blocking readback path, then extend this driver
to asymmetric text/image captures and failed-resource retention. Do not wire main
UI or mark complete feature parity from static-color success.

## M0-06c — Owned resource transport continuation

Version 1 remains byte-compatible for colors/receipts/Ready. Version 2 command
header is `SCUE`, u8 version=2, u8 kind=1, reserved u16=0, then u32 body length
(little endian). The first 61 body bytes match v1 command metadata. Background
tag 0 carries opaque RGBA4; tag 1 carries resource ID u128/revision u64, extent
u32/u32 and a u32-length normalized straight-alpha RGBA blob. Text tag 0 means
absent; tag 1 carries font ID/revision, font size u16, length-prefixed UTF-8,
then length-prefixed face-0 font bytes. No paths, mutable handles or hashes of
external files cross this boundary. Trailing bytes and unknown tags fail.

Body declarations outside 67..64MiB+160 fail before payload allocation. Per-field
limits remain 64KiB text, 8MiB font and 64MiB decoded image; aggregate owned
resources must fit 64MiB. `PreparedCue::from_owned` validates image length,
capabilities, font parsing and aggregate bounds, **not glyph/layout/GPU readiness**.
Frame construction and reconstruction are worker-only APIs for resource cues.
V2 receiver-local budget starts before reading length/body, so body transfer,
inbound queue and subsequent preparation delay cannot restart it. No shared-clock
or pipe-before-header deadline guarantee is claimed.

Pipe capacities remain 2 inbound/4 outbound plus executing frames, now each up
to 64MiB+172 wire bytes rather than inline 73 bytes. Thus a single endpoint can retain eight
maximal frames (~512MiB), excluding caller copies, kernel buffers and allocator
overhead. This explicit diagnostic ceiling is **not** a production RSS target.
Use Delivery's one-Cue/one-Safety admission; never use the pipe as a work backlog.
Native readiness and software captures are recorded separately below.

## M0-07d — Native prepared text/image submission

State: **implemented-unqualified**, standalone diagnostic only. The audience now
uses a single preparation worker with one queued frame and one buffered result.
Worker-only reconstruction/font parsing, explicit-font shaping/raster, allocation,
GPU upload and a two-second upload-completion wait precede native admission.
No resource file is opened by the audience. The pipe reader/writer remain separate
bounded workers. Saturated preparation retains one frame and stops pipe intake
until that frame can be enqueued, without changing its receiver timestamp or
consuming a newer ordering identity ahead of earlier preparation. Lane overload
is still rejected by RendererSession in preparation-completion order. No eviction
or unbounded retry backlog. Proper Delivery admission supplies at most
one Cue and one Safety; these are replacement lanes, not implemented mask policy.
Preparation is FIFO, not a preemptible real-time safety path.

Accepted now means GPU-ready resources entered RendererSession, not presentation.
The renderer deadline still uses the original reader timestamp: queue, shaping,
upload and completion-buffer delay are included. Expiry at admission or redraw
rejects TimedOut; malformed/glyph/layout failures reject RenderFailed. GPU upload
failure/timeout or worker disconnect retires the session (output Unknown), never
loops to accumulate more staging uploads. No automatic replay on restart.

At most two ready pending bindings, one applied binding, one buffered completion
and one executing upload are retained. Each background/mask pair is at most
64MiB+16MiB (~400MiB for five), excluding upload staging, driver allocations,
surface buffers and alignment. Native CPU ownership adds one queued resource
frame plus one retained backpressure frame (at most 64MiB+168 owned bytes extra),
one executing reconstruction (temporarily both frame and copied payload),
one completion and two pending/one applied cues to the pipe ceiling above.
Raster output plus inset mask can add 32MiB, font shaping copies/cache are bounded
by the diagnostic input limits but not measured RSS. No persistent cache exists.
These deliberately conservative ceilings require measured production tuning.

Redraw only encodes a pass using existing bindings, Queue::submit, native notify
and present. Applied follows those calls, not GPU completion/physical scanout.
No raster/decode/file/pipe/readback/upload wait occurs in redraw/about_to_wait.
Exact cue/surface extent must match. On resize the old bindings/scene remain
owned but are not sampled into an incompatible extent: new-extent preparation
is required; visible retention during resize is **not qualified**. Surface loss
and driver stalls still require supervision and physical qualification.

See composition-spike.md for policy, provenance and actual native evidence.

### Windows DX12 cue driver run — 2026-10-06 (UTC+7)

`python scripts/native-cues.py --backend dx12 --out .amp\in\artifacts\native-cues-windows`
**PASS** on Windows 11 with the RTX 4060 Laptop (driver 32.0.15.9159, DX12,
default power preference). The cross-platform driver captured the child client
area with Win32 BitBlt. Every receipt-correlated capture matched its expected
RGB: applied red/green, invalid-alpha, render-failure and stale retention, the
asymmetric text/image cue, and the invalid-font, missing-glyph, overflow,
oversize-text and expired cues that all retained the text/image scene. Old-epoch
commands were rejected, the restarted session stayed unconfirmed until its
explicit fresh cue, and consecutive Cue/Safety lanes ended blue. This is native
submission/capture evidence on a real GPU, not physical scanout timing.

## M0-08a — Mask layer and logo slot

State: **implemented-unqualified** (headless and fake-audience tests only; the
operator UI and native capture checks belong to M1-10c). Semantics come from
EW8-OBS-014..020 and live in `src/masks.rs`, which has no GPUI or rendering
types: a cover (None/Black/Logo, last press wins, repeated press turns it off)
plus an independent Clear flag. Black with Logo is unreachable. The renderer
receives only the resulting `Layer` (None, Clear, Black, Logo).

The renderer keeps three independent pieces of state: the applied slide, the
mask layer and a logo prepared in advance. A command's `Payload` is a `Scene`,
a `Logo` or a `Mask(Layer)`.

- Masks travel on the Safety lane. Slides and the logo share the Cue lane, so a
  logo occupies the normal slot like a slide and never takes mask capacity.
- `Delivery` still issues one sequence across both lanes, but `RendererSession`
  orders each lane independently (`consumed` and the applied duplicate stamp
  are per lane). A mask accepted while an earlier slide is still being prepared
  does not make that slide stale. Within a lane, older sequences stay Stale and
  duplicates of pending/applied commands return their original receipt.
- Masks bypass the audience preparation worker: there is nothing to prepare,
  so a mask never waits behind slide upload. Applied for a mask means a frame
  with that layer was submitted. A Logo mask without a logo at the surface
  extent is rejected RenderFailed and the previous layer stays.
- Each prepared slide has a full and a background-only bind group. Black is a
  plain clear pass, Clear samples the background-only group, Logo samples the
  retained logo. A wrong-extent slide under None/Clear keeps the last frame
  rather than sampling an incompatible extent; Black always wins.
- A failed logo keeps the previous logo. The controller re-sends the logo after
  session start and resize; the audience never opens files.
- The supervisor keeps one wanted/in-flight/rejected slot each for mask and
  logo, coalescing rapid toggles to the latest unsent value. It pumps mask
  first, then logo, then cue, and a Logo mask waits while a logo is in flight.
  Masks may be set while the session is still starting. Losing the session
  clears all slots: a fresh session starts unmasked and without a logo.

Wire additions (both receipt and Ready kinds are unchanged):

| Kind | Version | Body bytes | Fields, in order |
| --- | --- | --- | --- |
| 5 MASK | 1 | 30 | epoch u128, sequence u64, lane u8, remaining budget ms u32, layer u8 (0 None, 1 Clear, 2 Black, 3 Logo) |
| 6 LOGO | 2 | as v2 command | the M0-06c owned-resource body, applied to the logo slot |

Unknown layer bytes fail framing. Tests: `masks::tests` (repeated presses,
ordered pairs, triples, unreachable Black+Logo, Live double-click),
`delivery::tests::lanes_are_ordered_independently`,
`audience::tests::mask_overtakes_a_cue_waiting_for_preparation`,
`audience::tests::layers_never_show_text_under_a_mask_or_a_wrong_extent`, and
`tests/output_process.rs` (mask overtakes a cue, Logo mask needs a logo, failed
logo keeps the previous one, lost session forgets masks). Video logo is
deferred to M2-03.

### Windows DX12 mask run — 2026-10-06 (UTC+7)

`python scripts/native-cues.py --backend dx12 --out .amp\in\artifacts\native-cues-windows-masks`
**PASS** on the same RTX 4060 Laptop. After the expired-cue case, MASK frames on
the Safety lane run over the text/image slide: Clear (seq 11) keeps all six
image cells with no white pixels; Black (12) is black; Logo (13) with no logo
sent is RenderFailed and stays black; a duplicate of seq 12 returns Applied
without a redraw; None (14) restores a frame byte-identical to the retained
text/image capture. The operator side is checked by
`scripts/live-output-windows.py`; see [operator shell](operator-shell.md#m1-10c--masks-and-picture-logo).

## Cue preparation off the UI thread (M0-05/M0-06 follow-through)

`preparation::cue::CuePreparer` owns one `sela-prepare-cue` thread. The
operator submits an owned `CueJob` (slide, resolved faces, extent, sizing, the
already-fitted background); fitting, the normalized size cap and
`PreparedCue` assembly run on the worker. The UI thread only looks up faces and
fitted backgrounds (both already produced by their own workers), submits, and
presents landed cues in `Operator::poll_cues`.

- Live lane: ordered FIFO, `LIVE_DEPTH` (4) cues outstanding (queued, running
  or finished-but-unpolled). A fifth is refused with `PrepareError::Busy`
  and the operator shows "Still preparing earlier slides; try again".
- Preview lane: one slot, newest wins (older job cancelled, counted in
  `coalesced`). The worker serves Live before Preview. The operator has no
  preview cue consumer yet; the lane is covered by unit tests.
- Staleness: each submission has a generation; `cancel(lane)` raises the lane
  fence, drops queued jobs, flags the running one and discards any result at
  or below the fence, even if it completes later. The operator cancels on a
  new live item, Live output off/on, a surface change and font re-resolution.
- Failure: a failed or panicking build yields `Failed` for that ticket only;
  the audience keeps its scene and the operator shows
  "Slide could not be prepared: ...".
- Safety lane: Black/Clear/Logo never enter this worker. Masks go straight to
  the output supervisor and the logo uses its own `Preparer` thread, so a heavy
  cue cannot queue ahead of them.
- Memory: at most `LIVE_DEPTH` prepared cues plus one preview exist; the size
  cap is cached per (item, surface, sizing, resolution) on the worker.

### Measurements (2026-10-08, this workstation, debug build)

Workload: 100-slide song, 28 lines per slide, Normalize text size on (each cue
fits all 100 slides). `cargo test --locked --bin sela heavy_cue -- --ignored
--nocapture` times the `go_live()` call on the UI thread, five samples. Each
sample clears only the operator's own size cap; the worker's per-item size-cap
cache stays warm after the first sample, so only the first sample prepares cold
(its fit still runs off the UI thread).

| | UI-thread `go_live()` |
|---|---|
| Before (cue built inline) | 292, 298, 294, 297, 301 ms |
| After (worker) | 89.5, 28.3, 6, 4.8, 4.9 µs (first includes starting the worker) |

Native (`scripts/prep-windows.py`, same song, Go Live then Ctrl+B at once,
2560x1600 audience): release build audience black in 156 ms and the Black
button lit in 172 ms; main window not hung. The debug build lit the button in
about 520 ms because painting 100 slide tiles in an unoptimized build takes
hundreds of ms per frame, unrelated to preparation (audience black still 156 ms).
Test `black_applies_within_the_bound_while_a_heavy_cue_prepares` measured a
Black receipt of about 21 ms with a cue held in preparation.

### Black/Clear/Logo latency fix (fix-foundation-black-latency, 2026-10-13)

Timing breakdown along the safety lane, measured with a temporary
wall-clock trace (removed) in the operator and audience processes. Native run
= `scripts/prep-windows.py`, release binary. The stage figures were measured with
the audience on the 2560x1600 laptop panel before it was known that the later
"DISPLAY1" qualification runs had actually selected DISPLAY6 (see the
correction below).

| Stage (native) | Measured |
|---|---|
| Ctrl+B key to `toggle_mask` in the operator | 20-80 ms (OS input path, not Sela) |
| Operator send -> audience pipe read -> accept | about 1 ms |
| Audience accept -> composite -> present | 2-3 ms |
| Audience present -> operator receipt applied (before) | 12-24 ms (16 ms poll timer rounded to 2 x 15.6 ms ticks) |
| Operator repaint with lit button | 2-3 ms render |
| Harness `BitBlt` of the 2560x1600 audience panel | 109-157 ms per capture, one capture is the whole "observed" figure |

Findings: Sela's own audience path is 3-5 ms; the 250 ms "observed" figure is
dominated by the harness screen capture, and a run that misses the black frame
in its first capture pays a second one (about 140 ms), which is how 313-422 ms
readings occurred. Failed harness runs also left `sela --audience` children
(fullscreen, redrawing at 60 Hz) running, loading the GPUs and slowing the next
capture. Unit fixture (`black_applies_within_...`, 12 test threads): 83-355 ms
across runs (bound 100 ms); trace showed `simulate_keystrokes` 113-154 ms and the
settle poll 60-170 ms, both GPUI draws of the operator in an opt-level 0
build. 12 separate processes running the same test took 30-52 ms, 2 test
threads in one process 62 ms and 12 threads 232 ms, so the cost was
in-process contention of unoptimized dependency code (gpui, cosmic-text),
not the fake child or IPC.

Fixes (all measured): `[profile.dev.package."*"] opt-level = 2` (unit
fixture 175-355 ms -> 13-18 ms at 12 threads; 25 ms standalone -> 9 ms); audience
event loop is woken by the pipe reader and the prepare worker (winit
`EventLoopProxy`) and redraws immediately for an accepted command instead of
waiting for the next 16.7 ms tick; idle frames are no longer redrawn (1 s
heartbeat, resize/occlusion/pending command trigger a redraw); `timeBeginPeriod(1)`
in both processes (`src/timer.rs`); the operator polls on every inbound renderer
frame (`transport::inbound()` signal, armed only by `main`, because the GPUI
test scheduler rejects foreign-thread wakes); `scripts/native_win.py`
`App.close` now kills the whole process tree so failed native runs no longer
leak `sela.exe`.

After: unit fixture Black receipt 13.3, 18.1, 13.3 ms in three consecutive full
`cargo test --locked --all-targets -- --test-threads=12` runs (bound 100 ms
unchanged). Native `prep-windows.py --binary target\release\sela.exe`
(bound 250 ms unchanged): the earlier "DISPLAY1 observed/lit 109/203, 125/172,
141/172 ms" claim was WRONG. Those runs passed `--monitor secondary`, which is
"the first non-primary monitor in winit order"; after DISPLAY5 became primary
that resolved to DISPLAY6 (1920x1080 captures). Only the DISPLAY6 numbers were
valid. Correction below.

### DISPLAY1 qualification (fix-foundation-display1-latency-r4, 2026-10-13)

Cause of the wrong monitor: the script's default `secondary` is Sela's
documented "first non-primary monitor" fallback, not DISPLAY1; it is not a
product bug (a saved name that is gone also falls back to `secondary`, per
VAL-SETTINGS-002 the saved value is never rewritten). The script now defaults to
`--monitor name:\\.\DISPLAY1`, records `requested_monitor` and `audience_monitor`
(device, physical bounds, window rect, DPI, client extent) in `summary.json`
via `native_win.window_monitor`, and FAILS when a `name:` request does not match
the monitor the audience window covers (a request for a missing `DISPLAY9`
fails with "audience is on DISPLAY6 ... requested DISPLAY9").

Release `prep-windows.py` verified on `\\.\DISPLAY1` (bounds -2560,-146 ..
0,1454, 2560x1600 client, 168 DPI): three consecutive runs black observed/lit
203/219, 156/172, 188/204 ms (bound 250 ms unchanged). DISPLAY6 (1920x1080):
62/78 ms. The remaining time is dominated by the harness BitBlt of the full
panel (one 156-203 ms capture is the whole observation), so DISPLAY1 has a thin
margin of 30-95 ms; Sela's own audience path is unchanged at 3-5 ms. Evidence:
`.amp/in/artifacts/prep-d1-a|b|c`, `prep-d6`.

Upstream GPUI paths inspected (zed rev a84689073d29): `crates/gpui_windows/src/
dispatcher.rs` (threadpool timers, `increase_timer_resolution`),
`crates/gpui/src/platform_scheduler.rs` (timer resolution only raised while
blocking), `crates/gpui_windows/src/platform.rs` (`WM_GPUI_TASK_DISPATCHED_ON_
MAIN_THREAD` wake), `crates/gpui/src/platform/test/platform.rs` (Noop text
system; test scheduler panics on foreign-thread activity).

## M3-01/M3-02 — Stage output on the same wire (stage-display, 2026-10-22)

A second renderer session (`sela --stage`, its own supervisor and epoch)
uses this protocol unchanged except for one new version-2 command kind:
**7 STAGE**, the owned-resource command metadata and an opaque color
background followed by a stage panel (flags, face, five bounded UTF-8
fields). It decodes to `Payload::Scene` with `PreparedCue::stage()` set; an
audience renderer rejects it (RenderFailed, scene kept) and a stage renderer
rejects every non-stage scene and logo. Receipts, lanes, ordering, deadlines
and loss handling are those above, per session. Field layout, bounds and the
renderer-drawn clock: [stage-display.md](stage-display.md).

## M2-02/M2-03 — Video cues, transport and reports (video-playback, 2026-10-23)

Additions to the same protocol (receipts, lanes, ordering and loss handling
unchanged; design in [media.md](media.md#video-backgrounds-and-playback-m2-02-m2-03-m2-05-basic)):

| Addition | Version | Body | Meaning |
| --- | --- | --- | --- |
| Background tag 2 | 2 (COMMAND) | content version (u128, u64), aspect u8 (0 Maintain, 1 Stretch, 2 Zoom), repeat u8, clip (start and end in ms as u32, 0 is the end of the file; volume u8 0 to 100; muted u8), u32 length + UTF-8 absolute path (at most 4,096 bytes) | A video background. Both ends refuse a path `media::ffmpeg::input_args` refuses; the renderer decodes it in its own supervised FFmpeg child and accepts the cue only once its first frame is uploaded, so a video that fails to open is RenderFailed and the previous scene stays. |
| Kind 8 MEDIA | 1 | 38 bytes (30 before 2026-12-29): epoch, sequence, lane, budget, action u8 (0 Play, 1 Pause, 2 Restart, 3 Stop, 4 Seek, 5 Level), value u64 (Seek: the place in ms; Level: percent 0 to 100, bit 8 muted; else 0, anything else is refused) | `Payload::Media`: never prepared, applied to the applied scene's video; RenderFailed when no video is applied, or for a Seek in one that repeats or has no known length. `Payload::Level` (action 5) needs no video; the supervisor keeps it in a slot of its own and sends it once the lane is free. Sent on the Safety lane in this revision; since M2-03 (safety-lane) it travels only on the Transport lane (byte 2), see below. |
| Kind 9 STATUS | 1 | 50 bytes: renderer epoch u128, scene content version (u128, u64), state u8 (0 Primed, 1 Playing, 2 Paused, 3 Ended, 4 Failed), presented position ms u32, duration ms u32 (0 unknown), audio u8 (0 none, 1 playing to a device, 2 no device, 3 failed) | Renderer to operator only, never a receipt: offered on a change of state and every 250 ms while playing through `PipeWorkers::offer_status`, a one-slot latest-wins slot the writer drains between queued frames, so reports never take one of the four receipt slots. A wrong epoch is a protocol loss. |

Masks bypass preparation for kind 8 as for kind 5 (`Frame::is_mask` covers
both). A renderer refuses a STATUS frame as a command (protocol loss).
Tests: `transport::tests::{video_backgrounds_round_trip_their_path_aspect_and_repeat,
media_commands_bypass_preparation_and_round_trip,
status_frames_round_trip_and_reject_unknown_states,
a_status_offer_is_written_without_a_receipt_slot_and_latest_wins}`,
`tests/output_process.rs::media_commands_need_a_scene_and_the_status_follows_the_live_scene`,
and the fuzz seeds for the three additions.

## M2-03 — Transport lane (safety-lane, 2026-10-29)

State: **implemented-unqualified** (U/I/fuzz and GPUI fake-renderer tests;
no native run). Before this change MEDIA (kind 8) shared the one-command
Safety lane with MASK (kind 5): a Black/Clear/Logo pressed while a
Play/Pause/Restart was unacknowledged waited one round trip for that receipt
(video-playback review round 1, finding f).

Design: a third lane, `delivery::Lane::Transport`, with its own reserved
slot at both ends. Capacity is one outstanding command per lane (Cue,
Safety, Transport), including sent-but-unacknowledged work; saturation of
one lane returns `Busy` without touching the others, so transport can
neither delay a mask nor take a slide's or a mask's slot. One sequence still
covers all lanes and each lane is ordered on its own (`consumed` and the
applied duplicate stamp are per lane): an older transport command is Stale,
a duplicate of a pending or applied one returns its original receipt, a
foreign epoch is WrongEpoch, exactly as on the other lanes. Receipts,
deadlines and loss handling are unchanged; `Supervisor::mask()` and the
Live pane still show only the renderer-acknowledged layer.

- **Controller** (`output::Supervisor::pump`): a mask no longer waits for a
  transport command in flight and transport no longer waits for a mask in
  flight or wanted; when both are wanted in one pump the mask is sent first.
  Each keeps its one wanted (latest wins) and one in-flight slot.
- **Renderer** (`RendererSession::present`/`pending`): oldest accepted first,
  except that a mask goes ahead of transport commands accepted before it
  (they change only the applied video, never the layer). A transport command
  never passes a slide or logo (a Pause sent for the applied video must not
  reach the next one), and a mask still never passes a slide accepted before
  it, as before. The audience takes the prepared entry for the command
  `pending` names by stamp rather than from the front of its queue.
  Transport frames bypass the preparation worker like masks (`Frame::is_mask`).
- **Lane per kind**: `Lane::carries` and the wire's `lane_of` allow COMMAND
  on Cue (0) or the Safety replacement lane (1), LOGO and STAGE on Cue only,
  MASK on Safety only and MEDIA on Transport (2) only. `Delivery::submit*`
  asserts it; `RendererSession::accept` rejects a mismatch RenderFailed,
  consuming that lane's sequence without touching applied state.

Wire change. The header version bytes are unchanged (MASK/MEDIA stay
version 1, 30 bytes); this is a protocol revision of the lane byte, and both
ends must build from the same Sela revision (the operator spawns its own
`sela --audience`/`--stage` binary). The receiver refuses, before anything
is admitted:

| Kind | Allowed lane bytes | Refused |
| --- | --- | --- |
| 1 COMMAND | 0 Cue, 1 Safety | 2 and every unknown byte |
| 5 MASK | 1 Safety | 0, 2, unknown |
| 6 LOGO, 7 STAGE | 0 Cue | 1, 2, unknown |
| 8 MEDIA | 2 Transport | **1 (the previous revision's Safety byte)**, 0, unknown |

`Frame::command_lane`/`into_command` return `InvalidData` for a refused
pair; the audience checks the lane in `forward_preparation`, so an old or
invalid lane byte retires the controller pipe (protocol loss; the operator
then sees missing receipts and reports output unknown) instead of being
admitted on the wrong lane. `Frame::command` refuses to encode a pair the
receiver would refuse. The stage renderer keeps refusing what it refused
before: non-stage scenes and logos at preparation, transport with no video
applied (RenderFailed).

Memory: at most three commands are pending per renderer session (one per
lane) instead of two; a transport and a mask entry carry no composition.

Tests: `delivery::tests::{a_mask_is_sent_and_applied_while_a_transport_command_awaits_its_receipt,
each_of_the_three_lanes_has_one_slot_that_a_flood_on_the_others_never_takes,
a_mask_goes_ahead_of_transport_but_transport_never_passes_a_slide,
the_transport_lane_is_ordered_on_its_own, a_lane_only_carries_its_own_payloads,
a_slide_cannot_be_submitted_on_the_transport_lane}`,
`transport::tests::each_kind_travels_only_on_its_lanes_and_old_or_unknown_lane_bytes_fail`,
`audience::tests::transport_bypasses_preparation_on_its_own_lane_and_a_wrong_lane_is_a_loss`,
`tests/output_process.rs::a_mask_is_applied_while_a_transport_command_awaits_its_receipt`
(fake renderer mode `hold-media`), GPUI
`tests::safety_lane::black_during_a_held_pause_is_lit_on_its_own_receipt`
(fake renderer mode `hold-media:<ms>`), and the fuzz check that every decoded
command sits on a lane its payload may use. Native: `scripts/video-windows.py`
gains a Black-during-Pause step (not run here).

## Alerts lane (M3-04)

Public alerts (`src/alerts.rs`) are drawn over the scene and must delay neither a
slide nor a mask, so they have a fourth lane, `Lane::Alerts`, with one
outstanding command of its own like the others.

| Kind | Lane | Content |
| --- | --- | --- |
| 10 ALERTS (version 2) | 3 Alerts only | The whole wanted list: revision, surface size, look, up to 8 nursery calls and 8 messages, Hide, and one jump with its turn. A message carries its style, display method, count and up to 4 timers. A font other than the bundled one travels once per list, at most 16 MiB together |
| 11 ALERT REPORT | renderer to operator | The list's revision, the running message, finished passes per message, ended calls |

- **The renderer owns time.** `alerts::Player` counts passes and call lifetimes
  there, so a finite alert ends on time while the operator hangs. Time stands
  still under Black, because nobody can see the alert.
- **Lists, not changes.** The operator sends all it wants and the newest list
  replaces one still waiting. Progress is kept by id, and ids are not reused in a
  session: sending a list again neither restarts an alert nor revives an ended
  one. A new renderer starts with none.
- **Order.** A mask goes ahead of alerts accepted before it, like it does for
  transport.
- **Preparation.** The `audience-alerts` thread draws the texts and uploads them;
  unchanged texts are reused. Each frame then writes at most 2 KiB of positions.
  Only a moving message asks for a frame every time.
- **Display methods.** Scrolling crosses the screen once per count. Static breaks
  the text into lines, makes it smaller until it takes at most half the height,
  and shows it for 10 seconds per count. Scroll when needed is static while the
  line fits the screen. A message without an end takes turns with the others and
  stays until it is removed.
- **Timers.** The operator sends what a timer counts to, never its text, so clocks
  go on while the operator hangs. The alert worker sleeps until a text changes,
  draws it again and hands it over; a frame reads no clock. A countdown to a time
  of day follows the wall clock. A countdown of a given length uses monotonic time
  from when the message was put up, and sending the list again does not start it
  over. A countdown to a service carries that service's start and end, chosen when
  the message is put up. Black does not stop any of them. A message that waits for
  a timer ends with it for good, also when the clock is set back.
- **Refusals.** A stage renderer has no alert worker and refuses every list. A list
  for another surface size is refused and the alerts before it stay.
- Reports are best effort, in a slot of their own beside the video status, so
  neither replaces the other.

Tests: `alerts::tests`, `delivery::tests`, `transport::tests`, `audience::tests`,
both state fuzzers, `tests/output_process.rs`, GPUI `tests::alerts`, and
`scripts/alerts-x11.py`, which stops the operator with SIGSTOP.

## Transitions (M0-07e)

How one picture becomes the next is decided in the renderer (`src/transition.rs`,
`src/audience/change.rs`), so no cue, mask or acknowledgment waits for it.

| Kind | Lane | Content |
| --- | --- | --- |
| 12 TRANSITIONS (version 1) | 2 Transport only | Stamp, lane, budget, then the rows Slide, Black, Clear and Logo with 6 bytes each: kind, direction, flags (Fade In, Fade Out, Lock), ease 0 to 100, duration in ms as u16, at most 5,000. Anything else is refused |

- **When it is sent.** The rows go out when loaded settings or OK change them, when a
  profile with other rows is opened, and with a new Live session unless they are the
  default, which a renderer starts with. They count from the next change on. The
  supervisor keeps the newest in a slot of its own, like the volume.
- **Applied on the first frame.** The new picture is acknowledged with the first frame
  that shows it move. The way there is drawn by the frames after it, and a failed
  preparation starts none.
- **Interrupted.** A change that comes before the last one is over starts from the
  picture that was on the output, which is kept in a texture of the output's size. There
  is at most one set of these textures. After a change of the output's size the next
  picture cuts, because the old one was made for another size.
- **Lock.** With the same background on both sides only the words move, if Lock is on
  or the kind is Blend. A video behind them plays on.
- **What takes none.** A slide sent under Black or Logo, another slide with the same
  background under Clear, the same slide sent again, and the clock of the stage. The
  same slide with another theme or arrangement is another picture. The stage always cuts.
- **Videos.** A replaced video goes silent at once and plays on while it is seen. Sent
  again meanwhile, it starts from the beginning with a decoder of its own. Its decoder
  ends with the transition's time, also while the window cannot be drawn.

Tests: `transition::tests`, `audience::change::tests`, the GPU comparisons with the rule in
`audience::compositor`, `transport::tests`, GPUI `tests::transitions` and
`tests::profiles::the_output_learns_the_transitions_of_the_new_profile`, and
`scripts/transitions-x11.py`, which reads the audience's own pixels.

## In front or aside (M1-03c)

| Kind | Lane | Content |
| --- | --- | --- |
| 13 FRONT (version 1), both ways | none | Epoch, then 1 for in front of the operator window or 0 for aside. Anything else is refused |
| 14 MARGINS (version 1), operator to renderer | none | Epoch, then left, top, right and bottom in pixels, 16 bits each. One over 2000 is refused |

- The renderer sends it after Ready when it shares the operator's monitor, and only then. That
  is how the operator knows.
- The operator sends at most one and waits for the same frame back. It is no command: it has no
  stamp, and neither a slide in preparation nor an unanswered mask holds it back.
- No answer within the acknowledgment time ends the session and the process with it, so a
  renderer that hangs cannot keep the operator's screen.
- A renderer that shares the monitor exits when its controller is gone, whatever
  `retain_on_disconnect` says.
