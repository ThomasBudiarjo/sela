# M1-02a provisional operator shell

Implemented-unqualified on local main `115f545`, with the owner's approved
early-UI sequencing exception. This is an original empty GPUI operator workspace,
not song editing, storage, an audience renderer or EasyWorship parity.

Schedule / Preview / Live occupy the upper row at provisional 24/38/38 percent;
Resources spans the bottom. Five resource tabs change the truthful empty-library
label, retaining the selected tab through collapse and reset. Collections had
no stored entries (built in Songs since M1-04, [storage](storage.md#song-collections-schema-10-m1-04)). Go Live, Black, Clear and Logo are disabled text with **no
handlers**; Live says Output not connected. Quit is clickable and uses the existing
semantic `Quit` action / Sela key context / Ctrl+Q. No other shortcuts were invented.

Two six-pixel column splitters and a six-pixel row splitter use typed GPUI drag
events and an Empty ghost, capturing the original mouse-down position rather than
the post-threshold constructor offset. Release anywhere in the window clears the
owned marker; a retained activation subscription cancels it on deactivation.
Drags do not focus another control. Geometry is recalculated from viewport bounds
on render; resizing retains proportions, with 150px upper pane minima and 140px
upper/resources area minima. Subminimum viewports use nonnegative equal-share
fallback minima. Resources collapse/restore and Reset layout support click and keyboard;
reset restores provisional ratios and expands Resources. Layout persistence landed
later (`layout-persistence`, `src/pane_layout.rs`): splitters, Resources collapsed
and the window placement live in `settings.txt`. A saved window reopens on the
monitor whose work area holds most of it, passed to GPUI as `display_id`, because
without it GPUI opens on the primary monitor and replaces bounds that are not on
it. A window on no connected monitor is centred on the primary. Any malformed or
out-of-range layout value, including an `i32::MIN`/`i32::MAX` origin, drops the
whole layout to the default. Alternative layout modes, installed-reference
focus/traversal and mixed-DPI qualification remain parent M1-02 acceptance, not
silently dropped functionality.

## Provenance and unknowns

Historical official v7 Quick Start (2023):
<https://support.easyworship.com/support/solutions/articles/24000020385-quick-start-guide>
supports the pane families, bottom Resources, five tabs and alternative views.
Exact 8.0.49 geometry, control positioning and focus behavior are unknown.
The owner rejected further Painter use. Its early images are not the UI
specification or parity evidence. No proprietary assets or invented import/help/
menu controls were copied.

Reviewed pinned Zed `a84689073d296dfd39987bc7dd478e43ef76d83a`:
`crates/gpui/src/elements/div.rs` (on_drag, on_drag_move, mouse capture),
`crates/gpui/src/app/context.rs` (observe_window_activation/bounds),
`crates/gpui/src/window.rs` (viewport bounds),
`crates/gpui/src/app/test_context.rs` (mouse, resize, debug selectors),
`crates/gpui/examples/tab_stop.rs` (focus/key-context patterns).
GPUI has no resizable wrapper. Only Apache-2.0 framework APIs are used;
no GPL Zed application UI components, assets or code were copied.

## Reproduction and executed checks

From this worktree, using the shared target directory:

```sh
export CARGO_TARGET_DIR=/home/user/workspace/repo/target
cargo test --locked --all-targets -j 4
cargo build --locked --bin sela -j 4
cargo clippy --locked --all-targets -j 4 -- -D warnings
cargo fmt --all -- --check
uvx ruff check scripts/operator-shell.py
DISPLAY=:99 VK_DRIVER_FILES=/dev/null python3 scripts/operator-shell.py
DISPLAY=:99 VK_DRIVER_FILES=/dev/null scripts/native-smoke.sh "$CARGO_TARGET_DIR/debug/sela"
git diff --check
```

29 tests pass: 18 library, **five actual operator tests** (three existing Quit/
focus/context tests and two substantive shell interaction tests), five composition,
one output diagnostic. Shell tests cover all tabs, collapse/restore, reset, both
sizes, bounds, all three drags beyond viewport, release, cross-axis isolation,
retained focus and subminimum geometry. Simulated input is not native evidence.

Native driver uses existing :99 Xvfb/Openbox/xcompmgr, Debian12 x64 software GL
llvmpipe, debug build. Requires xdotool, xwininfo (`x11-utils` installed in this
orb), ImageMagick import/convert. PID-scoped discovery and verified focus precede
input; bounded subprocess waits, owned process reaping and temporary runtime/root
captures avoid touching other windows or stopping shared services. xwininfo client
coordinates correct xdotool's decoration offset before root crop/input. Script
exit verifies Ctrl+Q, while native-smoke also checks 720x440, unbound input and WM
close. Script sends controls; visual inspection plus GPUI tests verify their state,
not an accessibility-tree or physical-display assertion.

Inspected corrected client crops, all in `.amp/in/artifacts/operator-shell/`:
`normal.png` (1280x800), `compact.png` (720x440), `scriptures.png`
(selected tab and label), `collapsed.png` (restore control, no library),
`drag-minimum.png` (Schedule minimum, no pane overlap). All have readable chrome,
dark canvases, explicit development/output limitations and no clipped controls.
Initial captures exposed decoration-offset targeting and shared typed-listener
cross-axis movement; corrected both and added an isolation regression assertion.

Not executed/claimed: Windows/native GPU/physical output, screen-reader/traversal,
mixed DPI, installed EasyWorship, persistence, other modes or measured performance.
Software Vulkan black captures remain a known environment limitation; explicit
GL is diagnostic only. Next: integrator merges this local ticket, reruns combined
checks and retains parent qualification/persistence/mode items open.

## M1-02b: contemporary light chrome

The owner's target is EasyWorship layout with a clean Codex/T3code/Notion/Zed
visual finish, not the original dated desktop skin. This styling slice preserves
all pane extents, control regions, minimum sizes and interaction handlers. Sela's
own neutral palette, 13px UI text, restrained weight hierarchy, 1px visible
splitters (unchanged 6px hit region), subtle hover/pressed buttons, underlined
active resource tab and centered empty states are implemented directly in GPUI.
Preview/Live retain charcoal canvases; unavailable live controls remain inert.
Existing DejaVu font dependency is retained, not a copied Zed font asset.

Inspected current Zed HEAD (same pinned `a84689073d296dfd39987bc7dd478e43ef76d83a`):
`assets/themes/one/one.json`, `assets/settings/default.json`,
`crates/ui/src/styles/typography.rs`, `crates/ui/src/components/tab.rs`,
`crates/ui/src/components/button/button_like.rs` for design observations.
Zed defaults to One Light, compact sans typography, flat adjacent surfaces and
subtle neutral button feedback. GPL application components/theme files are not
copied/imported; original styles use Apache GPUI `Styled`/`InteractiveElement`
from `crates/gpui/src/styled.rs` and `crates/gpui/src/elements/div.rs`.
Codex/T3code/Notion are user-provided aesthetic references, not code dependencies.

Merged-tree checks: 40 all-target tests, strict Clippy, fmt, native driver and
native-smoke pass. Parent inspected normal, compact, selected Scriptures,
collapsed, minimum drag and new `hover-reset.png` captures. At 720×440 Preview
text is centered at y≈168 within its y72–264 canvas; Live centers higher because
its bottom controls consume 32px. No extra geometry correction is required.
Before-style capture is retained for comparison; this is a first styling slice,
not a finished product UI or owner approval of the design.

## M1-03a: bounded shell keyboard access

Implemented-unqualified on `ticket/m1-03-focus`, based on local main `c937670`.
Tab / Shift+Tab traverse Reset layout, Quit, Collapse/Restore resources, then
Songs / Scriptures / Media / Presentations / Themes, wrapping in either direction.
Traversal does **not** select a tab. Enter / Space activate only the focused
control. Click focuses and activates once. Focus has a pale blue background;
selected resource tabs retain their separate underline. Root Ctrl+Q still routes
from child contexts. No Go Live, safety, slide navigation or search bindings exist.
Disabled Live labels have no focus handle or action handler.

These keys/order/wrapping are reversible **Sela accessibility policy**, not
observed EasyWorship 8.0.49 behavior. Layout 1:1 remains the target; no Painter,
new control placement, domain behavior or output connection is introduced.
Retained handles and GPUI's rendered tab-stop tree exclude hidden resource tabs.
Collapse clicks focus the surviving collapse control; reset focuses its own
surviving control and expands Resources without changing selected tab. Splitter
mouse down suppresses GPUI's default ancestor refocus, retaining the current
root or child focus while preserving geometry and drag/release handling.

Reviewed current upstream HEAD via `git ls-remote` (same pinned
`a84689073d296dfd39987bc7dd478e43ef76d83a`): Apache-2.0
`crates/gpui/examples/tab_stop.rs`, `crates/gpui/src/window.rs`
(`FocusHandle::tab_index/tab_stop`, containment, rendered-tree focus_next/prev),
`crates/gpui/src/elements/div.rs` (track_focus, focus style, default mouse focus
and synthesized keyboard clicks), and `crates/gpui/src/interactive.rs`
(`ClickEvent`). Original implementation uses semantic actions in `Sela` and
`SelaControl` contexts. Keyboard click synthesis is explicitly rejected by the
click callback so an unbound key cannot bypass action policy or double-activate.
No GPL application UI was copied.

Executed reproduction commands above: **42 all-target tests pass**, including
seven actual operator-tree tests. New tests assert forward/backward wrapping,
focused Enter/Space including Quit, hidden-tab removal, safe collapse/reset,
unfocused/unbound rejection, unchanged selection/ratios on irrelevant keys,
root Quit from children, inert Live labels and exact focus retained after drags.
Native driver additionally asserts pixel colors at focus/selection locations
in fixed 1280×800 captures, PID focus, size, survival and exit; these are bounded
rendered-state assertions, not an accessibility-tree or physical-device test.

Inspected `focus-scriptures-unselected.png` (Songs underline/empty label while
Scriptures has focus), `focus-media-selected.png` (Media focus and underline),
`keyboard-collapsed.png` (focused Restore, no tabs), and `keyboard-reset.png`
(focused Reset, Resources restored, Media selection retained), under
`.amp/in/artifacts/operator-shell/`. Native Enter collapse stayed collapsed,
demonstrating no synthesized second activation on key release. Native-smoke
also passes Ctrl+Q and WM-close clean termination. Shared X11 services unchanged.

Open qualifications: installed reference observation, Windows/UIA/Narrator,
physical GPU/display, mixed DPI, screen readers and performance. Text inputs,
modals, multi-selection and actual navigation/live commands are not implemented
in this shell; qualify their ownership with their future controls, not here.

## M1-02c — Reference-directed toolbar correction

Implemented-unqualified, local base `231fffb`, branch `ticket/m1-ui-reference`.
No Painter. Personally fetched and inspected the official marketing interface
image linked in the reference ledger. One toolbar: **New, Open, Save, Web,
Remote** left; **Go Live, Alerts, Logo, Black, Clear, Live** right, above Live.
There is no separate menu row in that image. Its build is not proven 8.0.49.
Only New is supported in this operator toolbar; other labels are disabled,
not focusable and have no handlers. Offline/output-unavailable status is explicit.
The diagnostic color renderer is not connected. Bottom Live buttons are removed.

New opens a small original menu with a real New Song item. Songs has a real
bottom-left + New Song launcher. Both open a blank draft; the companion M1-05d
slice supplies the corrected editor. Reset/Quit remain accessible in Resources
chrome, with existing semantic shortcuts and bounded splitters preserved.
New joins the existing keyboard traversal after the prior nine controls; its
menu item follows it only when rendered. Activation returns operator focus to
the surviving New button before removing the menu, so later Ctrl+Q routes.
The menu overlays rather than reflows Schedule/Preview/Live/Resources.
These menu/focus/compact policies are provisional, not installed observations.

Upstream checked before implementation: current HEAD and pinned dependency both
`a84689073d296dfd39987bc7dd478e43ef76d83a`, confirmed with `git ls-remote`.
Personally inspected Apache-2.0 `crates/gpui/examples/tab_stop.rs`,
`crates/gpui/src/elements/div.rs`, `crates/gpui/src/window.rs`,
`crates/gpui/src/tab_stop.rs` and `crates/gpui/LICENSE-APACHE`. Original GPUI
Div/control/focus implementation; no GPL application UI, assets or code copied.

- [x] Correct action groups/order; remove bottom Live controls; honest disabled state.
- [x] Real New menu and Songs +; preserve splitters/collapse/reset/Quit.
- [x] Actual-tree keyboard/menu/no-reflow tests and inert output assertions.
- [x] Updated native coordinates without dropping focus/selection pixel assertions;
  both launch routes and independent editor dirty-close guarantee replayed.
- [x] Inspect actual normal/New menu/compact/keyboard/drag captures.
- [ ] Installed 8.0.49, Windows/accessibility/DPI, physical output and performance.

Combined checks with M1-05d: `CARGO_TARGET_DIR=/home/user/workspace/repo/target
cargo test --locked --all-targets -j4`: **96 passed, 1 ignored child fixture**
(fixture is invoked by three process tests); both new test names observed.
Strict all-target Clippy, fmt check, Ruff for both native drivers and diff check
passed. Build immediately before serial `DISPLAY=:99 VK_DRIVER_FILES=/dev/null
CARGO_TARGET_DIR=/home/user/workspace/repo/target python3 scripts/operator-shell.py`
passed, as did song-library driver and native-smoke against the same binary.
Existing shared X11 services untouched. Retained actual ignored evidence:
`.amp/in/artifacts/operator-shell/{normal,new-menu,compact,keyboard-collapsed,
keyboard-reset,drag-minimum,editor-close-guard}.png`. Initial driver detected focus
on the removed menu item; repaired the implementation, not the exit assertion.

## M1-10b — Operator live output, Go Live and acknowledged Live

Implemented-unqualified on local `main`. Supersedes the inert Go Live / Live
statements in the M1-02 sections above. The operator now drives the real
`sela --audience` renderer (M1-10a). Owner's request to integrate the UI with the
engine is the sequencing approval; M1-03, M1-09 and M0-08 remain open.

- **Live ○ Off / ● On** (toolbar, rightmost) starts or ends one audience child
  through `output::Supervisor` with a fresh epoch. `SELA_AUDIENCE_MONITOR`
  chooses `secondary` (default), a monitor index or `window`;
  `SELA_AUDIENCE_BACKEND` overrides the graphics backend. Off ends the child. A
  new session never replays earlier intent: Go Live must be repeated.
- **Songs** lists the library catalog, loaded by the storage worker and refreshed
  when the window is activated. Clicking or Enter/Space on a song previews it.
  `sela --operator-library PATH` opens the operator on a chosen library.
- **Preview** shows one slide per song section (trimmed lyrics, label below);
  since M1-06c, per occurrence of the song's first arrangement if it has one.
  Selecting a slide never touches the audience. Double-click sends it to output,
  per the historical v7 Quick Start (SRC-02, documented-only for 8.0.49).
- **Go Live** sends the selected Preview slide. **‹ Previous / Next ›** step the
  Live item and stop at its first/last slide (Sela policy, unobserved).
- **Live** shows only what the renderer acknowledged as Applied: a red border on
  the confirmed slide. "On screen: Song · Section" and a cue still in flight
  are only read out by screen readers (M1-02e). At most one cue is in flight and
  the latest wanted cue replaces any older unsent one, so rapid input cannot apply an older slide
  last. A rejected cue shows "Last cue not shown: …" and keeps the prior Live
  state; a lost renderer shows "output state unknown". A settled surface change
  resends the current slide at the new extent.
- Slide cues are white centered DejaVu Sans on black (provisional until a theme
  ticket). Size is fitted from the font's glyph advances, 5% margin, within the
  renderer's text limits (96px, raised to 288px in M1-06c; 32 lines, 4096 bytes,
  4096px text area). Missing
  glyphs or oversize text fail before delivery and leave Live unchanged.
- Tab order: the ten existing controls, then Live output, Go Live, Previous,
  Next, song rows and preview slides. Sela accessibility policy, not observed.

Not implemented: schedule items, Black/Clear/Logo and Page Down (added in
M1-10c below), Alerts, themes, arrangements on output, slide-level arrow keys, auto-follow,
combined/contiguous modes and multi-output targeting.

Cue construction runs on the UI thread. Measured `slides::cue` for a two-line
slide at 2560x1600, 200 runs, dev profile: p50 0.10 ms, p95 0.11 ms, max 0.79 ms.
Each cue carries the 760 KB (759,720-byte) bundled font over the pipe; visible latency below is
an upper bound at capture granularity, not scanout timing.

### Windows native evidence — 2026-10-06 (UTC+7)

`cargo build --locked && cargo build --locked --example seed_library`, then
`python scripts/live-output-windows.py` (keyboard only, operator foreground
asserted before every key without re-activating it). PASS three times on the
laptop panel (`secondary`, 2560x1600 @168 DPI, DX12, RTX 4060 Laptop): no audience
before Live on; child window covers the monitor without taking focus; empty first
frame; Go Live, Next, Next, Previous changed the captured output (observed
171–188 ms after the key); Next at the end changed nothing; Previous restored the
second slide exactly; Live off and Ctrl+Q ended the child; second session empty.
Evidence: `.amp\in\artifacts\live-output-windows{,-r1,-r2}\`. The first run caught a
real renderer rejection (fitted 256px exceeded the 96px limit): Live showed "Last
cue not shown" and "nothing confirmed" while the audience stayed black. That fix
added `audience::tests::operator_slide_cues_fit_the_audience_text_preparer`.

Open: installed 8.0.49 observation (W02/W03), audience monitor hotplug, primary-
monitor output, Linux/macOS native runs, mask states and measured Go Live latency.

## M1-10c — Masks and picture logo

Implemented-unqualified on local `main`, on top of M0-08a (mask layer and logo
slot in [delivery](delivery.md#m0-08a--mask-layer-and-logo-slot)). Behavior
follows EW8-OBS-014–019; cases listed in EW8-OBS-020 are marked provisional.

- **Logo / Black / Clear** in the toolbar toggle the operator's mask intent
  (`src/masks.rs`): Black and Logo replace each other, Clear stacks with either,
  a second press turns a mask off. The button shows what the renderer
  acknowledged, not the click: plain when off, amber outline while the change
  is in flight (or armed with Live output off), pale red fill with red text once
  the audience confirmed it. Logo is greyed out until a logo is set. Live output off keeps the intent and the lit-but-armed state;
  Live output on sends it again in the new session (EW8-OBS-017).
- **Keys**: Ctrl+B, Ctrl+L, Ctrl+C toggle Black, Logo, Clear and Page Down is
  Go Live (EW8-OBS-018). They are GPUI actions bound in the
  `SelaShow && !SelaTextInput` context, so they do nothing while a search or
  editor text field has focus. That text-field rule is Sela policy; EasyWorship
  focus contexts are still open (W04). While a song editor's close prompt is
  open, the operator window takes no input at all: a backdrop holds back the
  pointer and a keystroke interceptor drops every key, so no click, show key,
  Live pane key or menu can change the audience (`EditorPromptOpen`,
  VAL-FOCUS-001; fix-sunday-focus-modality, SC-SONG-01). Unobserved in
  EasyWorship: whether a click on the main window brings such a prompt
  forward; Sela does not.
- **Live pane**: under a mask it shows "Mask: Black" and reads out "Under mask: Song ·
  Section"; in flight "Sending mask: …"; with Live output off "Mask armed: … ·
  shown when Live output is on"; a renderer refusal "Mask … not shown: …".
  Masks persist across Go Live, Preview double-click and ‹ › (EW8-OBS-016).
- **Live slides**: single-click applies the clicked slide (EW8-OBS-014).
  Double-click also clears the mask once that slide's cue has left the slot
  (EW8-OBS-016 for a single mask). One double-click clears Black+Clear or
  Logo+Clear, and a single click keeps the mask (EW8-OBS-079). A click also
  ends a Go Live that is still loading or being checked (EW8-OBS-066b).
- **Media → Images** lists PNG/JPEG files in the profile's
  `Resources/Images/` folder (next to the library). **Import image…** opens the
  native file picker for one or more files (docs/media.md); each copy is written under a free name ("Logo (2).png").
  Selecting an image and **Use As Logo Background**, also in the right-click menu, stores its name in `Resources/Images/logo.txt`. Listing,
  copying, hashing and reading run on a bounded image worker, never on the UI
  thread; images are capped at 8 MiB and 4096 files.
- **Logo on output**: the operator prepares the logo for the current surface
  extent with the existing off-thread `Preparer` (5 s budget) and hands it to
  the supervisor, again after a new session or a resize. Until the logo for this
  surface is with the renderer, a Logo intent is sent as Black so slide text
  never shows in between; Live shows "Preparing logo · covering with Black".
  Without a logo, Logo refuses with "No logo set · Media → select an image →
  Use As Logo Background". A failed logo keeps the previous one.
- Tab order adds Logo, Black, Clear after Next, and Import image… / Use As Logo
  Background after them while Media is shown; image rows follow the slides.
  M1-06c adds "Normalize text size across slides" after them while Songs is
  shown (see [arrangement](arrangement.md#m1-06c--better-slide-output)).

The logo fills the output (EW8-OBS-019). One of another shape is scaled evenly
and loses its edges, like a new background image (Zoom, the owner's default).
Whether EasyWorship crops or stretches it is not observed (PP-MASK-09). Video
logos are deferred to M2-03. Image items as live items (where Clear does nothing, EW8-OBS-019) are not implemented.

### Windows native evidence — 2026-10-06 (UTC+7)

`python scripts/live-output-windows.py` (extended for masks) PASS three times on
the laptop panel (`secondary`, 2560x1600, DX12, RTX 4060 Laptop). After Go Live,
Next and Previous, from the unmasked slide: Ctrl+B is black, Ctrl+C removes the
text, Ctrl+L shows the seeded logo color at the center with no text, and each
second press restores the identical slide frame; the matching toolbar button is
lit only after the audience changed. Logo left on survives Live off/on and comes
back lit in the new session without replaying a slide. Each change was observed
171–188 ms after the key (16 ms capture polling; an upper bound, not scanout).
Evidence: `.amp\in\artifacts\live-output-windows-masks{,-r1,-r2}\`.
`scripts/native-cues.py` adds renderer-level mask frames, including Clear over an
image background (see delivery).

Unmask barrier: every explicit operator cue request (click, step, Go Live,
Normalize) gets a unique, monotonic submission id (`request_generation`; never
reused, also across output sessions, and independent of the reusable
`ContentVersion`). The id travels with the cue into the supervisor
(`Supervisor::present_submission`), which records it against the wire stamp and
keeps a `Submissions` ledger of the wanted and in-flight id and the newest
Applied and failed ids. A Live double-click under a mask arms an `UnmaskIntent`
for exactly that id. The mask lifts only when the ledger shows a successful
Applied receipt carrying that id; a confirmation of the same slide that predates
the double-click carries an older id and never counts, and neither does a
receipt for another id or any RenderFailed/Stale/Rejected receipt. Queue
acceptance alone never lifts it. Any newer explicit request, mask toggle, item
change or output toggle cancels the intent at any stage — in preparation,
queued with the supervisor, or awaiting the receipt — so an older cue (for
example a delayed B) may still complete under the mask but never lifts it, and
neither does its late Applied receipt. Internal retries of the same request
(font/image deferral, surface/font refresh) re-use its id, and re-presenting an
id forgets a receipt already recorded for it (an earlier presentation of the
same request that is still in flight may still settle the intent, and it shows
the same slide). A failed receipt keeps the mask over the
retained scene and kills the intent; a repeated double-click is a new request
and unmasks on success. `src/masks/model.rs` drives the production `Masks`,
`UnmaskIntent` and `Submissions` types through random (60 000 sequences) and
exhaustive (all sequences up to four steps) interleavings of clicks, steps, Go
Live, mask toggles, output toggles, refreshes, deferral, preparation
outcomes and renderer receipts, asserting that masks only lift on a toggle or
on the Applied receipt of the latest explicit request and that the audience
then shows that request; a version-matched control proves the model catches
the old bug. Dependency retries of the same
request (fonts, background decode) and surface/font refreshes rebuild the
newest request with its own slide and generation (`refresh_live_request`), so
a refresh can never rebind the intent to the previous slide. If the first
click already settled as a substitute, the second click finds a non-clean
presentation and leaves the mask on. Preparation failure, refusal (`Busy`,
`Disconnected`, not connected) or cancellation also keep the mask and its
indicator on and report in the Live status. Deferred cues carry the live item
version, output session and generation; a retry sends only if it is still the
newest request for that item and session, and `cancel_cues` clears it.
Tests: `live_double_click_under_black_never_reveals_the_previous_slide`,
`failed_live_double_click_keeps_the_mask_and_reports`,
`double_click_after_the_first_cue_was_substituted_keeps_the_mask`,
`newer_deferred_request_cancels_the_double_click_unmask`,
`same_request_retry_keeps_the_double_click_unmask`,
`deferred_cue_dies_with_a_newer_request_or_a_new_session`,
`surface_refresh_keeps_the_masked_deferred_request`,
`font_refresh_keeps_the_masked_deferred_request`,
`newer_request_cancels_the_unmask_before_the_receipt`,
`render_failed_double_click_keeps_the_mask_and_the_old_scene`,
`double_click_a_while_b_is_in_flight_never_exposes_b_or_the_stale_a`,
`same_version_render_failed_retry_never_unmasks`, and the `masks::model`
property tests.

GPUI tests: `show_keys_toggle_masks_with_acknowledged_indicators`,
`live_slide_clicks_apply_and_double_click_unmasks`,
`show_keys_stay_out_of_text_fields`, `media_logo_is_imported_persisted_and_shown`
and `images::tests`. The native file picker itself was not driven by the native
script (the logo is seeded into the profile); it is covered by the GPUI test
through the simulated path prompt.

Open: installed observation of the cases in EW8-OBS-020, W04 focus contexts,
logo fit, Linux/macOS native runs, UIA names for the mask buttons and the
image context menu, and physical scanout timing.

## M1-09a — Basic schedule

Implemented-unqualified on local `main`. Phase 4 of the approved 2026-10-06
spec; a first slice of [M1-09](backlog.md#m1-09--schedule-editing-and-versioned-content-snapshots).
The framework-free model is `src/schedule.rs`; saving and opening use the
existing schedule tables through the storage worker, never the UI thread.
Since the schedule-files change (owner decision 2026-10-13) the user-facing
document is a `.selaschedule` file, described below; the DB schedule tables are
no longer written by the operator.

- **Items are pinned song revisions.** Add to Schedule (Songs footer) or a
  drag from Songs adds the song revision the library shows now. Editing the song
  later does not change the item; reopening a saved schedule resolves the saved
  revisions, not today's library. The same song can appear more than once.
  Up to 32 items (the storage limit); a full schedule says so and adds nothing.
- **Schedule pane**: header "Schedule · file name" (or "Schedule" when untitled)
  and "Unsaved" while it differs from what was last saved or opened. Rows show
  a number and the song title. Selecting a row previews its slides; Page Down
  (Go Live) sends the preview slide as before, then selects the next item
  (EW8-OBS-082). Options › Advanced › "Advance Schedule after Go Live is
  pressed" turns that off (`advance_schedule=0`): the Schedule and Preview then
  stay on the item that went live. A selection of several items is left alone. A double-click on a row is Go Live. Down/Up select the next/previous
  item and stop at the ends.
- **Reorder and remove**: drag a row onto another row to move it there, footer
  **Up / Down** buttons, or right-click → Remove From Schedule. The footer
  **Remove** and the menu ask first ("Remove “title” from the schedule?"), with
  focus on Keep. Ctrl+Delete removes the selected item without asking. A song
  dropped on a row is inserted before it; dropped on the empty list area it is
  appended. Releasing a drag outside the pane does nothing.
- **Live identity**: each item has a session-local ID, so the Live item stays
  the same item when items before it move, are removed or are duplicates of it.
  "● Live" marks a row only once the renderer confirmed one of its slides.
  Removing or moving the live item never sends a cue: the audience keeps the
  current slide and Live shows "Live item is no longer in the schedule".
- **Schedule files** (`.selaschedule`, see `src/schedule_file.rs` and
  [storage](storage.md#schedule-files)): Ctrl+S or **Save** writes the current
  file; an untitled schedule opens the native Save dialog first
  (`cx.prompt_for_new_path`; `.selaschedule` is appended when missing and never
  doubled; cancelling writes nothing). **File › Save Schedule As…** always asks
  and switches the current file, leaving the old one unchanged. Ctrl+O, **Open**
  and **File › Open Schedule** use the native Open dialog
  (`cx.prompt_for_paths`, one file). **File › Open Recent** lists up to 10 paths
  (newest first, no duplicates, kept as `recent=` lines in the settings file);
  a missing file shows an error and is removed from the list. **File › Close
  Schedule** clears to an untitled empty schedule. Reads (8 MiB, 32 items, 1024
  byte title) and atomic writes (temp file beside the target, then rename) run on
  the schedule-file worker. A corrupt, truncated, oversized, too-long-title or
  newer-version file shows an error dialog (OK) and leaves the open schedule and
  Live untouched. Edits made while a save is in flight stay "Unsaved". The
  window title is "name.selaschedule — Sela" with `*` when unsaved ("Untitled
  schedule* — Sela" before the first save). Opening a file whose song revisions
  are not in the library stores them as schedule-only revisions hidden from the
  Songs list, so the schedule renders and goes live in a fresh profile.
- **Unsaved guard**: Open, Open Recent, **New ▾ → New Schedule**, Close
  Schedule, Ctrl+Q and closing the window ask "The current Schedule is not
  saved. Would you like to save it now?" with **Save** (writes the file, Save As
  first when untitled, then continues), **Don't Save** and **Cancel** (default)
  when the schedule is unsaved. Quit waits while a file save is in progress.
- **Library double-click** goes straight to Live and focuses the Live pane,
  from the slide chosen in Preview when the song is already there, else from
  the first (EW8-OBS-081); single-click still previews.
- The save, open, remove dialogs and the item and New menus block clicks to the
  panes behind them. The same fix applies to the Media image menu.
- Tab order adds Open, Save, Add to Schedule, Up, Down, Remove and New
  Schedule (while the New menu is open); schedule rows follow the song rows,
  and the unsaved dialog cycles Save, Don't Save and Cancel. Ctrl+S, Ctrl+O, Up, Down and Ctrl+Delete are GPUI actions
  in the `SelaShow && !SelaTextInput` context.

Provisional (not observed in EasyWorship 8.0.49): the Up/Down move buttons,
Ctrl+Delete without confirmation, Down/Up stopping at the ends, drop-on-row inserting before the
row, and the dialog wording. Not yet
implemented: duplicate/copy item, multi-item select and move, autoscroll while
dragging, themes and media items, schedule-level next/previous from Live, an
explicit library refresh for pinned items, and persistent item IDs (reopening
allocates new ones).

### Windows native evidence — 2026-10-06 (UTC+7)

`python scripts/schedule-windows.py --out .amp\in\artifacts\schedule-windows-m1-09a-r2`
PASS (secondary 2560x1600, DX12). Keyboard only: adds a song twice and a
second song, selects with Down/Up, removes one with Ctrl+Delete, moves one up,
saves as "sunday" with Ctrl+S and reads the saved title, order and pinned
revisions back from SQLite. With Live output on, Page Down sends the first item
and Down + Page Down the second, each changing the audience capture (62 and
63 ms, capture polling); Ctrl+Delete on the live item leaves the audience
frame unchanged. WM_CLOSE and Ctrl+Q both stay open behind the unsaved guard;
Cancel keeps the window, Discard quits. A second launch reopens "sunday" with
Ctrl+O. `scripts/live-output-windows.py` still passes with the new controls.

GPUI tests: `schedule_add_reorder_select_navigate_and_remove`,
`drag_songs_into_the_schedule_reorder_and_cancel`,
`live_item_identity_survives_reorder_duplicates_and_removal`,
`save_and_reopen_pin_revisions_behind_an_unsaved_guard`,
`quit_and_new_schedule_are_guarded`, `library_double_click_goes_straight_to_live`,
plus `schedule::tests` and `storage` `schedule_catalog_lists_current_titles`.
Mouse drag and drop is covered by GPUI tests only.

Open: installed observation of schedule shortcuts, context menu, drag/drop
insertion and delete confirmation; Linux/macOS native runs; UIA names.

## Items of the Schedule: edit, name, note, copy (M1-09a, 2026-12-29)

Implemented-unqualified, on Linux only. Code: `src/operator/item_edit.rs`; the
model is `Remarks`, `StoredItem` and `paste` in `src/schedule.rs`.

- **Menu** of a row in EasyWorship's order (EW8-OBS-108): Edit Item…; Edit Title…,
  Edit Note…; Move Item Up, Move Item Down; Duplicate Item and Combine into
  Presentation (Sela's own); Remove From Schedule. An entry that cannot be used is
  grey. Move, Duplicate and Remove act on the whole selection when the row is part
  of it.
- **Edit Item…** opens the Song Editor as "Schedule Editor - title" on the revision
  the item pins. Apply and OK store the words as a hidden song (as an opened
  schedule file does) and pin it for this item only. Copies of the item, the
  library song and Live stay as they are; Live changes with the next Go Live. OK
  without a change keeps the library revision, so Update Items in Schedule still
  finds the song. If the item left the Schedule or shows something else by then,
  no item changes, and the words stay in the editor with a message. While an editor
  holds words that are not stored, New, Open, another profile and closing Sela bring
  it forward and ask, also when they were typed while a file was being chosen or read. An
  editor without changes closes with its Schedule. Go Live right after OK waits until
  Preview shows the new words; if the item has another number of slides by then and not the
  first was chosen, nothing goes live and Live asks to choose again.
  Images and videos open their list of slides instead (M4-02), and Bible verses
  their own dialog (M1-09d, `src/operator/item_verses.rs`): a list of the verses and
  the words of the chosen one. OK changes that item only, not the Bible or a copy, and
  Live keeps its slide until the next Go Live. Numbers, reference and slides are made
  again from the new words, so a line end in the field means nothing. The item is then
  called "John 3:16-18 (KJV, edited)" for the operator; the audience sees the reference
  alone, as in EW. A verse cannot be left empty. Look and theme come from a drop on the
  item or slide, as before.
- **Edit Title… and Edit Note…** open one dialog, "Title and Note", with the field
  asked for selected; Enter is OK. Schedule, Preview, "next" on the stage and the
  assistant use the item's own title. The note stands under the title and makes the
  row 44 px high instead of 28. The audience sees neither. An empty title, or the
  one the song has, means the song's title. Each holds at most 1024 bytes; line
  breaks become spaces.
- **Edit menu**: Cut, Copy, Paste, Delete and Select All act on the text field that
  had the focus, else on the Schedule. Copied items are kept in Sela with their
  words, look, title and note; the system's clipboard gets their titles. Paste
  works while it still holds those titles, puts the items after the last selected
  one, and selects them. All of them fit or none is pasted. Ctrl+X and Ctrl+V work
  on a row. **Ctrl+C on a row stays Clear** (best guess, PP-SCH-06), so Copy shows no
  key there.
- A title and a note are part of the unsaved state, the schedule file (version 9)
  and autosave (version 4). Both versions are written only when an item has one, so
  an older Sela still opens every other file.

Tests: `tests::item_edit`, `schedule::tests`, `schedule_file::tests`,
`autosave::tests`. Native: `scripts/schedule-items-x11.py`.

## Items that open, sizes, Add Item, and the check (M1-09c, 2026-12-29)

Implemented-unqualified, on Linux only (EW8-OBS-110). Code:
`src/operator/item_slides.rs`, `item_edit.rs` (menus), `schedule_check.rs` and
`src/storage/check.rs`.

- **An item opens** with its arrow, or with Right and Left on its row. A click on a
  slide under it shows that slide in Preview, a double-click sends it live. A file or a
  theme dropped on a slide changes that slide only, as in Preview (M1-09b). Which items
  are open is not saved. A row is read only while the list shows it, the slides of an open
  item always; they are drawn only in view. When the item changed since the list was drawn,
  a double-click sends the slide with the words that were shown, at its new place; when
  that slide is gone it sends nothing and says so. The slides are no Tab stops:
  the arrow keys in Preview go through them.
- **View** is small, medium (default) or large pictures, or Summary: titles without
  pictures and notes. It is kept in the profile (`schedule_view`). The header has a
  button for it and one for the choices that need no item; so has a right-click on the
  empty list.
- **Add Item** takes the items of a schedule file or package (after the ones that are
  there; the open file stays the same), an empty presentation that opens for editing, a
  PowerPoint file and media files. Browse For Presentation File… is left out until
  Sela has such a file (M4-06a).
- **Check Schedule for changes…** lists each song or presentation of the Schedule that
  the library does not have, or has otherwise. An item belongs to its library song. Any
  other is matched with one that has slides of it (an edited copy keeps their ids), else
  with one of its kind and title; of several, the one with its title, then most of its
  slides, then most slides that show the same. Slides made of files have the same ids
  everywhere, so they count only by what they show. When two are as near, the item counts
  as new.
- Ids and line ends are no difference, nor is an item's own theme. One image or video is
  never listed: the Media tab has it.
- An item the library lacks starts with Add to Library, one that is only behind the
  library with Update Schedule, one made from a library song with Replace in Library.
  When they share a title and no slide, the row says so and starts with Add, however alike
  the words are: this week's "New Presentation" repeats most of last week's. Two items
  cannot replace the same song, and of two equal ones only one is added: the last choice
  counts, and the other one goes to Do Nothing.
- Import changes the library first, in one transaction, then the Schedule. If a song
  changed since the check, nothing is stored and the list is made again: choices stay,
  except for the items of that song, which go to Do Nothing. An item whose editor has
  words that are not stored holds Import back, whatever is chosen for it; when they were
  stored since the check, the list is made again.
- "Only lyrics" keeps the title, authors, look and theme that the library song has, and
  its arrangements that still have all their slides. Each slide takes the look of the one
  it was, found by id, words, label or place; a slide that is a picture keeps it. An added
  song then has no look of its own. Pictures become a presentation. Live waits for the
  next Go Live.
- **Compare** opens with a button or a double-click, at the first slide that differs; a
  dot marks every slide that does, themes aside. Its choice goes on to the next item.
- The window also comes up when a schedule is opened and something differs, after the
  check of the files, unless that is turned off in it (`check_schedule=0`). While
  something is live and the output is on, the Schedule only says how many items differ: a
  window would take the keys away from Live.

Sela says "library" where EasyWorship says "resource". Update items in Schedule in the
Songs menu stays: it only brings newer revisions into the Schedule.

Tests: `storage::check::tests`, `tests::open_items`, `tests::schedule_check`,
`tests::presentations`. Native: `scripts/open-items-x11.py`.

## The views of the window (M1-02f, 2026-12-29)

Implemented-unqualified, on Linux only (EW8-OBS-111). Code: `src/operator/views.rs`,
`layout.rs`, `src/ui/theme.rs`. The View menu has three views and Interface Color ▸.

| | Preview and Live | Combined | Resource Preview |
| --- | --- | --- | --- |
| Above, from the left | Schedule, Preview, Live | Schedule with the output above it, one pane | Schedule, Live, the output |
| A click on a slide of Preview | chooses it | sends it | ‹ and › choose it |
| A double-click | sends it, and lifts a mask | the same | |
| A click on a theme | selects it | selects it | tries it on a library song |
| A double-click on a theme | tries it in Preview | the same | goes live with it |

- **Combined.** The pane says "Preview · title" until its item is live, then "Live · title".
  EasyWorship always calls it Live. The red border stays what the renderer confirmed. The
  Schedule does not move on when an item goes live; Go Live on what is live already, or on
  its way, sends the next one, unless the advance is turned off.
- **Contiguous**, in the button of the Schedule while the view is Combined, lists all items
  under each other. Next and Previous go on to the item beside the live one, past items
  without slides. All items are read, one after another and after everything somebody waits
  for; what is in view stays in place meanwhile, and only slides in view are drawn. A song
  that is not in the Schedule is shown alone.
- A click sends the slide the list showed. When the item changed in between, nothing is sent
  and the pane says so. Both clicks of a double-click are for the slide of the first one: the
  arrangements of an item that comes into Preview move the list.
- A file or a theme goes to the slide it is let go on, or to the item whose line or gap it is
  let go on.
- **Resource Preview** keeps the column beside the resources in every tab. Its plus adds what
  Preview shows, a song with the theme it wears there. A double-click on a theme that does
  not apply sends nothing.
- **The output picture** shows what the renderer confirmed: slide, Black, Clear or Logo. A slide
  it refused never appears there, and nothing does without an output. A video is a still
  picture. In a low window the picture goes first, its buttons stay.
- **Dark.** Every color of `ui/theme.rs` is a pair of light and dark. A click changes all
  windows at once. The slides, the output and the stage are not part of it.
- Below 220 px the Schedule uses small pictures, and a dot in place of "Live" and "Unsaved".
- All of it is kept in the profile: `view=combined|resource`, `contiguous=1`,
  `interface=dark`, written only when they differ from the default.

Tests: `tests::views`, `tests::profiles`, `settings`. Native: `scripts/views-x11.py`.

## Slide numbers, alert keys and Go Back (M1-03b, 2026-12-29)

Implemented-unqualified, on Linux only (EW8-OBS-112). Code: `src/main.rs` (keys),
`src/operator/navigation.rs`.

- **A number and Enter** send that slide of the live item, as the label keys do and in the
  same places. A number it does not have changes nothing, and what was typed is forgotten after
  a second.
- **Ctrl+N** opens Alerts with the cursor in Nursery; when it is open, it stays open.
  **Ctrl+M** also opens the window for a message. **Ctrl+F** opens Stage Message…, or says that
  Foldback is off. All three also work in a text field, since the cursor is in one after a
  nursery call.
- **Go Back.** When something that is no presentation takes the place of one with more than
  one slide, Live gets a button that names it and its slide, and the row in the Live menu
  works. It goes live there again, after the check of its files, as the Schedule has it by then.
  Black, Clear and Logo stay. Another presentation, or another profile, ends it; a single
  picture or video does not.

Tests: `tests::navigation`, `tests::alerts`, `tests::playlist`. Native: `scripts/keys-x11.py`.

## One monitor and Ctrl+Space (M1-03c, 2027-01-01)

Implemented-unqualified, on Linux only (EW8-OBS-112). Code: `src/audience/front.rs`,
`Audience::step` in `src/audience.rs`, `Supervisor::switch_front` in `src/output.rs`.

- **When.** The audience process decides, from the monitors there are when it starts: sent to
  the second or to a named monitor while there is one in all, it shares that one. Monitors in
  the same place count as one. Not on Wayland, where a window cannot be hidden. The stage
  never does, and a monitor chosen by index or `window` is a developer's choice. With a second
  monitor nothing changes and the key does nothing.
- **Aside first.** Turning Live on covers nothing. What EW does first is not known (PP-DSP-07).
- **The window.** Aside it is hidden. Slides and masks are applied and acknowledged without
  being drawn, because Windows paints no hidden window. Coming in front, the newest picture is
  drawn before the window shows, whole: a transition starts from what was seen last, so what is
  applied aside counts as seen (`Changes::follow`).
- **The keyboard** stays with the window that has it. On Windows the output is shown on top
  without being activated, and refuses activation, so a click does not change that. On X11 the
  window manager does not handle it.
- **Ctrl+Space** is bound for the whole app: the output may cover a text field, a dialog or the
  Song Editor. A press within 0.3 s of the one before is a key held down and does nothing.
- **An output that hangs** does not keep the screen. The command waits for no slide. An output that does not answer in
  three seconds is ended. One that loses its operator ends too, where an output on a monitor of
  its own keeps its picture. Not covered: an operator process that hangs with the output in
  front, which has to be ended, and another program that has the keyboard.

Tests: `ctrl_space_switches_an_output_on_the_same_monitor_from_anywhere`,
`only_an_audience_without_another_monitor_shares_the_operators`,
`an_output_on_the_operators_monitor_switches_and_a_silent_one_is_ended`. Native:
`scripts/one-monitor-x11.py`.

## M1-05i — Operator song menu

Implemented-unqualified; merged into local `main` in parallel wave 1. Ticket M1-05i of
[M1-05](backlog.md#m1-05--song-model-and-editor); item order from
EW8-OBS-021.

- **Menu**: right-clicking a Songs row selects it like a click (Preview shows
  its slides) and opens a menu at the pointer with, in order, **New Song…**, **Edit Song…**, **Delete**,
  **Update items in Schedule**, **Sort by ▸** and **Refresh**. Update items in
  Schedule and Sort by ▸ are shown disabled (their behavior is unobserved).
  With a Songs row focused, Shift+F10 or the Menu (Apps) key opens it below the
  row with New Song… highlighted. Down/Up (and Tab/Shift+Tab) move the
  highlight, skip disabled items and wrap; Enter or Space chooses; Escape or a
  click outside closes it and focus returns to the row. These are GPUI actions
  (`OpenSongMenu` in the `SelaSongRow` context; `MenuNext`, `MenuPrevious`,
  `MenuConfirm`, `MenuDismiss` in `SelaSongMenu`), bound in `Operator::new`.
  The menu blocks clicks to the panes behind it, like the other operator menus.
- **New Song…** opens a blank song editor window; **Edit Song…** opens the
  editor on that song (the editor selects the revision once its catalog
  arrives; `song_library::open_song`).
- **Delete** asks "Delete “title” from the song library?" with the note
  "Schedules that use this song keep their copy. Live output does not change."
  Focus starts on **Keep**; **Delete** confirms. The delete goes through the
  operator's storage worker (one job at a time; a second delete while one is
  queued says "Not deleted: wait for the library to finish the previous
  change"). Storage soft-deletes the song, so schedule items keep their pinned
  revisions, and nothing is sent to the audience. On success the row leaves
  Songs, the selection (so Preview) and keyboard focus move to the neighbour
  row (the one below, or the one above for the last row), and the Songs
  footer says "Deleted “title”". Deleting the only song clears the
  selection, Preview keeps the slides it shows and focus stays on the empty
  list, so Page Down does not go live. If the song changed or was deleted
  elsewhere first, the footer says "Not deleted: “title” was changed or
  deleted elsewhere" in red and the row stays; other storage failures say so
  with the error.
- **Refresh** and editor changes: Refresh marks Songs stale and the catalog is
  reloaded through the storage worker, not the UI thread. An editor window
  bumps the `LibraryChanged` GPUI global after each save or delete; the
  operator observes it and reloads Songs the same way. A library selection
  follows its song to the newer revision after a reload.

Provisional (not observed in EasyWorship 8.0.49): keyboard access to the menu
(Shift+F10/Menu key, highlight, wrap), the Delete wording and Keep as the
default button, Preview keeping a deleted song's slides, and the message
texts. Not implemented: Update items in Schedule, Sort by options, deleting
several selected songs at once.

GPUI references (pin `a84689073d`): `crates/gpui/src/elements/anchored.rs`,
`crates/gpui/src/elements/deferred.rs`, `crates/gpui/examples/popover.rs`
(deferred + anchored + `on_mouse_down_out`), `crates/gpui/src/elements/div.rs`
(`on_mouse_down_out`, `on_children_prepainted`, focus on mouse down),
`crates/gpui/src/app.rs` and `crates/gpui/src/app/context.rs`
(`set_global`, `observe_global`), `crates/gpui/src/keymap/context.rs`,
`crates/gpui/src/window.rs` (action dispatch), and
`crates/gpui_windows/src/events.rs` (VK_APPS maps to the `menu` key).

GPUI tests: `song_menu_items_order_disabled_items_and_dismissal`,
`edit_song_opens_that_song_new_song_a_blank_one_and_a_save_refreshes_songs`,
`deleting_a_scheduled_live_song_keeps_snapshots_and_the_live_scene`,
`a_failed_delete_shows_why_and_keeps_the_row`.

Native: `scripts/operator-menu-windows.py` (Shift+F10 and Escape, keyboard
Edit Song…, a real right-click, Menu key Delete → Keep, then Delete with the
SQLite row checked and a schedule save keeping the pinned item) **PASS** on
Windows 11 after the wave-1 merge (`python scripts/operator-menu-windows.py
--out .amp\in\artifacts\operator-menu-windows-m1-05i`: menu 64,794 changed
pixels, Escape residue 0, Keep kept the song, Delete deleted it, the saved
schedule still pins it, exit 0). The script first selects the row with
Space, because opening the menu selects its row; the first run, without
that step, failed on a Preview change, not a menu defect. The confirmation
appears at the operator's top left, over the Schedule pane and the Preview
header, like the other operator confirmations. The EasyWorship observation
of the unobserved items was skipped by owner decision for this ticket.

Open: EW observation of keyboard access,
Delete confirmation and the two disabled items; Linux/macOS native runs; UIA
names.

## M1-02d — EasyWorship main menu bar

Implemented-unqualified. A 28 px menu row above the toolbar carries **File,
Edit, Live, Profiles, View, Help** in the observed order (EW8-OBS-010,
EW8-OBS-053; Profiles/View/Help contents from `ew-w07d-options/menu-*.png`).
It is not a Tab stop: Alt+mnemonics and the mouse reach it, keeping the pane
traversal unchanged. The toolbar Options button was removed (EW has no
equivalent; Options is Edit › Options).

- **File**: New ▸ header with **Song…** and **Schedule** (the GPUI popover
  supports one level, so the ▸ submenu is flattened into an inert header row
  plus its two items, a documented deviation), Open Schedule (Ctrl+O), Open
  Recent (enabled once a schedule file was saved or opened; its up to 10 paths
  follow as indented rows, `bar-file-recent-0..9`), Save Schedule (Ctrl+S), Save
  Schedule As…, Close Schedule, Export Standalone Schedule… (M1-13, enabled
  with schedule items; [bundle.md](bundle.md)), Reports and Printing ▸
  (disabled), Exit.
- **Edit**: Cut, Copy, Paste, Delete, Select All (for the text field that had
  the focus, else for the Schedule; see
  [Items of the Schedule](#items-of-the-schedule-edit-name-note-copy-m1-09a-2026-12-29))
  and **Options…**, which opens the existing Options dialog.
- **Live**: **Go Live**, Go Back (disabled), **Show Logo on Live Output**,
  **Black on Live Output**, **Clear Text on Live Output** and **Show Live
  Output** — the same code paths as the toolbar buttons and Ctrl+L/B/C, with
  a ✓ on Show Live Output while the audience output is on.
- **Profiles** lists the profiles, ✓ on the open one; a row switches to it
  (M1-12b, EW8-OBS-077). Unsaved schedule changes are asked about first. The
  library and the Schedule are swapped, Live and Preview stay as they are.
- **Profiles Manager…** (M1-12b, EW8-OBS-077): the list with + and − under it,
  the selected profile's name and folder, then New, Switch To, Edit… and Close.
  Up and Down move in the list. + and New ask for a name, with "Start using
  this profile when finished" on; Enter is OK. − asks Yes / No with No focused
  and only takes the profile off the list. The open profile, and the one this
  run started with, cannot be deleted; the dialog says so. Esc leaves the name
  and delete pages first, then the dialog.
- **Profiles/View/Help** render their other captured items disabled
  (Add/Remove Demo Data…, Utilities ▸; the captured view
  items; Help topics, Sela Help and About Sela…); unbuilt features stay inert
  instead of being hidden. M1-13 adds two enabled Sela rows after Profiles
  Manager…: **Back Up Profile…** and **Restore Profile…** (UNOBSERVED
  placement, EW8-OBS-BUN-5; [bundle.md](bundle.md)).

Interaction: Alt+F/E/L/P/V/H opens a menu with its first enabled item
highlighted, also from a text field, where nothing is typed (Alt+L and Alt+P
observed, EW8-OBS-083; the rest are first-letter best guesses). Clicking a label opens its
menu; while a menu is open, hovering another label switches to it and a
click anywhere else is swallowed, closing the menu, like a Windows menu.
Down/Up (and Tab/Shift+Tab) move the highlight past separators, headers and
disabled rows and wrap; Left/Right switch menus; Enter/Space chooses;
Escape closes and returns focus to whatever had it before the menu opened.
Opening a dialog or any other menu closes the bar menu; the `SelaMenuBar`
key context keeps menu keys away from the show/schedule contexts, and text
fields never see the mnemonics (`Sela && !SelaTextInput`). Items dispatch
through the same Operator methods as their toolbar/keyboard equivalents, so
dirty-schedule guards and confirmations are shared. All strings go through
`src/i18n.rs` (English and Indonesian); element ids stay static English.

GPUI references (pin `a84689073d`): `crates/gpui/examples/popover.rs` and
`crates/gpui/src/elements/{deferred,anchored}.rs` (popup placement, reused
from M1-05i), `crates/gpui/src/elements/div.rs` (`on_mouse_down_out`,
`on_children_prepainted`, and the track_focus mouse-down focus transfer that
`window.prevent_default()` suppresses on the label press so a mouse-opened
menu keeps its keyboard focus), `crates/gpui/src/keymap/context.rs`. GPUI's
app menus are macOS-only, so this is an in-window bar; no GPL UI copied.

GPUI tests: `tests::menu_bar` — label order and menu contents against the
captures, mouse open/hover-switch/swallow/outside-dismiss, Alt mnemonics
with Esc focus restore, arrow/wrap navigation, item dispatch parity (masks,
Show Live Output, New/Open/Save Schedule, Options, Exit), disabled items
inert, and text-field isolation; the existing song-menu pointer assertion
gained a 1 px tolerance for fractional pane heights. Existing shell tests
were updated for the removed Options toolbar stop (14 tabs when collapsed,
25 to the first song).

Native: `scripts/menu-bar-windows.py` **PASS** on Windows 11
(`.amp/in/artifacts/menu-bar-windows/`): Esc restores focus (a subsequent
Enter still fires Go Live), every menu opens via Alt and via the mouse with
captures, label-click toggles and outside-click dismisses, Open Recent is
inert, and from the menus: Logo/Black/Clear drive the real audience output
with lit toolbar buttons, Show Live Output ends and restarts the audience
child, Edit › Options opens the dialog, File › Save Schedule As… saves
"Menu Set", Open Schedule reopens it and File › Exit closes both processes
cleanly. Baselines `live-output-windows`, `schedule-windows`,
`song-editor-windows`, `operator-menu-windows`, `options-windows` and
`i18n-windows` were updated for the removed toolbar Options stop and all
PASS. Captures `menu-file.png`, `menu-live.png`, `menu-profiles.png` and
`options-from-menu.png` were viewed: order, shortcuts, disabled greys and
the first-item highlight match the reference.

Open: EW confirmation of the unobserved mnemonics and of File › New ▸'s
submenu; screen-reader exposure of the bar; collapsed-window menu captures;
the disabled items become enabled with their features.

## M1-16-a11y — AccessKit roles, names and UI Automation

Implemented-unqualified on local main (2026-10-08). Every critical operator
control now has a stable element id, an AccessKit role and a localized name,
so the Windows UI Automation tree is fully navigable. The pinned GPUI rev
(`a846890`) exposes `role`, `aria_label`, `aria_toggled`, `aria_selected` and
`aria_expanded`; it has no `aria_disabled`, so disabled state is set by
mutating the node through `a11y_synthetic_children`
(`Control::mark_disabled` in `src/operator/controls.rs`).

Roles/names (ids in parentheses): menu bar (`menu-bar`, MenuBar "Menu bar"),
its labels and popups (MenuItem with Expanded state, Menu) and items
(MenuItem / MenuItemCheckBox with toggled state and disabled); toolbar
buttons (Button) with ToggleState on the masks — Black/Clear/Logo report
On/Off (Mixed while an acknowledgement is pending) and Live output reports
On/Off; the Resources tab strip (TabList "Resources", tabs report selected);
the Songs, Schedule, saved-schedule and Media image lists (List with
localized pane name) whose rows/tiles are ListItem with selected and
position-in-set/size-of-set; the Preview and Live slide panes (List, tiles
named "n · slide name", selected); the New/song/schedule-item/image popups
(Menu with a localized name, e.g. "Song actions"). Names follow the Options
language and were verified in English and Indonesian.

Tab order is unchanged in count (25 tabs to the first song row; 27 since M1-04,
which puts the collections tree and its + button before it) and is now
documented end to end from the native walk: song rows, schedule rows,
preview slides, reset-layout, quit, collapse-resources, the five resource
tabs, open-library, new-menu, live-output, go-live, live-previous,
live-next, mask-logo, mask-black, mask-clear, normalize-text, open/save
schedule, add-to-schedule, schedule-up/down/remove, then wrap. In the Songs
list, Down/Up move the song selection (new `NextSongRow`/`PreviousSongRow`
actions in the `SelaSongRow` context) without touching the schedule or the
focus.

Two scripts carry the native evidence: `scripts/uia-names-windows.ps1`
(.NET UIAutomationClient tree dump — AutomationId, ControlType, Name,
IsEnabled, IsOffscreen, HasKeyboardFocus, bounds and Toggle/Selected/
Expanded states; `-Hwnd`, `-ProcessId`, `-FocusedOnly`, `-OutJson`, UTF-8
output) and `scripts/a11y-windows.py` (drives VAL-A11Y-001…005: every
expected id+role+name in English, Indonesian and restored English; mask
toggles observed in UIA and on the audience; list selection reporting;
a full keyboard-only Tab walk with focus-fill pixel probes and Enter/Space
activation of Go Live/Previous/Next/masks on the real audience).

GPUI-on-Windows probing note: the backend never receives `WM_MOUSELEAVE`,
so teleporting the pointer off the window leaves hover stuck on the
last-clicked element, and hover paint wins over the focus fill. Native
probes park the pointer over an inert in-window area (empty list space)
instead of the desktop. A focused row under the resting pointer shows the
hover fill; this matches common desktop behavior and is recorded as policy,
not a bug.

Native run **PASS** (`.amp/in/artifacts/a11y-windows/summary.json` + dumps
01–07, menu popup and per-stop walk captures, several viewed). Open:
Narrator/screen-reader qualification (M5-03), mixed-DPI runs, and Live-tile
keyboard activation policy.

M1-07b added the Songs search box: `TextInput` gained `set_accessible`, which
gives it Role `SearchInput` (UIA Edit), id `song-search` and the localized name
"Search songs" / "Cari lagu"; the clear button is a Button `song-search-clear`
("Clear search" / "Hapus pencarian"). The box is one Tab stop (tab index 499,
after the last song row and before the schedule), so the 25 tabs to the first
song row are unchanged. `scripts/a11y-windows.py` now expects the Edit in
English and Indonesian and PASSES (VAL-A11Y-001 complete).

## M1-07b — Songs search box (operator)

The box sits under the Songs list (EW8-OBS-044) with a clear button at its
right while it holds text. Behavior, see [search](search.md) for the index:

- Two or more characters (after trimming) filter the list through
  `storage::Command::Search`; shorter text shows the full list and sends no
  query (owner decision; EasyWorship filters from one character, EW8-OBS-045).
- The box is a `SelaTextInput`, so the `SelaShow && !SelaTextInput` bindings
  (Ctrl+B/L/C, Page Down, Up/Down) never fire while it has focus, and plain
  letters are text. Esc (context `SelaSongSearch`) and the clear button empty
  it and keep focus in the box.
- No-results shows "No songs found" (EW shows an empty list, EW8-OBS-045).
- Selecting a result previews it. If the selected library song drops out of a
  new result set the selection clears; Preview keeps its content and no other
  song is previewed. A schedule-entry selection is left alone.
- Saving or deleting a song reloads the catalog and re-runs the active query.
- Search jobs share the single storage worker slot with Song/Catalog loads, so
  only the newest query waits for it (older ones are replaced, never queued).
  Every query takes a `search::Generations` value; a reply whose generation is
  not current is dropped. After a search is sent a 2 ms task picks up the
  reply instead of waiting for the 16 ms poll tick.

### Schedule files — native evidence and open points (2026-10-15)

Native, Windows 11 (secondary 2560x1600), one script at a time:
`schedule-windows.py` types a path without extension into the native Save
dialog's file-name box and reads `sunday.selaschedule` back (title, song ids in
order, no doubled extension, no temp file); a second launch reopens it with
Ctrl+O and the native Open dialog. `menu-bar-windows.py` drives File › Save
Schedule, Open Schedule, Save Schedule As…, Open Recent and Close Schedule
through the menu and the native dialogs (captures `file-saved.png`,
`file-opened.png`, `file-open-recent.png` show the header with the file name and
the two recent rows). `operator-menu-windows.py` saves after the scheduled song
was deleted and checks the file embeds the song. `preflight-windows.py` opens a
`seed_library --vanished-schedule` file (now written as `Sunday.selaschedule`).
Dialog automation: `native_win.drive_file_dialog` finds the `#32770` dialog,
types the path and presses Enter.

UNOBSERVED (EasyWorship 8.0.49 was not run for this change; see
`docs/reference-observations.md`): the title-bar format ("name.selaschedule —
Sela" with `*` is a best guess), the default Save folder (beside the current or
newest recent file, else `<profile>\Schedules`), and Open Recent labelling (file
name only). Unsaved-changes wording is taken from the recorded EW exit prompt.
Not built: themes/assets inside the file (version bump; images travel in
standalone schedules instead, M1-13), Indonesian visual pass of the new
dialog.

## M1-02e: calmer chrome, hierarchy and quiet waits

Implemented-unqualified. The owner asked for a UI that stays comfortable for a
whole service, with a clear hierarchy and without loading states nobody needs.
Panes, their order and the EasyWorship control positions stay as they were. This
section replaces the M1-02b statements about charcoal canvases, the interface
font and the separate Resources header.

- **Color.** The canvas behind the slides is soft gray, so the slides are the
  only dark areas. Colors of the operator and song editor are tokens in
  `src/ui/theme.rs` (the section kinds keep theirs in `song_library.rs`); a test holds the text colors to WCAG AA (4.5:1).
- **Type.** The interface uses embedded Inter 4.1 (`assets/fonts/inter`, SIL
  OFL 1.1), the same on every platform. Slides keep their own fonts.
- **Hierarchy.** Buttons have five looks (`controls::Look`). Blue fill is the
  likely next step: Go Live once Live output is on and Preview holds an item,
  or a dialog's main choice. Red fill means the audience output is on, pale red
  a mask over it. Choices that lose something are never filled.
- **Focus.** The focus fill shows only while the keyboard is in use. In dialogs
  the focused button also keeps a ring after a click, because Enter presses it;
  the first focus is still the choice that changes nothing.
- **Toolbar.** Icons (`assets/icons`, original) leave below 1180 px. Below
  920 px Web and Remote, which do nothing yet, and the dividers leave too and the
  buttons move closer, so Live always fits the 720 px minimum, also with
  Indonesian labels.
- **Resources** has one bar: tabs left; Quit, Reset layout, warnings and the
  fold arrow right. The output state moved out of it; the Live pane has it.
- **Waits.** A wait is named only after 600 ms (`src/ui/wait.rs`, clocks in
  `src/operator/waiting.rs`). An amber mask button still marks a request at
  once. Failures, lost output and imports report as before. The song
  editor keeps the song on screen while it loads or saves, and takes no input.

- **Live pane** (owner's second look, same day). No "On screen" line and no sign
  of a slide on its way: the red border alone says what the audience sees and
  moves on the renderer's acknowledgment. `live_lines` keeps both as lines
  without a color, which only the accessible name carries. Failures, a lost
  output and masks stay visible.
- **Text view.** One card per slide: number and label in a bar with the color
  its kind has in the Song Editor, the lines below it, and the border a tile
  would have. Slides without a label get a gray bar.

Upstream patterns read at `a84689073d296dfd39987bc7dd478e43ef76d83a`:
`crates/gpui/src/elements/svg.rs` (icon data and tint) and
`crates/gpui/src/elements/div.rs` (`focus_visible`). No GPL application code or
icons were copied.

## M3-04: Alerts panel

Implemented-unqualified, from the manual (EW8-OBS-092..095). `src/operator/
alerts.rs` holds the panel, `src/operator/options/alerts.rs` the Options page.

- The panel hangs under its button and is not modal: slides and masks stay in
  reach. Menus go over it. It is not drawn while a dialog is open and returns
  after it, because deferred elements are painted over dialogs.
- Its controls share one tab position right after **Alerts**, so the keyboard
  order of the others does not depend on it.
- Typed text stays in its field until Add or OK. A call over the limit is refused
  and stays in the field.
- The panel shows what the renderer reports: which message runs, how many passes
  are left, and which calls have ended. How alerts travel is in
  [delivery.md](delivery.md#alerts-lane-m3-04).
- Message Alert lists the templates, then the simple message and the editor
  (EW8-OBS-094). `src/operator/alerts/templates.rs` holds both dialogs: Live Alert
  Editor (list, +, −, Use, Edit…) and Edit Alert. The library worker reads and
  writes the templates, and a font is read off the UI thread before its message is
  sent.
- `templates/tokens.rs` holds the Tokens drop-down, Add/Edit Token, which takes the
  place of Edit Alert while it is open, and the page that asks for Text tokens.
  The arrows light a row of the drop-down and Enter presses it. The panel lists a
  timer by its name and does not count along.
- `options/services.rs` is Options › Service Intervals: a list of days, two times
  and an X per row. Up, Down and the small arrows change the part of a time the
  cursor is in. OK goes to a time it cannot read, from any section.
- `resources/media_grid.rs` draws the tiles of the Media tab, their search and keys
  ([media](media.md#media-tab-and-editor)).
- `resources/collections.rs` draws the tree of Songs and of Media: one `Tree` for each
  `Shelf`, with its own selection and open folders. `collection_editor.rs` is the dialog
  of both.
- `resources/media_items.rs` turns a row of the Media tab into an item
  ([media](media.md#images-and-videos-as-items-m2-06)).
- `options/foldback.rs` is Options › Foldback › Alerts and Clocks: the clock and the
  service interval of the stage. Its rows are inert while Foldback is off, and OK
  goes to a custom format it cannot use.
- `options/transitions.rs` is Options › Main Output › Transitions: the four rows with what
  each does, a preview beside them and the controls of the chosen row below. The preview
  follows the same rule as the renderer ([delivery](delivery.md#transitions-m0-07e)) and
  plays after each change and with Play Transition. Controls a kind has no use for are
  left out.
- The preview in Edit Alert is drawn at the scale of the output, so its lines
  break where they break on the screen.
- `controls::drop_down` is the drop-down of these dialogs and of the collection
  editor.
- Settings: `alert_*` keys in `settings.txt`, written only when they differ from
  the default, and up to 20 `service=Sun 10:00:00 12:00:00` lines. An older build
  ignores both.

## Fonts of Main Output (M1-16a, 2027-01-01)

Implemented-unqualified, on Linux only (EW8-OBS-056, EW8-OBS-119, EW8-OBS-122). Code: `src/output_fonts.rs`,
`src/operator/options/fonts.rs`, `slides::Footer`, `Elements::write_in`.

- **Order.** Slide, theme, Song Font, Default Font, Sela's own look, field by field
  ([themes](themes.md#inheritance-explicit-field-by-field)). How EW ranks them is not known (PP-OPT-02).
- **Presentations** (2027-01-02) have a tab with Title, Subtitle and Content Font. For a box of a slide:
  what the slide, its masters or its theme changed, then the font of its role, then the Default Font, then
  Sela's own box. A property counts as changed when it differs from Sela's own box, as masters decide it
  (`pass_on`), so one set by hand to just that value takes the font. Of the Default Font a box has only how
  letters look, not size, vertical place or margins, which would undo the layout of every slide. A Scripture
  box has the Content Font, and words in no box have it too, over the whole Default Font. A locked box and a
  text box added to a slide stay as they were made. Margins leave half of the room in
  its shape for the words. There is no label and no list of words. All of this is a best guess (PP-OPT-02).
- **Live** keeps the faces it has when Options change, until the next Go Live (`Projected::fonts`).
  Only the fonts an item uses count (`OutputFonts::key`): a new Title Font leaves a live song the same item.
- **Menus.** EW opens a small window with tabs; here the same tabs open under the row, so that
  lists, Tab and a small window work.
- **Superscript and Subscript** are one choice, Position. They are for the words as a whole: letters of
  65 percent, higher or lower in a line that stays as high as it was (`format::Script`). The size that
  fits is counted as if they were not chosen. The label and the strip do not take part.
- **Opacity** is that of the letters. The background and the shadow are seen through them, the outline is
  not. Numbers, references and labels follow the words; the Copyright Font has its own.
- **Outline.** Outer, Center and Inner (`format::LinePlace`) with the whole size outside of the edge, half
  on each side, or all inside. Joins are Round, Bevel and Miter. Round corners are pixels around pixels
  (`text::dilate`, `text::erode`); the others are a pen along the paths of the letters (`text::stroke`),
  used outside of them only, since paths that overlap would leave lines inside. So Join is not offered
  for Inner. The strip always has a round Outer outline: one inside would leave nothing of its letters.
  `text::weigh` puts opacities and places into the mask, so the shader and its CPU twin stay as they are.
- **Word wrap** breaks a line between words (UAX #14) where the box ends. With a size that fits,
  the letters are then as large as all lines allow; with a fixed size a long line is broken instead of
  refused. `slides::broken` does it when the cue is made, so the song, the lists, Text mode and the stage
  keep the lines as they are written. A word wider than the box stays whole. EW has it on; here it is off,
  so that no song changes by itself. Bible verses are always wrapped (`scripture::passage`).
- **Label.** It is drawn as the reference of a slide of Bible verses is: `Verse::reference` with
  `Side::Words`, so it is part of the fitted size and not of the slide's words. Lists, the stage and
  a screen reader have the words alone. Underlined at first, as in the manual's picture. A label never
  keeps a slide off the output: when neither its font, the bundled one nor that of the words has its
  letters, it is left out. The words alone decide whether a fixed size fits and the strip stays.
- **Capitals.** Default Font and Song Font have the tab Format. One choice stands for EW's two check
  boxes: As written, First letter of each line, All letters; Automatic says nothing. `src/capitals.rs`
  writes the words of a slide when a song or verses become slides (`OutputFonts::dress`, `verse_item`),
  so tiles, Text mode, the stage and a screen reader have what the output shows, and the song, the
  Schedule and the Bible stay as they are. Of verses, a line is a whole verse: the lines of the slide
  are only where it was wrapped. Verses are laid out after that, since capitals are wider. A capital
  that the bundled font lacks is not used (Georgian), and a text that would be too long stays as it is.
  Capitals keep no slide off the output: a line that they make too wide for a fixed size makes the words
  smaller (only the number of lines as written is refused), and the bundled font stands in for one without them.
  Nor do they take the strip away: with word wrap they are smaller above it.
  Compare in Check Schedule shows the words as written.
- **Listed words.** In Song Font, for songs only. A word is listed when all of it is, without regard to
  capitals; "God's", "l'Éternel" and "kasih-Mu" have the words God, Éternel and Mu. EW has it on with a list of which the
  manual shows six words; Sela has these six and it is off, so that no song changes by itself.
- **Copyright Font.** The strip has a face, style, color, underline, alignment and size of its own;
  outline and shadow are those of the words. What it does not say is as the words are, but it is
  upright, and white on a slide without words. Its pixels are told apart in the mask
  (`text::STRIP`) only when its color is not that of the words.
- **Fonts that are missing.** Preview names them, those of Options too. The check of an opened
  schedule (`src/preflight.rs`) does not: it looks at what belongs to the schedule.
- **Settings.** `font_default`, `font_song`, `font_label`, `font_title`, `font_subtitle`,
  `font_content` and `font_copyright` hold
  `SlideFormat::encode` in hexadecimal, so the library's bounds apply; `font_default_capitals` and
  the same of the song and presentation fonts are keys of their own, which an older Sela passes by, and so are `_script`,
  `_opacity`, `_wrap` and `_outline` (place and join) of the same fonts; with `font_label_show=1` and
  `font_label_size=`, `font_words=1` and `font_word_list=` all are written only when not the default. A damaged value keeps the default.

Boxes of a slide are drawn with all of this (`element::paint`), but themes and the editors cannot
set capitals or these details yet (M1-05j, M1-05k, M1-05l): what
`SlideFormat::stored` leaves out needs a place in the codec, and a library or schedule version of its own.

Tests: `tests::output_fonts`, `output_fonts`, `capitals`, `settings`, `slides`, `text`,
`element::paint`. Native: `scripts/output-fonts-x11.py`, `scripts/presentation-fonts-x11.py`.

## Slide Labels (M1-16a, 2027-01-01)

Implemented-unqualified, on Linux only (EW8-OBS-056, EW8-OBS-120). Code: `src/labels.rs` (the
table), `src/operator/options/labels.rs` (its page), `bind_label_keys` in `src/main.rs`,
`row_kind` in `src/song_library.rs`.

- **Place.** A section of its own, as observed in 8.0.49. In the manual of a later version the same
  table is a menu of Main Output › Song.
- **Rows.** The names and keys of EW. Three rows are always there, at the end: no label, any other
  label, Bible verses; they have no X here, which EW shows on every row. The others are sorted by name
  on OK. Spaces, hyphens and capitals do not tell names apart, so a name cannot be there twice; a row
  without a name is none. EW has no Reset.
- **Which row a label has.** The longest name it begins with, unless a letter follows: "Chorus (soft)"
  is a chorus, "Chorusline" is not. To jump, only a number may follow: V 1 does not go to "Verse 2a".
  With the rows Verse and Verse 1, "Verse 10" is a Verse.
- **Colors.** Automatic is Sela's own tint, light or dark with the interface; EW's table has its strong
  colors there. Over a chosen color, text on Automatic is black or white. Text view, the slides under
  a Schedule item and the Song Editor show them, at once on OK. Tiles keep their plain captions.
- **Keys.** A letter, an optional number and Enter. The bindings are made from the table; B, N and P
  need Shift, since alone they are Black, Next and Previous on Live. A letter that no row has any more
  stays bound and does nothing. Rows can share a letter (END, ENDING): the first slide of either.
- **Key of Bible verses.** The number is that of a verse, up to 999; the slide on which it begins goes
  live, first in the chapter on the screen, then in the others of the passage. Best guess: EW's table
  gives S to the row, and the manual does not say what it does.
- **The page.** Tab goes through the rows and scrolls to the one it reaches. Until the settings are
  loaded there are no rows.
- **Import.** In songs from an EasyWorship library without marks for labels, a line that is a name of
  the table begins a part ([import](import.md)). The table in use when the import starts counts.
- **Settings.** One `label=key,color,text,NAME` line for each row, only when the table is not the
  default. A damaged row is left out.

Tests: `tests::slide_labels`, `labels`, `settings`, `import::ew_rtf`. Native:
`scripts/slide-labels-x11.py`.

## Where the output is (M1-16a, 2027-01-01)

Implemented-unqualified, on Linux only (EW8-OBS-056, EW8-OBS-121). Code: `src/output_place.rs`,
`src/operator/options/output.rs`, `Placement::At` and `Gpu::paint` in `src/audience.rs`.

- **Screen Margins** (Main Output › General) are pixels of the output, 0 to 2000, each at most a
  third of it, so there is always a picture. Slides are laid out for what is left and drawn to the
  pixel, never squeezed; masks, alerts and transitions keep to it, and around it is black. OK reaches
  the output that is on without starting it again: the picture, the logo too, stays as it was until the
  one made for the new size takes its place. A video is opened again in the new size. One that plays
  once goes on from its place; a background that repeats begins again; one that was paused or had
  ended stays so.
- **Custom Position** is the last row under Output monitor. The four numbers are pixels of the whole
  desktop; with a monitor chosen they show where that is and cannot be edited. A change starts the
  output again, as another monitor does. OK refuses a place that no monitor shows. One that was stored
  stays when its monitor is gone, with a note in the status row, and Live output then fails to start.
  It never takes turns with Sela by Ctrl+Space, even on the only monitor. The stage by itself takes no
  monitor that shows a part of it. Options looks for the monitors again each time it opens.
- **Foldback** (2027-01-02) has both on its own General page, with the same rules, for the stage alone: new
  margins reach it as it runs, a new position starts only the stage again, and the audience output is not
  touched. Chosen by hand, a position may lie over the audience's picture, as a monitor may. OK refuses less than
  320 by 180 pixels within the margins, which the stage cannot draw, and goes to the number that is the reason.
  When no monitor is free for the stage, Custom Position begins with empty numbers, not over Sela. While Foldback is off the numbers
  can only be read, and one that cannot be is not stored. A stored position that no monitor shows has a note
  of its own. `SELA_STAGE_MONITOR` comes before the position, as before the monitor.
- **Show live screen on startup** (Advanced) turns Live output on once, when the settings and the
  monitors are known. Not after Live was pressed before that, and not when another profile opens. It is
  off at first, where EW has it on: covering the projector is the operator's choice.
- **Settings.** `output_place=left,top,width,height`, `screen_margins=left,top,right,bottom` and
  `live_on_start=1`, and for the stage `stage_place=` and `stage_margins=`, each only when it is not the
  default. A damaged one counts as the default.

Tests: `tests::output_place`, `tests::stage_display`, `output_place`, `settings`, `output_process`,
`the_stage_avoids_every_monitor_of_a_custom_position`, `a_video_in_another_size_goes_on_as_it_was`,
`a_picture_with_margins_is_the_same_pixels_in_its_place_on_black`. Native:
`scripts/output-place-x11.py`, `scripts/stage-place-x11.py`.
