# Linux native E2E harness (X11)

Status: **implemented-unqualified** (M0-03 slice, 2026-10-22). The harness
drives the real GPUI operator and the real `sela --audience` renderer on a
virtual X display. It is feature-level evidence that the application behaves
on Linux; it is **not** hardware, GPU, display-timing, DPI, Windows, screen
reader or EasyWorship-parity qualification (see [Known limits](#known-limits)).
Windows runs stay in [native-testing.md](native-testing.md); what the owner
still has to run on Windows and observe in EasyWorship is in
[parity-pending.md](parity-pending.md).

Tools for work in an orb, in `scripts/orb` (each says at its top how it is called):
`gatetree.sh` runs the gate on a commit in a worktree of its own, `calm.sh` runs cargo beside
it, `quiet.sh` repeats a timed script on a calm machine, `mutate.sh` removes one rule at a time
and runs the tests, `snapall.sh` and `restack.sh` move unfinished work onto a newer commit.
`mutants/` holds the lists of M1-03b, which never ran, M1-02f, where 4 of 33 ran, and THO-1027.

Files:

- `scripts/native_x11.py`: shared harness (Python standard library plus
  external tools; no pip packages).
- `scripts/<feature>-x11.py`: one script per feature. Ported so far:
  `live-output-x11.py`, `schedule-x11.py`, `song-editor-x11.py` (from the
  `*-windows.py` scripts of the same name). New with a Windows counterpart:
  `song-import-x11.py` (import-framework; `song-import-windows.py`).
  End-to-end scenarios (backlog "Repeatable end-to-end scenarios"):
  `scenario-s01-x11.py` (fresh profile, New Song, schedule, save, reopen,
  Go Live) and `scenario-s02-x11.py` (present A, edit B, Next/Previous,
  masks, Go Live under Black), with Windows counterparts
  `scenario-s0{1,2}-windows.py` (scrutiny-r2). Feature scripts written on
  the harness: `autosave-x11.py` (M1-12, S03; Windows counterpart
  `autosave-windows.py`), `themes-x11.py` (M1-08; Windows counterpart
  `themes-windows.py`). Finding while writing `themes-x11.py`: after an
  editor window of the operator process closes, or once the operator's X
  title names the schedule, AT-SPI lookups of the operator frame by title
  time out, so the script locates operator controls once and reuses their
  centers.
  Also new with their feature: `media-backend-x11.py` (media-core; needs
  `scripts/fetch-ffmpeg`). `scripture-x11.py` (M4-03/M4-04,
  docs/scripture.md; Windows counterpart `scripture-windows.py`). `stage-display-x11.py`
  (M3-01/M3-02, docs/stage-display.md; Windows counterpart
  `stage-display-windows.py`). `ew-import-x11.py` (M4-07 EasyWorship
  library, docs/import.md "EasyWorship library"; Windows counterpart
  `ew-import-windows.py`; both build a synthetic library with
  `scripts/ew_library_fixture.py` and reuse song-import's folder chooser
  driver). `profiles-x11.py` (M1-12b): switches profiles from the menu while
  the audience output runs, then makes, renames and deletes one in Profiles
  Manager… (Windows counterpart `profiles-windows.py`). `collections-x11.py`
  (M1-04, no Windows counterpart yet): makes a folder and collections, drags
  songs in, fills one by a rule and deletes while a song is live. `media-files-x11.py`
  (M2-06, no Windows counterpart yet): imports a folder of good and bad files in one go
  moves between and searches the tiles, deletes a picture while another is live, and
  fills one collection by dragging and one by a rule. `playlist-x11.py`
  (M4-02 and M2-06, no Windows counterpart yet): combines two pictures and a clip, times
  them, and reads two and a half rounds of the loop from the audience's own pixels.
  `transitions-x11.py` (M0-07e, no Windows counterpart yet): films blends, pushes, an
  interrupted push, Black in the middle of one and a clip that leaves, and switches to a
  profile with other transitions.
  `elements-x11.py` (M4-01a, no Windows counterpart yet): adds a star and a text box in the
  Song Editor, drags, turns, locks and stores them, adds a picture, a video and Bible verses, and reads them on
  the audience while the video plays, also
  with `--language id` and `--size 760x460`.
  `theme-elements-x11.py` (M4-01a, no Windows counterpart yet): makes a theme with a text box and a
  repeating video, applies it to a song, and reads on the audience that both are on every slide,
  that the video goes on, and that a slide can do without them.
  `presentation-editor-x11.py` (M4-01b, no Windows counterpart yet): writes a presentation of four
  kinds of slide in the Presentation Editor, stores it, reads each slide on the audience and opens
  it again, also with `--language id` and `--size 760x460`.
  `presentation-masters-x11.py` (M4-01b, no Windows counterpart yet): sets a background, a star and
  the place of a title in the Masters tab, stores them, and reads on the audience which slides
  follow which master, also with `--language id` and `--size 760x460`.
  `presentation-themes-x11.py` (M4-01b, no Windows counterpart yet): makes a theme for presentations on
  its masters, finds it in the Theme list, reads on the audience that title and content slides have
  it, and takes it out with Apply to Song; also with `--language id` and `--size 760x460`.
  `presentation-timing-x11.py` (M4-01b, no Windows counterpart yet): gives the Master two seconds,
  turns on Loop Presentation, and reads on the audience that three slides with words follow each
  other and come round, and that one with Loop Slide stays until Right; also with `--language id`
  and `--size 760x460`.
  `schedule-items-x11.py` (M1-09a, no Windows counterpart yet): changes the words of one of
  two copies of a song, gives it a title and a note, moves, cuts and pastes it, and compares
  the audience's pixels before, after and after a restart. `item-look-x11.py` (M1-09b, no
  Windows counterpart yet): drops pictures and a theme on a song's row and on one slide in
  Preview, tries a theme on a library song, and reads what is behind the words.
  `open-items-x11.py` (M1-09c, no Windows counterpart yet): goes live from the slides under
  an item, drops pictures on them, adds a schedule file, and brings an item into the library
  through Compare, read from the audience's pixels. `views-x11.py` (M1-02f, no Windows
  counterpart yet): sends slides from the combined pane and through Contiguous, tries a theme
  beside the resources, turns the window dark, restarts, and compares with the audience.
  `keys-x11.py` (M1-03b, no Windows counterpart yet): sends slides by number, leaves a
  presentation and goes back to its slide, and brings alerts up with their keys.
  `one-monitor-x11.py` (M1-03c, no Windows counterpart yet): the output covers the only
  monitor and steps aside with Ctrl+Space, read from the pixels of the whole screen; stops an
  output in front with SIGSTOP and kills the operator behind one.
  `output-fonts-x11.py` (M1-16a, no Windows counterpart yet): sets the Default, Song, Label and
  Copyright Font in Options and reads their colors and places from a 1920x1080 audience, then
  capitals, word wrap, and the light that comes through clear letters inside their outline.
  `presentation-fonts-x11.py` (M1-16a, no Windows counterpart yet): sets the Title, Subtitle and
  Content Font in Options and reads the boxes of a presentation from the audience before and after.
  `slide-labels-x11.py` (M1-16a, no Windows counterpart yet): gives the chorus a color and a
  key in Options, reads the color in Live and the Song Editor, and jumps with the key.
  `output-place-x11.py` (M1-16a, no Windows counterpart yet, two monitors): sets margins with a
  picture live, then a custom position, and starts Sela with Live output on; reads the place of
  the picture from the pixels of the whole desktop.
  `stage-place-x11.py` (M1-16a, no Windows counterpart yet, three monitors): the same for Foldback,
  with a clock that goes on and an audience output of which no pixel changes.
  `theme-kinds-x11.py` (M1-08c, no Windows counterpart yet): makes a scripture theme of a
  picture, drops pictures on one slide and on all slides of a scheduled psalm, saves, restarts
  and opens it again, and reads the audience's pixels.
  `alerts-x11.py`
  (M3-04, no Windows counterpart yet): nursery calls and messages over a slide,
  under Clear and Black, with a stopped operator, and the stage beside them; then
  a template made, shown, and shown again after a restart, and a 12 second
  countdown that ends its message while the operator is stopped, and a service set in
  Options with a countdown to it.
  `bundle-x11.py` (M1-13, S04, docs/bundle.md;
  Windows counterpart `bundle-windows.py`): two private profiles, the
  package and backup checked with Python's `zipfile`; result lines are read
  through their AccessKit ids `bundle-result-<n>` and `preflight-package-<n>`
  (list items: an AccessKit Label exposes no name over AT-SPI here).
  `video-x11.py` (M2-02/M2-03/M2-05 basic, docs/media.md "Video
  backgrounds and playback"; Windows counterpart `video-windows.py`; makes
  its clip with the fetched LGPL FFmpeg, so it needs `scripts/fetch-ffmpeg`).
- Older X11 scripts (`native-smoke.sh`, `operator-shell.py`,
  `song-library.py`) predate the harness and were not run or ported in this
  slice; the documented `native-smoke.sh` command still uses
  `VK_DRIVER_FILES=/dev/null`, which no longer works (see below).

## Prerequisites

Ubuntu 24.04 packages (this container has all of them; the last four groups
were installed on 2026-10-22 for this slice):

| Need | Packages |
| --- | --- |
| Virtual display, WM, input, capture | `xvfb openbox xdotool x11-utils imagemagick` |
| Software Vulkan for GPUI and the audience | `mesa-vulkan-drivers` (lavapipe ICD `/usr/share/vulkan/icd.d/lvp_icd.json`) |
| Private session bus | `dbus-daemon libglib2.0-bin` (`gdbus`) |
| Control lookup by id (AT-SPI) | `at-spi2-core` |
| File dialogs (GPUI uses xdg-desktop-portal on Linux) | `xdg-desktop-portal xdg-desktop-portal-gtk` |
| Two-monitor `dual` display | `xserver-xorg-video-dummy x11-xserver-utils` (pulls `xserver-xorg-core`) |

`python3 scripts/native_x11.py doctor` lists what is present. Build the
debug binary and the fixture seeder first (or pass `--build` to a script):

```sh
cargo build --locked -j 3 --bin sela --example seed_library
```

## Running

Every feature script takes the same options:

```sh
python3 scripts/live-output-x11.py                 # private Xvfb display (default)
python3 scripts/live-output-x11.py --kind dual     # private two-monitor Xorg display
python3 scripts/live-output-x11.py --display :100  # attach to an existing display
#   --binary PATH  --seed PATH  --out DIR  --build
```

By default a run starts its **own** X server (the server picks a free display
number through `-displayfd`) and its own Openbox, and stops both at the end.
Several scripts can therefore run at the same time without sharing focus or
the XTEST pointer (checked: `schedule-x11.py` and `song-editor-x11.py` in
parallel on `:0` and `:1`, both PASS). Lavapipe is CPU heavy: on a 4-CPU
machine keep at most two or three runs in parallel next to a cargo build.

To keep one display for repeated runs (the 2026-10-22 runs used `:100`):

```sh
python3 scripts/native_x11.py serve --display :100 &   # Xvfb :100 1920x1080x24 -nolisten tcp + Openbox
python3 scripts/schedule-x11.py --display :100
kill %1                                                 # stops Xvfb and Openbox
```

`serve` starts Openbox with the harness rules (below). An attached display
whose window manager lacks those rules still works, but the xvfb-kind
audience window may overlap the operator. Only one run may use an attached
display at a time.

## Display findings (2026-10-22)

- **GPUI needs Vulkan.** At the pinned zed `a846890` GPUI renders through
  wgpu's Vulkan backend on Linux. `VK_DRIVER_FILES=/dev/null` (the old
  software-GL workaround in [native-testing.md](native-testing.md)) now makes
  the operator exit with "Failed to create surface for any enabled backend".
  The harness sets `VK_DRIVER_FILES` to the lavapipe ICD for every app it
  starts (set `SELA_E2E_KEEP_VULKAN=1` to keep the caller's drivers). The
  audience renderer (winit + wgpu) also renders correctly on lavapipe; its
  `gl` backend is not compiled into this build.
- **Xvfb has one RandR CRTC.** winit (0.30.12, `x11/monitor.rs`) builds its
  monitor list from CRTCs, so under Xvfb the audience sees one monitor named
  `screen`, and `secondary` shares it with the operator window, hidden until
  Ctrl+Space (M1-03c).
  `xrandr --setmonitor` (RandR 1.5 monitors) does not help: checked on a
  3840x1080 Xvfb, `sela --list-monitors` still printed only `screen 3840 1080`.
  The `xvfb` kind therefore runs the audience in its development `window`
  placement (`SELA_AUDIENCE_MONITOR=window`), and the harness Openbox rules
  put the operator at the top-left and the audience at the top-right as a
  624x351 window that is not focused on map, so neither covers the other on a
  1920x1080 screen. The audience renders and reports "Live output 624×351".
- **`dual` kind: a real second monitor.** Xorg with the dummy driver exposes
  sixteen outputs; the harness enables DUMMY0 (primary) and DUMMY1 at
  1920x1080 side by side, so winit sees two monitors and the audience opens
  with the production `secondary` placement, borderless and covering DUMMY1
  (1920x1080 captures). No window rules are applied there.
- **Linux finding: the audience takes the focus.** On the `dual` display
  Openbox gives the input focus to the audience window when it maps: winit
  0.30's X11 backend ignores `with_active(false)`, which keeps it unfocused
  on Windows. `live-output-x11.py --kind dual` fails on this unless
  `--tolerate-audience-focus` records it (each Live on is listed in
  `summary.json`) and re-activates the operator. Tracked in
  [backlog M1-10](backlog.md#m1-10--previewlive-controls-and-acknowledged-state);
  Windows is unaffected (`live-output-windows.py` asserts it).
- File dialogs are the GTK file chooser of `xdg-desktop-portal-gtk`, served by
  the run's private D-Bus session (portal choice pinned by a private
  `portals.conf`). They open in a separate process and are found through the
  run's process tag, never by title.

## Harness API (`import native_x11 as nx`)

Script scaffolding:

- `nx.main(body, __doc__, "<feature>-x11", seed=True, options=None)`: parses
  the common options, checks tools and binaries, starts or attaches the
  display, calls `body(session)` (which returns the PASS message), prints the
  final `PASS:`/`FAIL:`/`ENVIRONMENT:` line, captures every window of every
  app on failure, writes `summary.json` and always cleans up. `options` adds
  script-specific arguments.
- `Session`: `args`, `display`, `out`, `summary` (dict written to
  `summary.json`), `app(args, name=..., scratch=None, env=None, a11y=True,
  portal=True, audience_monitor=None, audience_backend=None)`,
  `temp(prefix)` (deleted at the end), `save(window_or_image, name)`,
  `close_app(app)` (keeps its log).
- `Failure` (exit 1) and `EnvironmentProblem` (exit 2). A plain `assert`
  also counts as a failure, with its traceback in `summary.json`.

Processes and profile:

- `App` launches the binary with a new temporary profile (`HOME`,
  `XDG_RUNTIME_DIR` mode 700, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`,
  `XDG_CACHE_HOME`) and a private `dbus-daemon`; with `--operator-library`
  or `--library` the Sela profile is that file's folder. Every process it
  starts, and everything they spawn (audience, D-Bus services, portal),
  carries a private `SELA_E2E_RUN=<tag>` environment entry; `close()` kills
  every live process with that tag (TERM, then KILL) and deletes the profile.
  The harness is a child subreaper, so orphans are reaped, not left as
  zombies.
- `app.window(timeout, title=None)`, `app.windows()`, `app.all_windows()`
  (with the audience), `app.new_window(known)`, `app.audience(timeout)` →
  `(pid, window)` of the child titled "Sela audience output",
  `app.wait_exit(timeout)` (fails if a window outlives the process),
  `app.running()`, `app.log()`, `app.descendants()`; module level
  `alive(pid)`, `wait_dead(pid, timeout)`, `children(pid)`.
- `app.controls(window)` → `{author_id: Control}` and
  `app.control(id).center`: AccessKit ids (the same ids UIA exposes on
  Windows, e.g. `live-next`, `mask-black`, `song-0`) with window-relative
  rectangles, read over AT-SPI with `gdbus`. Positions hold only for the
  layout at the time of the call. `Control.role` is the AT-SPI role name
  ("dialog", "push button", "list item", ...): AccessKit's adapter answers
  GetRoleName with an empty string, so the harness maps GetRole's number
  (scrutiny-r2; before that every role read as ""). Controls are looked up
  under the window's current title, which GPUI hands to AT-SPI when a frame
  begins.
- `app.file_dialog()`, `app.drive_file_dialog(path, cancel=False,
  owner=window)`: the portal Save/Open dialog; the path is typed into the
  location entry (Ctrl+L) in one burst because GTK's inline completion
  rewrites a slowly typed path.
- `nx.seed_library(path, *flags, seed=...)` (`examples/seed_library`),
  `nx.solid_png(path, w, h, rgb)`, `nx.write_png`, `nx.default_binary()`,
  `nx.default_seed()`, `nx.build()`.

Input (every call verifies the X input focus first; window-relative client
coordinates):

- `activate(window)` (bounded, verified), `ensure_focus(window, what,
  strict=False)`: a focus theft is printed and listed in `nx.THIEVES` (and in
  `summary.json`), then the window is re-activated, or the run fails when
  `strict`.
- `press(window, *chords)` with Windows-script names (`ctrl+q`, `pagedown`,
  `shift+tab`, `ctrl+delete`, `enter`) or xdotool keysyms;
  `type_text(window, text)`; `click`, `double_click`, `right_click`,
  `click_with(window, "ctrl", x, y)`, `mouse_move`, `mouse_down`,
  `mouse_up`, `drag(window, start, end)`, `scroll(window, x, y, clicks)`;
  `wm_close(window)` (Openbox Alt+F4, i.e. WM_DELETE_WINDOW, the X11 analogue
  of WM_CLOSE); `resize`, `move`, `geometry`, `focused()`,
  `window_name`, `window_exists`, `visible_windows(pid)`.

Waiting and captures:

- `wait_until(probe, timeout, what)`: bounded polling; returns the probe's
  truthy value or fails naming `what`.
- `capture(window)` → `Image` (root grab cropped to the client area; direct
  window grabs of GL/Vulkan windows are black or hang under Xvfb),
  `capture_stable(window)` (two equal consecutive grabs), `digest(window)`,
  `wait_for_change(window, before_digest, timeout, what)` → `(settled image,
  ms to first change)`.
- `Image`: `pixel`, `center`, `crop`, `digest`, `save`, `samples`,
  `count(rgb_or_predicate, tolerance, step, region)`, `box(...)`,
  `ink_box()` (near-white text box), `brightest()`, `colors()`,
  `difference(other)`; `near(a, b, tolerance)`.

Library and schedule files (read-only SQLite URIs, never through the app):
`song_payloads`, `section_ids`, `section_formats`, `backgrounds`,
`catalog_song_ids`, `read_schedule`, `sqlite_ro`.

Command line: `python3 scripts/native_x11.py doctor | serve [--display :N]
[--kind xvfb|dual] | openbox-config PATH [--kind] [--screen WxH]`.

## Conventions for feature scripts

1. **Name and shape.** `scripts/<feature>-x11.py`, executable, `#!/usr/bin/env
   python3`, standard library plus `native_x11` only. The module docstring is
   the `--help` text: usage, every check in order, and an "X11 differences"
   paragraph naming what differs from the Windows script or from Windows
   behavior. End with `sys.exit(nx.main(body, __doc__, "<feature>-x11"))`.
2. **Private everything.** Default to a private display (do not hard-code
   `:100`); start apps only through `session.app`, seed fixtures only into
   `session.temp()` folders with `nx.seed_library` and original synthetic
   content. Never search windows by title across the display, never touch
   the user's profile, session bus or display services.
3. **Input.** Use `press`/`click`/`type_text` (focus verified). Locate
   controls by AccessKit id (`app.control`) rather than counted Tabs when the
   path is not itself under test; pixel coordinates only where the Windows
   script also uses them (scale is 1.0 under Xvfb).
4. **Waits.** Every wait is bounded (`wait_until`, `wait_for_change`,
   `app.window`, `app.audience`); short fixed sleeps only to let a frame
   settle before a capture, as the Windows scripts do.
5. **Assertions.** Assert the same behavior as the Windows script where X11
   allows; document each difference in the docstring and in the work log.
   Prefer data assertions (SQLite, schedule files, process exit) over pixels;
   pixel checks sample colors or compare digests, never a stored golden PNG.
6. **Exit codes.** 0 PASS, 1 behavior failure, 2 environment problem (missing
   tool, binary or display; never reported as a pass), 130 interrupted. The
   last line is `PASS: <what was checked>`, `FAIL: <why>` or
   `ENVIRONMENT: <why>`.
7. **Artifacts.** `.amp/in/artifacts/<feature>-x11/` (ignored by git;
   `--out` to change): `summary.json` (binary path and SHA-256, git
   revision, display kind and monitors, measurements, focus thieves, error),
   named window captures, `failure-<app>-<n>.png` and each app's log. The
   folder's earlier PNG/log/summary files are deleted at start. Never keep a
   root capture: other runs' windows may be on it.
8. **Evidence.** Inspect the captures yourself before claiming a pass, and
   record the exact command, display kind, result and artifact path in the
   work log. A pass here never closes a Windows, hardware or reference item.

## Results (2026-10-22 onward; `:N` = `serve --display :N`)

The first six rows ran the HEAD f05e27a debug binary on 2026-10-22; each
later row names its stream and date and ran the debug binary of that
stream's tree (commits in the work log record of the same name).

| Script | Display | Result |
| --- | --- | --- |
| `live-output-x11.py --display :100` | xvfb, audience `window` 624x351 | PASS (58 s) |
| `schedule-x11.py --display :100` | xvfb | PASS (34 s) |
| `song-editor-x11.py --display :100` | xvfb, editor 1180x740 | PASS (64 s) |
| `live-output-x11.py --kind dual --tolerate-audience-focus` | private dual, audience `secondary` 1920x1080 | PASS, four tolerated focus thefts |
| `live-output-x11.py --kind dual` | private dual | FAIL as expected: the audience took the focus |
| `schedule-x11.py` + `song-editor-x11.py` in parallel | private xvfb `:0` and `:1` | PASS, PASS |
| `song-import-x11.py --display :112` (import-framework, 2026-10-22) | xvfb, audience `window` | PASS (27 s) |
| `ew-import-x11.py --display :121` (ew-library-import, 2026-10-23, binary sha256 `9b7bc1893541af33…`) | xvfb `:121` (own Xvfb + openbox), no audience | PASS (18 s) |
| `ew-import-x11.py --display :121` (ew-library-import review round 2, 2026-10-23, binary sha256 `b560f23fe0c0eafb…`, revision `6f70639` plus the uncommitted fix) | xvfb `:121` (own Xvfb + openbox), no audience | PASS (19 s; same summary and rows) |
| `ew-import-x11.py --display :121` (ew-library-import review round 2 after merging `c0df21e`, 2026-10-23, binary sha256 `bccea19e0295d5f6…`) | xvfb `:121` (own Xvfb + openbox), no audience | PASS (18.4 s; same summary and rows) |
| `video-x11.py --display :123` (video-playback, 2026-10-23; own `native_x11.py serve --display :123`) | xvfb, audience `window` 624x351 | PASS (41 s; Go Live to first audience change 159-418 ms, audience 48% CPU and its FFmpeg child 7% while playing, this VM only) |
| `video-x11.py --display :123` (video-playback review round 1, 2026-10-23: per-cue pin checks) | xvfb, audience `window` 624x351 | PASS (Go Live to first audience change 322 ms, two FFmpeg children, audience 49.5% CPU, this VM only) |
| `autosave-x11.py --display :113` (2026-10-22, autosave-recovery; review round 1 adds the unanswered-close step) | xvfb `serve --display :113` | PASS (19 s; round 1: 20.5 s) |
| `songs-browser-x11.py --display :114` (songs-browser, 2026-10-22; re-run 2026-10-23 after review) | xvfb (`serve --display :114`), audience `window` 624x351 | PASS (Sort by keys mouse + keyboard, restart, label search, Options Song tab; since 2026-10-23 a song is Live and typing "bravo." in the search box, "CCLI b." in License Info and OK with changed options leave the audience frame unchanged; this catches leaked Black/Clear/Logo keys but not a re-cue on OK, which re-renders a pixel-identical slide here because the 351 px output draws no copyright strip: the GPUI test `typing_in_license_info_never_toggles_masks_or_cues_live` covers that) |
| `themes-x11.py --display :117` (themes stream, 2026-10-22, binary sha256 `f37bf47ba9dd1ca2…`) | xvfb `:117` (`serve --display :117`), audience `window` 624x351 | PASS (40 s) |
| `themes-x11.py --display :117` (themes review round 1, 2026-10-23, binary sha256 `0e1855b2e1137d1a…`; step 6 now edits the live theme) | xvfb `:117` (`serve --display :117`), audience `window` 624x351 | PASS (42 s) |
| `themes-x11.py --display :117` (themes review round 2, 2026-10-23, binary sha256 `9b60e612488b600a…`) | xvfb `:117` (`serve --display :117`), audience `window` 624x351 | PASS (42 s) |
| `bundle-x11.py --display :122` (bundle-backup-restore, 2026-10-23; `serve --display :122`) | xvfb, no audience output | PASS (about 45 s) |
| all eight `*-x11.py` scripts `--display :131` (pr1-review, 2026-10-23, after the native_x11 timeout and AT-SPI probe fixes) | xvfb (`serve --display :131`), audience `window` 624x351 | PASS: schedule 35 s, song-import 31 s, autosave 24 s, songs-browser 47 s, live-output 60 s (underline run 514 px of a 514 px line; non-underlined slides at most 31 px), scenario-s01 47 s (chorus black samples 23684), scenario-s02 52 s, song-editor 66 s |
| all fifteen `*-x11.py` scripts `--display :198` (wave completeness check, 2026-10-23, merged head `4e1b6ff`, binary sha256 `d61e0ca86b9bd457…`) | xvfb (`serve --display :198`), audience `window` 624x351 | PASS: autosave 22 s, bundle 45 s, ew-import 19 s, live-output 61 s, media-backend 21 s, scenario-s01 49 s, scenario-s02 57 s, schedule 36 s, scripture 52 s, song-editor 66 s, song-import 32 s, songs-browser 44 s, stage-display 33 s, themes 46 s, video 43 s |

GTK portal folder chooser notes (song-import-x11.py): it opens on Recent,
where Enter in the location entry does nothing, so the script first clicks
the sidebar's Home row; a GTK tooltip under a resting pointer is a visible
portal window that `App.file_dialog()` may return, so the pointer is parked
away before the chooser opens; GPUI reads the X keymap at start and ignores
xdotool's on-the-fly mapping for characters outside the US layout, so "ñ" is
mapped to a spare keycode with `xmodmap` before the operator starts.

scrutiny-r2 (2026-10-22, `:111` = `serve --display :111`, HEAD of
`wave/scrutiny-r2`): `scenario-s01-x11.py` and `scenario-s02-x11.py` PASS,
and the three ported scripts above PASS again on the same binary (exact
commands and timings in the work-log record "scrutiny-r2"). Review round 1:
`native_x11.viewable(wid)` answers "exists and mapped" from one xwininfo
query (a window vanishing between two queries counts as gone), used by
`App.wait_exit`, the file dialog close wait and the scenario scripts; S01 now
also checks Options and the editor close prompt, S02 the Schedule item menu.
Review round 2: S02 step 2c drives New ▾ (show keys inert while open; a
press released 300 px away closes it and the first Enter reopens it) with
`nx.drag`; it FAILS on the binary without the SC2-FOCUS-03 fix.

Failure handling was checked with a nonexistent binary and an unusable
display (exit 2) and with a deliberate failure while the audience was live
(exit 1, operator and audience captured, all twelve tagged processes ended,
no temporary folder left).

## Known limits

- Software rendering (lavapipe/llvmpipe) on a virtual framebuffer: no GPU,
  driver, present pacing, vsync, scanout, hotplug, sleep/resume or device
  loss evidence; timings in `summary.json` are capture-polling latencies, not
  cue latency.
- Scale 1.0 at 96 dpi only; no mixed-DPI, fractional scaling or HiDPI.
- Openbox, not DWM: activation, focus-stealing and close semantics differ;
  Alt+F4 stands in for WM_CLOSE.
- The `xvfb` audience is a decorated development window, not the
  monitor-covering production window; use `--kind dual` for that path.
- AT-SPI ids are AccessKit's author ids, the same source as UIA ids, but this
  is not a Narrator/UIA or Orca qualification.
- The GTK portal file chooser is not the Windows common dialog; dialog
  wording, default folders and keyboard behavior differ.
- Fonts differ (no Arial; DejaVu fallback), so text metrics differ from
  Windows; no IME.
- No EasyWorship reference can run here; nothing in these runs is parity
  evidence.

## Stage output (stage-display, 2026-10-22)

`scripts/stage-display-x11.py` drives the operator with Foldback enabled and
checks both renderer children (`sela --audience`, `sela --stage`); see its
docstring and [stage-display.md](stage-display.md). Harness additions:
`STAGE_TITLE`, `App.stage(timeout)`, an Openbox rule placing the `window`
stage (`SELA_STAGE_MONITOR=window`, 624x351) below the audience on the `xvfb`
kind, and a `triple` display kind (Xorg dummy, DUMMY0 primary plus DUMMY1 and
DUMMY2 at 1920x1080) for the production placement of both outputs. Since
2026-12-29 step 9 also sets the clock and the service interval in Options and
sees them count on the stage only.

What works for two or more outputs on Linux (checked on `:118`):

- One Xvfb screen: one winit monitor, so both outputs use `window`.
- `Xvfb :118 -screen 0 1920x1080x24 -screen 1 1920x1080x24`: two X
  screens; `sela --list-monitors` prints one `screen` monitor on `:118` and
  on `:118.1`, so it does not give winit a second monitor either.
- Xorg with the dummy driver and three RandR outputs (the `triple` kind, or
  started by hand on `:118` with the same `dummy.conf` at `Virtual 5760 1080`
  and the `xrandr --addmode/--output` commands of `Display.start`): winit sees
  DUMMY0/1/2; the audience covers DUMMY1 and Options › Foldback "Automatic"
  puts the stage on DUMMY2. Openbox focuses each output window on map (the
  M1-10 Linux finding also holds for the stage); `--tolerate-output-focus`
  records it.
- Full-screen captures of a 5760x1080 root need ImageMagick temporary space;
  with `/` full, set `MAGICK_TEMPORARY_PATH` and `TMPDIR` to a tmpfs folder.

| Script | Display | Result |
| --- | --- | --- |
| `stage-display-x11.py --display :118` | Xvfb 1920x1080 + harness Openbox rules; both outputs `window` 624x351 | PASS |
| `stage-display-x11.py --display :118 --tolerate-output-focus` | Xorg dummy, three monitors; audience DUMMY1, stage DUMMY2 (Automatic) | PASS, two tolerated focus thefts by the stage window |
