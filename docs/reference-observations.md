# EasyWorship reference evidence and Windows runbook

## Scope and status — 2026-10-04

Update 2026-10-06: the first installed run (RUN-W01-2026-10-06 below) recorded
EW8-OBS-010–012 against an unlicensed 8.0.49 install. RUN-W03-2026-10-06
then executed the static single-item W02/W03 cases and recorded
EW8-OBS-014–020. The rest of this section describes the 2026-10-04 research
checkpoint.

M0-02 partial research checkpoint; installed observation is **blocked**. No lawful
installed EasyWorship reference or Windows runner is available for this slice.
There are **zero installed observations** and no Sela compatibility or hardware
passes. This document does not change [plan gates](plan.md) or
[backlog acceptance](backlog.md). M0-01 remains independently active.

Initial reference target: EasyWorship **8.0.49 on Windows**. A public listing is
not evidence of the installed binary, license entitlement, or workflow behavior.
All OS/DPI/display/fixture/action/result/artifact fields for installed observation
remain unverified until the run below is executed. Public-page research observer:
Amp task executor, Linux x86_64 orb, 2026-10-04; full pages fetched live with
`read_web_page(forceRefetch=true)` rather than relying on search snippets.

Evidence states are separate from ticket states:

- `observed`: executed against identified installed build with durable evidence.
- `documented-only`: authoritative page says this; not installed verification.
- `unverified`: no qualifying evidence; never fill an expected result by guessing.
- `conflicting`: preserve both results and run a discriminating test.
- `approved deviation`: record explicit approval and scope; not reference parity.

Stable IDs below must not be renumbered. Append dated runs rather than overwriting
contradictions. Documentation claims can remain documented-only even after an
installed result is added in a separately identified run.

## Authoritative source register

| ID | Source, page metadata | Exact decisive evidence and limits |
| --- | --- | --- |
| SRC-01 | [Official update listing](https://www.easyworship.com/software/update), fetched 2026-10-04 | “Build 8.0.49 · Released Jun 30, 2026”; Windows and MacOS download links. Establishes public listing only. No installer downloaded or executed; no checksum/signature verified. |
| SRC-02 | [Quick Start Guide](https://support.easyworship.com/support/solutions/articles/24000020385-quick-start-guide), modified Jan 5, 2023, 3:10 PM (page timezone unspecified) | Under Preview Area: preview displays current resource/schedule selection; double-click sends to output; forward/back in Preview “does not advance them in the live output.” Under Live Area: no editing; double-click a Live slide while Logo/Black/Clear is active turns that off and resumes output. Historical guide explicitly describes version 7 views, not 8.0.49 qualification. |
| SRC-03 | [Shortcut Keys For EasyWorship 7](https://support.easyworship.com/support/solutions/articles/24000020383-shortcut-keys-for-easyworship-7), modified Nov 24, 2020, 3:43 PM (timezone unspecified) | Show Control: Page Down = Go Live; Ctrl+C toggles live text; Ctrl+B Black; Ctrl+L Logo; Home/End first/last slide; Up/Down previous/next. Editor section also assigns Ctrl+C to copy. Does not establish 8.0.49 bindings or focus dispatch/priority. |
| SRC-04 | [Screen Setup](https://support.easyworship.com/support/solutions/articles/24000020382-screen-setup), modified Feb 12, 2026, 12:49 PM (timezone unspecified) | Extended desktop separates control and audience/foldback. Windows instructions: Edit → Options → Output Monitor; Foldback has its own monitor setting. Now includes Mac instructions, despite Support 7 navigation. No explicit 8.0.49 applicability or timing/crash independence proof. |
| SRC-05 | [Toolbar](https://help.easyworship.com/Toolbar.html), help.easyworship.com, © 2026, fetched 2026-10-06; build not stated | Logo, Black and Clear are each "a toggle button"; clicking again toggles it off. Clear "clears all text and foreground elements from the live output". Live enables/disables output; when off "the audience will see the Windows wallpaper or another program". Silent on combinations. |
| SRC-06 | [Live Area](https://help.easyworship.com/LiveArea.html), © 2026, fetched 2026-10-06 | Forward/back arrows or shortcut keys advance slides; no editing in Live; "if you are currently on a Logo, Black, or Clear screen, you can double-click a slide in the Live Area to turn that off and resume Live Output." |
| SRC-07 | [Preview Area](https://help.easyworship.com/PreviewArea.html), © 2026, fetched 2026-10-06 | Preview shows the current resource or schedule selection; double-click sends to live immediately; Preview forward/back "does not advance them in the live output". Preview Area exists only in the "Preview and Live" view. |
| SRC-08 | [Helpful Shortcut Keys](https://help.easyworship.com/HelpfulShortcutKeys.html), © 2026, fetched 2026-10-06 | Show Controls: Page Down Go Live; Ctrl+C toggles text and foreground; Ctrl+B Black; Ctrl+L Logo; Right/Left next/previous slide; Home/End first/last slide; Down/Up next/previous schedule item; Ctrl+O/Ctrl+S open/save schedule; V/C/#+Enter jumps. Editor Keys: Ctrl+Enter new or split slide; Ctrl+Del deletes the selected schedule item; Ctrl+C copy. Focus dispatch between the two groups is not described. |
| SRC-09 | [Editing Images](https://help.easyworship.com/EditingImages.html), © 2026, fetched 2026-10-06 | Image right-click menu: Media Usage (background/foreground/Automatic), Aspect Ratio, Copy to Theme ▸ Song/Scripture/Presentation Theme, "Use as Logo Background" (Logo button outputs that image; clicking again turns it off), Delete, Update items in Schedule. |
| SRC-10 | [Editing Videos](https://help.easyworship.com/EditingVideos.html), © 2026, fetched 2026-10-06 | Video right-click "Set as Logo Background"; Repeating On loops "until you stop it or until you go live to something else". Mask behavior during playback not described. |
| SRC-12 | [Global song settings in EasyWorship](https://blog.easyworship.com/2019/12/04/global-song-settings-in-easyworship/) (blog, 2019-12-04; search snippet only, page returned 404 on 2026-10-06) and [Options (EW 6)](https://testportal.easyworship.com/support/solutions/articles/8225-options-ew-6-) (2015) | Auto Sizing: "Do not auto size text" or "Resize text to fit element"; with the latter, a "Normalize text size across slides" check box. Applies to older builds; 8.0.49 placement and default are not established. |
| SRC-11 | [Adding And Editing Songs](https://support.easyworship.com/support/solutions/articles/24000020402-adding-and-editing-songs), modified Sep 3, 2024, re-read 2026-10-06 (also D-UI-02) | Ctrl+Enter at a line start splits a slide; drag songs from Resources to Schedule; select a song and Go Live, or double-click it to send it directly to Live; Remove From Schedule asks for confirmation. |

Source dates, titles and quotations above are durable textual evidence, not a
mirror of proprietary manuals/assets. No community requests or marketing parity
claims are accepted as exact behavior. These pages do not resolve mask precedence,
Go Live under masks, transport continuation or global focus rules.

## Observation ledger and acceptance mapping

Every installed run must add build/About evidence, Windows build, GPU/driver,
display geometry/refresh/DPI/topology, timezone/date/observer, lawful access method
(no secrets), fixture hashes, preconditions, exact input sequence, actual result
and artifact paths. Record selection, keyboard focus, Preview, Live, audience,
mask indicators and video/audio positions independently, before and after each
action. A thumbnail is not proof of physical audience output.

| ID | Status | Claim or unresolved question | Run / acceptance owners |
| --- | --- | --- | --- |
| EW8-OBS-001 | documented-only | SRC-01 lists 8.0.49; actual installed build/OS/layout/license method unknown. | W01; M0-02, all downstream parity tests |
| EW8-OBS-002 | documented-only | SRC-02 distinguishes Preview selection/navigation from Live; exact 8.0.49 selection, double-click and edit-live behavior unknown. | W02; M0-05, M1-03, M1-09, M1-10; S02 |
| EW8-OBS-003 | documented-only | SRC-02 describes double-click in Live clearing Logo/Black/Clear; 8.0.49 target slide, transition and restoration unknown. | W03; M0-08, M1-10; S02 |
| EW8-OBS-004 | documented-only | SRC-03 names v7 shortcuts; Ctrl+C has editor/show meanings. 8.0.49 focus capture, propagation and precedence unknown. | W04; M1-03, M1-10; S02 |
| EW8-OBS-005 | unverified | Black/Clear/Logo precedence, combinations, repeat toggles, initial state, restore and Go Live under any mask. Static single-item cases since observed as EW8-OBS-015–017; the rest is EW8-OBS-020. | W03; M0-06, M0-08, M1-10; S02 |
| EW8-OBS-006 | unverified | Media/audio continue, pause, reset or restart under each mask and masked cue change; per-output scope unknown. | W03; M2-03, M2-04, M3-01, M3-04; S05/S06 |
| EW8-OBS-007 | documented-only | SRC-04 describes extended desktop/control versus output routing; actual 8.0.49 topology, focus and hotplug behavior unknown. | W05; M0-04, M0-09, M0-10; S06 |
| EW8-OBS-008 | unverified | Full menu/settings/dialog/pane/layout/editor/resource/context/drag-drop inventory and feature-family coverage. | W06; M0-02, M1-02, M5-06 and backlog family owners |
| EW8-OBS-009 | unverified | Sela Windows output continuity/control response under stalls, overload and failure. This is Sela acceptance, not inferred EasyWorship internals. | G01; M0-04, M0-06–M0-10; H/P |
| EW8-OBS-010 | observed (RUN-W01-2026-10-06) | Installed executable FileVersion 8.0.49.0, unlicensed edition; About dialog not captured. Empty Default profile main-window layout: menus, toolbar groups, Schedule/Preview/Live panes, Preview Output/Live Output strips, Resources tabs and Songs library. | W01; M0-02, M1-02, M1-10 |
| EW8-OBS-011 | observed (RUN-W01-2026-10-06) | Unlicensed output at startup: output windows already cover the non-primary laptop panel and show the logo with "NOT LICENSED FOR LIVE PROJECTION"; the Live Output strip shows the logo thumbnail and "Slide 1 of 1". | W01/W05; M0-08, M0-09, M1-10 |
| EW8-OBS-012 | observed (RUN-W01-2026-10-06) | Song editor structure and dirty-cancel prompt (Yes/No/Cancel). Slide splitting from typed text is unverified. | W01/W06; M1-05, M1-06 |
| EW8-OBS-013 | unverified | W02 Preview/Live selection, Go Live and next/previous with original fixtures. Blocked: synthetic clicks did not move focus inside the song editor, so fixtures were not created; the unlicensed edition may also restrict live projection. Single-item part since observed as EW8-OBS-014; multi-item, editing and schedule cases remain open. | W02; M1-10, M1-03 |
| EW8-OBS-014 | observed (RUN-W03-2026-10-06) | One 4-slide song: single-click in Preview changes only the Preview selection; Go Live applies the selected Preview slide; double-click in Preview applies the clicked slide; single-click on a Live slide applies it immediately; Live Output ‹ › move one slide and › stops at the last slide (no wrap); with the main window focused after a Preview click, Page Down applies the selected Preview slide and Right/Left/End/Home move Live next/previous/last/first. | W02; M1-10, M1-03 |
| EW8-OBS-015 | observed (RUN-W03-2026-10-06) | Mask truth table, button clicks from all-off: each mask toggles on/off on repeat. Black and Logo replace each other (the later press wins, the other indicator goes off); Clear stacks with either. Reachable: none, Black, Clear, Logo, Black+Clear, Logo+Clear; Black+Logo unreachable. Black shows full black, Logo shows the logo image over the whole output, Clear shows the slide background without text; Black/Logo cover a stacked Clear, and turning them off reveals the Clear state. | W03; M0-08, M1-10 |
| EW8-OBS-016 | observed (RUN-W03-2026-10-06) | Under each single mask, Go Live, Preview double-click and Live ‹ › keep the mask and its indicator while the Live pane moves; turning the mask off shows the newly applied slide. Double-click on a Live slide turns the single mask off and applies that slide (confirms SRC-06 for single masks). | W03; M0-08, M1-10 |
| EW8-OBS-017 | observed (RUN-W03-2026-10-06) | Live off with a mask on: Live indicator goes off, the mask indicator stays lit and the audience panel shows the Windows desktop; Live on returns the masked output. | W03; M0-08, M0-09, M1-10 |
| EW8-OBS-018 | observed (RUN-W03-2026-10-06) | With the main window foreground and focus in the Preview list, Ctrl+B, Ctrl+L and Ctrl+C toggle Black, Logo and Clear exactly like the buttons, and Page Down is Go Live. Behavior with focus in search, editor or dialogs is not observed (W04 stays open). | W03/W04; M1-03, M1-10 |
| EW8-OBS-019 | observed (RUN-W03-2026-10-06) | Logo source: Media → Images → + opens "Import Image Resource Item"; right-click → "Use As Logo Background" makes Logo show that image filling the output. The image menu matches SRC-09 (Media Usage Automatic ✓/Background/Foreground). Copy to Theme ▸ Song Theme creates a song theme; its "Set As Default Song Theme" re-renders the song preview with that background. With an image item (Automatic usage) live, Clear and Ctrl+C change nothing and the Clear indicator stays off. | W03/W06; M1-10, M2-03, M4-01 |
| EW8-OBS-020 | partly observed (RUN-W08-2026-12-28) | Combined-mask Live double-click and single-click under a mask: see EW8-OBS-079. Still not run: profile close/reopen with a mask; masks with motion/audio, multi-output, alerts, multi-item schedules; transition durations (only coarse settle times exist). | W03; M0-08, M2-03, M3-01 |
| EW8-OBS-044 | observed (RUN-W07A) | Songs search box shows previewed title then an empty "Search" state | W04/W07; M1-03, M1-04, M1-07b |
| EW8-OBS-045 | observed (RUN-W07A) | Live filtering, clear button, Esc, no-results state; plus B/C/L-in-search rule (UNOBSERVED, best guess) | W04/W07; M1-03, M1-04, M1-07b, M1-10 |
| EW8-OBS-046 | observed (RUN-W07A) | Word-prefix match over title, labels and lyric words | W04/W07; M1-04, M1-07b |
| EW8-OBS-047 | observed (RUN-W07A) | Result selection, double-click; Ctrl+B/L/C in search UNOBSERVED with `SelaShow && !SelaTextInput` best guess | W04/W07; M1-03, M1-04, M1-07b |
| EW8-OBS-048 | observed (RUN-W07A) | Schedule-focused arrows, Home/End, PageDown focus change | W04/W07; M1-03, M1-09 |
| EW8-OBS-049 | observed (RUN-W07A) | Preview-focused arrows, Home/End (partial) | W04/W07; M1-03, M1-10 |
| EW8-OBS-050 | observed (RUN-W07A) | Live-focused Left/Right/Home/End slides, PageDown next schedule item; PageUp target best guess | W04/W07; M1-03, M1-10 |
| EW8-OBS-051 | observed (RUN-W07A) | Boundary behavior without wrap | W04/W07; M1-03, M1-10 |
| EW8-OBS-052 | unverified (RUN-W07A) | Label jump keys; best guess states Live focus and Live target | W04/W07; M1-03, M1-10, slide-labels |
| EW8-OBS-053 | observed (RUN-W07A) | Menu inventory and Options entry point | W04/W07; M1-02, M5-06 |
| EW8-OBS-054 | observed (RUN-W07A) | Options sections and Main Output tabs | W04/W07; M5-06 |
| EW8-OBS-055 | observed (RUN-W07A) | Options text lists for Main Output tabs (VAL-REF-004) | W04/W07; M5-06 |
| EW8-OBS-056 | observed (RUN-W07A) | Slide Labels, Advanced and other Options sections as text (VAL-REF-004) | W04/W07; M5-06, slide-labels |
| EW8-OBS-057 | unverified (RUN-W07A) | Master edit reach: slide inheritance and cross-song/theme scope with implementation rule (VAL-REF-005) | W04/W07; M1-05h, themes-tab-editor, theme-model-storage |
| EW8-OBS-058 | observed (RUN-W07A) | Ctrl+A in Words keeps the Text tab reachable | W04/W07; M1-05 |
| EW8-OBS-059 | observed (RUN-W07A) | Schedule add by drag, context menu | W04/W07; M1-09, schedule-remainder |
| EW8-OBS-060 | observed (RUN-W07A) | Schedule copy/duplicate absent; multi-select and drag reorder best guesses | W04/W07; M1-09, schedule-remainder |
| EW8-OBS-061 | observed (RUN-W07A) | Library context menu, Update items in Schedule | W04/W07; M1-04, M1-09 |
| EW8-OBS-062 | observed (RUN-W07A) | Song Info tab fields | W04/W07; M1-05, song-metadata-fields |
| EW8-OBS-063 | observed (RUN-W07A) | Copyright strip on output; Administrator/CCLI best guesses | W04/W07; M1-05, song-metadata-fields |
| EW8-OBS-064 | observed (RUN-W07A) | Sort by submenu | W04/W07; M1-04 |
| EW8-OBS-065 | observed (RUN-W07A) | Delete confirmation default No | W04/W07; M1-04 |
| EW8-OBS-066 | observed (RUN-W07A) | Go Live under Black/Logo keeps the mask | W04/W07; M0-08, M1-10 |

## Windows observation runbook (W01 partial; W02/W03 single-item static cases executed)

### W01 — Access, environment and original fixtures

1. Obtain an authorized Windows operator and lawful 8.0.49 installation through
   the official supplier. Confirm About build rather than assuming the current
   download still supplies the pin. Record license/trial limitations without
   tokens, credentials or personal account screenshots. Stop if build differs;
   retain separate build records, do not relabel newer behavior as 8.0.49.
2. Use a disposable profile/service in a rehearsal space, never an active service.
   Record Windows build, CPU/RAM, GPU/driver, display connector/model/resolution,
   refresh, Windows scaling and coordinates; use extended, not mirrored, output.
   Start with operator + physical audience display. Add a distinct stage/alternate
   display only when available; record absent outputs as not run.
3. Create original A and B songs/presentations with slides A1/A2/A3 and B1/B2/B3,
   distinguishable colors/text, a separate original LOGO image, and an original
   timecoded motion clip with audible ticks. Record durations, hashes, loop and
   transition settings. Use no licensed songs, Bible text or supplier artwork.
4. Capture operator and actual audience together (camera where needed), include a
   visible action/time marker and audio recording for transport cases. Store
   reviewable redacted evidence under `.amp/in/artifacts/reference/<run-id>/`;
   this is a proposed path, no artifacts currently exist. Hash files, record
   capture method/frame rate and note dropped frames or camera limitations.

### W02 — Selection versus applied content

In every layout mode actually offered by 8.0.49 (record menu labels; do not assume
v7 mode names), reset to A1 live. Single-click B in Schedule, select B2 in Preview,
navigate Preview next/previous, select a resource, type a search, then edit/save
and cancel a copy of B. Record all state after each input and whether A1 remains
visible. Test edits to A while A is live separately. Press Go Live using its
button, then repeat from reset with Preview double-click and the installed
shortcut if confirmed. Record which selected item/slide applies and focus after
application. Navigate Live first/last/boundaries and repeat with duplicate A
schedule occurrences, preceding-item reorder/removal and live-item deletion.

Compatibility expected results remain pending installed observation. Sela's
independent invariant already requires private selection/editing not to mutate
the applied scene, and Live to follow renderer acknowledgment; do not describe
that design contract as measured EasyWorship acknowledgment behavior.

### W03 — Safety-mask truth table

Start each independent case at A1 live with all masks known off. Click controls
first; later repeat confirmed shortcuts and the documented Live double-click
exit separately. Never assume the masks are independent booleans or exclusive.
Record active indicators and visible layers; distinguish request from result.

| Matrix case | Exact sequence from reset | Required fields, all currently unverified |
| --- | --- | --- |
| Single/repeat | For each M in Black/Clear/Logo: M on → M again → M again | Visible text/background/logo; indicator; restore slide; transition |
| Ordered pairs | For all six ordered distinct pairs M,N: M → N → N → M | Precedence, replacement/stacking, restoration at every step |
| Ordered triples | All six permutations of Black/Clear/Logo, then reverse toggles | Reachable combined state and exit order; no assumed precedence |
| Masked apply | For every reachable masked state above: select B2 → Go Live → exit using recorded control sequence | Whether Go Live clears/preserves mask; selected/underlying/applied cue; exposed slide on exit |
| Masked navigation | Under each reachable state: next/previous Live; Preview double-click; Live double-click B/A slide as available | Which navigation unmasks, target slide and selection/focus changes |
| Lifecycle | With each single mask active: close/reopen disposable profile, toggle output off/on | Startup/output-enable state; last scene restoration; no assumed persistence |
| Motion/audio | Repeat single, pair and masked-apply cases with timecoded clip + ticks; include clip end and loop boundary | Presented position and audible continuation/pause/mute/restart; timeline after exit |
| Outputs | Repeat single-mask and masked-apply cases with each available audience/stage/alternate routing and alerts | Exact targeted outputs/layers and unaffected outputs; absent routes not run |

For each row write `(run, case, prestate, input, selected, focus, Preview, Live,
mask indicators, audience/stage/alternate pixels, video position, audio, poststate,
evidence timecode, status)`. If a combined state is unreachable, record the
sequence proving it, not a fabricated result. Missing/corrupt logo, failed B
preparation and rapid Go Live/mask alternation must get separate failure records.
Only observed static cases can unblock M0-08; pending media cases remain explicit
for M2. A documentation-only shortcut never fills this truth table.

### W04 — Keyboard/focus discrimination

With A1 live/B2 selected, explicitly click and record focus in Schedule, Preview,
Live, resource list, search text box and song editor; also test a modal dialog and
after Alt+Tab back from another app. Record Tab/Shift+Tab traversal and visible
focus separately from selection/live highlights. For each context test confirmed
Go Live, arrows/Home/End and mask bindings. Use Ctrl+C on selected synthetic editor
text and on show control as separate reset cases: record clipboard and audience,
including whether both change. Test typing ordinary characters in search/editor,
keyboard repeat and dialog dismissal. Do not install global bindings based on
the v7 guide. Record conflicts by context; rerun with a minimal fixture and exact
focus to discriminate. Native Sela actions/key-context tests belong to M1-03;
browser key emulation is not native qualification.

### W05 — Physical routing/focus behavior

Verify operator controls are only on the chosen operator display and the intended
cue only on the chosen audience display. Move/resize/minimize/occlude operator,
change operator focus, and move across mixed-DPI displays (record actual scaling).
Observe audience output while searching/editing. Unplug audience, record output
mapping/warnings and unaffected routes, then reconnect; repeat sleep/resume and
topology reorder. Capture whether focus is stolen or output falls onto operator.
These are observed reference behaviors, not proof of its rendering architecture
or a waiver of Sela's stricter independence/private-routing requirements.

### W06 — Full inventory continuation

Walk every backlog feature-family row, all menus/settings/dialogs/context menus,
empty/populated/error states, splitters/layout modes, resource tabs and editors.
Record each item's installed availability, exact labels, selection/focus and
drag/drop sequence (source, insertion target, autoscroll, cancel, modifiers).
Distinguish absent in 8.0.49 from inaccessible due to entitlement/hardware. Assign
new observation IDs and owner tickets; propose uncovered child tickets for the
backlog owner rather than silently dropping workflows. W02–W05 are a focused
subset, not an exhaustive M0-02 audit or permission to close its checkboxes.

## G01 — Sela M0-10 acceptance handoff (also not executed)

After native Windows Sela spike prerequisites exist, use the same named physical
dual-display setup and original fixtures. Link candidate commit, dependency pins,
backend/process design, build commands, diagnostics and evidence. Execute text +
image composition, cut/fade, reference-qualified masks/Go Live, mixed DPI,
hotplug/sleep/surface recovery, deliberate UI stalls, preparation overload and
renderer failure. Use controlled fault injection in the disposable Sela spike;
do not inject arbitrary failures into proprietary reference internals.

- During declared UI stalls (e.g. 100/500/2000 ms, repeated with recorded counts),
  measure physical motion continuity/frame intervals independently of control
  latency. Static output alone cannot prove frame pacing. Record distributions,
  sample counts, capture resolution and limits; submission times are not scanout.
- Separately timestamp input/request, command acceptance, renderer apply/ack and
  visible cue. Under overload verify bounded queues, safety capacity, rejection
  of failed/stale preparation and preservation of previous valid scene.
- Contrast operator-window occlusion, UI-thread stall, operator process exit,
  renderer exit and device/surface loss. Record actual survivable boundary; a
  thread is not process-crash isolation, and process separation is not GPU-loss
  isolation. Check controls recover, output routing stays intentional and stale
  cues do not reappear after restart.
- Failures need corrective tickets and reruns. Retain provisional plan budgets
  until workload/hardware/percentile boundaries are declared; do not invent new
  pass thresholds here. Linux/offscreen/native automation can supplement but
  cannot replace Windows H/P. M0-10 entry-to-M1 approval remains unchanged.

## Smallest unblock action

Arrange an authorized Windows operator with lawful **8.0.49**, two physical
displays and capture capability. Execute W01, then W02 and W03 static cases,
append identified results/artifacts and map only those proven workflows to tests.
Follow with W04/W05 and exhaustive W06; qualify Sela independently with G01 when
M0-03/M0-08/M0-09 are ready. No installed access, masks, focus, display timing,
provider rights or parity is inferred from this documentation checkpoint.

## RUN-W01-2026-10-06 — First installed observation (partial W01)

- Date/observer: 2026-10-06 ~11:00 +07:00, Droid agent on the owner's machine,
  owner present and authorizing. Lawful access: owner installed the free,
  unlicensed EasyWorship 8 download; no account, key or license dialog was
  touched. Registry display name "EasyWorship 8", version 8.0.49; executable
  `D:\Program Files\EasyWorship 8\EasyWorship.exe` FileVersion 8.0.49.0,
  ProductVersion 8.0. Help → About was not captured (menu popups do not render
  through the window-scoped capture), so the About build remains unconfirmed.
- Host: Windows 11 Home Single Language 25H2 build 26200.9457 (registry
  ProductName still reads "Windows 10"), i7-14650HX, 48 GB, Intel UHD + RTX 4060
  Laptop. Displays as in output-spike.md: DISPLAY5 2560x1440 at 125% primary,
  laptop DISPLAY1 2560x1600 at 175% left of it, DISPLAY6 1920x1080 at 100%.
  Extended desktop. EasyWorship windows are per-monitor DPI aware.
- Method: `scripts/reference_win.py` lists the EasyWorship PID's windows and
  captures one HWND at a time with PrintWindow, so no other application's
  content enters the evidence. Artifacts (ignored, local):
  `.amp/in/artifacts/reference/ew8-w01/`: `main-restored.png` (SHA-256 prefix
  2202935A6758114F), `live-output-initial.png` (F597AEDD58984D14),
  `song-editor-new.png` (529294CE345D831D), `editor-cancel-confirm.png`
  (980C71F8D75CAD61). Profile "Default", 0 songs, nothing saved.

Observed, EW8-OBS-010 (main window, empty profile, maximized on the primary):

- Menu row: File, Edit, Live, Profiles, View, Help. Dark theme by default.
- Toolbar left: New ▾, Open ▾, Save (disabled while empty), Web, Remote ▾
  (disconnected icon). Toolbar right: Go Live, Alerts ▾, Logo, Black, Clear,
  Live. Labels sit under icons. This matches D-UI-01 plus a separate menu row.
- Upper area, left to right: Schedule (header has a view-mode toggle ▾ and a
  gear ▾), Preview (view-mode ▾), Live (view-mode ▾). At this window size the
  widths are about 25% / 53% / 22% of the window.
- Preview and Live each end in an output strip: "Preview Output" with a black
  thumbnail and ‹ › arrows; "Live Output" with the current output thumbnail,
  "Slide 1 of 1" and ‹ › arrows.
- Resources: tabs Songs, Scriptures, Media, Presentations, Themes; right end
  has + and ▶. Songs tab: left tree SONGS → All Songs (selected), ONLINE →
  SongSelect, COLLECTIONS, MY COLLECTIONS, with +▾ and gear▾ below it; the list
  has columns Title, Author, Copyright; the footer has +, gear▾, a centered
  "0 songs" count and a view-mode ▾ at the right.

Observed, EW8-OBS-011 (unlicensed output): before any Go Live, three
"Live Output" and three "LayeredWindow" windows cover the laptop panel at
2560x1599 physical (one row short of the 1600 panel height). They show the
EasyWorship logo with "NOT LICENSED FOR LIVE PROJECTION" on black. EasyWorship
chose the non-primary laptop panel without being asked.

Observed, EW8-OBS-012 (song editor via the Songs footer +): window "Song Editor
- Untitled" with a Title field; Words/Slides tabs; slide row 1 with "label" and
"song" placeholders; toolbar Text, Scripture ▾, Shape ▾, Media ▾, then Format,
Animate, Presentation; WYSIWYG canvas reading "Double click to edit song" with a
"copyright" strip, 32% zoom slider; footer Apply (disabled until a change), OK,
Cancel. Cancel after edits asks "You have unsaved changes. Would you like to
save changes before closing?" with Yes/No/Cancel; No discarded the draft.

Not observed: synthetic mouse clicks on the editor's Title field did not move
keyboard focus; typed text landed in the slide label/body unpredictably, so no
fixture songs were created and slide splitting stays unverified (D-UI-02
documents Ctrl+Enter). W02–W06 did not run. Next: create fixtures A/B by hand
with the owner (or via an import file), then run W02 with Go Live, Preview
double-click and next/previous, noting what the unlicensed edition permits.

## RUN-W03-2026-10-06 — Static W02/W03 cases on one song

- Date/observer: 2026-10-06 13:26–13:40 +07:00, Droid agent on the owner's
  machine with the owner's authorization; the owner created the song and left
  the machine to the automation. Same install and host as RUN-W01. Output
  window: the laptop panel, rect (-2560,-146)–(0,1453), 168 DPI; main window
  maximized on the 120 DPI primary.
- Fixtures: song "waeqwe", 4 slides of placeholder text typed by the owner
  (no licensed lyrics). Original images generated for this run:
  `explore/sela-w03-logo.png` (orange 1920x1080 with a blue square, SHA-256
  prefix CD895BD8FDB3EAE4) as logo, and `explore/sela-w03-background.png`
  (green stripes, AFC69C3FFFCFAE36) as the default song theme background, so
  Clear (background only) differs from Black.
- Method: `scripts/reference-w03-windows.py run`. Input goes only to the
  EasyWorship PID's main window after a foreground check. Each step captures
  the Live Output window's screen rectangle until three identical frames,
  reads the toggle indicators (blue fill) from a PrintWindow toolbar crop and
  writes one JSONL row. Rows hash the output above the taskbar strip, which
  Windows keeps over the output's bottom edge. Per-case contact sheets show
  toolbar, Live pane and audience per step. Artifacts (ignored, local) in
  `.amp/in/artifacts/reference/ew8-w03/`: `RUN-W03-20261006-133553.jsonl`
  (165 rows, C703BBA1F4F56736), 32 `RUN-W03-20261006-133553-*-sheet.png`
  files and per-step `*-output.png` images.
- First attempt `RUN-W03-20261006-132625.jsonl` (0A593B12BA15D948) is kept
  but not used for mask rows: importing the logo left the Media tab active, so
  Preview and Live held the image item rather than the song. It is the source
  of the image-item Clear finding in EW8-OBS-019. Returning to the Songs tab
  restores the song preview.
- The unlicensed "EASYWORSHIP / NOT LICENSED FOR LIVE PROJECTION" watermark is
  drawn over every state, including Black and Logo. It did not hide any
  result: text, background, black and logo remain distinguishable.

Output classes by hash: slides s1–s4 (green with text), BG (green, no
text), BLACK, LOGO and DESKTOP. Indicators: B Black, C Clear, G Logo, V Live.
Every case starts at s1 live with all masks off, read back from indicators.

| Case | Inputs from reset → observed output [indicators] |
| --- | --- |
| Selection | Preview 2 → s1 [V]; Preview 3 → s1; Live slide 3 → s3; Live › → s4; › → s4; ‹ → s3; Preview 1 double-click → s1 |
| Single | Black → BLACK [BV] → s1 [V] → BLACK; Clear → BG [CV] → s1 → BG; Logo → LOGO [GV] → s1 → LOGO |
| Pairs | Black, Clear, Clear, Black → BLACK [BV], BLACK [BCV], BLACK [BV], s1. Black, Logo, Logo, Black → BLACK, LOGO [GV], s1, BLACK. Clear, Black, Black, Clear → BG, BLACK [BCV], BG [CV], s1. Clear, Logo, Logo, Clear → BG, LOGO [GCV], BG, s1. Logo, Black, Black, Logo → LOGO, BLACK [BV], s1, LOGO. Logo, Clear, Clear, Logo → LOGO, LOGO [GCV], LOGO [GV], s1 |
| Triples | All six orders then reverse are consistent with the pair rule. Example Clear, Black, Logo, Logo, Black, Clear → BG, BLACK [BCV], LOGO [GCV], BG [CV], BLACK [BCV], BLACK [BV] |
| Masked apply | Each mask on → Preview 2 + Go Live: mask unchanged → mask off: s2. Each mask on → Preview 3 double-click: mask unchanged → mask off: s3 |
| Masked nav | Each mask on → Live › and ‹: mask unchanged → Live slide 2 double-click: s2 [V], mask indicator off |
| Lifecycle | Each mask on → Live off: DESKTOP, mask indicator still lit, V off → Live on: mask output again → mask off: s1 |
| Shortcuts | Ctrl+B, Ctrl+L, Ctrl+C twice each: same as the buttons. Preview 3, Page Down → s3; Right → s4; Left → s3; End → s4; Home → s1 |

Coarse timing: inputs that changed the output settled 0.83–1.03 s after the
input (this includes about 0.2 s of stability detection), and unchanged
outputs 0.34–0.41 s. This is consistent with a default fade but does not
measure a transition duration.

Interpretation for Sela, provisional where marked: model masks as a cover
(None, Black or Logo; a new cover replaces the old one) plus an independent
Clear flag. Draw the cover if set, else the background-only slide if Clear is
set, else the full slide. Go Live and navigation change the underlying slide
and keep masks. Live double-click clears masks; clearing both cover and Clear
in a combined state is provisional (EW8-OBS-020). Output off keeps mask state.

## RUN-W06E-2026-10-06 — Song Editor Words/Slides (partial W06)

- Date/observer: 2026-10-06 ~16:30 +07:00, Droid agent on the owner's machine
  with the owner's authorization (owner chose agent-driven observation). Same
  install and host as RUN-W01. Editor window "Song Editor - …", class
  `FMTForm_PresentationEditor`, default 1292x750 physical at 120 DPI.
- Fixtures: the owner's placeholder song "waeqwe" (edited, then Cancel → No;
  not saved) and a new untitled song with original placeholder text ("Line
  one", "Chorus words", …), also discarded with Cancel → No. Nothing was saved.
- Method: local ad-hoc driver (`.amp/in/explore/ew.py`, not committed) using
  `scripts/reference_win.py` PrintWindow captures, `mouse_event` clicks and
  Unicode `SendInput` typing to the editor after a foreground check. Popup menus
  render only after the cursor hovers them; they were captured from the screen.
  Artifacts (ignored, local): `.amp/in/artifacts/reference/ew8-w06-editor/`
  `07-editor-waeqwe.png` … `35-confirm2.png`.

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-021 | observed (RUN-W06E) | Editor layout: Title field (placeholder "Title") top-left inside the toolbar with Import ▾, Print, Spell check ▾, Undo ▾ icons under it; then Text, Scripture ▾, Shape ▾, Media ▾; right end Format, Animate, Presentation. Left pane tabs Words / Slides with + at its bottom-left; right pane the rendered slide (theme background, theme text, "copyright" strip) on a dark surround, with a text tool icon, contrast icon and zoom slider (32%) below it. Footer: "Apply changes to items in schedule" checkbox, Apply (disabled until a change), OK, Cancel. Library row right-click: New Song..., Edit Song..., Delete, Update items in Schedule, Sort by ▸, Refresh. |
| EW8-OBS-022 | observed (RUN-W06E) | Words is one continuous document of slides. Each slide row: number, slide icon, a label line (bold; grey italic "label" placeholder when empty) and lyric lines ("song" placeholder). A labeled slide starts a bordered group; following unlabeled slides join it. Group color follows the label kind: Verse (and unrecognised text) blue, Chorus and Pre-Chorus rose, Bridge and Tag purple, Ending dark red, Intro green. The selected slide's number cell is highlighted. Ctrl+A selects the whole Words document. |
| EW8-OBS-023 | observed (RUN-W06E) | Editing: a new song focuses slide 1's label. Clicking text places the caret and selects that slide; the preview shows the caret's slide and updates per keystroke. Enter inserts a line in the same slide; a blank line does not split. Ctrl+Enter splits at the caret: the text after it becomes a new unlabeled slide right after (same group), the line break before the caret is dropped, the caret moves to the new slide, slides renumber. Down from a label moves into its lyrics, Up from the first lyric line into the label. Typing a label on an unlabeled slide starts a new group there. The Words + appends an empty slide as its own group and selects it; an empty slide previews as "Double click to edit song". Ctrl+Z undoes in typing groups. Cancel with changes asks Yes/No/Cancel (EW8-OBS-012). |
| EW8-OBS-024 | observed (RUN-W06E) | Slides tab: narrower left pane, vertical list of rendered slide thumbnails with the number at the left and a caption bar below each one, filled with the label kind color and showing the label, or "Slide N" (grey italic) when unlabeled; the selected slide has a blue rounded frame. |
| EW8-OBS-025 | observed (RUN-W06E) | Canvas: single-click on the song text selects its text box (covers the whole slide; eight handles and a rotate handle); double-click enters in-place text editing with a caret. Right-click on the box: Edit Points, Bring to Front, Send to Back, Align Elements ▸, Distribute Elements ▸, Cut, Copy, Paste, Paste Without Formatting, Duplicate, Lock, Reapply Layout to Element. |
| EW8-OBS-026 | superseded (RUN-W06G) | Toolbar buttons (Title field, Media ▾, Format) ignored synthetic `mouse_event` and absolute `SendInput` clicks, so Format/Animate/Presentation panels, font, size, color, style, alignment and background controls were not observed. Help "Edit a Song" (help.easyworship.com, © 2026, build not stated) documents font selector, auto sizing, font size, color, Bold/Italic/Underline/Shadow/Outline, horizontal and vertical alignment, indent, Reset Styles, Theme, Masters tab and Inspector background fill per song or slide. Needs the owner to click, or another input path. |

## RUN-W06G-2026-10-06 — Song Editor Format pane (partial W06)

- Date/observer: 2026-10-06 ~18:50–19:40 +07:00, Droid agent on the owner's
  machine with the owner's authorization; same install and host as RUN-W06E.
  The owner restarted EasyWorship and reopened the editor during the run; the
  editor was used at 1292x750 and maximized (2578x1398 physical, 120 DPI).
- Fixture: the owner's placeholder song "waeqwe". Every editor session was
  closed with Cancel → No (Yes/No/Cancel "You have unsaved changes…"); nothing
  was saved.
- Method: the RUN-W06E local driver plus local probes (`.amp/in/explore/`,
  not committed): `mouse_event` clicks, wheel, screen grabs, pixel samples.
  Notes `.amp/in/explore/ew-format-notes.md`; captures (ignored, local)
  `.amp/in/artifacts/reference/ew8-w06-editor/g11…g45` and
  `.amp/in/artifacts/reference/ew8-w06g-format/`.
- Input caveats (tooling, not EasyWorship semantics): the editor opened by the
  driver before the restart ignored all toolbar input (`mouse_event`, held
  `SendInput`, `PostMessage`, touch injection; `WM_NCHITTEST` was `HTCLIENT`,
  no overlay window, UI Automation exposes only the `Editor_Output` child).
  After the restart toolbar clicks worked. With the Format pane open, the
  toolbar buttons' hover/click area reached about 100 px below the drawn
  toolbar (over the pane's tab row and Style|Layout toggle), and clicks on
  B/I/U reopened the font list about 100 px above them, also after
  minimize/maximize and in a fresh editor. These controls were read from
  captures; their click behavior is not recorded.

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-027 | observed (RUN-W06G) | Format is a toolbar toggle that docks an inspector pane at the right (canvas zoom 32% → 25% at 1292x750); a second click closes it. Its content follows the canvas selection: a selected element shows tabs Style \| Text \| Arrange; no canvas element selected shows the Slide pane (with a Text tab beside it after selecting a slide in Words). The pane reopens on the last tab and scroll position. Selecting the box while the pane is closed does not open it. Animate opens a Transition pane instead (Blend, Change, Preview ▸, Duration 00:500, Show More; Slide Timing: Advance ▾ On Click, Delay, Loop Slide, Always start slide from beginning [x]). Media opens a docked Videos panel. |
| EW8-OBS-028 | observed (RUN-W06G) | Text › Style, FONT section: family dropdown (alphabetical installed fonts; each row shows the name in the UI font and a sample in that font); Size dropdown showing "Auto" with A▾/A▴ step buttons; Color swatch ▾; B, I, U, superscript, subscript; decrease/increase indent; horizontal align left/center/right; vertical align top/middle/bottom. The Size menu has header "Auto Sizing", radios "Do not auto size text" / "Resize text to fit element", then "Reset Size". Choosing "Do not auto size text" turns Size into an editable number showing the size the fit had produced (78 on this slide). Color popup: tabs Swatches \| Spectrum \| Values, a grey ramp row above a hue × lightness grid, and a Hex Value field (#FFFFFF). |
| EW8-OBS-029 | observed (RUN-W06G) | Text › Style continues: OUTLINE type ▾ (None, Outer, Center, Inner), color, join ▾ (Round, Square, Bevel), Size slider + spin, Opacity slider + spin; SHADOW mode ▾ (None, Enabled), color, Angle dial + spin, Offset, Blur and Opacity slider + spin; BULLETS Indent Level, Bullet Style ▾ (None). The theme defaults on this install's song box: Tahoma, Auto (resize to fit), white, Bold on, centered both ways, Outline Outer black Round 7 / 100, Shadow Enabled black angle 315 offset 18 blur 9 opacity 90. |
| EW8-OBS-030 | observed (RUN-W06G) | Text › Layout: MARGINS Left 23, Right 23, Top 14, Bottom 14; TEXT LAYOUT Vertical Align ▾ (Center), Rotate dial + spin + flip H/V; AUTO SIZING radios "Do not auto size text" / "Resize text to fit element" with the sub-option "Normalize text size across slides" [x]; TEXT FORMATTING Word Wrapping [x], Capitalize all words [ ], Capitalize first word of each line [ ]. |
| EW8-OBS-031 | observed (RUN-W06G) | Style tab (element): FILL, BORDER, SHADOW, REFLECTION dropdowns (None) and ELEMENT OPACITY slider + spin (100). Arrange tab: Back \| Front, Backward \| Forward; align left/center/right and top/middle/bottom; distribute (disabled for one element); Dimensions Left 0, Top 0, Width 2304, Height 1440 (the song box covers the whole slide), Constrain Proportions; Rotate + flip; Lock \| Unlock. |
| EW8-OBS-032 | observed (RUN-W06G) | Slide pane: Slide Layout thumbnail with "Master" ▾; Theme Elements (Show/Hide) checklist song [x], scripture [ ], copyright [x]; Background: Media Fill ▾ with thumbnail and name, Select Media…, Media Usage ▾ (Background), Aspect Ratio Auto + ▾ (Stretch), Repeating Auto (disabled), Rotate + flip H/V, Volume (disabled for an image), Opacity 100; Edit Slide Layouts at the bottom. |
| EW8-OBS-033 | observed (RUN-W06G) | Formatting scope is per slide: Shadow → None on slide 1 removed the shadow on slide 1 only; slide 3 kept Shadow Enabled, and slide 1 kept None after switching away and back. Apply became enabled once the box was selected and the Format › Text pane shown, before any value changed. A reopened editor shows the saved/theme values again (unsaved changes are discarded with Cancel → No). Not observed: a way to apply formatting to all slides at once (multi-select, Masters, Reset Styles, Reapply Layout to Element), what is saved, schedule/live rendering of a formatted song. |

## RUN-W06H-2026-10-07 — Ctrl+A whole-song formatting (partial W06)

- Date/observer: 2026-10-07 +07:00, Droid agent on the owner's machine with
  the owner present and authorizing; same install and host as RUN-W06G. The
  owner opened and maximized the editor himself (2578x1398 physical, 120 DPI);
  it was later restored to 1816x1005 (cause not recorded).
- Fixture: the owner's placeholder song "waeqwe" (four slides: "etsaer",
  two unlabeled, "sadsdasd"). The owner closed EasyWorship himself at the end;
  the agent saved nothing (its final Cancel click found no editor window).
- Method: the RUN-W06E driver through a local wrapper
  (`.amp/in/explore/ewh.py`, not committed). Captures (ignored, local):
  `.amp/in/artifacts/reference/ew8-w06h-format/h00…h08`.
- Input caveat (tooling): a synthetic `mouse_event` click and a hover-then-click
  on Italic both focused the font-family field instead (the RUN-W06G
  B/I/U quirk). The owner clicked Italic with the real mouse.
- The owner ended the run after EW8-OBS-035, reporting that with Ctrl+A every
  formatting choice (font and the rest) applies to all slides. Undo of a
  whole-song format change, typing over the selection, slider/dial drags and
  the Size step amount were not observed.

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-034 | observed (RUN-W06H) | Ctrl+A with the caret in slide 2's lyrics selects the text of every Words row (labels and lyrics of all slides, empty labels shown as selected gaps) and moves the caret to the end of the last slide; the preview follows that slide. The selection stays (grey) while a Format pane control has focus (h02, h03). |
| EW8-OBS-035 | observed (RUN-W06H) | With everything selected, Italic (owner's real click) made every slide italic: all Words rows render italic and every Slides thumbnail shows italic text (h05, h06). In the same run the family became Agency FB on every slide after the stray font-field focus; the agent did not choose it, so the trigger is unrecorded, but the change applied to all slides. The Slides tab shows every thumbnail selected and the Format pane shows only the Slide tab (no Text tab) while all slides are selected (h06). Owner-reported (not separately observed): every Format pane choice applies to all slides after Ctrl+A. |
| EW8-OBS-036 | observed (RUN-W06H) | Switching Words → Slides → Words ends the whole-song selection: Words shows only a caret at the end of the last slide, and the Text pane shows that slide's values (Agency FB, B and I on) (h07). One Ctrl+Z then changed no visible format (h08); what it undid is unrecorded. |

## RUN-W06I-2026-10-07 — Slide pane background and the Master layout (partial W06)

- Date/observer: 2026-10-07 +07:00, Droid agent on the owner's machine with
  the owner authorizing; same install and host as RUN-W06G. The owner had
  opened a new song editor ("Song Editor - Untitled", maximized 2578x1398
  physical, 120 DPI) with the Format pane on the Slide tab. The owner made
  steps i01–i04 with the real mouse, then went away; the agent drove the
  rest with synthetic clicks.
- Fixture: the new, untitled song (one empty slide, then two). The installed
  theme is "sela-w03-background" (the RUN-W03 image as its background).
  Images in Media › Images: "sela-w03-background" and "sela-w03-logo". The
  agent closed the editor with Cancel → No (i21); nothing was saved.
- Method: the RUN-W06E driver through a local wrapper
  (`.amp/in/explore/ewi.py`, not committed). Popups are separate
  `FMTsdPopupForm` windows that `PrintWindow` captures as blank, so they
  were captured with a screen grab of the popup rectangle only. Captures
  (ignored, local): `.amp/in/artifacts/reference/ew8-w06i-background/i00…i21`.
- Input caveat (tooling): the first synthetic click on Slide Layout ▾ opened
  an empty popup. After Edit Slide Layouts, synthetic clicks on the Fill ▾
  were ignored (the RUN-W06G quirk), so master edits were not observed.
- Owner-reported before the run: Aspect Ratio offers Maintain, Stretch and
  Zoom; the master theme is reached from the Slide tab.

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-037 | observed (RUN-W06I) | Slide Layout ▾ opens "Select a Layout" with one entry, "Master" (checked, black thumbnail), and a "< Change Theme" link (i02). The Master is a layout of the song's theme, not a separate song setting. |
| EW8-OBS-038 | observed (RUN-W06I) | Background fill ▾ lists None, Color Fill, Gradient Fill, Media Fill (i03). Color Fill shows a color swatch ▾ (blue, `#0000FF`, on first choice) and Opacity 100; the media rows disappear and Apply becomes enabled (i04). Switching back to Media Fill shows "None" with a black background: the earlier image is not kept (i05). |
| EW8-OBS-039 | observed (RUN-W06I) | Select Media… opens a picker: a category ▾ (MEDIA Videos, Images, Feeds; COLLECTIONS ▸; MY COLLECTIONS ▸, Videos first and empty here), a search field, and a grid of thumbnails named without extensions (i06–i08). No import control. One click on a thumbnail chooses it and closes the picker; the pane shows the thumbnail and name (i09). |
| EW8-OBS-040 | observed (RUN-W06I) | Aspect Ratio ▾ lists Maintain, Stretch, Zoom (i10). Choosing an image resets it to Auto (highlighted) + Stretch, which stretches a 16:9 image over the 16:10 (2304x1440) slide (i09). Choosing an aspect turns Auto off (i05, i11). Maintain letterboxes the image with black bars (i11). What Auto means beyond showing Stretch is unrecorded. |
| EW8-OBS-041 | observed (RUN-W06I) | A background is per slide: with slide 1 set to the logo image, a new slide (+) shows the theme's background (sela-w03-background, Auto + Stretch), not slide 1's (i12). The new slide's pane shows only the Slide tab. The slide context menu offers New Slide, Duplicate Slide, Delete Slide, Cut, Copy, Paste, Paste Without Formatting; no revert or reset of the background (i13). |
| EW8-OBS-042 | observed (RUN-W06I) | After Ctrl+A in Words, the Slide pane shows blank values where slides differ: Media Fill with an empty thumbnail and no name, an empty aspect with Auto off, an empty Theme Elements list (i14). Choosing Color Fill then gave every slide the blue fill (slide 1 sampled `0000ff`, slide 2 in the preview; i16, i17). |
| EW8-OBS-043 | observed (RUN-W06I) | Edit Slide Layouts opens a "Layouts ⊗" tab beside Words and Slides with a "Theme - sela-w03-background ▾" selector and one layout card "Master" (black thumbnail). The canvas shows sample lyrics ("song text line one…four") and a "Song Title Example - Author / © 2014 Publishing Company Copyright" footer over the theme background; the pane shows only a Slide tab with Theme Elements and the Master's Background (Media Fill sela-w03-background, Auto + Stretch, Opacity 100) (i19). Not observed: whether a Master change reaches slides without their own background, whether it changes the theme for other songs, and how the Layouts tab closes. |

## RUN-W07A-2026-10-08 — Foundation and Sunday-core unknowns (W04 search, keys, Options, editor, schedule)

- Date/observer: 2026-10-08, Droid agent (mission worker) on the owner's
  machine. EasyWorship 8.0.49.0, unlicensed edition (the "About EasyWorship"
  registration nag was dismissed with Continue at window pixels (574,353),
  96 DPI). Main window `FMTFormEZWorshipMain` "EasyWorship - Default" 1936x1048
  physical at 96 DPI on DISPLAY6; Song Editor 2578x1398 at 120 DPI.
- Fixture: the single library song "waeqwe" (labels "etsaer" and "sadsdasd",
  gibberish lyrics such as "wqeqwewe", "qweqwe", "fedwfeq2fqef"). No song was
  added, edited-and-saved or deleted; the schedule held three drags of that
  song. The Song Editor and the Delete confirmation were cancelled; on exit
  EW asked "The current Schedule is not saved. Would you like to save it
  now?" (Yes / No / Cancel) and the agent chose No. Nothing was saved; no EW
  data directory was written. EW closed via WM_CLOSE and `Get-Process
  EasyWorship` was empty.
- Method: local drivers in `.amp/in/artifacts/ew-w07-driver/` (`w07.py` wrapping
  `.amp/in/explore/ew.py`; `crop.py`, `montage.py`, `grabrect.py`, `drag.py`),
  PrintWindow captures plus screen grabs for popups. Captures (ignored,
  local): `.amp/in/artifacts/ew-w07a-search/`, `ew-w07b-keys/`,
  `ew-w07c-labeljump/`, `ew-w07d-options/`, `ew-w07f-editor/`,
  `ew-w07g-schedule/`, `ew-w07h-update/`, `ew-w07i-songs-menu/`,
  `ew-w07j-boundary/`, `ew-w07k-golive-masks/`, `ew-w07-nag/`.
- Input caveats (tooling, not EW semantics): toolbar buttons (Go Live, Logo,
  Black, Clear) ignore synthetic mouse clicks (the known toolbar quirk), so
  masks were driven with Ctrl+B / Ctrl+L and Go Live with the Live menu
  (Alt+L, Down, Enter). Top menus open only with Alt+letter; a menu opens
  upward and is cut off when the window is maximized, so menus were read at the
  800x600 restored size. Library-pane clicks that missed a control are
  noted below where it matters.
- Only one song exists, so search ranking, multi-hit lists and Sort by effects
  on order could not be observed.

### W04 library search box (topic 1)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-044 | observed (RUN-W07A) | Songs search box lives at the bottom of the Songs pane, left of it a magnifier/menu icon; placeholder "Search". When the pane first showed the box it displayed the previewed song title ("waeqwe") with the whole text selected and ignored typed keys (typed letters were dropped); clicking the left icon switched it to the empty "Search" field that accepts text. Likely a "current item" display state versus a search state; trigger not isolated (UNOBSERVED exact rule). Best guess for Sela: a plain empty search field, no title echo. |
| EW8-OBS-045 | observed (RUN-W07A) | Live filtering: the list updates after each keystroke, no Enter, minimum length 1 ("w" matches). A "clear" ⊗ button appears at the right of the box while it holds text; clicking it (or Ctrl+A then Backspace, or Esc) empties the box and restores the full list. Focus stays in the box while typing. No-results state: the list is empty with no message text, no "no results" row (typing "z" or "zq"). Enter in the box did nothing visible (no list change, no preview/live change). |
| EW8-OBS-046 | observed (RUN-W07A) | Match rule: case-insensitive **word-prefix** match over title, slide labels and lyric words. Matches: "w", "WAE", "waeqwe" (title word prefix); "qwe", "qweq" (lyric word "qweqwe"); "ets", "etsa" (label "etsaer"); "sad", "sads" (label "sadsdasd"). Non-matches: "aeq", "ae" (substrings inside "waeqwe" do not match), "z". Not a substring match. Whether the field is "contextual" beyond title+lyrics+labels (author, copyright) is UNOBSERVED (single song with empty metadata); best guess: same word-prefix rule over Title/Author/Copyright and lyrics. |
| EW8-OBS-047 | observed (RUN-W07A) | After a search, selection/focus: a click on the result row selects it into Preview; double-click sends it to Preview and Live. Down in the box was not shown to move into the list (UNOBSERVED). **Mask keys while the search box has focus (VAL-REF-001):** plain letters B, C and L were never typed into the box in RUN-W07A (only w, WAE, qwe, ets, sad, z, zq and similar), so whether plain B/C/L typed there toggles Black/Clear/Logo is UNOBSERVED (no new EW run was made). Best guess and Sela rule: plain typing in a text field never toggles a mask; B/C/L become characters in the box. Ctrl+B, Ctrl+L and Ctrl+C with focus in the search box are UNOBSERVED (EW8-OBS-018 observed them only with focus in the Preview list). Best guess and Sela rule: they follow the `SelaShow && !SelaTextInput` key-context policy in `docs/operator-shell.md`, so while the box has focus Ctrl+C is text copy and Ctrl+B/Ctrl+L do not toggle masks; masks stay reachable from the toolbar buttons and from the list/pane contexts. Owners: M1-03, M1-04, M1-07b, M1-10. |

Implementation implications (M1-07b): live filter from 1 character is EW
behaviour; the owner decision is FTS only for >=2 chars, so Sela shows the full
list for 1 character and records it as a deliberate deviation. Use word-prefix
matching on title, labels and lyric words, not substring. Esc and ⊗ clear;
empty result shows an empty list.

### Arrow/page/home/end semantics (topic 2)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-048 | observed (RUN-W07A) | Schedule focused (three song items): Up/Down move the selected item one step, End selects the last item, Home the first (no wrap at the ends); Preview and Live do not change when only the selection moves. PageDown moved the selection down one item and its highlight turned grey (focus left the Schedule); a following PageUp did not move it back. The exact focus target after PageDown is UNOBSERVED. Right/Left in the Schedule had no visible effect. |
| EW8-OBS-049 | observed (RUN-W07A) | Preview focused (song with 4 slides): Home selects slide 1, End slide 4, Up moved slide 2 → 1; Down at slide 2 did not move it (once; may step through lines inside a slide, UNOBSERVED); Right/Left did not change the slide from slide 1; PageDown left the slide and turned the highlight grey. Treat Preview arrows as partially observed. |
| EW8-OBS-050 | observed (RUN-W07A) | Live focused: Right goes to the next slide (s2 → s3), Left to the previous (s3 → s2); Home → slide 1, End → slide 4; Up and Down did not change the slide. PageDown from slide 2 loaded the **next Schedule item** into Live at its slide 1 (the schedule items were the same song three times); PageUp at slide 1 did not change it. This resolves the help-page conflict as: Left/Right (and Home/End) move slides, PageDown/PageUp move schedule items; Up/Down are not slide navigation in Live. Best guess, not observed: PageUp at slide 1 did nothing here because the previous schedule item did not exist or the item was the first one; the PageUp target (previous schedule item, mirroring PageDown) was not observed. Sela rule: PageUp loads the previous schedule item at its slide 1. |
| EW8-OBS-051 | observed (RUN-W07A) | Boundaries: with slide 4 (last) live, Right stayed on slide 4 twice (no wrap, no automatic jump to the next item); with slide 1 live, Left stayed on slide 1 (no previous item). The schedule selection did not change. Advancing across items is by PageDown (EW8-OBS-050) and by Go Live with Options › Advanced "Advance Schedule after Go Live is pressed". |

Implementation implications (M1-02/M1-03): Left/Right = prev/next slide with
no wrap or item crossing; Home/End = first/last slide of the live song;
PageDown/PageUp = next/previous schedule item (loads slide 1); Up/Down in the
Schedule move the selection. Preview Up/Down and PageUp-in-Schedule remain
open (best guess: Up/Down = line step, PageUp mirrors PageDown).

### Label jump keys (topic 3)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-052 | unverified (RUN-W07A) | Plain keys V, then 2, then Enter, and C, Enter, and 3, Enter with Live focused and slide 2 live changed nothing. The fixture's labels ("etsaer", "sadsdasd") are not recognised label kinds and a new labelled song cannot reach Live without saving, so a real "V,1,Enter" jump could not be tested. Options › Slide Labels (EW8-OBS-056) lists the key table, so the jump keys exist as a feature of the label table. Best guess: typing the label's shortcut letter, an optional number and Enter jumps to that labelled slide within a short timeout (as the help text says); Sela's label-jump feature will use that and treat unrecognised labels as Verse. **Focus and target (best guess):** the jump needs the Live pane to have keyboard focus (the same pane where Left/Right navigate slides, EW8-OBS-050) and acts on **Live**, applying the matched slide directly (Preview is not changed); with focus in Preview it would move only the Preview selection. Typing in a text field (search box, editor) never starts a jump. Owners: M1-03, M1-10, slide-labels work. |

### Options dialog inventory (topic 4)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-053 | observed (RUN-W07A) | Menus (read at 800x600): **File** New ▸, Open Schedule Ctrl+O, Open Recent, Save Schedule Ctrl+S, Save Schedule As..., Export Standalone Schedule..., Close Schedule, Reports and Printing ▸, Exit. **Edit** Cut, Copy, Paste, Delete, Select All and Options... (last). **Live** Go Live, Go Back (disabled), separator, Show Logo on Live Output, Black on Live Output, Clear Text on Live Output, separator, ✓ Show Live Output. Also Profiles, View and Help menus (captures `ew-w07d-options/menu-*.png`). The Options dialog opens from Edit › Options (class `FMTForm_Options`, 716x570, modal with OK / Cancel). |
| EW8-OBS-054 | observed (RUN-W07A) | Options is a left list of sections: Main Output, Alternate Output, Foldback, Service Intervals, Slide Labels, Advanced. **Main Output** has a tab strip General, Song, Scripture, Presentations, Transitions, Alerts (captures `main-*.png`, `opt00.png`). |
| EW8-OBS-055 | observed (RUN-W07A) | Main Output › Song tab includes copyright handling: the option "Show on first displayed slide only" governs where the copyright strip appears (unchecked in this install = every slide). Other Song/Scripture/Presentations/Transitions/Alerts controls were read from captures `ew-w07d-options/main-song.png`…`main-alerts.png` (montages `mA.png`, `mB.png`); the full textual control list is in EW8-OBS-056. |
| EW8-OBS-056 | observed (RUN-W07A) | Slide Labels section: table of label kind → shortcut: BRIDGE "B, NUM ."; CHORUS "C"; END/ENDING "E, NUM ."; INTRO "I"; MISC "M"; PRE-CHORUS "R"; TAG "T, NUM ."; VERSE "V" (`sec-labels.png`, `mD.png`). Advanced section contains "Advance Schedule after Go Live is pressed" (checked here) among its options; Alternate Output, Foldback and Service Intervals pages are in `mC.png`/`mD.png`. No Language selector was found in any section (UNOBSERVED beyond that; Sela's English/Indonesian switch is Sela's own). The dialog was closed with Cancel. Textual control list per section (transcribed from the captures, 800x570-class dialog, left list Main Output / Alternate Output / Foldback / separator / Service Intervals / Slide Labels / separator / Advanced; bottom of every page: a preview thumbnail with a red "12, 5" badge, a "Preview Output" checkbox, OK and Cancel):
- **Main Output › General** (`opt00.png`): "Select Output Monitor" group with Output Monitor combo (here "Monitor 2 (Secondary)"), Alpha Channel combo (Disabled), Output Position group with Left, Top, Width, Height spin boxes (-2560, -146, 2560, 1600) and a Monitor Setup button; "Screen Margins" Left, Top, Right, Bottom spin boxes (0); "Options" Default Font menu button and "Disable Logo on Live Output" checkbox (off).
- **Main Output › Song** (`main-song.png`): "Song Layout" Song Font menu, "Show Verse/Chorus Label" checkbox (off) with a disabled Label Font menu; "Copyright Info" "Display Copyright Information" checkbox (on) with a Copyright Font menu, a License Info text box (empty), and "Show on first displayed slide only" checkbox (off).
- **Main Output › Scripture** (`main-scripture.png`): "Enable Scripture Support" ("Enable support for displaying scriptures", on); "Scripture Layout" Scripture Font menu, "Show verse numbers" (on) with Verse Font menu, "Show Reference" (on) with Reference Font menu, Reference Location combo ("After Each Slide"), checkboxes Show Complete Passage (off), Reference Indent (on), Abbreviate Book Names (off), Additional Line Spacing (off), Show Reference Only (Hide Scripture Text) (off), then Break on new verse (off), "Automatically Flow Scripture on Multiple Slides" (on) and "Minimum font size before breaking slide" spin box (48). The page continues below the visible area, so further controls are unknown.
- **Main Output › Presentations** (`main-presentations.png`): "Presentation Layout" with Title Font, SubTitle Font and Content Font menus only.
- **Main Output › Transitions** (`main-transitions.png`): a segmented selector Slide / Black / Clear / Logo (Slide active); for each, "Blend" with Change and Preview > buttons, a Duration slider with a time box ("00:500") and a Show More button. Contents behind Show More are unknown.
- **Main Output › Alerts** (`main-alerts.png`): "Nursery Alert Options": Enable Nursery Alert (on) with Nursery Font menu, Background Color, Background Opacity slider and box (100), Screen Location combo (Top Right), "Automatically Remove" (on) with an After time box (01:00); "Message Alert Options": Enable Message Alert (on) with Message Font menu, Background Color, Background Opacity (100), Screen Location combo (Bottom), Scroll Speed slider.
- **Alternate Output** (`sec-alt.png`): tab strip General, Song, Scripture, Presentations, Transitions, Alerts; General shows "Enable support for Alternate Output" (off) and then the same Select Output Monitor / Output Position / Monitor Setup, Screen Margins and Options (Default Font) controls, all greyed. Other tabs were not captured (unknown).
- **Foldback** (`sec-foldback.png`): tab strip General, Song, Scripture, "Alerts and Clocks"; General shows "Enable support for Foldback Output" (off) and the same greyed monitor, margins and Default Font controls. The preview thumbnail shows a clock ("02:35") and a "next line" strip. Other tabs not captured (unknown).
- **Service Intervals** (`sec-service.png`, `mD.png`): title "Service Intervals - Service start and stop times", an empty table with Day, Start Time, Stop Time columns and an "Add Service Interval" button.
- **Slide Labels** (`sec-labels.png`, `mD.png`): "Slide Labels and Shortcuts" table with columns Label, Colors (two color combos), ShortCut combo and a remove ⊗ per row, plus an "Add Label" button; rows BRIDGE, CHORUS, END, ENDING, INTERLUDE, INTRO, INTRODUCTION, MISC, PRE-CHORUS, SLIDE, TAG, VAMP, VERSE, and an <EMPTY> row (INTERLUDE, SLIDE and VAMP have no shortcut; the table scrolls, rows below <EMPTY> unknown).
- **Advanced** (`sec-advanced.png`): "Live Options": "Show live screen on startup" (on), "Advance Schedule after Go Live is pressed" (on); "DVD Options": "Prevent DVD spin down" (off); "Advanced Font Settings": "Edit Font Fallback List" and "Edit Compatibility Fonts List" menu buttons; "Schedule File Options": "Always save schedules as standalone files (slower)" (off); "Remote Control Settings": "Enable Remote Control" (on) and a Name box ("EasyWorship Remote (THOMAS)").
Implementation implications: M5-06 Options maps General/Song/Scripture/Presentations/Transitions/Alerts and the Alternate/Foldback pages from this list; unknown items (Scripture tail, Transitions Show More, non-General Alternate/Foldback tabs, rows below <EMPTY>) stay open for a later observation. |

Implementation implications (M5-06 settings): mirror the section list; Options
stays Edit › Options with Cancel discarding. Per-field details are in the
captures; do not claim a field that is not in `mA/mB/mC/mD.png`.

### Song Master edit and Ctrl+A in the Song Editor (topics 5, 6)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-057 | unverified (RUN-W07A) | Whether a Master layout edit reaches existing slides. Edit Slide Layouts was not opened again: RUN-W06I already found synthetic clicks on the Fill control ignored, and no input path was found this run. Best guess (used by M1-05h): slides without their own background follow the Master; slides with their own keep it. **Cross-song/theme scope (UNOBSERVED, implementation rule):** the Layouts tab was reached from the Song Editor, with the "Theme - sela-w03-background" selector naming the theme it edits. Slide inheritance: slides without their own background follow the Master (best guess above). Scope rule for Sela: a Master edit in the Song Editor is a theme-level edit of the named theme, so other songs using that theme follow it only when they were saved against the same theme; to keep edits song-local, Sela copies the theme on first Master edit (copy-on-write) and tells the operator; deliberate theme-wide edits go through the Themes tab. Why unobserved: the Fill control ignored synthetic clicks and saving was forbidden. Owners: themes-tab-editor, theme-model-storage, M1-05h. |
| EW8-OBS-058 | observed (RUN-W07A) | Ctrl+A in Words (caret in slide 2) selects the whole document and the preview moves to the last slide. The Format pane then shows two tabs, **Slide and Text**, and clicking Text works: it shows Style/Layout (Tahoma, Auto, etc.) for the multi-selection, with Theme Elements blank. This differs from EW8-OBS-035 (only Slide tab while all slides selected in the Slides tab): the Text tab stays reachable after Ctrl+A in Words (`ew-w07f-editor/e09-ctrla.png`, `e10-text-click.png`). The editor was cancelled with Cancel → No. |

### Schedule (topic 7)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-059 | observed (RUN-W07A) | Dragging the song row from the Songs list onto the Schedule pane adds an item ("Schedule - UNTITLED"); three drags gave three items titled "waeqwe". Double-click on a library row sends it to Preview and Live, not to the Schedule. Right-click on a schedule item: Add Item ▸, Edit Item..., Edit Title..., Edit Note..., Move Item Up, Move Item Down, Remove from Schedule, Duplicate Slide (disabled), Expand All Items, Collapse All Items, Check Schedule for changes..., ✓ Auto-Expand Items When Dragging, Refresh Thumbnails, View ▸. There is **no** Duplicate Item or Copy Item entry. |
| EW8-OBS-060 | observed (RUN-W07A) | Ctrl+C then Ctrl+V and Ctrl+D with a schedule item selected did not add or copy an item. Multi-select (Ctrl/Shift click) was not captured (UNOBSERVED; best guess: Ctrl/Shift multi-select as in other lists, Move/Remove apply to the selection). Reorder by drag inside the Schedule was not captured. **Best guess, drag reorder (UNOBSERVED; schedule-remainder):** dragging an item row inside the Schedule moves it, with a horizontal insertion line between rows as the drop indicator, autoscroll when the pointer is near the top or bottom edge, Esc cancelling the drag with the order unchanged, and a drop on the same position being a no-op; Move Item Up/Down (EW8-OBS-059) is the keyboard-equivalent. Reason: synthetic mouse-drag inside the Schedule was not captured in RUN-W07A. The earlier work-log wording that this best guess already existed was incorrect; it is first recorded here. |
| EW8-OBS-061 | observed (RUN-W07A) | Library context menu on a song: New Song..., Edit Song..., Delete, Update items in Schedule, Sort by ▸, Refresh. With an empty schedule "Update items in Schedule" is disabled. With three schedule items it is enabled; choosing it (song unchanged) closed the menu with no dialog (UNOBSERVED: the dialog wording/diff only shows when the song changed, which needs a save). Best guess: a confirmation listing the affected schedule items; Sela's equivalent shows a count and Yes/No. |

### Song properties and copyright (topic 8)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-062 | observed (RUN-W07A) | Song Editor › Presentation › Info tab fields: Title, Author, Copyright (with a © button), Administrator, Song Number, and Reporting Provider ▾ (None). The Presentation pane sits at the right end of the toolbar and has tabs; Info is the metadata tab. |
| EW8-OBS-063 | observed (RUN-W07A) | Copyright on output: the slide's copyright strip (theme element "copyright") renders "Title - Author" on line 1 and the Copyright text on line 2 (typed Author "Synthetic Author", Copyright "Synthetic Copyright 2026" → strip "waeqwe - Synthetic Author…" / "Synthetic Copyright 2026"); updates as typed. Song Number was not shown in the strip. Administrator display and the CCLI number mapping are UNOBSERVED (a click aimed at the Administrator field typed into another field). First- vs last-slide: Options › Main Output › Song "Show on first displayed slide only" decides it (unchecked: every slide); the editor preview showed the strip on the shown slide. **Best guesses (UNOBSERVED; song-metadata-fields):** Administrator is stored and sortable (EW8-OBS-064) but not drawn in the default copyright strip, which shows only "Title - Author" and Copyright; Song Number is likewise not drawn and is an own field. CCLI number mapping: the Song Number field holds the CCLI song number, and the Administrator field the administering publisher; if a theme or the License Info box (Options › Main Output › Song, EW8-OBS-055) is non-empty, Sela appends it as a licensing line (best guess "CCLI Song # N" plus License Info). Reason: a click aimed at the Administrator field typed into another field, and saving was forbidden. The earlier work-log wording claiming these best guesses already existed was incorrect. |

### Songs list Sort by and Delete (topic 9)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-064 | observed (RUN-W07A) | Library context menu Sort by ▸ submenu: Title (✓), Author, Copyright, Administrator, Song Number; separator; Ascending (✓?) / Descending. The checked direction mark was read as Descending checked in the capture; treat direction default as unconfirmed. `ew-w07i-songs-menu/ctx2-sortby.png`. |
| EW8-OBS-065 | observed (RUN-W07A) | Delete opens a "Confirm" dialog (class `FMTForm_CollectionItemRemoveDlg`) "Are you sure you want to permanently delete this song?" with Yes and No. The default is No (it looks focused); Esc did **not** close it; clicking No closed it and kept the song. Enter was not pressed (it could have deleted). |

### Go Live under masks (topic 10)

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-066 | observed (RUN-W07A) | With Black on (Ctrl+B), selecting Preview slide 2 and Live › Go Live moves Live to slide 2 and Black stays on; Ctrl+B again turns it off. Same with Logo (Ctrl+L): Go Live to slide 3 kept Logo until Ctrl+L. This repeats and agrees with the W03 masked-apply rows. Toolbar button clicks were ignored by synthetic input and are not part of this observation. |
| EW8-OBS-066b | observed (RUN-W08-2026-12-28) | **Go Live versus a newer Live selection: the newest command wins.** A Songs double-click, or Go Live, followed in the same input burst by a click on Live slide 2 ended on slide 2 in 6 of 6 trials; the reverse order ended on the double-clicked slide. Limits: one short song, so EW had no load to hold, and both items had the same slides, so the click may have landed on the new item. Sela rule: a click on a Live slide ends a Go Live that is still loading or being checked. |

Implementation implications: Go Live and navigation keep masks; the Delete
confirmation defaults to No and ignores Esc (Sela should still allow Esc =
No); Sort by lists Title, Author, Copyright, Administrator, Song Number plus
direction.

## D-UI-01 — Official toolbar image (documented-only, 2026-10-04)

- Source: <https://www.easyworship.com/software/features>; directly fetched and
  visually inspected <https://cdn.easyworship.com/files/software/features/ew-interface.webp>.
- Visible single toolbar left New, Open, Save, Web, Remote; right Go Live,
  Alerts, Logo, Black, Clear, Live, in that order, above the Live pane.
  No separate menu row is visible. Schedule/Preview/Live span the upper area,
  tabbed Resources the lower area. Image dimensions 1736×954; not a native
  measurement or DPI/layout specification. Existing bounded pane ratios remain
  provisional rather than pretending these pixels prove exact 8.0.49 geometry.
- **Build unidentified, not proven EasyWorship 8.0.49.** Marketing imagery is
  documented evidence only, not an installed observation. Shortcuts, focus,
  menus, masks, selection, output behavior and responsive layout remain unknown.
- Used to correct M1-02c action placement with original GPUI styling; reference
  screenshot/song/background assets were not copied into application or fixtures.

## D-UI-02 — Official song authoring guidance (documented-only, 2026-10-04)

- Personally read <https://support.easyworship.com/support/solutions/articles/24000020402-adding-and-editing-songs>,
  modified **2024-09-03**, under **Support 7**: Songs bottom + opens Song Editor;
  Title, Words label/lyrics, bottom-left Add, top-right Inspector for song
  copyright information, OK saves changes. Documents Ctrl+Enter split/new slide,
  theme/text/scripture/media/arrange, import, search and live actions too; those
  are not implemented or silently treated as completed by this UI correction.
- Personally read <https://support.easyworship.com/support/solutions/articles/24000020385-quick-start-guide>,
  modified **2023-01-05**, **Support 7**: New toolbar → New Song; Words/Slides
  left and editable WYSIWYG preview right; Masters, Theme/Text/Scripture/Media,
  Arrange and Inspector. Sela's preview is local draft text, explicitly **not**
  that WYSIWYG functionality. Provisional shortcuts remain unchanged rather than
  pretending documented Ctrl+Enter is observed 8.0.49 or adding splitting here.
- Working official attachment personally fetched and visually inspected:
  <https://s3.amazonaws.com/cdn.freshdesk.com/data/helpdesk/attachments/production/24018643889/original/U0uDOPvM27V3pQwL_KlrGEv99LcimpEbvw?1516306231>.
  Visible title upper-left, editor/format toolbar, Words/Slides/Masters and
  section list left, large preview right, + bottom-left, OK/Cancel footer right.
  Attachment is historical (query timestamp), **not verified 8.0.49**. Broken
  older help image links are not substitute evidence. No reference lyrics,
  background, screenshot or proprietary icons used as Sela assets/fixtures.
- Supports M1-05d editor region correction only. Exact selected-section focus,
  cancel/dirty/conflict semantics, undo, small-window behavior, audience layout,
  metadata field details and full build-specific interactions still need lawful
  installed observations. The missing capabilities stay in the compatibility
  inventory/future tickets; no full editor/workflow-parity finding made.

### Schedule files — UNOBSERVED best guesses (2026-10-15, schedule-files)

EasyWorship 8.0.49 was not run for the schedule-files change. Nothing below is
an observation; each item is a reversible best guess to check in the next EW
session (observe only; never save in EW; cancelling a Save dialog is fine).

| ID | State | Record |
|---|---|---|
| EW8-OBS-067 | UNOBSERVED | Main-window title bar with a saved/unsaved schedule file. Sela shows "name.selaschedule — Sela" with `*` after the name when unsaved and "Untitled schedule* — Sela" before the first save. |
| EW8-OBS-068 | UNOBSERVED | Default folder of the native Save/Open schedule dialogs. Sela starts beside the current file, else beside the newest recent file, else `<profile>\Schedules`. |
| EW8-OBS-069 | UNOBSERVED | Open Recent labelling and count (Sela: file name only, up to 10, newest first). EW8-OBS-053 records only that the item exists. |
| EW8-OBS-070 | observed text, reused | Unsaved-changes wording "The current Schedule is not saved. Would you like to save it now?" comes from the recorded EW exit prompt (Yes/No/Cancel); Sela's buttons are Save / Don't Save / Cancel with Cancel as the default. |

- schedule-remainder (2026-10-15): Sela adds a Duplicate Item entry to the schedule item menu although EW8-OBS-060 observed none in EW (deliberate deviation, VAL-SCHED-001). Shift/Ctrl multi-select, group move, drag-reorder insertion line/autoscroll/Esc cancel, and the Update items diff dialog remain best guesses (UNOBSERVED beyond EW8-OBS-059..061).

- Note (preview-live-navigation, 2026-10-15): EW8-OBS-052 label jump keys remain UNOBSERVED; Sela implements C/E/I/M/R/T/V + number + Enter on the Live pane as a best guess, with Bridge on Shift+B because bare B/period are Black for presenter remotes.

## RUN-W08-2026-12-28 — Masks, keys, Go Live order, schedule advance, profiles

- Date/observer: 2026-12-28 19:07-19:45 +07:00, Claude Code on the owner's
  machine with the owner's go-ahead for this session. About shows "Version 8.0
  Build 8.0.49", Free Edition ("no projection (watermarked)"). EW offered
  8.1.120; Remind Me Later was chosen and the executable is still 8.0.49.0.
- Setup: main window maximized on the 120 DPI primary, output on DISPLAY6
  (1920x1080). Fixture: the placeholder song "waeqwe" (four slides) and three
  schedule entries of it, never saved. All entries being the same song, items
  were told apart by the Schedule selection and by the slide each one showed.
- Method: `scripts/reference_win.py` and `reference-w03-windows.py` helpers
  under a local driver. Each step captures the output until it is stable and
  reads the toolbar and the row colours. Evidence (ignored, local) in
  `.amp/in/artifacts/reference/ew8-w08/`: `keys.jsonl`,
  `RUN-W08-masks-*.jsonl` and PNG captures.
- State: the profile and settings folders were copied before the run. A test
  profile was made and deleted. Afterwards the changed files were restored and
  every file matched its copy.

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-079 | observed (RUN-W08) | **Masks and Live clicks.** With Black+Clear, Clear+Black, Logo+Clear or Clear+Logo on, a double-click on Live slide 2 turns both off and shows slide 2. A single click on Live slide 3 under Black, Clear or Logo keeps the mask; slide 3 shows once it is turned off. Both match Sela. |
| EW8-OBS-080 | observed (RUN-W08) | **Plain keys in Live.** With the Live pane focused, N and Space go to the next slide, P and Backspace to the previous. Plain B, C, L, period, S, E and V did nothing there (the song has none of the standard labels), and neither did S, a number and Enter. N, P, Space and Backspace did nothing with Preview focused. `Settings\HotKeys.2.ini` lists the same defaults: `SlideNextKeys=78, 39, 32`, `SlidePrevKeys=80, 37, 8`, `GoLiveNextKeys=34`, `GoLivePrevKeys=33`, and jump keys B, C, E, I, R, S, T, V. |
| EW8-OBS-081 | observed (RUN-W08) | **Focus after going live.** The Go Live button, Page Down and a double-click on a Songs row or schedule item give the Live pane the focus: Right then steps the slide. A double-click on a Preview slide leaves the focus in Preview, where Right does nothing. A double-click on a song or item already in Preview sends the slide selected there, not the first. |
| EW8-OBS-082 | observed (RUN-W08) | **Page Down and the Schedule.** Page Down sends what Preview shows from any pane, also with Live focused: a library song in Preview goes live, not the item after the live one (this corrects EW8-OBS-050). After a schedule item goes live by the button, Page Down or a double-click in the Schedule, the Schedule selects the next item and Preview shows it. The last item stays selected, and Page Down sends it again. A library Go Live and a Preview double-click do not move the Schedule. The option is "Advance Schedule after Go Live is pressed", on by default (EW8-OBS-056). Page Up did nothing with Live focused, and Live > Go Back was disabled every time. With the Schedule focused, Page Up moved the selection *down* one item (1 to 2, 2 to 3). |
| EW8-OBS-083 | observed (RUN-W08) | **Songs box.** It has two modes, switched by the icon at its left. The list icon jumps to titles: it shows the selected title, completes what is typed and ignores letters no title starts with, which explains the echo in EW8-OBS-044. The magnifier is the search. In the search, b, c, l and period are typed; Ctrl+B, Ctrl+L and Page Down do nothing; Down stays in the box. In the title mode Ctrl+B, Ctrl+L and Ctrl+C change no mask, and Ctrl+C copies the text. Alt+L opens the Live menu from the search and types nothing. |
| EW8-OBS-084 | observed (RUN-W08) | **Auto-follow.** In a window too low for four slides, Live and Preview scroll just enough to show the whole current slide after each step (keys and the arrow buttons). A list scrolled away by hand comes back at the next step. |
| EW8-OBS-085 | observed (RUN-W08) | **Songs row menu open.** Ctrl+B, Page Down and B do nothing and the menu stays; Esc closes it. Matches SC2-FOCUS-01. |
| EW8-OBS-086 | observed (RUN-W08) | **Preview list.** Home and End select the first and last slide without touching Live. Up, Down, Left, Right, N, P, Space and Backspace did nothing, which leaves the one Up step in EW8-OBS-049 unexplained. A click anywhere on slide 4, the only slide of the second labelled group, selected slide 2, and so did Live slide 4: an apparent EW defect, not to be copied. |

### Song collections (EasyWorship manual, read 2026-12-29)

From the public manual pages "Collections" and "Song, Scripture, Presentation
and Theme Collections" (help.easyworship.com). None was observed in 8.0.49.

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-087 | documented-only | **Tree.** Beside the list of each resource tab: COLLECTIONS and MY COLLECTIONS. A folder holds folders and collections, never songs; selecting it shows the songs of every collection under it. Collections belong to the database and its backup. My Collections are private to one Windows user and are not backed up. |
| EW8-OBS-088 | documented-only | **Menus.** + offers New Folder, New Collection, New My Folder and New My Collection. A right-click on a collection has Edit…; a double-click opens it too. |
| EW8-OBS-089 | documented-only | **Edit Song Collection.** Name, then a Match box with All or Any "of the following rules". A rule is a field (Title, Author, Copyright, Administrator, Words, Any Field), a condition, a text, and − and +. The pictures show no list of the conditions for songs. |
| EW8-OBS-090 | documented-only | **Songs.** Songs are dragged from the list onto a collection. Taking one out asks whether to remove it from the collection, with a "Permanently delete from Library" box; No is the default. |
| EW8-OBS-091 | documented-only | **Deleting.** Deleting a folder also deletes the collections in it. Both ask first. |

### Alerts (EasyWorship manual, read 2026-12-29)

From the public manual pages "Nursery Alerts", "Main Output Message Alerts" and
"Main Alerts" (help.easyworship.com). None was observed in 8.0.49; the Options
defaults are EW8-OBS-056.

| ID | Status | Observation |
| --- | --- | --- |
| EW8-OBS-092 | documented-only | **Panel.** Alerts in the toolbar opens a window with a Nursery Alert box and Add, the calls that are up with an X each, and a Message Alert area. |
| EW8-OBS-093 | documented-only | **Simple message.** Message Alert › Add simple message alert asks for one line. OK shows it at once. It scrolls three times; plus and minus change the count. Hide stops it at once. Priority shows only the selected message, Next goes to the next one. |
| EW8-OBS-094 | documented-only | **Alert templates.** The Live Alert Editor keeps named messages with text formatting, tokens, a display method (Static, Scrolling, Scroll when needed), an alignment and a count from 1 to 9, until removed, or until a token expires. The Message Alert drop-down lists the templates above "Add simple message alert…" and "Create/Edit alert template…". Edit Alert has a name, font, color, bold, italic, underline, shadow, outline, Reset Styles, tokens and the message. |
| EW8-OBS-096 | documented-only | **Tokens** (page "Tokens"). Tokens ▾ › Add opens Add/Edit Token: Name and Type (Text, Clock, Countdown to Service Start, to Service End, to Service Start/End, to Specific Time, Countdown Timer). Clock formats: hh:nn, hh:nn:ss, hh:nn am/pm, hh:nn:ss am/pm, HH:NN, HH:NN:SS, custom with a Custom Format field. Countdowns have a Format (nn:ss, hh:nn, hh:nn:ss, hh:nn{ss}) and Allow Overrun, which goes on in negative time; the last two also a Time. A token is clicked or dragged into the message. "Until a token expires" enables Token Name. |
| EW8-OBS-097 | documented-only | **Service intervals** (pages "Service Intervals" and "Foldback Alerts and Clocks"). Options › Service Intervals lists Day, Start Time and Stop Time on a 24-hour clock, with Add and an X per row. The countdown to the end begins at the greater of 15 minutes and a third of the service. Foldback has a clock and a service interval, each with font, background color, place and format; the preview reads "3 days 22:59". |
| EW8-OBS-095 | documented-only | **Outputs.** Both kinds show on every output where Options enables them. Foldback has message alerts of its own. |

### Images and videos as items (manual pages, read 2026-12-29)

Pages: Adding and Using Videos, Editing Videos, Inspector Format, Live Area
(help.easyworship.com, © 2026) and the support answer "Timeline of video playing".
Not observed in 8.0.49.

| ID | Status | Fact |
| --- | --- | --- |
| EW8-OBS-098 | documented-only | **On its own.** A video is dragged from Videos to the Schedule, or goes live by a double-click or Go Live. On its own it is a foreground: Aspect Ratio Auto is Maintain (Stretch for a background), Repeating Auto is off (on for a background), and it starts from the beginning each time. Media Usage, Repeating and Aspect Ratio are also in the row's right-click menu and in Video Properties, with start and end position, volume 0 to 100 and Mute. |
| EW8-OBS-099 | documented-only | **Player.** Only a video played as a foreground shows player controls and the time remaining. The Live Area picture has a speaker and a volume slider under the output for any slide. Ctrl+C (Clear) hides text and foreground elements. |
| EW8-OBS-100 | documented-only | **Files.** Import opens a file dialog; a file can also be dragged from Explorer onto the list. A video's right-click menu, in order: Import New Video File…, Media Usage, Repeating, Aspect Ratio, Edit Video Properties…, Copy to Theme, Use As Logo Background, Delete, Update items in Schedule, Open File Location, View, Sort by, Refresh. Delete "will prompt you to delete it completely from the /Resources/Videos folder". The manual does not say whether several files can be chosen at once. |
| EW8-OBS-101 | documented-only | **Tiles.** The Media tab picture shows files as tiles, a 16:9 picture with the title below, sorted by the Title column above them; a second column is File Name. The left column has a field, Search Any Field, over Videos, Images, Feeds, DVD, Audio, Collections and My Collections. The bar under the tiles counts them ("21 items") and has a view menu at the right. What the field searches, and the keys that move between tiles, are not described. |
| EW8-OBS-102 | documented-only | **Media collections.** Images and Videos share one tree of folders and collections. A file is dragged from Images or Videos onto a collection. Edit Media Collection has Name, Match with All or Any, "In these media types", then the rules; a rule can look in Directory, among other fields. The manual does not say in which order a collection shows its files, or what Delete does inside one. |
| EW8-OBS-103 | documented-only | **Properties.** Edit Image Properties… and Edit Video Properties… in the right-click menu open an editor with the picture at the left and two tabs at the right. Properties: Title, Media Usage, Repeating (video), Aspect Ratio, alpha channel, start and end position, volume and Mute; Auto is the first choice of each switch. Info: Title, Author, Copyright, Description and Tags; the search bar finds description and tags. "Update items in Schedule" brings an edited file into the schedule (SRC-09 and "Editing Videos", fetched 2026-12-29). |
| EW8-OBS-104 | documented-only | **Part and volume of a video.** Clip Properties: Start Position and End Position as `00:00:16.72`, each with an up and a down arrow, then Mark In and Mark Out, which take the place where the player in the dialog is, and Reset, which brings back the whole video. Audio Properties: Volume, a slider and a number from 0 to 100, and Mute, both "for playback to the audience". The mute and volume under the dialog's player are only for the dialog. Not documented: what an arrow adds, the shortest part, whether the position on Live counts from the start of the part, and whether this holds for a video behind words (SRC-10 and its picture, fetched 2026-12-29). |
| EW8-OBS-105 | documented-only | **Slide timing and loops.** Inspector › Animate › Slide Timing: Advance is On Click ("will only advance manually"), Automatic (when the video or audio on the slide ends, plus Delay; without one it advances "right away") or Fixed Duration (after Delay). Loop Slide shows one slide over and over. "Always start slide from beginning" is ticked in the picture. Inspector › Presentation has Loop Presentation: the slides loop "until you go live with the next item in the Schedule". The older page on announcement loops names the choices On Click, Automatically and Delayed. No playlist of media files is described anywhere; a presentation is made instead. Not documented: the shortest time, whether Black, Clear or Logo stop the time, whether a video that repeats ever ends, and what a file that cannot be shown does to a loop ("Inspector Animate", "Inspector Presentation", "Announcement Loops", fetched 2026-12-29). |
| EW8-OBS-106 | documented-only | **Media items become a presentation.** "In the Preview and Live and Preview and Live Combined views, you can drag media items on top of each other in the schedule and EasyWorship will create a presentation. Drag them to the Preview Area and they'll be added to the presentation. Hold down the Ctrl key while dragging and dropping to combine schedule items." Not documented: which part of a row counts as on top, the name of the new presentation, whether it is also kept in Presentations, and what combining with a song does ("Adding Items to the Schedule", fetched 2026-12-29). The manual also says that a media file dropped on a song becomes its background. |

### Transitions (manual pages, read 2026-12-29)

Pages: Main Transitions, Alternate Transitions and Inspector Animate
(help.easyworship.com, © 2026) with their pictures. Not observed in 8.0.49.

| ID | Status | Fact |
| --- | --- | --- |
| EW8-OBS-115 | documented-only | **Scripture options** (page "Main Scripture"). Reference Location: Before Each Slide, After Each Slide, After Each Passage. Show Complete Passage puts "the complete scripture passage reference" on every slide. Break on a new verse "will start a new slide for each verse". Automatically Flow "will automatically insert slide breaks when there is too much text to fit in a slide"; without it "all of the selected scripture" is on one slide. Minimum font size is the "minimum size limit on the text in a scripture slide before EasyWorship creates another slide". Show Reference Only is ignored in edit mode. Page "Editing Scripture": Edit Item… opens the Schedule Editor for a scripture. |
| EW8-OBS-116 | documented-only | **Elements of a slide** (manual and its pictures of the Song, Theme and Presentation Editor). The toolbar has Text, Scripture, Shape and Media. Shape opens a list with a search field and the groups Rectangles, Basic Shapes, Block Arrows, Stars and Banners, Callouts. A chosen element has a frame with eight handles and a round one that turns it; some shapes have a yellow point that changes their form. The Format pane then shows Style (Fill, Border, Shadow, Reflection, each a drop-down that starts at None, and Element Opacity), Text, for a picture or a video Media (name, Replace Media, Media Usage, Aspect Ratio, Repeating, Volume), and Arrange: Back, Front, Backward, Forward, six buttons that align and three that distribute, Left, Width, Top, Height, Constrain Proportions, Rotate with a dial and two flips, Lock and Unlock. A text box added to a slide belongs to that slide, on Masters to all of them, and its words are not in Words. A clicked file lands in the middle; dragged onto the slide it becomes the background. Scripture opens a search for verses: "Either double-click the verse(s) or drag and drop the verse(s) to add the scripture to the current slide. The scripture will be added in its own text box that you can resize and move"; pressing Enter adds them too. Unknown: how the verses are written in that box, the size and color of a new element, the keys on the slide, what Shift does while dragging, what happens to elements when slides are joined, split or replaced, and whether Clear hides them (PP-ED-08). |
| EW8-OBS-117 | documented-only | **Elements of a theme** (manual, Theme Editor and Inspector). The Theme Editor has the same toolbar as a slide: a text box there is "to display on each slide", and Scripture, Shape and Media are added in the same way. The sample words cannot be changed. In the Slide tab of the Format pane, "Theme Elements: Select or De-select the elements you want displayed on the slide". Something for a whole song goes on its master slide. Unknown: how a theme's elements lie among those of a slide, whether the list has one tick for each, which video plays when both have one, and whether one goes on over the next slide (PP-ED-09). |
| EW8-OBS-118 | documented-only | **Presentation Editor** (manual, Editing Presentations, Creating Presentations, Using Themes; pictures of the editor and of the Slides tab). Opened by New Presentation… in New, in File and in the menu of the Presentations tab, by Edit Presentation… there and by Edit Item… in the Schedule. The menu of a presentation has New Presentation…, Edit Presentation…, Import Presentation File…, Import PowerPoint File…, Export Presentation File…, Set as Logo Background, Delete, Update Items in Schedule, View, Sort by, Refresh. The editor has a Title field, the tabs Words, Slides and Masters, and Theme, Text, Scripture, Media and Shape. Words has "the Title, Subtitle and Content". The Masters are Master ("any changes made to this theme will apply to all themes"), Title (title and subtitle), Title & Content, Content Only, Blank and Scripture. The first slide is a Title slide, one added with the add icon is Title & Content. Theme lists the themes, and hovering over one lists the kinds. "Any text you type in the additional text box will not appear in the Words tab." Double-click the Scripture slide to open the look-up. The Masters tab "shows your slide Themes", the Master first. A background set there "will automatically apply to the theme", and shapes for the whole presentation go on the master slide. Unknown: how a slide that was changed follows its master, whose masters they are, the places and sizes of the boxes, where an added slide goes, and what another kind does with words that have no box there (PP-ED-10). |
| EW8-OBS-119 | documented-only | **Font menus and labels of Options** (manual, Main General and Main Song, with their pictures). Default Font opens under its button with the tabs Font, Outline, Shadow, Margins and Format. Font: Font Name, Size (78), Color (white), Style (Bold), Underline, Superscript, Subscript, Opacity (100), Text Alignment (Center), Vertical Align (Center), Reset. Outline: Style (Outer), Color (black), Join (Round), Size (6), Opacity (100). Shadow: Style (Enabled), Color (black), Angle (315), Offset (16), Blur (8), Opacity (90). Margins: 12 on each side. Format: Do not auto size text, Resize text to fit element with Normalize text size across slides, Word Wrapping (on), Capitalize all words, Capitalize first word of each line, Automatically capitalize first character of these words (on) with a list that begins CHRIST, FATHER, GOD, HE, HIS, HIM. "Capitalize all words" makes "all words appear in call caps" and in the Inspector "will capitalize all characters of every word"; first word of each line "will capitalize only the first letter of each line of text"; words are added to the list by typing and removed with Delete (read again 2027-01-01). Song Font, Label Font and Copyright Font have "the options in this window". Show Verse/Chorus Label displays "labels that have been entered into your song"; the preview shows "verse 1" underlined, in the font and size of the words, on the line above them. In this version the label table is a menu of the Song tab, "Labels for Importing and Color Coding", with Label, two colors, ShortCut, a remove button and Add; it ends with EMPTY, OTHER and SCRIPTURE (key S). Advanced has Show live screen on startup (on). Unknown: how Default Font, Song Font and a theme rank, and whether the values shown are the defaults (PP-OPT-02). |
| EW8-OBS-120 | documented-only | **Table of labels** (manual, Main Song, with its two pictures; read again 2027-01-01). "Labels for Importing and Color Coding": "set the color coding of your choice for labels and set custom shortcut keys for each type of label". "Click Add. Type in the Label name. Select the Label colors (optional). Choose the Label shortcut (optional)." The picture has Label, two colors, ShortCut and a minus on each row, also on `<EMPTY>` (color None), `<OTHER>` (blue 3454B7 with light text B7B7B7) and `<SCRIPTURE>` (dark red 6D1313, key S), which come last; the others are sorted by name, an added YOYO too. BRIDGE and TAG are purple 651365, CHORUS and PRE-CHORUS rose, END and ENDING dark red, INTRO and INTRODUCTION green, MISC, SLIDE and VERSE blue. BRIDGE, END, ENDING and TAG say "B, NUM DEL" and so on. Add puts an empty row at the end and is off until it has a name. Helpful Shortcut Keys lists V, C and a number with Enter, and nothing for S. Unknown: what S does, and whether the last three rows can be removed (PP-OPT-03). |
| EW8-OBS-121 | documented-only | **Place of the output** (manual, Main General, Foldback General and Advanced; read again 2027-01-01). Output Position "shows you where [EasyWorship] is sending its output by pixel location. If custom position is select[ed] from the Output Monitor drop down, you will enter the location you want to send its output to in these fields." Screen Margins: "customize the screen margins, i.e., fine-tuning the placement of EasyWorship content on the output screen. (Margins normally do not need to be set.)" Alternate Output and Foldback have both too. Not stated: the unit and limit of margins, whether content is made smaller or cropped, and what happens outside every monitor. |
| EW8-OBS-122 | documented-only | **Fonts of presentations** (manual, Main Presentation, with its picture; read 2027-01-02). Options › Main Output › Presentation has one group, "Presentation Layout", with three rows: Title Font, SubTitle Font and Content Font. Each button opens the same options as Default Font (EW8-OBS-119). Not stated: how they rank against a theme, a master and a box that was changed by hand, whether the Default Font is under them, which of them a Scripture box has, and whether presentations made before a change follow it. |
| EW8-OBS-113 | documented-only | **Themes of each kind.** In the Themes tab "Select the type of theme you want to create (Song, Scripture, or Presentation)". The menu of a theme has New, Edit, Import Theme File…, Export Theme File…, Set as Default (Song, Scripture, Presentation) Theme, the same for Alt, Delete, Update Themes in Schedule, View, Sort by and Refresh. "When you set a default scripture theme, any scripture you go live to will have your default background on it"; a default presentation theme is for "any new presentation or existing presentations that are using the default settings". A file or a theme is dropped on a scripture in the Schedule, or on one slide of it under its arrow. The menu of a file in Media has Copy to Theme ▸ Song Theme, Scripture Theme, Presentation Theme: it "will place the media item in the Themes Area". Not documented: whether a scheduled scripture follows a default that changes later, what a theme for all does to a slide with one of its own, and which elements a scripture theme can hide |
| EW8-OBS-114 | documented-only | **Utilities of the Profiles menu.** Reset Songs to Default Theme "will roll back any customization made to the songs in the selected profile" and asks first. Rebuild Search Keys is for a song in Russian or Ukrainian that a search does not find. Clear Thumbnail Cache "will only remove the thumbnail images so they can repopulate". Unknown: whether the reset keeps backgrounds of single slides, whether items in the Schedule change, and what is shown when each is done |
| EW8-OBS-112 | documented-only | **Keys of a service and Go Back.** "# + Enter: Selects the slide number you entered". Ctrl+N "Opens the Alerts window". Ctrl+M "Opens the Alerts window and opens the New simple message alert (Live) window". Ctrl+F does the same on the tab Foldback. Ctrl+Space "Switches between live output and control screen in single monitor mode". **Go Back**, in the Live menu, "Allows you to jump in and out of a PowerPoint presentation without losing your place": while a presentation is live a scripture goes live, "A Go Back button appears at the top of the Live pane", and it brings the presentation back "at the same place you exited". Not documented: how long a number waits for Enter, whether the number counts slides or their pictures in another arrangement, whether a song also gives a Go Back button, whether it stays after another presentation, and whether a second Ctrl+N closes the window ("Helpful EasyWorship Shortcut Keys", "Live Menu", "PowerPoint Integration", read 2026-12-29). |
| EW8-OBS-111 | documented-only | **View menu.** The picture shows Preview and Live (checked), Preview and Live Combined, Live with Resource Preview, a line, and Interface Color ▸ with Light and Dark (checked). **Preview and Live Combined:** Live Output is top left with the Schedule under it, one Live window takes the rest. A selected resource "will show up in the Live Area, but does not go live until you select the item in the Live window or until you click Go Live". Themes are dragged to the slides there. **Contiguous** is a choice of the button in the Schedule's top right corner in this view: all scheduled slides in one list; "Use the right-arrow button on the keyboard to advance through the entire schedule". **Live with Resource Preview:** Schedule, Live and Live Output above, and the resource area has a third column, Compose, with a plus and a play button above one large slide. A click on a theme applies it to the selected song, a double-click goes live. **Dark** has a "dark or gray background". Not documented: what Go Live does with an item that is live already, whether a click on a slide lifts Black, what the title of the pane says about an item that is not live, whether the output picture moves with a video, and whether other windows are dark ("View Menu", "Live Area", "Preview Area", "Resource Area", "Compose", "Main Sections of the Interface", with pictures, read 2026-12-29). |
| EW8-OBS-110 | documented-only | **The rest of the Schedule's menu.** An item has an arrow: "Clicking the arrow" shows its slides. Expand All Items and Collapse All Items do it for all; Auto-Expand Items When Dragging opens "any media item automatically when hovering over it while dragging". View has small, medium and large icons and a summary; Refresh Thumbnails makes the pictures again. Add Item has Import Schedule File…, New Blank Presentation…, Browse For Presentation File…, for PowerPoint and for media. **Check Schedule for changes…** opens "Update Local Computer", heading "Import schedule items", "Individually select which items or properties to update". Each row has a check, a picture with its kind, the title and a list: Do Nothing, Add to Resource, Replace in Resource, Update Schedule. Under it: Select / deselect all to update Resources (on in the picture), the same for the Schedule, Import only lyrics for songs, Compare, and Show this window when a schedule is open (on), Import, Cancel. **Compare Schedule to Resource** has both slide lists as text with a picture and Slide 1 of 5 under each, then Use Schedule Item, Use Resource Item, Skip and Cancel; "Skip to skip this schedule item and move to the next one". Not documented: how an item is matched with a resource, which choice an item starts with, what "only lyrics" keeps, how long a drag waits, and what a click on a slide in the Schedule does. | Manual "Editing Schedule Items", "Schedule Area", with pictures, read 2026-12-29 |
| EW8-OBS-109 | documented-only | **Files and themes dropped on an item.** "Drag and drop the desired video or image onto the song in the schedule" sets its background. For one slide the item is opened with its arrow and the file dropped on that slide. A theme is dropped "on top of its respective item" in the Schedule: a song, a scripture or a presentation. **Compose:** a song selected in the Schedule or the database, then a double-click on a theme, applies the theme "to the song in the preview window"; "If you want a different theme on one slide only, drag and drop the theme to the slide in the Preview window"; then Go Live. In the view Live with Resource Preview a click applies and a double-click goes live. Not documented: whether slides that have a background keep it, what a file does on a slide that is itself a picture, with Ctrl, or on Preview; whether the file's own volume and part are used; what a theme does with settings of a slide; whether the song in the database is changed by Compose; and what Live does ("Song Backgrounds", "Compose", "Themes", "Using Themes", fetched 2026-12-29). |
| EW8-OBS-108 | documented-only | **The menu of a Schedule item.** The picture shows, with lines between the groups: Add Item ▸, Edit Item…; Edit Title…, Edit Note…; Move Item Up, Move Item Down; Remove from Schedule; Expand All Items, Collapse All Items; Check Schedule for changes…; Auto-Expand Items When Dragging, Refresh Thumbnails; View ▸. The text leaves out Edit Title… and Remove. A note stands under the title, in italics. Edit Item… opens the item in the Schedule Editor, for a song, a presentation and a scripture; the library gets the change only through Check Schedule for changes…. The Edit menu has Cut, Copy, Paste ("at the cursor point, or replacing the current selection"), Delete ("without copying it to the clipboard"), Select All ("all items in the schedule") and Options…. Ctrl+C is listed both as Copy and as Clear. Not documented: how title and note are typed, whether the audience or the stage sees them, where Paste puts items and what is selected then, what Copy gives another program, whether an open editor follows an item that changes, and what Live does ("Editing Schedule Items", "Edit a Song", "Editing Scripture", "Edit Menu", fetched 2026-12-29). |
| EW8-OBS-107 | documented-only | **Options › Main Output › Transitions.** Four fields: Slide ("between schedule items, and between items in a song, scripture, or presentation"), Black ("between black and un-black displays"), Clear and Logo. Each has Transition with a play button, Duration (a slider and a number; the default "00.50 which is 1/2 a second"), Ease In / Ease Out (one slider, in the middle in the picture; in "will cause the transition to start out slowly", out to "slow down at the end"), Options that depend on the transition, and Lock background when possible: with the same background on both slides "it will only transition the foreground elements". The list, in order: None, Blend, Cover, Iris, Push, Reveal, Wipe. The picture of Cover shows Direction "left-down", Fade In and Fade Out, both empty; Blend has no options. Preview Output in the corner of Options shows changes on the output while they are made. Foldback has no such page. Per slide (Inspector › Animate) the list also has Cube, Drop, Hex Tile and Page Flip. Not documented: the longest duration, the curve, the directions of the other kinds, and what a change does that comes before the one before it is over. |

### Profiles (PP-AUTO-10)

- The Profiles menu lists the profiles (check mark on the current one), then
  Profiles Manager…, Add/Remove Demo Data… and Utilities > Reset Songs to
  Default Theme, Rebuild Search Keys, Clear Thumbnail Cache. No backup or
  restore entry (EW8-OBS-075, EW8-OBS-BUN-5).
- The manager is titled "Profile Editor": a list with + and −, then Profile
  Name, Instance Location (a link), Options Name, and New, Switch To (disabled
  for the current profile), Edit… and Close.
- New opens "Add Profile" with three tabs. General: name ("New Profile").
  Advanced: Instance Location Type (New), Where, Browse, and an Options set.
  Sort Order: a language. "Start using this profile when finished" is on. The
  folder follows the name and is only created at the first switch.
- Switching (the menu row or Switch To) asks "The current Schedule is not
  saved. Would you like to save it now?" Yes / No / Cancel. Cancel stays in
  the profile and closes the manager. No empties the Schedule and swaps the
  library within about two seconds. **Live output is not interrupted, and
  Preview and Live keep the old song.** A new profile then offers demo data.
- Edit… renames. A taken name gives "This profile name already exists. Please
  try a different name." The current profile can be renamed; its folder keeps
  the old name and the window title changes only at the next switch.
- − asks "Are you sure you want to delete this profile?" Yes / No, without
  naming it, also for the current profile (answered No). Deleting another
  profile keeps its data folder. With one profile left, − does nothing.
- Per profile: databases, resources, thumbnails and output options under the
  instance folder. Shared: `Settings\` (hot keys, monitors, labels) and Bibles.
- Unobserved: deleting the current profile, a shared or missing folder, a
  profile in use elsewhere, masks across a switch.

## Owner-approved deviations from observations

- **EW8-OBS-080, plain B and period:** EW ignores them in Live; Sela keeps them as Black because presenter remotes send them (2026-10-15 rule).
- **EW8-OBS-082, Page Up in Live:** EW did nothing; Sela sends the schedule item before the live one, so a remote can go back.
- **EW8-OBS-086, Preview Up/Down:** EW did nothing; Sela moves the Preview selection, for keyboard access.
- **EW8-OBS-045, search minimum length:** EW filters from one character; Sela starts at two (owner decision, bounds the one-letter p95 of 109 ms measured in M1-07a). One character shows the full list and issues no query.
- **EW8-OBS-045, label matching:** resolved by songs-browser (2026-10-22): schema 7 indexes the distinct section labels of each song, so a label-only query finds the song (word prefix like the other columns). Until then Sela did not index labels.
- **EW8-OBS-064, Sort by:** Sela offers EW's Title, Author, Copyright, Administrator and Song Number (songs-browser, 2026-10-22) plus its own Date modified (last in the list), with Ascending/Descending. The checked direction in EW was unconfirmed, Sela defaults to Ascending. The choices open in place under Sort by instead of a flyout.
- **EW8-OBS-065, Delete confirmation:** wording and Yes/No with default No follow EW; Esc closes the dialog as No in Sela (EW ignored Esc).

## Song metadata best guesses (song-metadata-fields)

- Copyright footer is drawn on every slide (EW8-OBS-063, first-slide-only option unchecked); since songs-browser the Options › Song tab can switch it to the first slide or off (see below).
- Administrator is stored and shown in the Inspector but not drawn in the footer (unobserved).
- CCLI maps to the Song Number field.
- Metadata search covers authors, copyright, license, administrator and song number.
- Close prompt: Yes saves and closes, No discards, Cancel or Esc keeps editing; it is modal.

## Song import — UNOBSERVED best guesses (2026-10-22, import-framework)

EasyWorship 8.0.49 was not run for the import framework (M1-14, M4-07
OpenSong/ChordPro). Nothing below is an observation; each row is a
reversible best guess to check in the next EW session (observe only; never
import into the reference profile unless it is a disposable one). IDs use an
`IMP` suffix so parallel streams cannot collide on numbers.

| ID | State | Record |
|---|---|---|
| EW8-OBS-IMP-1 | UNOBSERVED | Where library import lives. EW8-OBS-053 lists the File menu without an Import row and EW8-OBS-061 the Songs context menu without one; the Song Editor has an Import ▾ (EW8-OBS-021) for one open song. Sela adds File › Import ▸ Songs… / Song Folder… after Close Schedule. |
| EW8-OBS-IMP-2 | UNOBSERVED | Which song formats EW8 imports and from which dialog (OpenLyrics, OpenSong, ChordPro, plain text, SongSelect, older EasyWorship). Sela imports OpenLyrics 0.8/0.9, OpenSong and ChordPro files; folders are walked three levels deep. |
| EW8-OBS-IMP-3 | UNOBSERVED | Whether EW shows a preview or report before saving imported songs. Sela stages every file in a preview dialog with its warnings and errors and saves nothing until Import is pressed. |
| EW8-OBS-IMP-4 | UNOBSERVED | Duplicate handling. Sela: same title (case, spacing and punctuation ignored) and same words → Skip by default; same title only → Import as copy; Replace saves a new revision of the library song; a bulk "All duplicates" choice. |
| EW8-OBS-IMP-5 | UNOBSERVED | What follows an import: Sela selects the imported songs in the Songs list, previews the first, moves focus to its row and reports counts in the Songs footer; Live is untouched. |
| EW8-OBS-IMP-6 | UNOBSERVED | Cancel during an import and partial failures. Sela commits all accepted songs in one transaction; cancel or any failure saves none of them. |
| EW8-OBS-IMP-7 | UNOBSERVED | Quit (Ctrl+Q, File › Exit, window close) while EW's import dialog or progress is open. Sela refuses to close while its import preview is reading, checking, in review or committing, and says "Finish or cancel the import before quitting." in the dialog (its own line; an import error stays shown); any other dialog that would replace the preview cancels the import first. A quit resumed after Don't Save (settings write pending) or after Save is refused the same way when the preview opened meanwhile. |

## EasyWorship library import — UNOBSERVED best guesses (2026-10-23, ew-library-import)

EasyWorship 8.0.49 was not run for the EasyWorship library importer (M4-07,
no Windows host). Nothing below is an observation except the `SongWords.db`
words shape already recorded in docs/import.md ("Observed format",
2026-10-22). Each row is a reversible best guess from public sources (the
open-source OpenLP EasyWorship importer's description of the two
databases). Check them only against a **copy** of the owner's real EW 8.0.49
library (never the original; hash it before and after) in the next EW
session; the steps are PP-EWL-01..08 in parity-pending.md.

| ID | State | Record |
|---|---|---|
| EW8-OBS-PRES-1 | UNOBSERVED | EW's Presentations tab: how a PowerPoint file is imported, whether it needs PowerPoint, and what plays. Sela imports through the installed PowerPoint as still pictures, with **Import…**, **Add to Schedule** and **Delete** in the tab footer, and hidden slides left out. Observation steps: PP-PRES-01. |
| EW8-OBS-EWL-1 | UNOBSERVED | Where an operator imports an EasyWorship library into another program, and whether EW offers its own export. Sela adds File › Import ▸ EasyWorship Library… after Song Folder…, opening a folder chooser. |
| EW8-OBS-EWL-2 | observed (RUN-W08-2026-12-28) | `Songs.db` and `SongWords.db` are in `C:\Users\Public\Documents\Softouch\Easyworship\Default\v6.1\Databases\Data`; `journal_mode` is `delete`, with no `-wal` or `-shm` beside them while EW ran or after it closed. Sela accepts the profile folder or any folder down to `Data`. |
| EW8-OBS-EWL-3 | UNOBSERVED | The `UTF8_U_CI` collation's exact rules (case folding, accents, Indonesian/Unicode text). Sela: Unicode lower case, then code point order; it only sorts the preview. |
| EW8-OBS-EWL-4 | partly observed (RUN-W08-2026-12-28) | `song` columns: `song_item_uid` (unique), `song_rev_uid`, `song_uid`, `title`, `author`, `copyright`, `administrator`, `description`, `tags`, `reference_number` (text), `provider_id`, `vendor_id` (integer), `presentation_id`, `layout_revision`, `revision`; `word` has `song_id` and `words`. Unobserved: which editor field each column holds (the only song has them empty). Sela reads the CCLI number from `vendor_id` and does not read `reference_number`, which may be the Song Number field. |
| EW8-OBS-EWL-5 | partly observed (RUN-W08-2026-12-28) | `word_song_id` is a UNIQUE index on `word.song_id`, so a song has at most one `word` row in this schema. Whether a song can have none is unobserved. Sela uses the highest rowid and reports older rows; a song without words is a failed row. |
| EW8-OBS-EWL-6 | UNOBSERVED | Whether two song rows can share a `song_uid` (copied or duplicated songs) and what EW does on a repeated import. Sela treats a repeated `song_uid` as the same song inside one import (Skip) and matches the library by title and words. |
| EW8-OBS-EWL-7 | UNOBSERVED | How EW 8.0.49 stores non-ASCII lyrics and metadata (Indonesian text, `\uN` or code pages in words; UTF-8 in metadata columns). Sela decodes the words per docs/import.md and reports invalid UTF-8 in metadata. |
| EW8-OBS-EWL-8 | UNOBSERVED | How many songs a real library holds and in which order EW lists them, (`word.song_id` has a unique index, EW8-OBS-EWL-5). Sela stages at most 500 songs per import: songs whose titles are not yet in Sela's library first, then songs it already has, listed by title, so importing a larger library again continues with the rest; word rows are read in one pass, needing no index. |

## Scrutiny round 2 — UNOBSERVED best guesses (2026-10-22, scrutiny-r2)

EasyWorship 8.0.49 was not run for scrutiny round 2 (no Windows host). The
fixes below keep Sela's own rules consistent; none of them is an
observation. Each has an item in [parity-pending.md](parity-pending.md)
(Stream: scrutiny-r2).

| Fix | Related record | Sela rule now (best guess) |
|---|---|---|
| SC2-FOCUS-01 | EW8-OBS-010 (menus, Esc), EW8-OBS-018 (show keys) | While the Songs row context menu is open, B, period, Ctrl+B/C/L, Page Down, arrows and label keys do nothing; Esc or a menu choice closes it first (PP-SC2-01). |
| SC2-LIVE-01 | EW8-OBS-014, -050 | After Go Live on another item, Next/Previous step only from a slide of that item that was shown; if its Go Live failed they send nothing and say so, and the footer reads "<title> · not sent" (PP-SC2-02). |
| SC2-LIVE-02 | EW8-OBS-013 | Go Live on a duplicate schedule entry drops the earlier entry's cues still being prepared (PP-SC2-03). |
| SC2-LIVE-03 | EW8-OBS-050 | Picking a song in Songs cancels a Live-pane Page Down that is still waiting for its item to load (PP-SC2-04). |
| SC2-I18N-01 | EW8-OBS-067 (unobserved title) | The idle and untitled window titles follow the UI language (PP-SC2-06). |
| SC2-FOCUS-02 | EW8-OBS-010 (menus, Esc), EW8-OBS-018 (show keys) | The Schedule item and Media image right-click menus take the focus (Up/Down/Tab move inside, Esc closes back to the row), and while one of them or the toolbar New ▾ menu is open every show shortcut, the Schedule row keys and Ctrl+Delete are inert; a press outside closes the menu (PP-SC2-01). |
| SC2-LIVE-04 | EW8-OBS-014 | Normalize text size re-sends the newest requested live slide, including a Go Live or step still being prepared, not only the acknowledged one (PP-SC2-08). |
| SC2-LIVE-05 | EW8-OBS-014, -016 (double-click unmask) | Normalize text size rebuilds that newest request in place: the cue still being prepared with the old sizing is cancelled (never shown), and a double-click unmask intent armed for it still lifts the mask when it lands (PP-SC2-08). |
| SC2-FOCUS-03 | EW8-OBS-010 (menus) | A press on New ▾ that closes its open menu only swallows the click that completes on New ▾; a press released elsewhere or a right press leaves nothing behind, so the next Enter or left click on New ▾ opens the menu (PP-SC2-01). |
| SC2-I18N-02 | EW8-OBS-012 (observed wording) | Not a guess for the wording: the Song Editor close prompt asks "Save changes before closing?" to match its observed Yes = save, No = discard answers (it said "Close without saving?"). The shortened question and Sela's description line are Sela's own (PP-SC2-09). |

### Autosave and recovery — UNOBSERVED best guesses (2026-10-22, autosave-recovery)

EasyWorship 8.0.49 was not run for M1-12 (no Windows host). No earlier
observation in this ledger covers autosave, crash recovery, backups or a
second instance (searched: autosave, recover, crash, backup, instance,
profile). Each row is a reversible best guess; the steps to observe them are
PP-AUTO-01..05, -09 and -10 in [parity-pending.md](parity-pending.md#stream-autosave-recovery).
IDs may be renumbered when parallel streams merge.

| ID | State | Record |
|---|---|---|
| EW8-OBS-071 | UNOBSERVED | Whether EW autosaves an unsaved schedule at all, and where. Sela commits schedule revisions to `<profile>\Recovery\` 2 s after the last change (at most 10 s after the first), off the UI thread. |
| EW8-OBS-072 | UNOBSERVED | EW after a forced termination with an unsaved schedule: any recovery prompt, its wording, buttons and default. Sela shows a modal "Recover the unsaved schedule?" with Restore (default) / Don't Restore and discloses lost newer edits, damaged and interrupted autosaves. |
| EW8-OBS-073 | UNOBSERVED | What a restored schedule looks like in EW (title bar, unsaved marker, file association). Sela restores the entries with their original file and baseline, so only unsaved changes show as unsaved; Live is untouched. |
| EW8-OBS-074 | UNOBSERVED | EW's behaviour on a second launch while running (focus the running window, a message, or a second window). Sela shows "Sela is already running" naming the profile and exits without touching it. |
| EW8-OBS-075 | UNOBSERVED | EW schedule/profile backups and their retention (Profiles menu, backup folders). Sela keeps the newest 20 autosave revisions within 4 MiB, across sessions; declined copies stay. |
| EW8-OBS-076 | UNOBSERVED | EW closed while its recovery prompt (if any) is unanswered, or before it appears: whether the next launch asks again and with what wording. Sela commits and acknowledges nothing, records the run as `offered`, and the next prompt starts "Sela was closed last time before this recovery question was answered." (PP-AUTO-09). |
| EW8-OBS-077 | observed (RUN-W08-2026-12-28) | EW Profiles menu and Profiles Manager…: see "Profiles" in that run. Sela lists and switches profiles from the menu and manages them in Profiles Manager… (M1-12b; differences in PP-PROF-02). |
| EW8-OBS-078 | UNOBSERVED | EW recovery after the schedule file was saved later than its newest autosave (crash between a Save and the next autosave): whether EW offers the older autosave, prefers or compares the file, or warns. Sela offers the older revision and replaces "never saved to the schedule file" with "Its schedule file was saved again {ago}, after this autosave, so the file may hold newer work …" when the file's modification time is newer than the revision (PP-AUTO-11). |

## Songs browser — UNOBSERVED best guesses (songs-browser, 2026-10-22)

EasyWorship 8.0.49 was not run for this stream (no Windows host). Each item
is a reversible best guess; the steps to observe them are in
[parity-pending.md](parity-pending.md#stream-songs-browser).

- **Sort by keys (EW8-OBS-064):** Author, Copyright and Administrator compare
  the field text with runs of whitespace collapsed, ignoring ASCII case
  (SQLite `NOCASE`; accented letters compare by code point); Song Number
  compares numerically (`0042` sorts as 42). Songs whose key is empty sort
  **last in both directions**; equal keys (including keys that differ only
  in ASCII case, and Song Numbers that differ only in leading zeros, such as
  `7` and `007`) fall back to Title ascending, then the song id. Copyright is compared as typed, so "(c) 1999" sorts before
  "© 2001". The list keeps showing titles only; whether EW shows the key or
  a column is unobserved.
- **Search results and Sort by:** while a query is active the results stay
  in relevance order (title, then lyrics, metadata and labels); Sort by
  applies to the unfiltered list. EW showed no ranking for one song only.
- **Label ranking (EW8-OBS-046):** songs whose only hits are in their
  section labels rank after every song with a title, lyric or metadata hit
  (a separate first sort key, so song length cannot reverse it); within each
  group bm25 weighs title 10, lyrics 1, metadata 2 and labels 0.5. Each
  distinct label is indexed once per song. EW's order is UNOBSERVED
  (PP-SB-04).
- **Options › Main Output › Song › Copyright Info (EW8-OBS-055/056):** Sela
  builds the observed "Display Copyright Information" (default on), "Show on
  first displayed slide only" (default off) and License Info (empty).
  Best guesses: "first displayed slide" means slide 1 of the item in
  presentation order (not whichever slide happens to go live first); a
  non-empty License Info adds a third strip line "CCLI Song # N · License
  Info" (just the License Info when the song has no Song Number); changes
  apply to the next cue sent to Live and never redraw the live slide; a song
  without copyright text shows no strip whatever License Info holds; a
  licensing line wider than the strip never shrinks the title and copyright
  lines but is cut with "…" (PP-SB-11; before pr1-review one long License
  Info shrank the whole strip, to 12 px at 1080p, and hid it below 720p). The
  Copyright Font menu, Song Font and "Show Verse/Chorus Label" controls of
  the same tab are not built.
## Themes — UNOBSERVED best guesses (themes, 2026-10-22)

EasyWorship 8.0.49 was not run for M1-08. Observed inputs: the Themes tab
exists (EW8-OBS-010); the Master is a layout of the song's theme
(EW8-OBS-037, -043); Theme Elements song/scripture/copyright (EW8-OBS-032);
Copy to Theme and "Set As Default Song Theme" re-render the song preview
(EW8-OBS-019); format and margin controls (EW8-OBS-028..030); copyright strip
(EW8-OBS-063). Everything below is a reversible Sela choice to check
(docs/parity-pending.md, PP-TH-01..11; TH-BG-08 is PP-TH-11; design in docs/themes.md).

| ID | State | Record |
|---|---|---|
| TH-BG-01 | UNOBSERVED | Themes tab content: Sela lists the built-in theme then library themes by name, each with a 160x90 rendered thumbnail, Default/In Preview badges and warnings, and a one-line footer of commands. |
| TH-BG-02 | UNOBSERVED | Applying a theme to a library song changes that song for every later Preview (by song id, no new song revision); Live changes only on a new Go Live. |
| TH-BG-03 | UNOBSERVED | Schedule items keep a theme snapshot: captured from the song's library theme when first shown or saved, explicit after Apply to Item; library edits never reach it; `.selaschedule` v4 stores it. |
| TH-BG-04 | UNOBSERVED | Editing a theme while a song using it is live never changes the audience until a re-cue (consistent with EW8-OBS-057's song-local rule being unverified). |
| TH-BG-05 | UNOBSERVED | Theme editor = Song Editor in theme mode over a one-slide sample (EW8-OBS-043 shows sample lyrics); margins under the Text tab (EW: Text › Layout); Copyright under Slide › Theme Elements; Reset Look returns to the built-in look as one undo step. |
| TH-BG-06 | UNOBSERVED | Default song theme applies to songs without their own; deleting it returns to the built-in theme; a song naming a deleted theme shows the default with a Preview note. |
| TH-BG-07 | UNOBSERVED (Sela addition) | Warnings for an uninstalled font, a missing/changed image, WCAG contrast below 3:1 (no separating outline) and an image aspect off the output by more than 2%; EW is not known to warn. |
| TH-BG-08 | UNOBSERVED | Copyright position: only the bottom strip (shown/hidden) is built; EW's free element placement is unobserved. |
| TH-BG-09 | UNOBSERVED (diverges from the EW8-OBS-057 implementation rule) | The song master (M1-05h) is a song-local layer above the theme (slide → song master → theme → black); a Song Editor Master edit never edits a theme, and there is no copy-on-write. EW8-OBS-057's rule (Master edit = edit of the theme named by the Layouts tab "Theme - name" selector, copied on first edit) is not implemented; the selector itself and image "Copy to Theme ▸ Song Theme" (EW8-OBS-019) are missing. Tracked: backlog M1-08a/M1-08b, PP-TH-08/09. |
| TH-BG-11 | UNOBSERVED (Sela safety rule) | A theme load that fails on a lock held by another connection, or a full storage queue, is retried after 2 s with the status "Themes could not be loaded (Locked) · retrying"; until then TH-BG-10 applies. A corrupt theme row is not retried (it would fail again) and waits for the next library change. |
| TH-BG-12 | UNOBSERVED | A theme deleted in the Themes tab while its editor is open: OK/Apply reports the failure (failure styling), keeps the edits, and the next OK/Apply saves them as a new theme under a fresh id (never re-inserting the deleted id that songs may still name). EW's behavior is unobserved. |
| TH-BG-10 | UNOBSERVED (Sela safety rule) | A substitute theme is shown with a Preview note and never captured into a schedule item or saved in a `.selaschedule`: a song naming a deleted theme, or themes not loaded / failed to load, leave the item without a snapshot until the theme resolves or one is applied. |

## Media decoding best guesses (media-core, 2026-10-22)

EasyWorship 8.0.49 was not run for media-core. Each item is a reversible
best guess; the observations to make are PP-MC-01, PP-MC-02 and PP-MC-05 in
[parity-pending.md](parity-pending.md).

- UNOBSERVED best guess: a video file EasyWorship cannot decode (unknown codec, damaged or not media). Sela's decoder reports `UnsupportedCodec` or `Corrupt` before any frame and never replaces what is live; the operator-facing wording and where it shows belong to the video-playback stream.
- UNOBSERVED best guess: variable frame rate clips. Sela keeps each frame's own timestamp (no resampling to a constant rate), so playback follows the source timing.
- UNOBSERVED best guess: a local playlist or reference file that points at a network URL. Sela refuses it with a protocol error and makes no network request (offline-first; VAL-MEDIA-038).
- Sela-only, not a parity item: the "Video and audio unavailable" status when Sela's bundled FFmpeg is missing or is a GPL/nonfree build. EasyWorship has no separate decoder to report. When the narrow Resources header truncates it (or the Live output line), hovering shows the full text in a hint (review round 2); also Sela-only.
- Not decided here: how a video background is fitted. The decoder can letterbox to the cue extent (`Fit::Exact`); EW8-OBS-032 shows Aspect Ratio Auto/Stretch for slide media, which the video-playback stream maps.

## Scriptures — UNOBSERVED best guesses (2026-10-22, scripture)

EasyWorship 8.0.49's Scriptures tab was not run for this change. Observed
facts it builds on: the Resources tab row (EW8-OBS-010) and the Options ›
Main Output › Scripture controls with their defaults (EW8-OBS-056: Show
verse numbers on, Show Reference on, Reference Location "After Each Slide",
Show Complete Passage off, Abbreviate Book Names off, Automatically Flow
Scripture on Multiple Slides on, minimum font size 48). The historical 2020
support article (SRC register) is not 8.0.49 evidence. Everything below is
an UNOBSERVED best guess, each listed in docs/parity-pending.md (Stream:
scripture) with the exact observation to make.

| Topic | Sela now (best guess) |
| --- | --- |
| Tab layout | Translations listed in the left column (where Songs shows its tree); a Reference/Keyword switch and one box above the verse list; footer Import Bible…, Add to Schedule, status, selection count. |
| Reference box | Parses as you type; on a malformed or missing reference the previous list, selection and Preview stay and a red note explains (VAL-BIBLE-009). `John 3 16 18` is John 3:16-18 (EW's manual); `Jude 5` is chapter 5 (PP-BIB-01). |
| Completion | Up to six books in canonical order (exact alias first) as buttons under the box; Tab or a click takes the first/that one and adds a space (VAL-BIBLE-010). |
| Verse list | The whole chapters around the reference; referenced verses selected and scrolled near the top; Shift = consecutive range, Ctrl = toggle (nonconsecutive), double-click = Go Live. |
| Keyword search | Separate Keyword mode, all words must match (last as prefix), canonical order, 200 hits; starts at two characters (owner decision, not EW behavior). |
| Slides | As many verses as fit at the smallest font size, 48 at 1080 lines; what 48 means in EW's own units is unobserved (PP-BIB-05). Small raised numbers: 0.6 of the words, raised by 0.32, measured in the small picture of the manual page Main Scripture. |
| Reference on output | EW8-OBS-115: "GEN 1:1-2 (KJV)" at the right in the manual's picture. Sela: 0.6 of the words' size, a sixteenth of the box as indent; with Show Reference Only every slide has it. Book names in the translation's language. |
| Translation switch | Keeps the selected verses; names those the new translation lacks; refuses the switch when the book or chapter is missing. With nothing selected it selects the referenced verses there; after a Reference/Keyword switch, or while a typed reference is still loading, it looks the box's text up in the new translation (PP-BIB-07). |
| Bible import | Import Bible… adds the translation row and changes nothing else: the verse list, selection, Preview and schedule selection stay; only when no translation was usable before does the box's text fill the list (Preview still stays). One file dialog at a time (PP-BIB-10). |
| Translation rows | "ID · Name", with "(damaged)" (also red) or "(restricted)" in words, visible and spoken, EN/ID; EW's marking is unobserved (PP-BIB-10). |
| Schedule item | Add to Schedule pins the selected verse text (like a song revision); title "John 3:16-18 (KJV)". EW's own scripture schedule item and its update behavior are unobserved. |
| Typing | Never triggers live shortcuts (same `SelaShow && !SelaTextInput` rule as the Songs search, EW8-OBS-047 best guess). |

### Stage output (Foldback) — UNOBSERVED best guesses (2026-10-22, stage-display)

EasyWorship 8.0.49 was not run for the stage-display stream (no Windows host).
The only observed facts are EW8-OBS-054/056: Options has a **Foldback**
section with tabs General, Song, Scripture and "Alerts and Clocks"; General
shows "Enable support for Foldback Output" (off) and its own monitor, margins
and Default Font controls; the preview thumbnail shows a clock ("02:35") and a
"next line" strip. Everything below is a reversible Sela best guess; IDs are
stream-scoped so parallel streams do not collide (the integrator may renumber).
Steps and re-runs are the PP-STG items in [parity-pending.md](parity-pending.md#stream-stage-display).

| ID | State | Record |
|---|---|---|
| EW8-OBS-STG-1 | UNOBSERVED | Foldback content and layout. Sela: header with "title · slide name" (left) and the clock (right), optional message band, current slide large, divider, "Next · <slide name>" and the next slide smaller; dark background (16,17,20), white current text and clock, sky-blue next, amber labels and message; current and next slides drawn in the live slide's resolved face (bundled DejaVu Sans while nothing is live); header label, clock, "Next ·" label and message drawn in the bundled DejaVu Sans unless only the live face draws them (`stage::chrome_face`); characters the chosen face lacks shown as U+FFFD stand-ins, fitted per region. EW's Foldback › General "Default Font" may own this instead. |
| EW8-OBS-STG-2 | UNOBSERVED | What "next" is at the last slide. Sela: "Next item · <title>" of the following schedule entry (its text is not loaded), "End of schedule" after the last entry or for a library song outside the schedule; next is computed from the live item's own slide snapshot (repeated chorus = next where the arrangement repeats it). |
| EW8-OBS-STG-3 | UNOBSERVED (format seen) | Clock: the preview showed "02:35". Sela: local time of day, 24-hour "HH:MM", no seconds, drawn by the stage process itself and updated on the minute; on by default with an Options switch. Countdowns/timers are out of scope (owner, Mission 2026-10). |
| EW8-OBS-STG-4 | UNOBSERVED | Black/Clear/Logo and the foldback. Sela: masks target the Main Output only; the stage keeps showing the current and next slide so performers keep their place. |
| EW8-OBS-STG-5 | UNOBSERVED | Foldback lifecycle and menu. Sela: with Foldback enabled the stage starts and stops with Live › Show Live Output; Sela adds Live › Show Stage Output (stop a running stage, restart a lost one in one activation, start one while Live output is on; inert while Live output is off) and Live › Stage Message… (EW8-OBS-053 lists neither). |
| EW8-OBS-STG-6 | UNOBSERVED | Stage-only message. Sela: one line (≤ 160 characters) typed privately in a dialog and sent only on Show on Stage; never drawn on the audience. EW's Alerts (EW8-OBS-056 Main Output › Alerts) are M3-04 and may own this. |
| EW8-OBS-STG-7 | UNOBSERVED | Foldback monitor default with no free monitor. Sela: "Automatic" picks a monitor that is neither primary nor the audience's; with none, the stage is not started and the Live pane says so; an explicit choice (even the audience or primary monitor) is honoured. Only Foldback › General is built; Song, Scripture and Alerts and Clocks tabs show "not available". |

### Portable bundles, backup and restore — UNOBSERVED best guesses (2026-10-23, bundle-backup-restore)

EasyWorship 8.0.49 was not run for M1-13 (no Windows host). The only observed
fact is EW8-OBS-053: the File menu has an **Export Standalone Schedule...**
row between Save Schedule As... and Close Schedule. Nothing in this ledger
covers what it writes, how such a file opens, or EW's profile backups
(EW8-OBS-075 is also unobserved). Each row below is a reversible Sela best
guess; IDs are stream-scoped (the integrator may renumber). Steps and re-runs
are the PP-BUN items in [parity-pending.md](parity-pending.md#stream-bundle-backup-restore).
Format and policy: [bundle.md](bundle.md).

| ID | State | Record |
|---|---|---|
| EW8-OBS-BUN-1 | UNOBSERVED | What Export Standalone Schedule writes: file type/extension, whether media (images, videos, audio), themes, fonts and scripture text are included, and any options dialog. Sela writes a `.selapackage` (strict ZIP + manifest) with the schedule snapshots and the profile images it uses; fonts are listed, never copied; restricted scripture is left out and listed; no options dialog. Since video-assets (2026-10-30): the videos the schedule pins are embedded by default (1 GiB per video, 2 GiB of videos and 64 videos per package; larger or over-budget ones are listed as not included) — Sela's choice until observed (PP-BUN-09). |
| EW8-OBS-BUN-2 | UNOBSERVED | How a standalone schedule opens in EW (Open Schedule, double-click, a separate import), where its media goes and what happens when a file of the same name exists. Sela opens it through File › Open Schedule: images go to the profile's Resources/Images without replacing another image (a different one keeps its name, the copy gets "name (2).png"), the schedule becomes a new file in Schedules and opens as saved. |
| EW8-OBS-BUN-3 | UNOBSERVED | EW's report of missing fonts or media after opening a schedule from another machine. Sela shows the M1-11b preflight report with the package notes on top and Locate… for each missing image; missing fonts are named with "DejaVu Sans is used instead". |
| EW8-OBS-BUN-4 | UNOBSERVED | Whether EW's standalone schedule export saves the schedule itself (title bar, unsaved marker afterwards). Sela's export is not a Save As: the schedule keeps its file and unsaved state. |
| EW8-OBS-BUN-5 | UNOBSERVED | EW profile/library backup and restore: menu placement (Profiles menu, Profiles Manager, Utilities ▸, File), file type, what is included (songs, media, schedules, settings, scripture, themes), and whether restore replaces the current profile or creates another. Sela adds Profiles › Back Up Profile… and Restore Profile… after Profiles Manager…; restore always creates a new profile folder and never replaces one. Since video-assets (2026-10-30): a backup also carries `Resources/Videos/*` (each at most 1 GiB, 2 GiB together, larger ones skipped with a listed reason) — Sela's choice until observed (PP-BUN-09). |
| EW8-OBS-BUN-6 | UNOBSERVED | EW's progress and cancel behavior for exports, backups and restores. Sela shows a modal progress dialog with Cancel (Esc) and blocks Quit while a job runs; a standalone schedule whose import completed before it saw Cancel is kept in Schedules but not opened, with a note. |
| EW8-OBS-BUN-7 | UNOBSERVED | EW's reaction to a damaged, foreign or newer package/backup. Sela refuses it before changing anything and says why (damaged, unsafe, newer Sela, wrong kind), adding "Nothing was changed." |

### Video playback — UNOBSERVED best guesses (2026-10-23, video-playback)

EasyWorship 8.0.49 was not run for the video-playback stream (no Windows
host). Observed facts it builds on: EW8-OBS-032 (the Slide pane's Background
has Media Fill, Select Media…, Media Usage, Aspect Ratio, Repeating Auto,
Volume, disabled for an image), EW8-OBS-038 (Fill list), EW8-OBS-039 (Select
Media… lists Videos first, thumbnails named without extensions) and SRC-10
(Repeating loops "until you stop it or until you go live to something
else"; "Set as Logo Background" for a video). Everything below is a
reversible Sela best guess; steps and re-runs are the PP-VP items in
[parity-pending.md](parity-pending.md#stream-video-playback). Design:
[media.md](media.md#video-backgrounds-and-playback-m2-02-m2-03-m2-05-basic).

| ID | State | Record |
|---|---|---|
| EW8-OBS-VP-1 | UNOBSERVED | Media tab: Sela has Videos and Images as two categories in the tab's left column (Images stays the tab's first view); EW's Media tab categories and their order are unobserved (EW8-OBS-019 saw Media › Images only). Rows show a poster and the name without its extension. |
| EW8-OBS-VP-2 | UNOBSERVED | Video thumbnails and Preview tiles show the clip's first frame; which frame EW shows is unobserved. |
| EW8-OBS-VP-3 | UNOBSERVED | A new video Media Fill repeats ("Repeating Auto" read as on for a background) and uses the aspect default (Zoom, like images); Repeating off plays once and holds the last frame. Volume per file is not built (EW8-OBS-VP-13). |
| EW8-OBS-VP-4 | UNOBSERVED | Go Live on a slide with a video background starts the video at its first frame when the slide appears; the renderer prepares (primes) it before, and a video that does not open never replaces the live slide (Sela failure policy). |
| EW8-OBS-VP-5 | UNOBSERVED | Next/Previous between slides that share the same background video keep it running (no restart); a slide with another background stops it. |
| EW8-OBS-VP-6 | UNOBSERVED | Masks over a playing video (EW8-OBS-006): Black and Logo hide it while it keeps running; Clear shows it without the text; turning the mask off shows the current position. Masks never pause, restart or mute it. |
| EW8-OBS-VP-7 | UNOBSERVED | Live transport: a row under the Live pane with Play/Pause, Restart and "state · position / length" while a video background is live; no keyboard shortcuts. Since 2026-12-29 icons, and Stop, a position slider and the time left for a video on its own (EW8-OBS-099). EW's own media controls (placement, a seek bar, shortcuts) are unobserved. |
| EW8-OBS-VP-8 | UNOBSERVED | Restart plays from the first frame, also from Paused or after the end; Play after the end replays. |
| EW8-OBS-VP-9 | UNOBSERVED | A missing or replaced background video shows black behind the text with the warning "Background video ‘NAME’ is missing; showing black" (the image rule of M1-05h), checked again for every cue, also after the clip played earlier in the session (Sela best guess; review round 1); no Go Live dialog for videos yet. Select Media… › Import… in the Song Editor runs one import at a time with Cancel import (best guess; EW's import progress UI is unobserved). |
| EW8-OBS-VP-10 | UNOBSERVED | Preview never plays a video (its tiles show the first frame); only Live does. |
| EW8-OBS-VP-11 | UNOBSERVED | Importing a video copies it into the profile (like images); a file FFmpeg cannot play is refused with the reason; the same name with other bytes gets "name (2)". EW's copy-versus-reference choice is unobserved. |
| EW8-OBS-VP-12 | UNOBSERVED (order seen) | Select Media… opens on Videos unless the current media is an image (EW8-OBS-039 showed Videos first and empty). |
| EW8-OBS-VP-13 | UNOBSERVED | Audio of a background video (M2-04 slice): plays with the live video at the volume beside Previous and Next (100 % at every start), follows its Pause/Play/Restart/Seek and loop, is silent after a play-once end, and keeps playing under Black, Clear and Logo (masks never mute it); an amber dot on the speaker notes "No sound output" or "Sound failed; the video plays on silently". EW's background-video audio default (Volume, mute, whether masks or the Audio mute affect it) is unobserved. |
