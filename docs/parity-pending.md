# Parity pending: EasyWorship observations and Windows runs

The short version, by machine: [hardware-checks.md](hardware-checks.md).

Use this checklist for remaining EasyWorship **8.0.49** observations and
Windows checks. A checked script covers only the assertions in that script.
Separate observations, accessible interaction, device and release checks stay
open until exercised. Row numbers refer to the [run order](#windows-script-run-order).

How to use it:

- Observation rules stay those of the reference runbook: lawful install,
  disposable profile, original fixtures (songs A1–A3/B1–B3, an original logo,
  an original timecoded clip with audible ticks), never save into EasyWorship
  unless an item says so, record build/OS/DPI/displays and artifacts. Append a
  dated `RUN-…` section and new `EW8-OBS-…` rows to
  reference-observations.md; never overwrite an earlier result.
- When an item is done, tick it and add `run/record, date, evidence path`.
  When an observation contradicts Sela, open a ticket and link it here.
- "Sela now" is the current behavior or rule (best guesses are marked); "Re-run"
  names the Sela script to run after the observation or after a fix.
- Feature streams add their own items under their `## Stream:` section below
  (same item format), including every Windows script they could not run.

Common Windows prerequisites are listed once in
[Windows script run order](#windows-script-run-order).

## Reference access and fixtures (W01)

- [x] **PP-REF-01 About build and license limits** (EW8-OBS-001, -010).
  Steps: open Help › About in the installed EasyWorship, capture the build
  string (menus do not render through PrintWindow: use a screen grab); record
  what the unlicensed edition blocks. Sela now: the pin is FileVersion
  8.0.49.0 read from the executable only. Re-run: none (record only).
  **RUN-W08, 2026-12-28**: "Version 8.0 Build 8.0.49", Free Edition; output is
  watermarked, nothing else was refused.
- [ ] **PP-REF-02 Original A/B fixtures and capture setup** (W01 steps 2–4).
  Steps: create songs A and B with three slides each by hand (synthetic input
  did not reach the editor's fields in RUN-W01), an original logo and a
  timecoded clip with audible ticks; set up a camera or capture of the
  physical audience display with a visible time marker. Needed by most items
  below. Sela now: n/a. Re-run: none.

## Selection, Preview and Live (W02)

- [ ] **PP-W02-01 Multi-item selection and Go Live** (EW8-OBS-002, -013; M0-02
  "multi-item W02"). Steps: with A1 live, single-click B in the Schedule,
  select B2 in Preview, step Preview next/previous, select a resource, type a
  search; record whether A1 stays on the audience after each; then Go Live by
  button, by Preview double-click and by Page Down, and record which slide
  applies and where focus lands. Sela now: Preview selection never changes
  the audience; Go Live applies the selected Preview slide and focuses the
  Live pane (EW8-OBS-014, single item). Re-run: `live-output-windows.py`,
  `navigation-windows.py`.
- [ ] **PP-W02-02 Editing the live item.** Steps: with A live, edit and save A
  (and separately edit-and-cancel a copy of B); record whether the audience
  changes before a new Go Live. Sela now: the live scene changes only on a
  new cue; schedule items pin song revisions until Update items. Re-run:
  `schedule-remainder-windows.py`.
- [ ] **PP-W02-03 Duplicate occurrences, reorder and removal of the live
  item.** Steps: schedule A twice, go live on the second occurrence, reorder
  and remove preceding items, then delete the live item; record the Live
  marker and the audience. Sela now: the live item keeps its identity across
  reorder/removal and no cue is sent (M1-09a). Re-run: `schedule-windows.py`,
  `schedule-remainder-windows.py`.
- [x] **PP-W02-04 Pending library Go Live against a newer Live selection**
  (EW8-OBS-066b). Steps: start a Songs-tab Go Live on a large song and, while
  it loads, click another Live slide; record which wins. Sela now: the older
  pending Songs Go Live still replaces the newer Live selection when it loads
  (UNOBSERVED, held load in `src/tests/pending_go_live.rs`). A load that fails
  ends the request. The existing `live-output-windows.py` smoke alone cannot
  decide this race.
  **RUN-W08, 2026-12-28**: the newest command wins (EW8-OBS-066b). Sela changed: a
  Live click ends a pending Go Live. EW had no slow load to hold.

## Masks and logo (W03)

- [x] **PP-MASK-01 Live double-click with combined masks** (EW8-OBS-020,
  M0-02 "combined-mask double-click"). Steps: from A1 live set Black+Clear,
  double-click Live slide 2; repeat with Logo+Clear; record indicators and
  audience. Sela now: one double-click clears both cover and Clear
  (provisional). Re-run: `live-output-windows.py`.
  **RUN-W08, 2026-12-28**: both masks clear (EW8-OBS-079). Sela matches; row 11 passed
  2026-12-28 but has no combined-mask double-click.
- [x] **PP-MASK-02 Single-click on a Live slide under a mask** (EW8-OBS-020).
  Steps: under each single mask single-click Live slide 3. Sela now: applies
  the slide and keeps the mask (provisional). Re-run: `live-output-windows.py`.
  **RUN-W08, 2026-12-28**: slide applied, mask kept (EW8-OBS-079). Sela matches.
- [ ] **PP-MASK-03 Mask across profile close/reopen** (W03 lifecycle).
  Steps: with each single mask on, close and reopen EasyWorship; record the
  startup mask state. Sela now: masks persist across Live output off/on in one
  session (EW8-OBS-017); no mask state is saved, so a restart starts with
  none. Re-run:
  `live-output-windows.py`.
- [ ] **PP-MASK-04 Masks with motion and audio** (EW8-OBS-006, -020; M0-02
  "motion/audio"). Steps: W03 single, pair and masked-apply cases with the
  timecoded clip live, including clip end and loop boundary; record picture
  position and audible continuation. Sela now: no video/audio playback yet
  (M2-03/M2-04). Re-run: none yet (stream `video-playback`).
- [ ] **PP-MASK-05 Masks with several outputs and alerts** (EW8-OBS-020, W03
  outputs). Steps: repeat single-mask and masked-apply cases with alternate or
  foldback output enabled and with an alert showing. Sela now (best guess):
  Black covers alerts and stops their clock; they stay over Clear and Logo.
  Re-run: `alerts-x11.py`.
- [ ] **PP-MASK-06 Transition durations** (EW8-OBS-020). Steps: measure the
  slide and mask transitions with a camera or frame capture (Options ›
  Transitions shows 00:500 blends). Sela now: blends of half a second for all
  four, see PP-TRN-01. Re-run: `transitions-x11.py`.
- [ ] **PP-MASK-07 Logo failure cases** (W03 failure records). Steps: set a
  logo, then delete or corrupt the image file and press Logo; also alternate
  Go Live and masks rapidly. Sela now: a failed logo keeps the previous one;
  without a logo, Logo refuses with a message. Re-run:
  `live-output-windows.py`, `prep-windows.py`.
- [ ] **PP-MASK-08 Video logo** (SRC-10 "Set as Logo Background"; M0-08).
  Steps: right-click a video › Set as Logo Background, press Logo; record
  playback. Sela now: picture logos only. Re-run: none yet (stream
  `video-playback`).
- [ ] **PP-MASK-09 Logo of another shape** (EW8-OBS-019; M0-08). Steps: set a
  square and a very wide image as logo, press Logo with each and capture the
  audience; note bars, distortion or cut edges. Sela now (best guess): fills
  the output, scaled evenly, edges cut. Re-run: `live-output-windows.py`.

## Keyboard and focus (W04)

- [ ] **PP-KEY-01 Show keys while a text field has focus** (EW8-OBS-004,
  -018, -047). Steps: with focus in the Songs search box type plain b, c, l;
  then press Ctrl+B, Ctrl+L, Ctrl+C; repeat in the song editor and in a modal
  dialog; record clipboard and audience separately. Sela now (best guess):
  plain letters are text, Ctrl+B/L do nothing and Ctrl+C copies while a text
  field has focus (`SelaShow && !SelaTextInput`). Re-run: `search-windows.py`,
  `a11y-windows.py`.
  **RUN-W08, 2026-12-28**: Songs box done (EW8-OBS-083). Song editor and dialogs open.
- [x] **PP-KEY-08 Alt menu mnemonics while a text field has focus**
  (EW8-OBS-010). Steps: with focus in the Songs search box press Alt+L, Alt+F
  and Alt+V; repeat in the Scripture reference box; record whether the menu
  opens and whether a character is typed. Sela now (best guess): the menus do
  not open from a text field (`Sela && !SelaTextInput`); a click elsewhere,
  such as on the current resource tab, frees the mnemonic. Re-run:
  `scripture-windows.py`, `menu-bar-windows.py`.
  **RUN-W08, 2026-12-28**: Alt+L opens the menu and types nothing (EW8-OBS-083). Sela
  changed. Scripture box, Alt+F and Alt+V unobserved.
- [x] **PP-KEY-09 Focus after a double-click Go Live** (EW8-OBS-014, -047).
  Steps: double-click a Songs row, then press Right; double-click a Preview
  slide, then press Right; repeat with Live › Go Live; record whether the slide
  steps. Sela now (best guess): only the Go Live button and Page Down move focus
  to the Live pane, so Right on a Songs row does nothing after a double-click
  (operator-guide.md warns about it). Re-run: `navigation-windows.py`.
  **RUN-W08, 2026-12-28**: EW8-OBS-081. Sela changed, and treats Live › Go Live
  like the button (that menu item was not tried in EW).
- [x] **PP-KEY-02 Down from the search box** (EW8-OBS-047). Steps: type a
  query, press Down; record whether focus moves into the list. Sela now: no
  rule is recorded or tested for Down in the box. Re-run: `search-windows.py`.
  **RUN-W08, 2026-12-28**: focus stays in the box (EW8-OBS-083).
- [x] **PP-KEY-03 Preview Up/Down and PageUp targets** (EW8-OBS-049, -050).
  Steps: Preview-focused Up/Down on a multi-line slide; Live-focused PageUp on
  the second schedule item; Schedule-focused PageUp. Sela now (best guess):
  Up/Down move the Preview selection; PageUp loads the previous schedule item
  at slide 1. Re-run: `navigation-windows.py`.
  **RUN-W08, 2026-12-28**: EW8-OBS-082 and -086. Sela keeps Up/Down and Page Up as
  recorded deviations.
- [x] **PP-KEY-04 Focus after Page Down in the Schedule** (EW8-OBS-048).
  Steps: Schedule focused, Page Down; record which pane has focus. Sela now:
  Go Live focuses the Live pane. Re-run: `navigation-windows.py`.
  **RUN-W08, 2026-12-28**: the Live pane (EW8-OBS-081). Sela matches.
- [ ] **PP-KEY-10 Go Live with the Schedule advance off** (EW8-OBS-056, -082;
  M1-10). Steps: clear Options › Advanced › "Advance Schedule after Go Live is
  pressed"; with three schedule items go live by the button, Page Down and a
  double-click in the Schedule; record the selected item, Preview and the focus
  after each, then press Page Down again. Sela now (best guess): off, none of
  them moves the Schedule or Preview, and Page Down sends the same item again.
- [ ] **PP-VIEW-01 View-mode menus** (EW8-OBS-010; M1-10). Steps: open the ▾ in
  the headers of Schedule, Preview and Live and at the right of the Songs
  footer; record the rows, then choose each and capture the pane with a labelled
  song of several lines: columns, label colors, long lines, what a click, the
  arrows and Home/End do, a thumbnail size control, and whether the choice
  survives a restart. The public help pages do not describe them. Sela now:
  **Slides** and **Text** on Preview and Live, each on its own; text rows have
  number, label and the slide's lines. Re-run: `slide-views-windows.py`.
- [ ] **PP-KEY-05 Label jump keys** (EW8-OBS-052; M0-02 "label jump keys").
  Steps: with a saved song whose labels are Verse 1/Chorus, Live focused,
  press V 1 Enter, C Enter, B 1 Enter (and Shift+B), with Preview focused too.
  Sela now (best guess): C/E/I/M/R/T/V + number + Enter on the Live pane jump
  Live, S to a Bible verse (PP-OPT-03); Bridge is Shift+B because bare B is Black. Re-run:
  `navigation-windows.py`.
  **RUN-W08, 2026-12-28**: S, a number and Enter did nothing on nonstandard labels.
  Needs a song with Verse/Chorus labels.
- [ ] **PP-KEY-06 Focus after Alt+Tab and modal dialogs** (W04). Steps: from
  each pane, Alt+Tab away and back, open/close a dialog; record focus and
  Tab/Shift+Tab traversal. Sela now: Esc returns focus to the opener; the
  documented 31-stop Tab order. Re-run: `a11y-windows.py`,
  `resource-browser-windows.py`.
- [ ] **PP-KEY-07 Song editor close prompt and the main window** (unobserved,
  operator-shell.md). Steps: open the editor's unsaved-changes prompt, click
  the main window; record whether the prompt comes forward and whether the
  main window accepts input. Sela now: the operator takes no input while the
  prompt is open and does not bring it forward. Re-run:
  `song-metadata-windows.py`.

## Displays, routing and hardware (W05, M0-04, G01)

- [ ] **PP-DSP-01 Output routing and focus** (EW8-OBS-007; W05). Steps: move,
  resize, minimize and occlude the main window; search and edit while
  watching the audience; record whether focus is ever stolen or output lands
  on the operator display. Sela now: audience window is non-activating on
  Windows (asserted by `live-output-windows.py`). Re-run:
  `live-output-windows.py`, `audience-smoke-windows.py`.
- [ ] **PP-DSP-02 Hotplug, sleep/resume, topology reorder** (W05; M0-04,
  M1-10). Steps (EasyWorship, then Sela): unplug and replug the audience
  display during Live, sleep/resume, change the primary monitor; record
  warnings and where output goes. Sela now: untested; a missing saved monitor
  falls back to the first non-primary, never the primary. Re-run:
  `output-spike-windows.py`, `options-windows.py`, `live-output-windows.py`.
- [ ] **PP-DSP-07 One monitor** (EW8-OBS-112, M1-03c). Steps, with one monitor and with a
  projector that duplicates it: in EW start Live and record whether the output covers the screen at
  once, what Go Live and each click do then, and how the control screen comes back. Press Ctrl+Space
  with the output in front, aside and off, in a search box, in Options and in the Song Editor. With
  the output in front use the arrows, Black and Logo, and click on it. Connect a projector while
  Live is on. Sela now (best guess): Live on covers nothing, only Ctrl+Space does; with Live off the
  key does nothing; a projector is used after Live is turned off and on.
  Sela on Windows, never run: the output covers the taskbar; it never takes the keyboard, also the
  second time it is shown and after a click or Alt+Tab; the slide before does not flash when it
  comes in front; no pointer over it and no sound at a click; an output hung in front is ended.
  Re-run: `one-monitor-x11.py`.
- [ ] **PP-DSP-03 Device loss and present pacing** (M0-04, M0-07). Steps:
  driver reset (or GPU switch) during Live; measure frame intervals with a
  physical capture under UI stalls. Sela now: not measured. Re-run:
  `output-spike-windows.py`.
- [ ] **PP-DSP-04 Mixed-DPI window restore** (layout-persistence, M1-02). Steps:
  maximize the operator on a monitor whose scale differs from the primary,
  quit and restart; also restore a non-maximized window there. Sela now: the
  non-maximized case passes (`layout-windows.py` run 5); the maximized case is
  unit/GPUI only; song editor windows always open centered on the primary
  (not saved). Re-run: `layout-windows.py`.
- [ ] **PP-DSP-05 G01 physical acceptance** (M0-10). Steps: the G01 handoff in
  reference-observations.md on the named dual-display setup: text+image
  composition, masks, mixed DPI, hotplug, UI stalls, overload, renderer exit
  and device loss with timestamps. Sela now: implemented-unqualified slices
  only. Re-run: `output-spike-windows.py`, `prep-windows.py`,
  `live-output-windows.py`.
- [ ] **PP-DSP-06 Physical projector and older hardware** (wave-2 records;
  M1-07, M1-03/M1-04). Steps: run the live and search scripts on a real
  projector and on an older integrated-GPU laptop; record frame timing and
  search keystroke-to-paint. Sela now: measured only on the i7-14650HX laptop.
  Re-run: `live-output-windows.py`, `search-windows.py` (release, 20k
  library), `resource-browser-windows.py` (release).

## Song editor and formatting (W06)

- [ ] **PP-ED-01 Master edit reach** (EW8-OBS-043, -057; M0-02 "Master edit
  reach"). Steps: in Edit Slide Layouts change the Master background; check a
  slide without its own background, a slide with one, and another song on the
  same theme; record how the Layouts tab closes. Sela now (best guess):
  slides without a background follow the song master; slides with one keep
  it; the master is song-local. Re-run: `song-editor-windows.py`.
- [ ] **PP-ED-02 Ctrl+A tabs and whole-song undo/replace** (EW8-OBS-035,
  -036, -058; M1-05g). Steps: Ctrl+A in Words and in Slides, record which
  Format tabs show; undo a whole-song format change; type over the whole-song
  selection. Sela now: Ctrl+A shows the Slide tab with Text reachable; one
  undo step per whole-song change; typing replaces the song with one slide.
  Re-run: `song-editor-windows.py`.
- [ ] **PP-ED-03 Format pane control behavior** (EW8-OBS-026–033). Steps: with
  the real mouse, click B/I/U, outline/shadow sliders and dials, the Size
  step buttons; record step amounts and what is saved. Sela now: implemented
  from captures (M1-05g3a). Re-run: `song-editor-windows.py`.
- [ ] **PP-ED-04 Aspect Auto and gradient fill** (EW8-OBS-038, -040). Steps:
  choose an image, record what Auto does for 4:3, 16:9 and 21:9 images;
  inspect Gradient Fill. Sela now: Zoom is the default; Gradient Fill is
  unavailable (M1-05p, M1-05s). Re-run: `song-editor-windows.py`,
  `live-output-windows.py`.
- [ ] **PP-ED-05 Splitting and pagination** (EW8-OBS-012, M1-06). Steps: type a
  long verse that overflows a slide; record whether EasyWorship splits,
  shrinks or clips, and any manual break. Sela now: overflowing sections
  paginate into balanced audience pages. Re-run: `arrangement-windows.py`.
- [ ] **PP-ED-06 Copyright strip details** (EW8-OBS-055, -063). Steps: fill
  Administrator and Song Number, check the strip; toggle "Show on first
  displayed slide only"; fill License Info. Sela now (best guess): strip on
  every slide, Administrator and Song Number not drawn, Song Number holds the
  CCLI number; the first-slide option is not built. Re-run:
  `song-metadata-windows.py`.
- [ ] **PP-ED-07 Arrangement editor** (M1-06d). Steps: observe EasyWorship's
  arrangement/order controls, if any, and the editor's behavior for repeated
  sections. Sela now: Arrangement tab (GPUI tests only; no native editor
  run). Re-run: `arrangement-windows.py`; a native editor case is still to be
  written.

- [ ] **PP-ED-10 Presentation Editor** (M4-01b, EW8-OBS-118). Steps: New Presentation…; record the
  place and size of the title and subtitle boxes, and of those of the other four kinds. Type both in
  Words, then change the title on the slide. Press + on the first of three slides and record where
  the new one goes, and what `Ctrl+Enter` does. Change a Title slide with words to Content Only, Blank and
  Scripture, then back: which words are left? Record the list under Theme with two presentation
  themes, whether an empty box is seen in Live, how Words shows a slide without boxes, and what Edit Presentation… does with an
  imported PowerPoint file. Sela now: `docs/presentations.md`; Theme lists the kinds and the themes,
  a new slide goes after the one shown, words without a box stay as a text box. Re-run:
  `presentation-editor-x11.py`, `cargo test --bin sela presentation_mode`.
  Masters: record which boxes the Master has and what they say. Give one Title slide a title of
  another color and place; then change the color, size and place of the title on the Master, then on
  the Title master. Which slides change, and does the size of verses? Put a background and a star
  on the Master, a background on the Title master, one on a slide, and drop a picture on the
  Master. Which is seen where, and is the star in front of or behind the words? Try to delete a box
  of a master. Is a master of one presentation or of its theme? Sela now: of the presentation;
  a slide keeps what was changed on it; the look on the Master goes to all kinds, the place only to
  the same place; the star is behind the words; boxes stay. Re-run: `presentation-masters-x11.py`,
  `cargo test --bin sela master_mode`.
  Themes: make two presentation themes with another title color, background and a star on the
  Master. In a presentation with a moved box, a background on one slide and a shape on another, choose
  the second theme under Theme: for one slide or for all, what of the slides stays, and can slides have
  different themes? Edit the theme in the Themes tab: does the presentation follow? Then drop a theme
  on its row in the Schedule and use Apply to Song. What does a new presentation start with? Sela now:
  for all slides; words, times and other elements stay, looks go; the presentation keeps the theme as it
  was; a dropped or applied theme takes its place; the default theme at the start. Re-run:
  `presentation-themes-x11.py`, `cargo test --bin sela theme_list`.

- [ ] **PP-ED-09 Elements of a theme** (M4-01a, EW8-OBS-117). Steps: in the Theme Editor add a text
  box, a star behind the words, a picture and a repeating video; Apply the theme to a song whose
  second slide has a text box and a video of its own, in the same places. Record which is in front
  and which video plays, whether the video goes on when the next slide goes live, and what a slide
  shows that is only a picture. In the Song Editor record whether the theme's elements are seen and
  can be changed, and the list under Slide › Theme Elements: is it one tick for all or one for each? Drop
  the theme on one slide of an item, then another theme on it. Edit the theme while the song is
  in the Schedule. Sela now: the theme's elements are behind the slide's own on each side of the
  words; the slide's own video plays; a repeating video goes on; a slide that is only a picture has
  none; one tick for all; the Song Editor does not show them; another theme takes them away; items
  in the Schedule keep the theme they had. Re-run: `theme-elements-x11.py`,
  `cargo test --bin sela a_theme`.

- [ ] **PP-ED-08 Elements of a slide** (M4-01a, EW8-OBS-116). Steps: in the Song Editor add a
  text box and a star; record their size, place and color, the arrow keys with and without
  Shift, and what Shift does while an element is dragged, resized and turned. Double-click
  each; join, split and replace slides that have elements; put a text box behind the words;
  Go Live, then Clear. Record also the numbers that Fill, Border, Shadow and Reflection begin
  with. Add a small and a very large picture with Media: record their size, the Aspect Ratio
  they begin with, whether Style has a Fill for them, what Replace Media keeps, and what the
  output shows when the file is gone. Add a video and play it, also twice on one slide and over a
  video background: record whether it begins by itself, what Repeating Auto does, what
  the controls in Live are for, what its Volume and Media Usage do, and what goes on when the
  next slide has the same file. Press Scripture, look up John 3:16-18, and add the verses with a
  double-click, with Enter and by a drag: record the list (one field or two, which translation it
  begins with, whether it stays open), the size of the box, whether numbers are small and raised,
  where the reference is, whether Options › Scripture changes any of it, and what a whole chapter
  does. Record whether its sound goes on under Clear, and whether a
  shadow follows the picture or the whole box when there are bars. Sela now: one video a slide, which begins by itself, plays once
  and begins again on the next slide, but one that repeats goes on when the next slide has the same; the controls are for the background when there are both.
  Verses become one text box of 1600x700 with raised numbers and the reference below, as Options ›
  Scripture has them, the list closes, and a chapter that is too long is refused.
  A picture has its own size up to 1280x720 and
  Maintain, no Fill, and keeps place and style when it is replaced; without its file the rest of
  the slide is shown, after a question; a text box is 960x200 and a shape 400x400 in the middle, blue; arrows move
  by 10 pixels, with Shift by 1; Shift keeps a drag straight, the proportions, or steps of 15
  degrees; joined slides keep all elements, a split leaves them on the first; Clear hides them
  with the words. Re-run: `elements-x11.py`, `cargo test --bin sela song_library::canvas`
  and `song_library::verse_pane`.

## Songs library, search and sort

- [x] **PP-LIB-01 Search box title echo** (EW8-OBS-044). Steps: find the
  trigger for the box showing the previewed title. Sela now: a plain empty
  search field. Re-run: `search-windows.py`.
  **RUN-W08, 2026-12-28**: the box has a title mode (EW8-OBS-083). Sela has the search
  only; the title mode is not built.
- [ ] **PP-LIB-02 Search fields** (EW8-OBS-046). Steps: with author and
  copyright filled, search for a word that is only there. Sela now: matches
  author, copyright, license, administrator and song number; slide labels
  are indexed since schema 7 (songs-browser). Re-run: `search-windows.py`,
  `song-metadata-windows.py`.
- [ ] **PP-LIB-03 Sort direction default** (EW8-OBS-064). Steps: read the
  checked direction under Sort by on a fresh profile. Sela now: Ascending;
  every observed key plus Date modified. Re-run: `resource-browser-windows.py`,
  `songs-browser-windows.py`.
- [ ] **PP-LIB-04 Update items in Schedule wording** (EW8-OBS-061). Steps: edit
  and save a scheduled song, choose Update items in Schedule; record the
  dialog (this needs one save in a disposable profile). Sela now (best guess):
  a reviewable old/new list with Yes/No. Re-run: `schedule-remainder-windows.py`.

## Schedule and schedule files

- [ ] **PP-SCH-01 Multi-select and drag reorder** (EW8-OBS-060). Steps:
  Ctrl/Shift-click schedule items, Move Up/Down and Remove on the selection;
  drag an item inside the Schedule (insertion line, autoscroll, Esc). Sela now
  (best guess): Shift range, Ctrl toggle, group move, insertion line,
  autoscroll, Esc cancels. Re-run: `schedule-remainder-windows.py`.
- [ ] **PP-SCH-02 Title bar with a schedule file** (EW8-OBS-067). Sela now:
  "name.selaschedule — Sela", `*` when unsaved, "Untitled schedule* — Sela".
  Re-run: `schedule-windows.py`.
  **RUN-W08, 2026-12-28**: unsaved: the pane header reads "Schedule - UNTITLED", the
  window title stays "EasyWorship - Default". A saved file is open.
- [ ] **PP-SCH-03 Save/Open default folder** (EW8-OBS-068). Sela now: beside
  the current file, else beside the newest recent file, else
  `<profile>\Schedules`. Re-run: `schedule-windows.py`.
- [ ] **PP-SCH-04 Open Recent labels and count** (EW8-OBS-069). Sela now: file
  name only, up to 10, newest first. Re-run: `menu-bar-windows.py`.
- [ ] **PP-SCH-05 Schedule item types beyond songs** (M1-09). Steps: add
  scripture, media and presentation items; record their rows and menus. Sela
  now: songs only. Re-run: none yet (streams `scripture`, `media-core`).
- [ ] **PP-SCH-06 Items edited, named, noted and pasted** (EW8-OBS-108, M1-09a). Steps, with
  a song twice, a scripture and a presentation in the Schedule: open Edit Title… and
  Edit Note… and record whether they are dialogs or typed in the row, and how long a text
  may be. Record where the title and the note show: row, Preview, Live, Foldback. Change
  the song with Edit Item… while it is live, with Apply and OK, and record when the
  audience changes, whether the other copy does, and what the library has. Remove or update
  the item while its editor is open, then press OK. Select two items and use Move Item
  Up at the top, Cut, Copy and Paste: record where they land, what is selected, and what
  Notepad gets. Press Ctrl+C on a row with Live on: Copy or Clear. Sela now (best
  guess): one dialog for both; the audience never sees them, the stage shows the title;
  Live changes with the next Go Live; the words stay in the editor; Paste goes after the
  last selected item and selects what it pasted; another program gets the titles; Ctrl+C
  is Clear. Known differences: Duplicate Item and Combine into Presentation are Sela's.
  Edit Item… on a scripture is PP-BIB-11. Re-run: `schedule-items-x11.py`, `cargo test --bin sela
  tests::item_edit`.
- [ ] **PP-SCH-07 Items that open, View, Add Item and the check** (EW8-OBS-110, M1-09c).
  Steps, with a song, a scripture and a presentation: open each with its arrow; record what
  a click and a double-click on a slide do, and the keys. Drag a file over a closed item with
  Auto-Expand on and time it. Record the height of a row in each view and what Summary
  leaves out. Add another schedule file with Add Item: where its items land and which file
  Save writes. Change a song in the Schedule, another in the database, and rename a third;
  delete a fourth from the database. Open Check Schedule for changes… and record which
  items it lists, the choice each starts with, and what Skip, Use Resource Item and Import
  only lyrics do. Have the same song in the Schedule twice with different words. Close and
  open the schedule and record when the window comes up by itself. Sela now (best guess): a
  click shows the slide in Preview; 0.7 seconds; an item only behind the library starts with
  Update Schedule, one that only shares a title with Add; the window comes up only when
  something differs and nothing is live. Known differences:
  "library" for "resource"; no Browse For Presentation File…. Re-run: `open-items-x11.py`,
  `cargo test --bin sela tests::schedule_check`.

- [ ] **PP-VIEW-02 The views and the dark interface** (EW8-OBS-111, M1-02f). Steps: choose
  Preview and Live Combined; select an item while another is live and record the title of the
  pane. Click a slide, click it again, and do both with Black on. Press Go Live twice and
  record which item is live and which is selected. Turn Contiguous on and press Right through
  three items, then Left. Choose Live with Resource Preview: click and double-click a theme with
  a library song, then with a scheduled item; press the plus on each tab. Play a video and look
  at Live Output. Choose Dark and open Options, the Song Editor and a dialog. Restart. Sela now
  (best guess): the pane says Preview until its item is live; one click sends a slide and leaves
  Black on, a double-click lifts it; Go Live on what is live already sends the next item; the
  output picture is a still one; a click on a theme leaves a scheduled item alone; every window
  is dark. Re-run: `views-x11.py`, `cargo test --bin sela tests::views`.

- [ ] **PP-KEY-13 Numbers, alert keys and Go Back** (EW8-OBS-112, M1-03b). Steps: with a song of
  twelve slides live, type 1, wait a second, type 2 and Enter; type 12 and Enter without a wait;
  type 40 and Enter. Press Ctrl+N twice, Ctrl+M and Ctrl+F, also with the cursor in a search box.
  With a PowerPoint file live on its third slide send a scripture, then a song: record when the
  Go Back button is there, what it says, and what it does with Black on. Send another
  presentation and look again. Sela now (best guess): what is typed is forgotten after one
  second; an unknown number does nothing; Backspace does not correct a digit, it is the key it
  always is; the alert keys work in a text field; the button is there after anything
  that is no presentation of several slides, names it and its slide, and another presentation
  takes it away; one edited in the Schedule meanwhile comes back as edited.
  Known difference: Ctrl+F opens Stage Message…, since Foldback has no tab in Alerts.
  Re-run: `keys-x11.py`.

## Options and settings

- [ ] **PP-OPT-02 Fonts of Main Output** (EW8-OBS-119, EW8-OBS-122, M1-16a). Steps, in a new EW profile: record
  every value of Default Font, Song Font, Label Font and Copyright Font. Give Default Font, Song Font
  and a theme different colors and sizes, and look at a song with the theme, one with the default
  theme and one with a color of its own; then verses and a presentation. Show labels: on which slides,
  above which alignment, in what size, with "Verse 1" on two slides, and with a long copyright line in
  a large Copyright Font. Does OK change the slide on Live? Sela now (best guess): slide, theme, Song
  Font, Default Font; the label on the first slide of a part, as large as the words and underlined;
  the strip at most 72 large; Live keeps its slide. Format: record the whole
  list of words. Show a song and verses with each check box and with both, a listed word with 's and
  after a hyphen, and look at Words in the editor, the slide lists and the Foldback. Sela now: a verse
  is one line, the list is for songs and off, and lists and stage show the capitals too. Font: turn on
  Superscript, then Subscript, with auto size and with a fixed one: how large and how high are the
  letters, and can both be on? With Opacity 50 and an outline and a shadow: is either seen through the
  letters? Outline: Outer, Center and Inner in size 20 with each join, on letters and on the copyright
  line, and Inner at Opacity 50. Is Word Wrapping on in a new profile? With a long line, a long word and
  a fixed size: where does it break, and do lists and Foldback break too? Sela now: letters of 65 percent
  in the same line; the shadow is seen through them and the outline is not; no join for Inner; word wrap
  off, and only on the output. Presentations: give Title, SubTitle and Content Font different colors and
  sizes, and Default Font another color, size, margins and underline. Look at all kinds of slide in a new
  presentation, in an older one, in one with a theme, and where a master or the box itself was changed;
  at a Scripture box, a text box added by hand and an imported PowerPoint file. Sela now: slide, master,
  theme, font of the box, how the Default Font looks; added text boxes stay.
  Re-run: `output-fonts-x11.py`, `presentation-fonts-x11.py`.
- [ ] **PP-OPT-03 Slide Labels** (EW8-OBS-120, M1-16a). Steps: in EW, read the colors of every row.
  Give CHORUS another color and key, add REFF, remove TAG, and try to add CHORUS again, an empty name
  and "VERSE 2". Look at Words, Slides and the slide lists, and at a label that is not in the table.
  With a song live press the new key and the old one; with Psalm 119 live press S, 1, 1, 9, Enter, and
  S, Enter. Can EMPTY, OTHER and SCRIPTURE be removed? Import a library with a part named REFF. Sela
  now: see [Slide Labels](operator-shell.md). Re-run: `slide-labels-x11.py`.
- [ ] **PP-OPT-04 Place of the output** (EW8-OBS-121, M1-16a). Steps, with two monitors and a slide
  live: set margins of 100, 50, 0 and 0. Is a picture cropped, squeezed or made smaller, are lines
  broken again, and do Black, a video and an alert keep to the margins? Does OK interrupt Live? What is
  the largest number? Choose Custom Position: which numbers are there first, what does a place outside
  every monitor do, and one over two monitors? Start EW with and without "Show live screen on startup",
  also with one monitor. Sela now: see [Where the output is](operator-shell.md). On Windows also with
  two monitors of different scale. The same with Foldback › General on a third monitor: is the color around
  it black or that of the stage, does the audience output blink on OK, and what does a position over the
  audience's monitor do? Sela now: black, no, and the stage covers it.
  Re-run: `output-place-x11.py`, `stage-place-x11.py`.
- [ ] **PP-OPT-01 Unread Options pages** (EW8-OBS-056). Steps: scroll Main
  Output › Scripture to the end, open Transitions › Show More, read every
  Alternate Output and Foldback tab, scroll Slide Labels below <EMPTY>.
  Sela now: Options mirrors the read parts only. Re-run: `options-windows.py`.

## Media and images

- [ ] **PP-MED-03 Images and videos as items** (EW8-OBS-098/099, M2-06). Steps:
  click, double-click and drag a video and an image from the Media tab; record the
  Schedule row, Preview, the player and its buttons, the end of the video, a second
  Go Live, and Black, Clear and Logo over it. Sela now (best guess): a click previews,
  a double-click goes live, a drag or Add to Schedule adds; the whole picture on
  black; a video plays once, holds its last frame, and starts over on the next Go
  Live. Clear leaves the picture (EW's manual says it hides a foreground). Re-run:
  `video-x11.py` step 8, `cargo test --bin sela tests::media_items`.
- [ ] **PP-MED-04 Adding and deleting media files** (EW8-OBS-100, M2-06). Steps, on a
  disposable profile: choose several files with Import, one of them damaged; drop files
  from Explorer on Images and on Videos; record what each says and what is selected
  after. Right-click a video and an image and record the menus. Delete one that a song,
  a theme and the schedule use, and one that is live; record the question, its default
  answer, whether the file is gone, and what the song shows. Press Delete on a row.
  Sela now (best guess): files come in one by one, a refused one stops no other, and the
  footer counts them; the question names what shows the file, No is the default, a live
  file and the logo are refused. Known differences: files are copied, never linked; the
  menu has no Media Usage, Repeating, Aspect Ratio, Properties, Copy to Theme, View or
  Sort by; a video cannot be the logo. Re-run: `media-files-x11.py`,
  `cargo test --bin sela tests::media_items`.
- [ ] **PP-MED-05 Tiles and search in Media** (EW8-OBS-101, M2-06). Steps, on a profile
  with some 30 images: record what Search Any Field finds (title, file name, part of a
  word), whether it stays when Videos is opened after Images, what the arrow keys, Home,
  End and Page Down do on a tile and whether Preview follows, the view menu at the right
  of the bar, and the order of the tiles. Sela now (best guess): the field is under the
  tiles, as in Songs, finds part of the file name without its extension and stays; arrow
  keys move and preview; Page Down is still Next. Known differences: no list view, sort
  menu or count of items. Re-run: `media-files-x11.py`,
  `cargo test --bin sela tests::media_items`.
- [ ] **PP-MED-06 Media collections** (EW8-OBS-102, M2-06). Steps, on a disposable
  profile: make a folder and a collection in Media; drag an image and a video onto it, and
  several at once if they can be selected; record the order of the files, what Delete asks
  inside it, and what it says for a file that is live. Open Edit…, turn Match on and record
  the media types, fields and conditions; import a file that fits the rules. Delete a file
  from the profile and look in its collection. Sela now (best guess): images and videos
  together by title; one file at a time; Delete asks to take the file out, No is the
  default; the types are All, Images and Videos; the fields Title, File Name and Any Field.
  Known differences: no Directory field, because Sela does not read folders inside
  Images and Videos; no My Collections, no gear menu, no feeds or audio. Re-run:
  `media-files-x11.py`, `cargo test --bin sela tests::media_items`.
- [ ] **PP-MED-07 Media properties** (EW8-OBS-103, M2-06). Steps, on a disposable
  profile: rename an image and a video; record the order of the tiles, whether the file is
  renamed too, whether the search finds the old name, and what the schedule and the Song
  Editor show. Set Repeating and Aspect Ratio with the file live and in the schedule;
  record what changes, and what Update items in Schedule does. Set a title to nothing.
  Record the values Auto stands for. Sela now (best guess): only the title changes, both
  names are found, Live and the Schedule keep what they have, an empty title is the file
  name, Auto is Maintain and Off. Known differences: no Media Usage,
  alpha channel, thumbnail choice or Info tab yet; the settings are not
  in the right-click menu itself; no Update items in Schedule for a file. Re-run:
  `media-files-x11.py`, `cargo test --bin sela tests::media_items`.
- [ ] **PP-MED-08 Part and volume of a video** (EW8-OBS-104, M2-06). Steps, with a clip
  that has a clock in it and a tone: record what an arrow adds in each place of the time,
  what a start behind the end does, and the shortest part. Use Mark In and Mark Out. Go
  live: record the first and the last picture, the times on the player, and where the
  slider, Stop and Restart go. Turn Repeating On and film the loop point; listen for a gap.
  Set Volume to 50 and compare with the Live volume at 50; mute one of the two. Use the
  same file behind a song. Sela now (best guess): an arrow is one second, a part is at
  least one second, the times on Live count from the start of the part, both volumes
  multiply, a file behind words plays whole and at full volume. Known difference: the
  picture in the dialog stands still, so there is no Mark In or Mark Out; it shows the
  changed place instead. Re-run: `video-x11.py` step 8, `cargo test --bin sela
  a_part_of_a_video`.
- [ ] **PP-MED-09 Playlists and timed slides** (EW8-OBS-105/106, M2-06, M4-02). Steps, with
  two pictures and two clips: drag one onto another in the Schedule and record which part
  of the row takes it, the name of the new item, whether Presentations lists it, and
  whether an editor opens. Repeat with Ctrl, with a song, and with the Preview area. Give a
  picture Automatic with no delay, then Fixed Duration 0, in a loop: record how fast they
  change. Give a clip Automatic, once with Repeating On. Loop two items and film the way
  from the last slide to the first. Press Black, Clear, Logo and Next while a time runs;
  pause a clip that is timed. Remove a file from the disk and record what the loop does.
  Edit the item while it is live. Sela now (best guess): the middle half of a row; "New
  Presentation", in the Schedule only; combining opens the dialog; at least one second a
  picture; Automatic turns Repeating off; masks do not stop the time, a paused clip does; a
  missing file is passed after one second; a joined presentation loops if a part of it
  did; Live keeps its slides. Known differences: no "Always start slide from beginning", no
  transition per slide; the times of pictures and videos are set in a dialog of its own. Loop Slide:
  turn it on for a slide with a clip, once On Click, once Automatic with a Delay of 3 seconds, once with
  a Fixed Duration shorter than the clip; when does the clip begin again? Do the same with Repeating
  Off and on a slide whose words need two pages. Then press Next, and let Loop Presentation come
  round to it. Sela now: On Click and Automatic without a delay the clip repeats, else it begins again
  after the time; both pages take turns if there is a delay; Next goes on, and the loop stops at that slide.
  Re-run: `playlist-x11.py`, `cargo test --bin sela tests::playlist`.
- [ ] **PP-MED-10 Files and themes on an item or a slide** (EW8-OBS-109, M1-09b). Steps, with
  a song in the Schedule twice, one slide of it with a background of its own: drop a
  picture on the row, on a slide in Preview, on the edge of a row, and with Ctrl; record
  each time what changes, in the other copy, in the database and on Live. Do the same with
  a clip that has sound, a part and a volume of its own. Drop one on a presentation, on a
  scripture and on an item of pictures. Drop a theme on the row and on one slide, first of a
  song whose slides have a font color of their own. Double-click a theme with a song of the
  database in Preview, go live, add it to the Schedule, select another song and come back.
  Sela now (best guess): all slides take the background, only one that is just a picture
  keeps it; the file fills the output and repeats unless its properties say otherwise, whole
  and at full volume; the middle half of a row takes it, with Ctrl it is the last slide; a
  theme on the row takes away what the slides had of their own, except their times; a theme
  tried on a song of the library is gone with the next selection, and Add to Schedule keeps
  it; Live waits for Go Live. Re-run:
  `item-look-x11.py`, `cargo test --bin sela tests::item_look`.
- [ ] **PP-TRN-01 Transitions** (EW8-OBS-107, M0-07e). Steps, with two pictures, two
  slides over the same picture, a clip and a logo, filmed at 60 frames a second: record the
  ends of the Duration slider and the directions of each kind. Film each kind at two
  seconds with Ease at both ends and in the middle. Film Fade In and Fade Out, Lock on and
  off, and a soft or hard edge of Wipe and Iris. Press Black, Clear and Logo on and off:
  record whether a mask leaves the way it came. Go from Black to Logo. Send a third slide
  in the middle of a change, and Black in the middle of one. Replace a clip with sound:
  listen for when it goes silent. Sela now (best guess): at most five seconds; ease up to
  the third power; eight directions for Cover, Reveal and Wipe, four for Push, out and in
  for Iris; an edge 4 percent wide; a mask leaves the way it came, and from one mask to
  another the arriving one decides; a new change goes on from what is on the output; the
  sound of a replaced clip ends at once; a blend over the same background moves only the
  words, locked or not. Known differences: no Preview Output (Options has a small preview
  of its own), no transition per slide, so no Cube, Drop, Hex Tile or Page Flip. Re-run:
  `transitions-x11.py`, `cargo test --bin sela audience::`.
- [ ] **PP-MED-01 Media tab and image items** (M1-11; EW8-OBS-019). Steps:
  observe Media › Images/Videos lists, thumbnails, import and relink of a
  missing file, and an image item live with Clear. Sela now: Media › Images
  imports pictures for the logo, with the preflight report and Locate…;
  image items cannot go live yet; Media › Videos lists and imports videos
  (video-playback, PP-VP-01). Re-run:
  `preflight-windows.py`, `live-output-windows.py`.
- [ ] **PP-MED-02 Native Locate… and large imports** (M1-11b record). Steps:
  run Locate… through the native file chooser, import a 24 MP photo and
  cancel an import. Sela now: covered by GPUI/unit tests only. Re-run:
  `preflight-windows.py` (extend for Locate…).

## Import and scripture cores

- [ ] **PP-IMP-01 EasyWorship song storage details** (import-ew-rtf-words).
  Steps: in a disposable profile, save songs with non-ASCII lyrics and
  per-slide formatting and with a legacy "Verse 1" first line; inspect how
  EasyWorship stores them. Sela now: the RTF words parser follows the
  documented format only; these cases are unobserved (docs/import.md).
  Re-run: `cargo test --lib import::ew_rtf import::ew_library`, then the
  PP-EWL items below (stream `ew-library-import`, 2026-10-23).
- [ ] **PP-BIB-01 Scripture reference entry** (VAL-BIBLE-010). Steps: type
  references in the Scriptures tab: completion order and accept key, "Jude 5",
  "John 3 16", "John 3:16-4:2". Sela now: the Scriptures tab parses as you
  type; `John 3 16 18` is John 3:16-18, as EW's manual says, `Jude 5` is chapter 5 (missing); book
  suggestions in canonical order, Tab or a click takes one (best guess).
  Re-run: `scripture-windows.py`, `cargo test --bin sela tests::scripture`.

## Windows-only Sela runs

- [ ] **PP-WIN-01 Narrator pass** (M1-16, M1-07, M5-03). Steps: walk the
  operator, Options, song editor and search box with Narrator; record roles,
  names and toggle states heard. Sela now: UIA tree verified by
  `a11y-windows.py` and `uia-names-windows.ps1`, not with a screen reader.
  Re-run: `a11y-windows.py`.
- [ ] **PP-WIN-05 UIA focus stuck on the window for a whole session** (M5-03).
  Found 2026-12-28: in some launches UIA reports the window, never the focused
  control, for the rest of the run, so a screen reader would not follow the
  focus. Clicking a song and then the Songs tab four times per launch gave the
  window every time in one of two launches of `dcb566f`, and the tab every time
  in the other and in two of `ca9f0a2`. Row 4 failed on it once ("could not
  seed keyboard focus") and passed when rerun. Cause unknown; look at how
  AccessKit is activated at startup. Re-run: `a11y-windows.py`, several times.
- [ ] **PP-WIN-02 Indonesian visual pass** (schedule-files, preflight,
  schedule-remainder records). Steps: switch to Bahasa Indonesia and inspect
  the schedule file dialogs, the preflight report and Update items for
  clipping. Re-run: `i18n-windows.py`.
- [ ] **PP-WIN-03 Song editor modal close user test** (SC-SONG-03). Steps: owner
  test of the editor close prompt with receipt counts (VAL-FOCUS-001). Re-run:
  `song-metadata-windows.py`.
- [ ] **PP-WIN-04 Power loss and installer** (M1-01, M1-16). Keep physical
  interruption tests during save and migration on disposable hardware and
  data separate from process termination. `scripts/installer-smoke.ps1` passed on the developer machine.
  Run the unsigned installer on a clean offline standard-user account, launch
  from Start, verify output and profile persistence, then exercise S08.

## Stream: scrutiny-r2

- [ ] **PP-SC2-01 Keys while a context menu is open** (SC2-FOCUS-01;
  EW8-OBS-010, -018). Steps: with A1 live, right-click a Songs row so its
  context menu opens, then press B, period, Ctrl+B and Page Down; repeat with
  the Schedule item menu open; record whether the audience or the toolbar
  Black state changes and whether the menu stays open; also open the
  toolbar New ▾ dropdown and the Media image row menu and press the same
  keys, then Esc. Sela now: the Songs row menu, the Schedule item menu
  (Duplicate/Remove) and the image menu take the focus, and while any of
  them or New ▾ is open every show shortcut (B, period, Ctrl+B/C/L, Page
  Down, arrows, Home/End, Ctrl+Delete) is inert; Esc closes the menu and
  returns the focus to the row or button that opened it (SC2-FOCUS-01, -02;
  UNOBSERVED best guess). Also on New ▾: with its menu open, press the left
  button on New ▾, drag away and release, then press Enter (and separately
  right-press New ▾, then left-click it); record whether the menu opens.
  Sela now: the press closes it, and the next Enter or left click opens it
  (SC2-FOCUS-03). Re-run: `scenario-s02-windows.py` (Songs, Schedule item and
  New ▾ menus).
  **RUN-W08, 2026-12-28**: Songs row menu matches (EW8-OBS-085). Schedule item, image
  and New menus open.
- [ ] **PP-SC2-02 Next/Previous after a Go Live that did not show**
  (SC2-LIVE-01; EW8-OBS-014, -050). Steps: hard to force in EW; the nearest
  case is Go Live on an item whose background media is missing. Record
  which slide Next/Previous then send and what the Live pane footer says.
  Sela now: until a slide of the new live item has been shown, Next/Previous
  send nothing and say "<title> is not on screen yet; use Go Live first"; the
  footer says "<title> · not sent" (UNOBSERVED best guess). Re-run:
  `navigation-windows.py`, `scenario-s02-windows.py`.
- [ ] **PP-SC2-03 Go Live on a duplicate schedule item while the original is
  stepping** (SC2-LIVE-02; EW8-OBS-013). Steps: schedule A1 twice, take the
  first live, press Right and immediately select the second A1 and Go Live;
  record whether the first item's next slide flashes on the audience. Sela
  now: a Go Live on another entry, even of the same song revision, drops the
  earlier entry's cues still being prepared, so only the duplicate's slide is
  shown. Re-run: `schedule-remainder-windows.py`.
- [x] **PP-SC2-04 Live Page Down then a Songs click** (SC2-LIVE-03;
  EW8-OBS-050). Steps: with schedule item 1 live and the Live pane focused,
  press Page Down and at once click a song in Songs; then press Page Down in
  Live again; record which schedule item goes live. Sela now: picking a song
  cancels the waiting Page Down, and the next Page Down goes to the item
  after the one on screen. Re-run: `navigation-windows.py`.
  **RUN-W08, 2026-12-28**: Page Down sends the song in Preview (EW8-OBS-082). Sela
  changed.
- [ ] **PP-SC2-05 Screen reader announcement of dialogs and the window
  title** (SC2-A11Y-01, -02; VAL-A11Y). Steps: with Narrator on, open the
  unsaved-schedule prompt (Ctrl+Q with an unsaved schedule), the Delete song
  confirmation, Options and the Song Editor close prompt; then add an item to
  an untitled schedule. Record what Narrator reads. Sela now: each dialog is a
  UIA Window element (AccessKit Dialog) named with its question (the editor
  prompt is named "Save changes before closing?" and carries "Unsaved
  changes. Save, discard, or keep editing." as its description; Delete song
  carries its note "Schedules that use this song keep their copy. Live
  output does not change." and a file error its message), and the title change reaches
  UIA with the next frame Sela requests. Re-run: `a11y-windows.py`,
  `scenario-s01-windows.py` (unsaved prompt, Options, editor close prompt).
- [ ] **PP-SC2-06 Indonesian window title** (SC2-I18N-01). Steps: switch to
  Bahasa Indonesia, add an item to an untitled schedule, read the title bar.
  Sela now: "Sela — Pratinjau teknis" and "Jadwal tanpa judul* — Sela"
  (EW8-OBS-067 itself is still unobserved). Re-run: `i18n-windows.py`.
- [x] **PP-SC2-07 Run the S01 and S02 Windows scenarios**. Rows 24 and 25
  passed on 2026-10-29/30 and 2026-11-07 respectively. S01 used a color
  fill. Named theme persistence, EW behavior and load testing stay in M1-15.
- [ ] **PP-SC2-08 Normalize text size while a Go Live is in flight**
  (SC2-LIVE-04; EW8-OBS-014). Steps: with item A live, select item B, press
  Go Live and immediately click "Normalize text size across slides"; record
  the size B's first slide lands with and whether it changes on the next
  slide; also under Black double-click a Live slide and click Normalize at
  once, and record whether the mask lifts. Sela now: the toggle rebuilds the
  newest requested slide (B's Verse 1 here) in place, so B lands once, with
  the new sizing and no intermediate old-sizing frame, and a double-click
  unmask still lifts the mask over that slide (SC2-LIVE-04, -05; UNOBSERVED
  best guess; the timing window is short on fast hardware). Re-run:
  `live-output-windows.py`.
- [ ] **PP-SC2-09 Song Editor close prompt wording** (SC2-I18N-02;
  EW8-OBS-012). Steps: edit a song, press Cancel (and close the editor
  window), read the prompt and press each of Yes, No and Cancel in turn on a
  fresh edit. EW 8.0.49 observed: "You have unsaved changes. Would you like
  to save changes before closing?", Yes/No/Cancel, No discarded. Sela now:
  heading "Save changes before closing?" (ID "Simpan perubahan sebelum
  menutup?"), Yes saves and closes, No discards, Cancel or Esc keeps editing;
  it said "Close without saving?", which inverted Yes and No. Re-run:
  `scenario-s01-windows.py`, `song-metadata-windows.py`.

## Stream: import-framework

Added 2026-10-22 (M1-14, M4-07 OpenSong/ChordPro; docs/import.md "Import
framework", reference-observations "Song import — UNOBSERVED best guesses").

- [ ] **PP-IMPF-01 Where EW8 imports songs into the library**
  (EW8-OBS-IMP-1). Steps: in a disposable profile, open every top menu at a
  size where nothing is cut off (File, Edit, Live, Profiles, View, Help,
  including File › New ▸ and Profiles › Utilities ▸), the Songs library
  context menu, the Songs footer and the Song Editor's Import ▾; record each
  import entry, its submenu and dialog title. Sela now: File › Import ▸
  Songs… / Song Folder… after Close Schedule (best guess; EW8-OBS-053 shows
  no Import row). Re-run: `song-import-windows.py`, `menu-bar-windows.py`;
  GPUI `menu_contents_match_the_captures_plus_tracked_deviations`, whose
  DEVIATIONS table must lose the Import rows (or this item close) once EW
  is observed.
- [ ] **PP-IMPF-02 Formats and the chooser** (EW8-OBS-IMP-2). Steps: open the
  import dialog found in PP-IMPF-01; record its file-type filter list,
  whether several files or a folder can be chosen, and import one original
  OpenLyrics, OpenSong and ChordPro file each (fixtures from
  `tests/fixtures/import/batch/`). Record what EW keeps and drops (labels,
  order, chords, authors, CCLI). Sela now: those three formats, several
  files or folders, chords removed with a warning. Re-run:
  `song-import-windows.py`.
- [ ] **PP-IMPF-03 Preview or report before saving** (EW8-OBS-IMP-3). Steps:
  import the batch folder (including `broken.xml` and `empty.cho`); record
  whether EW shows a list, warnings or errors before or after saving, and
  what happens to the bad files. Sela now: staged preview with every file,
  its warnings and errors; nothing saved before Import. Re-run:
  `song-import-windows.py`.
- [ ] **PP-IMPF-04 Duplicates** (EW8-OBS-IMP-4). Steps: import the same
  folder twice, then a file with an existing title but other words; record
  EW's prompt wording, choices and default, and what the library holds
  afterwards (two songs, replaced, skipped). Sela now: same words → Skip,
  same title → Import as copy, Replace = new revision, bulk choice. Re-run:
  `song-import-windows.py`; GPUI `duplicate_choices_skip_copy_and_replace`.
- [ ] **PP-IMPF-05 After the import** (EW8-OBS-IMP-5). Steps: record which
  song is selected or previewed, where focus lands, whether the Songs list
  scrolls to the new songs and whether any message shows. Sela now: imported
  songs selected, first previewed and focused, counts in the Songs footer.
  Re-run: `song-import-windows.py`.
- [ ] **PP-IMPF-06 Cancel and partial failure** (EW8-OBS-IMP-6). Steps: start
  a large import (copy the batch folder 50 times) and cancel midway; record
  whether part of it was saved. Sela now: one transaction, nothing saved on
  cancel or failure. Re-run: `song-import-windows.py`; GPUI
  `cancel_while_files_are_read_commits_nothing`.
- [x] **PP-IMPF-07 Windows run of `song-import-windows.py`**. Row 23 passed
  2026-11-07 using the folder picker's Import button. Reviewed captures
  `01-import-preview.png` and `05-audience-imported-slide.png` on 2026-12-25.
  Preview shows three ready and two invalid entries, with the final warning
  partly below the viewport. The audience shows accented text and a footer.
  Verify warning reachability during PP-IMPF-08.
- [ ] **PP-IMPF-08 Indonesian and Narrator pass of the import dialog.**
  Steps: switch to Bahasa Indonesia, open the preview with duplicates and
  failures, check for clipping; with Narrator, Tab through the choice groups
  and confirm each is announced as a radio group with its title and the
  selected choice. Sela now: EN/ID strings and AccessKit roles exist, not
  heard with a screen reader. Re-run: `i18n-windows.py`, `a11y-windows.py`.
- [ ] **PP-IMPF-09 Quit while an import is open** (EW8-OBS-IMP-7). Steps:
  make an unsaved schedule change, open EW's import dialog found in
  PP-IMPF-01 and, with its list or progress showing, press Ctrl+Q, then try
  the window's close button; record whether EW closes, prompts about the
  schedule, or refuses, and whether the import survives. Sela now: the
  close is refused with "Finish or cancel the import before quitting." in
  the import dialog (its own line under any import error, which stays);
  after Cancel the usual Save / Don't Save / Cancel prompt appears. The same
  refusal holds when the preview was opened while an earlier quit waited
  for a settings write after Don't Save, or for a Save before quitting.
  Also observe in EW: if a quit is pending (prompt answered, still saving)
  can the import dialog be opened at all. Re-run: GPUI
  `quit_waits_for_an_open_import_and_a_replaced_preview_cancels_it`,
  `an_import_opened_during_the_settings_wait_after_dont_save_keeps_the_window`,
  `an_import_opened_during_a_save_then_quit_keeps_the_window`; native
  `python3 scripts/song-import-x11.py` (Ctrl+Q and Alt+F4 on the duplicate
  preview) and `scripts/song-import-windows.py` (Ctrl+Q and WM_CLOSE).

## Stream: ew-library-import

Added 2026-10-23 (M4-07 EasyWorship 6-8 child; docs/import.md "EasyWorship
library", reference-observations "EasyWorship library import — UNOBSERVED
best guesses"). Work only on a **copy** of the owner's EW 8.0.49 library:
record SHA-256, size and mtime of every file in its data folder before and
after (PowerShell `Get-FileHash`), close EasyWorship first, never import
into the reference profile. Never paste lyric text into notes; record
structure and counts only.

- [ ] **PP-EWL-01 Entry point** (EW8-OBS-EWL-1). Steps: in EW 8.0.49 look
  for any library export or "import from EasyWorship" entry (File, Songs
  context menu, Profiles › Utilities); record names and dialogs. Sela now:
  File › Import ▸ EasyWorship Library… after Song Folder…, a folder chooser.
  Re-run: `ew-import-windows.py`; GPUI
  `menu_contents_match_the_captures_plus_tracked_deviations` (the
  `bar-file-import-easyworship` deviation row).
- [ ] **PP-EWL-02 Library location and journal mode** (EW8-OBS-EWL-2).
  Steps: find `Songs.db` and `SongWords.db` of the default profile; record
  the full path, whether `-wal`/`-shm`/`-journal` files exist while EW runs
  and after it closes, and `PRAGMA journal_mode` of the copy (`python -I`,
  `sqlite3`, `?mode=ro`). Then run Sela's import on a copy of the profile
  folder while EW is closed, and once with EW open on the copy. Sela now:
  looks in the chosen folder and `Data`, `Databases/Data`,
  `v6.1/Databases/Data`, `Default/v6.1/Databases/Data`; copies `-wal` and
  `-journal`; refuses the import when either source changes before both
  copies are done. Re-run:
  `cargo test --lib import::ew_library`, `ew-import-windows.py`.
  **RUN-W08, 2026-12-28**: path and `delete` journal mode recorded (EW8-OBS-EWL-2). Import
  on the copy open.
- [ ] **PP-EWL-03 `UTF8_U_CI` collation** (EW8-OBS-EWL-3). Steps: on the
  copy, `SELECT sql FROM sqlite_master` (record which columns and indexes
  name `UTF8_U_CI` or other collations); in EW, sort the Songs list by
  title with titles differing only in case and accents (disposable
  profile); record the order. Sela now: lower case, then code point order;
  only the preview order uses it. Re-run:
  `cargo test --lib import::ew_library::tests::titles_sort_with_the_registered_case_insensitive_collation`.
- [ ] **PP-EWL-04 `song` and `word` columns** (EW8-OBS-EWL-4). Steps: on the
  copy, record `PRAGMA table_info(song)` and `PRAGMA table_info(word)`
  (names and types only); in a disposable profile create one song with
  every Song Properties field filled (title, author(s), copyright,
  administrator, CCLI number, description, tags/keywords) and find which
  column holds each; check whether `word.song_id` is the song's rowid.
  Also record the indexes (`SELECT name, tbl_name, sql FROM sqlite_master
  WHERE type = 'index'`), in particular whether one covers `word.song_id`.
  Sela now: the mapping table in docs/import.md; description and tags are
  reported as not imported; word rows are found in one pass over `word`,
  so no index is assumed (EW8-OBS-EWL-8). Re-run: `cargo test --lib import::ew_library`,
  `ew-import-windows.py`; update `src/import/ew_fixture.rs` and
  `scripts/ew_library_fixture.py` to the observed schema.
  **RUN-W08, 2026-12-28**: columns and indexes recorded (EW8-OBS-EWL-4, -5). Field mapping
  open; Sela does not read `reference_number`.
- [ ] **PP-EWL-05 Missing and repeated `word` rows** (EW8-OBS-EWL-5). Steps:
  on the copy, count songs without a `word` row and songs with more than
  one (`SELECT song_id, count(*) FROM word GROUP BY song_id HAVING
  count(*) > 1`); edit one song's words twice in a disposable profile and
  see whether rows are added or replaced. Sela now: newest rowid wins with
  an "older rows" warning; no row is a failed row. Re-run:
  `cargo test --lib import::ew_library`.
- [ ] **PP-EWL-06 `song_uid` duplicates and re-import** (EW8-OBS-EWL-6).
  Steps: on the copy, `SELECT song_uid, count(*) FROM song GROUP BY
  song_uid HAVING count(*) > 1`; in a disposable profile duplicate a song
  (copy/paste in Songs) and check whether the copy gets a new `song_uid`.
  Then import the owner's library copy into Sela twice. Sela now: a repeated
  uid inside one import defaults to Skip; a re-import finds every song as a
  library duplicate with Skip. Re-run: GPUI
  `an_easyworship_library_is_previewed_committed_and_reimported_as_duplicates`,
  `ew-import-windows.py`.
- [ ] **PP-EWL-07 Real library comparison**. Synthetic row 31 passed
  2026-11-07. Reviewed `01-ew-preview.png` and `03-ew-duplicates.png`
  on 2026-12-25 (one duplicate initially, four on repeat, one missing
  words row). With permission, point Sela's
  File › Import ▸ EasyWorship Library… by hand at a copy of the owner's real
  library and record counts only: songs staged, failed rows by reason,
  warnings by kind, duplicates, time to the preview, and the source hashes
  before and after. Sela now: the Linux counterpart `ew-import-x11.py`
  passes. Re-run: the script itself.
- [ ] **PP-EWL-08 Non-ASCII songs and large libraries** (EW8-OBS-EWL-7,
  EW8-OBS-EWL-8, PP-IMP-01). Steps: in a disposable profile save a song
  with Indonesian and accented title, author and lyrics; import a copy and
  compare in Sela's preview and editor. Record the owner's library song
  count; if it is over 500, import the copy into an empty Sela library
  repeatedly (Import each time) and record, per run, songs staged, new
  songs, duplicates and the time from choosing the folder to the preview,
  until a run stages no new song; then compare Sela's song count with
  EW's. Sela now: words per docs/import.md, metadata as UTF-8 with
  invalid bytes reported; 500 songs per import, songs whose titles are not
  in Sela's library first, so each import continues with the rest. Re-run:
  `ew-import-windows.py`, `cargo test --lib import::ew_rtf`,
  `cargo test --lib import::worker::tests::importing_a_large_library_again_continues_with_the_songs_not_imported`.

## Stream: autosave-recovery

Sela side: [autosave.md](autosave.md); best guesses EW8-OBS-071..078 in
reference-observations.md. Observe only on a disposable EW profile and
schedule; never on a service in use.

- [ ] **PP-AUTO-01 Does EW autosave schedules?** (EW8-OBS-071). Steps: on a
  disposable profile create a new schedule, add two songs, do not save; note
  the time; wait 1, 5 and 10 minutes, each time listing the profile folder
  (`%ProgramData%\Softouch\EasyWorship\<profile>\` and
  `%LOCALAPPDATA%`/`%APPDATA%` EasyWorship folders) with timestamps; record
  any new or changed file and its name. Sela now (best guess): revisions in
  `<profile>\Recovery\` 2 s after the last change, at most 10 s after the
  first. Re-run: `autosave-windows.py`.
- [ ] **PP-AUTO-02 EW after a forced termination** (EW8-OBS-072, -073).
  Steps: with an unsaved two-song schedule (and once with a saved schedule
  plus one unsaved change), end `EasyWorship.exe` in Task Manager (End task)
  or `taskkill /F`; relaunch; capture any prompt (wording, buttons, default
  button, Esc), which schedule appears, its title bar and unsaved marker,
  and whether Live/audience state comes back. Sela now (best guess): modal
  "Recover the unsaved schedule?" with Restore (default) / Don't Restore,
  lost-work disclosure, original file and baseline kept, Live untouched.
  Re-run: `autosave-windows.py`, then `cargo test --bin sela autosave_recovery`.
- [ ] **PP-AUTO-03 EW second instance** (EW8-OBS-074). Steps: with EW
  running, start `EasyWorship.exe` again (Start menu and a double-clicked
  `.ews` file); record whether the running window comes to the front, a
  message appears (capture its text), or a second window opens. Sela now:
  "Sela is already running" naming the profile, exits 0, no profile change.
  Re-run: `autosave-windows.py`.
- [ ] **PP-AUTO-04 EW profile/schedule backups and retention** (EW8-OBS-075).
  Steps: open the Profiles menu and Options; record every backup/restore
  item, its default folder and any count or age limit; list the profile
  folder for backup files after several saves. Sela now: newest 20 autosave
  revisions within 4 MiB, kept across sessions and after Don't Restore.
  Re-run: none (record only; M1-13 owns explicit backup/restore).
- [ ] **PP-AUTO-05 EW Exit with an unsaved schedule after a recovery**.
  Steps: after PP-AUTO-02, change the restored schedule and choose File ›
  Exit; record the prompt (EW8-OBS-070 wording) and whether a later launch
  asks about recovery again. Sela now: the normal unsaved guard; Don't Save
  marks the run clean and the next start asks nothing. Re-run:
  `autosave-windows.py`.
- [x] **PP-AUTO-06 Run `autosave-windows.py`** (M1-12, S03). Row 26
  passed 2026-10-29/30. Second instance refused, TerminateProcess after
  a newer edit, committed schedule restored with loss disclosure and no
  repeat prompt after a clean exit.
- [ ] **PP-AUTO-07 Real Windows failure conditions** (M1-12 checklist 5).
  Steps: on a disposable profile, (a) put the profile on a small nearly full
  VHD and edit until autosave fails, then free space; (b) deny write on
  `Recovery\` with an ACL; (c) hold `Recovery\session.json` open with a
  sharing lock (e.g. PowerShell `[IO.File]::Open(..., 'Open', 'Read', 'None')`);
  record the footer notes and that editing and Live continue; (d) end Sela
  with TerminateProcess after an unsaved edit has been autosaved, then
  relaunch while (c)'s lock is held: the recovery prompt must still appear
  with the "Autosave is off (…), so this answer cannot be recorded" line and
  Restore must work read-only. Sela now: fault-adapter tests only
  (`autosave::tests`, `tests::autosave_recovery`).
  Re-run: the same steps after any fix.
- [ ] **PP-AUTO-08 Power loss and the autosave hitch** (M1-12 acceptance,
  P/H). Steps: (a) pull power (or hard-reset a VM) during repeated
  autosaves on a disposable profile, then reopen and record the prompt and
  restored schedule; (b) during the 90-minute rehearsal on the older
  integrated-GPU laptop, edit the schedule every few seconds while Live
  output runs a slide sequence and record frame pacing around commits
  (`frame_log`). Sela now: process-kill tests (SIGKILL, Linux) and a GPUI
  check that Live receipts arrive while a commit is held; no physical
  power-loss or hardware timing evidence. Re-run: `autosave-windows.py`,
  `prep-windows.py`.
- [ ] **PP-AUTO-09 EW closed with a recovery prompt unanswered**
  (EW8-OBS-076). Steps: after a forced termination as in PP-AUTO-02, if EW
  shows a recovery prompt, close EW (title-bar X, and once Alt+F4) without
  answering it; relaunch and record whether the prompt returns, its wording
  (does it still say EW closed abnormally?) and whether the schedule is
  still offered. Also close EW as fast as possible after launch (before any
  prompt appears) and record the same. Sela now (best guess): nothing is
  committed or acknowledged, `session.json` says `offered`, and the next
  prompt starts "Sela was closed last time before this recovery question
  was answered." Re-run: `autosave-x11.py` / `autosave-windows.py` step 4,
  `cargo test --bin sela autosave_recovery`.
- [x] **PP-AUTO-10 EW Profiles menu and Profiles Manager…** (EW8-OBS-077,
  M1-12b). Steps: on a disposable install open Profiles; record every item
  and its state; open Profiles Manager… and capture the dialog; create a
  profile "Test B", switch to it, rename it, switch back and delete it,
  recording each prompt (wording, buttons, default), whether a running
  schedule/Live output is closed or kept on switch, and which data (songs,
  media, schedules, settings, backups) is per profile (list
  `%ProgramData%\Softouch\EasyWorship\` before and after). Sela now: the
  menu switches between profiles and Profiles Manager… manages them.
  **RUN-W08, 2026-12-28**: see "Profiles" in that run.
- [ ] **PP-PROF-01 Switching edge cases in EW** (M1-12b). Steps: switch
  profiles with Black, then Logo on; switch to a profile whose folder was
  renamed away; switch while a second computer has the shared folder open.
  Record what the audience sees and each message. Sela now (best guess):
  masks stay, the old logo stays until its mask is off, and a target that is
  missing or in use is named in the Schedule pane and changes nothing.
  Re-run: `cargo test --bin sela tests::profiles`.
- [ ] **PP-PROF-02 Profiles Manager… details in EW** (M1-12b). Steps, on a
  disposable install: answer Yes to deleting the current profile; click
  Instance Location; press Enter, Delete, arrows and a double-click in the
  list; type an empty and a very long name; press New when "New Profile" is
  taken. Sela now (best guess): the open profile is not deleted and the dialog
  says to switch first; the location is plain text; arrows select, nothing
  else acts in the list; at most 60 characters; a taken name is refused with
  EW's words. Known differences: the title is "Profiles Manager", not "Profile
  Editor"; no Options Name, Advanced or Sort Order (Sela has no shared option
  sets); the delete question names the profile; no offer of demo data.
- [ ] **PP-PROF-03 Utilities** (EW8-OBS-114, M1-12c). Steps, on a copy of a profile: give one song
  a theme, another a background on one slide and bold text, and put both in the Schedule. Choose
  Reset Songs to Default Theme; record the question, both songs, their items and Live. Record what
  Rebuild Search Keys and Clear Thumbnail Cache show when they are done. Sela now (best guess): the
  songs lose theme, backgrounds and text settings, picture slides, items and Live stay; each tool
  ends with a window that says what it did, or with a line at the Schedule while Live is on. Re-run: `cargo test --bin sela utilities`.
- [ ] **PP-AUTO-11 EW crash between a Save and the next autosave**
  (EW8-OBS-078). Steps: open a saved schedule, add an item and wait until
  EW has autosaved it (if PP-AUTO-01 shows EW autosaves at all), add one
  more item, press Ctrl+S and end EW with Task Manager within a second;
  relaunch and record whether a recovery copy is offered, its wording,
  whether EW compares it with the newer file, and what Restore then puts in
  the schedule (and whether saving overwrites the newer file). Sela now
  (best guess): the older revision is offered with "Its schedule file was
  saved again {ago}, after this autosave, so the file may hold newer work:
  restoring brings back this older copy, and saving it replaces the file."
  instead of "never saved". Re-run: `cargo test --bin sela
  a_file_saved_after_the_last_autosave`, `cargo test --lib
  a_file_saved_after_the_offered_revision`.

## Stream: bundle-backup-restore

Sela state after the stream (2026-10-23): File › Export Standalone Schedule…
writes a `.selapackage`, File › Open Schedule opens one into the profile with
the preflight report, Profiles › Back Up Profile… / Restore Profile… write and
restore `.selabackup` files into a new folder ([bundle.md](bundle.md)). Linux
evidence: `scripts/bundle-x11.py` PASS on Xvfb `:122`; nothing below is closed
by it.

- [ ] **PP-BUN-01 What Export Standalone Schedule writes** (EW8-OBS-BUN-1,
  -4; EW8-OBS-053). Steps: in a disposable profile, schedule songs A and B
  with an image background and a theme, a scripture passage and a video;
  choose File › Export Standalone Schedule...; record any options dialog,
  the default folder and extension, the file size; open the file with 7-Zip
  (or a hex viewer) and list what it contains (media, themes, fonts,
  scripture text); record whether the title bar or unsaved marker changed.
  Sela now (best guess): `.selapackage` ZIP with schedule snapshots and
  profile images, fonts listed only, restricted scripture left out, no
  options dialog (images are always embedded from the menu; the library's
  `embed_images: false` waits for the backlog M1-13 item "Operator export
  options", which this record decides), schedule not saved. Re-run:
  `bundle-windows.py`.
- [ ] **PP-BUN-02 Opening a standalone schedule** (EW8-OBS-BUN-2; menu rows
  `bar-profiles-backup`/`-restore` are a tracked deviation in
  `menu_contents_match_the_captures_plus_tracked_deviations`). Steps: copy the
  PP-BUN-01 file to a second disposable profile that already has a
  different image with the same name as one in the package; open the file
  (File › Open Schedule, double-click, any import entry); record where the
  media went, what happened to the same-named image, the schedule's title
  and saved state. Sela now: Open Schedule; images stored without replacing
  ("name (2).png"); the schedule becomes `Schedules/<title>.selaschedule`,
  opened as saved. Re-run: `bundle-windows.py`.
- [ ] **PP-BUN-03 Missing fonts and media after a transfer** (EW8-OBS-BUN-3).
  Steps: on the second profile, uninstall (or never install) a font the
  package's songs use and delete one image before opening; record EW's
  report, wording, and repair path. Sela now: preflight report with the
  package notes on top, Locate… per image, "Font ‘…’ is not installed …;
  DejaVu Sans is used instead". Re-run: `bundle-windows.py`,
  `cargo test --test bundle_s04`.
- [ ] **PP-BUN-04 EW profile backup and restore** (EW8-OBS-BUN-5, EW8-OBS-075,
  PP-AUTO-04). Steps: look in the Profiles menu, Profiles Manager…,
  Utilities ▸ and File for backup/restore; back up a disposable profile;
  record the file type, what it includes, and whether restore replaces the
  current profile, asks first, or creates another profile. Sela now:
  Profiles › Back Up Profile… / Restore Profile… (UNOBSERVED placement),
  restore into a new folder only. Re-run: `bundle-windows.py`.
- [ ] **PP-BUN-05 Progress, cancel and quit during a job** (EW8-OBS-BUN-6).
  Steps: export a large schedule package and back up a large profile;
  record any progress indicator, Cancel, and what Exit does meanwhile.
  Sela now: modal progress with Cancel (Esc), Quit held back with a footer
  note; a standalone schedule whose import finished before it saw Cancel
  is kept in Schedules but not opened ("Cancel came too late …"); a job
  that fails internally reports it and frees the menu and Quit. Re-run:
  `cargo test --bin sela a_running_job_can_be_cancelled`,
  `cargo test --bin sela an_import_that_finishes_after_cancel`,
  `cargo test --lib a_job_panicking_mid_write`.
- [ ] **PP-BUN-06 Damaged, foreign and newer packages** (EW8-OBS-BUN-7).
  Steps: truncate a copy of the PP-BUN-01 file; rename a plain ZIP to the
  package extension; open both; record EW's messages and whether anything
  was imported. Sela now: refused before any change, with the reason and
  "Nothing was changed." Also export to a nearly full USB stick, to a
  network share unplugged mid-export, and back up a song library over
  256 MB; record EW's wording. Sela now (UNOBSERVED best guess): a
  localized reason in EN and ID ("the disk is full", "the connection to
  the drive or network share was lost", "it is larger than 256 MB, or
  copying it took too long"), never the system's English error text, and
  no unfinished file left. Re-run: `bundle-windows.py` (hostile package
  step), `cargo test --bin sela operator::bundles`.
- [x] **PP-BUN-07 Refuse an occupied restore destination**. Row 32 passed
  2026-11-07. The Windows Save dialog enters an existing directory. The
  script instead puts a file at the target, confirms replacement in Windows
  and checks Sela refuses the path without changing the restored profile.
  Existing directory refusal is covered separately by the GPUI test
  `backup_and_restore_from_the_profiles_menu_never_touch_the_open_profile`.
- [x] **PP-BUN-08 Windows run of `bundle-windows.py`**. Row 32 passed
  2026-11-07, including rename to `harbor (2).png` with `HARBOR.png`
  preserved. Transfer to another physical machine remains open in M1-13.

- [ ] **PP-BUN-09 Whether EW packages videos, and with what limits**
  (EW8-OBS-BUN-1/5). Steps: in a disposable profile put a small and a
  several-hundred-MB video on slides and a song master; Export Standalone
  Schedule and inspect the file (does it carry the videos? size limits?
  options?); back up the profile and inspect that too. Sela's best guess
  since video-assets (2026-10-30): packages embed each pinned video still
  matching its pin, at most 1 GiB per video and 2 GiB of videos per package
  (64 videos), listing the rest as not included; backups carry
  `Resources/Videos/*` under the same per-video bound and a 2 GiB total,
  skipping larger ones with a listed reason; a bundle with video entries is
  manifest version 2, a video-less one stays version 1. Re-check those
  budgets against the observation. Re-run: `bundle-windows.py`.

## Stream: songs-browser

Sela state after the stream (2026-10-22): Sort by Title/Author/Copyright/
Administrator/Song Number (+ Date modified), schema 7 slide-label search and
Options › Main Output › Song › Copyright Info. Linux evidence:
`scripts/songs-browser-x11.py` PASS on Xvfb; nothing below is closed by it.

- [ ] **PP-SB-01 Sort by order rules** (EW8-OBS-064). Steps: in a disposable
  profile create (or import) four songs: one without an author, two with
  authors differing only in case ("alpha writer", "Bravo Writer"), Song
  Numbers 7, 10 and 0042, one Copyright starting "(c)" and one "©". Choose
  Sort by > Author, Copyright, Administrator, Song Number, each Ascending and
  Descending; record the order and where empty keys go, and whether Song
  Number sorts as text or number. Sela now (best guess): empty keys last in
  both directions, ASCII case ignored, Song Number numeric, ties by Title.
  Re-run: `songs-browser-windows.py`, `resource-browser-windows.py`.
- [ ] **PP-SB-02 Sort by with a search active** (EW8-OBS-045/064). Steps: type
  a query matching several songs, then change Sort by; record whether the
  results reorder. Sela now: search results stay in relevance order; Sort by
  applies to the unfiltered list. Re-run: `songs-browser-windows.py`.
- [ ] **PP-SB-03 Sort key shown in the list** (EW8-OBS-064). Steps: after Sort
  by Author, record whether the Songs list shows an author column or text.
  Sela now: titles only. Re-run: `songs-browser-windows.py`.
- [ ] **PP-SB-04 Label search ranking** (EW8-OBS-046). Steps: with one song
  titled "Glory Road" and another whose slide label is "Glory", type "glo";
  record the result order; then type a label number ("verse 2"). Also add a
  long song (many slides) with "glory" once in its lyrics and record whether
  it lists above or below the label-only song. Sela now: title match first,
  then songs with a lyric or metadata hit, and label-only matches after all
  of them whatever the song lengths; "verse 2" needs both words.
  Re-run: `songs-browser-windows.py`, `search-windows.py`.
- [ ] **PP-SB-05 "Show on first displayed slide only"** (EW8-OBS-055/056).
  Steps: tick it in Options › Main Output › Song; send a song with copyright
  text Live starting at slide 3 (click slide 3, Go Live), then step to slides
  4 and 1; record which slides show the strip. Sela now (best guess): only
  slide 1 of the item shows it, whichever slide went live first. Re-run:
  `songs-browser-windows.py`.
- [ ] **PP-SB-06 License Info text on the output** (EW8-OBS-055/063). Steps:
  type "CCLI License # 1234567" in License Info, OK, send a song with a Song
  Number and copyright text Live; capture the strip. Sela now (best guess): a
  third line "CCLI Song # N · CCLI License # 1234567". Re-run:
  `songs-browser-windows.py`, `song-metadata-windows.py`.
- [ ] **PP-SB-07 Options change while a song is Live** (EW8-OBS-055). Steps:
  with a copyright song Live, untick Display Copyright Information and OK;
  record whether the live slide redraws at once or only on the next slide.
  Sela now: only the next cue changes; OK sends no renderer cue (GPUI test
  `typing_in_license_info_never_toggles_masks_or_cues_live`, submission
  count). The Linux script only shows the frame stays the same, which cannot
  reveal a re-cue there (no strip on the 351 px xvfb output, so a re-sent
  slide is identical); the Windows script would see slide 2 gain the strip.
  Re-run: `songs-browser-windows.py`.
- [ ] **PP-SB-08 Copyright Font, Song Font and Show Verse/Chorus Label**
  (EW8-OBS-056). Built with M1-16a; compared in PP-OPT-02.
- [x] **PP-SB-09 Windows run of `songs-browser-windows.py`**. Row 20a
  passed 2026-11-07. To reproduce, seed with
  `seed_library.exe --sort-songs`, run the script with the audience on the
  secondary monitor; it covers mouse and keyboard Sort by with UIA ticks,
  label search, the Options Song tab, the strip ink on slides 1 and 2 with
  first-slide-only, and (since 2026-10-23) a real Options change typed into
  License Info while slide 2 is Live (zero frame changes expected; a re-cue
  on OK would add the strip to slide 2). Since review round 2 the License
  Info text is typed as one virtual-key press per character (B and "." as
  VK_B and VK_OEM_PERIOD), because `KEYEVENTF_UNICODE` input reaches GPUI
  (zed a846890 `crates/gpui_windows/src/events.rs`, `VK_PACKET => None`)
  only as WM_CHAR text and never runs the keymap. Sela now: the Linux script
  PASSES; since 2026-10-23 it also keeps a song Live and checks that typing
  in the search box and License Info and OK leave the audience frame
  unchanged (no strip ink check there, the xvfb output is 351 px tall, so it
  cannot see a re-cue on OK; the GPUI test counts cues). Re-run: itself.
- [ ] **PP-SB-10 20k search and sort timings on the reference laptop**
  (M1-07, M1-04). Steps: `cargo run --locked --release --example search_bench`
  and `search-windows.py --latency-library` on the Windows machine of the
  2026-10-13 runs and on the older integrated-GPU laptop. Sela now: only a
  Linux VM run with opt-level overrides (work log, songs-browser record).
  Re-run: `search-windows.py`, `resource-browser-windows.py`.
- [ ] **PP-SB-11 A License Info longer than the output width**
  (EW8-OBS-055/063; pr1-review 2026-10-23). Steps: type a License Info of
  about 250 characters, OK, send a song with copyright text and a Song
  Number Live at 1920x1080 and at a small output (e.g. 854x480); capture the
  strip; record whether EW wraps, shrinks, cuts or hides the licensing line
  and whether the "Title - Author" and copyright lines change size. Sela now
  (best guess): the title and copyright lines keep the size they have
  without License Info; a licensing line wider than the strip is cut at a
  character and ends in "…" (dropped when not even that fits). Re-run:
  `cargo test --lib a_long_license_line_is_cut`, `songs-browser-windows.py`.

- [ ] **PP-ALERT-01 Alerts panel** (EW8-OBS-092/093, M3-04). Steps, with Live
  on: open Alerts and record its controls and size; whether a click outside,
  Esc or a second press closes it, and whether slides can be changed while it is
  open; add calls until it refuses one; press Hide and record its new label.
  Repeat with Live off. Sela now (best guess): a panel under the button that
  stays open until Esc or the button; 8 calls of 12 characters and 8 messages of
  200; Hide becomes Show, hides messages only and pauses their count; nothing
  can be added while Live is off. Re-run:
  `cargo test --bin sela tests::alerts`, `alerts-x11.py`.
- [ ] **PP-ALERT-02 Alerts on the screen** (EW8-OBS-056/093). Steps: at
  1920x1080 capture one and three calls, and a short and a long message, in each
  Screen Location; time one pass at the lowest, middle and highest Scroll Speed;
  record the default colors and fonts and where a call goes when a message runs
  on the same edge. Sela now (best guess): white on a black box, a call 7% and a
  message 5.5% of the height, calls in one box with commas, clear of the
  message; ten speeds, 2.5% to 25% of the width a second, 5 by default.
- [ ] **PP-ALERT-03 Order, Priority and session** (EW8-OBS-093). Steps: run three
  messages; press Priority and Next on each; change a slide; turn Live off and
  on; quit and start again. Record which message runs and what comes back.
  Sela now (best guess): one message at a time in list order; Priority and Next
  start theirs at once and the others follow; a slide change does not touch
  them; they end with Live and never return by themselves.
- [ ] **PP-ALERT-04 Alert templates** (EW8-OBS-094). Steps: make a template of
  each display method with a short and a long message; time one display of a
  static one; run one "until removed" beside a counted one; give it shadow and
  outline; edit and delete a template whose message is up. Record sizes, line
  breaks, order and what changes on the screen. Sela now (best guess): static
  text breaks into lines and shrinks to at most half the height; 10 seconds per
  count; a message without an end takes turns with the others; shadow and outline
  are only on or off; a message that is up keeps its old look.
- [ ] **PP-ALERT-05 Tokens** (EW8-OBS-096). Steps: record what the Tokens
  drop-down lists and how a token is changed or deleted; how it looks in the
  message; when a Text token asks for its text; whether Add also inserts it. Run
  each countdown past zero with and without Allow Overrun, once "until a token
  expires"; give a Specific Time that passed 5 minutes and 5 hours ago; look at
  nn:ss with more than an hour left and at hh:nn{ss} in the last minute; press
  Black during a countdown. Sela now (best guess): `{Name}` in the message; a
  pencil on each row; the text is asked for at each use; Add inserts; at zero the
  countdown stays 00:00, with overrun it reads -00:01 and never expires; a time
  that passed within the last hour counts as over, any other means tomorrow;
  90:00 for an hour and a half; seconds as 00:00:45; Black stops no countdown.
- [ ] **PP-ALERT-06 Service countdowns** (EW8-OBS-097). Steps: add two services
  on one day; record what Add Service Interval puts in, what the arrows change, the
  order after OK, and what a stop time before the start does. Put up all three
  countdowns before, during and after a service, with and without Allow Overrun, more
  than a day ahead, and with no service. Sela now (best guess): Sunday 10:00 to 12:00;
  the arrows change the part with the cursor; the order stays as entered; an earlier
  stop is on the next day, the same time is refused. A countdown is about the running
  service, else the nearest, also one that began within the last hour. Until the end
  is near, the one to the end waits at its first value and the one to either stays at
  00:00, or goes on below zero with overrun. "1 day 02:21" in the language of the
  operator; nn:ss shows no days. Without a service the message is refused.
- [ ] **PP-COL-01 Collections tree and menus** (EW8-OBS-087/088, M1-04).
  Steps, on a disposable profile: make a folder with two collections and one
  collection beside it; record the order of the rows, the menus of +, the gear
  and a right-click on each kind of row, the name a new one starts with, what
  arrows, Enter, Delete and F2 do, and whether rows can be dragged. Restart and
  record which folders are open and what is selected. Sela now (best guess):
  sorted by name; the + menu has New Folder and New Collection, a row also
  Edit… and Delete; Left and Right fold; rows cannot be dragged; every folder
  is open and All Songs is selected after a restart. Known differences: no My
  Collections, no gear menu, and only Songs and Media have collections.
  Re-run: `cargo test --bin sela tests::collections`, `collections-x11.py`.
- [ ] **PP-COL-02 Rules** (EW8-OBS-089, M1-04). Steps: open Edit… on a
  collection and turn Match on; record the conditions offered for each field;
  try "contains" with other capitals, punctuation and two words across a line
  break; press OK with an empty text; turn Match off on a collection that held
  songs before. Sela now (best guess): "contains" and "is"; capitals,
  punctuation and line breaks do not matter; an empty rule is ignored, and a
  collection with only empty rules is refused; the songs put in by hand come
  back when Match is off.
- [ ] **PP-COL-03 Songs in and out** (EW8-OBS-090/091, M1-04). Steps: drag one
  and three selected songs onto a collection, a folder and a collection with
  rules; press Delete on a song inside each; delete two songs at once; type in
  the search box while a collection is selected. Sela now (best guess): all
  selected songs go; a folder and a rule-filled collection refuse with a
  message; Delete asks about the collection only where songs were put in by
  hand, else about the library; the library box shows for one song only; the
  search looks inside the selected folder or collection.

## Stream: media-core

- [ ] **PP-MC-01 Undecodable and damaged video in EasyWorship** (M2-02;
  best guess in reference-observations "Media decoding best guesses").
  Steps: in a disposable profile, import into Media › Videos (a) a text file
  renamed `broken.mp4`, (b) an original FFV1-in-AVI clip whose codec tag was
  renamed (make it with the fetched FFmpeg as `tests/media_decode.rs` does),
  (c) an original clip cut in half; note any import message, the thumbnail,
  and what Preview and Go Live do with each (does Live keep the previous
  item?). Sela now: the decoder fails with `Corrupt`/`UnsupportedCodec`
  before any frame (a half clip delivers what decodes, then ends); since
  video-playback (2026-10-23) a Media › Videos import of such a file is
  refused with the reason (PP-VP-01) and a video cue that does not open keeps
  the previous slide (PP-VP-03). Re-run: `cargo test --locked --test
  media_decode`, then `video-windows.py`.
- [ ] **PP-MC-02 Variable frame rate timing** (M2-02). Steps: play an
  original clip whose frames 0-9 run at 30 fps followed by a 0.5 s gap (the
  `setpts` recipe in `tests/media_decode.rs`) with an audible tick per frame
  as a video background; film or capture the audience and note whether EW
  holds the frame for the gap or plays at a constant rate. Sela now: every
  frame keeps its source timestamp (`variable_frame_rate_keeps_each_frames_own_timestamp`).
  Re-run: that test and the video-playback script.
- [ ] **PP-MC-03 Windows run of the FFmpeg base** (VAL-MEDIA-004/030/031).
  Steps: `powershell -NoProfile -ExecutionPolicy Bypass -File
  scripts\fetch-ffmpeg.ps1` (expect "size and SHA-256 verified", then
  "already holds" on a second run), `cargo build --locked` and `cargo build
  --locked --examples`, then `python scripts\media-backend-windows.py
  --gpl-dir <a GPL ffmpeg bin folder, e.g. a gyan.dev full build>`. It checks
  the accepted dev copy and its log line, no console window during the
  probe, the GPL and missing warnings with Live output/Go Live/Black still
  working, and runs `cargo test --locked --test media_decode` with
  `SELA_REQUIRE_FFMPEG=1` (the drop and outside-kill tests exercise the Job
  Object). Not covered by that Windows run: the stall-watchdog, hanging-probe
  and `first_frame` timeout tests and the `fetch-ffmpeg` usage test use
  `cfg(unix)` shell fakes, and the GPL half of the locator test needs
  `/usr/bin`; check those paths on Windows by hand (a `.cmd` ffprobe that
  runs `timeout /t 30` must end in `ProbeTimedOut`) or port the fakes.
  `fetch_ffmpeg_ps1_reports_usage_mistakes_as_exit_2` runs the PowerShell
  usage checks (exit 2 for `-Platform` without a value, `-Dest -Force`,
  `-Platform bogus`, `-Bogus x`) under `powershell` on Windows; confirm it
  ran rather than printed `SKIPPED`, and also run it with
  5.1 is covered. Row 28 passed 2026-11-07 for the accepted and missing
  copies, plus 23 `media_decode` tests. The saved `summary.json` explicitly
  skips GPL (`--gpl-dir` absent) despite the generic PASS message. Keep
  that variant, PowerShell version checks and timeout cases open.
  Re-run: the same commands.
- [ ] **PP-MC-05 Media that points at a network address** (wave
  completeness check 2026-10-23; best guess in reference-observations
  "Media decoding best guesses": a local playlist or reference file naming a
  network URL). Steps: in a disposable profile, with the network cable in,
  try to add to Media › Videos (+ / import) (a) an original `.m3u` whose
  only line is `http://example.invalid/clip.mp4`, (b) a Windows `.url`
  shortcut to the same address, (c) the `.m3u` of (a) renamed
  `playlist.mp4`; then pull the network cable and repeat;
  record whether EW accepts either, shows a thumbnail, makes a network
  request (watch with Resource Monitor › Network) or shows an error and its
  wording. Online video is M4-08, so only the local-file behavior is
  compared here. Sela now: Media › Videos refuses (a) and (b) by extension;
  for (c) the import probe refuses any non-file protocol before FFmpeg opens
  it (`MediaError::ProtocolRefused`, VAL-MEDIA-038), so the file is refused
  as not playable and no network request is made (UNOBSERVED best guess).
  Re-run:
  `cargo test --locked --lib media` and `cargo test --locked --test
  media_decode`.
- [ ] **PP-MC-04 Mapped network and subst drives** (docs/media.md "Decoder
  input arguments" known gap). Steps: map a share as `Z:` and `subst Y:` a
  local folder; start a decode of a clip on each from a worker (or the
  video-playback UI once it exists) and note that both are accepted today.
  Decide whether `GetDriveTypeW` should refuse `DRIVE_REMOTE`. Re-run:
  `cargo test --locked --lib media` after the change.

## Stream: video-playback

Observe each in EasyWorship 8.0.49 on a disposable profile with an original
timecoded clip with audible ticks (PP-REF-02) imported into Media › Videos,
and a song whose master background is that clip (Slide pane › Media Fill ›
Select Media… › Videos). Record the audience with a camera or capture with a
visible time marker. Design and best guesses:
[media.md](media.md#video-backgrounds-and-playback-m2-02-m2-03-m2-05-basic),
reference-observations "Video playback — UNOBSERVED best guesses".

- [ ] **PP-VP-01 Media tab Videos** (EW8-OBS-VP-1, VP-2, VP-11). Steps: open
  Media, note the categories and their order, import the clip (+), note
  whether the file is copied into the profile, the thumbnail's frame, the
  row name, and what importing a renamed text file `broken.mp4` says. Sela
  now: Videos and Images in the left column (Images first view), poster =
  first frame, copied into Resources/Videos, unplayable files refused with
  the reason. Re-run: `video-windows.py` step 1, `cargo test --lib videos::`.
- [ ] **PP-VP-02 New video fill defaults** (EW8-OBS-VP-3, EW8-OBS-032).
  Steps: choose the clip as Media Fill; record Aspect Ratio, Repeating
  (Auto? on?), Volume and Media Usage; turn Repeating off and on. Sela now:
  Zoom, repeating on, a Repeating button, no Volume. Re-run:
  `cargo test --bin sela song_library::tests::select_media_videos`.
- [ ] **PP-VP-03 Go Live on a video background** (EW8-OBS-VP-4). Steps: Go
  Live on slide 1; note whether the video starts at its first frame, any
  delay or black flash, and what happens if the clip file was deleted
  first. Sela now: primed first frame, then plays; a file that does not open
  keeps the previous slide. Re-run: `video-windows.py` step 2.
- [ ] **PP-VP-04 Next slide over the same video** (EW8-OBS-VP-5). Steps: with
  the video playing, Next and Previous between slides that inherit the
  master; then go to a slide with a color background and back. Sela now:
  continues across the shared slides; another background stops it; coming
  back starts it again. Re-run: `video-windows.py` step 3.
- [ ] **PP-VP-05 Loop and play-once** (EW8-OBS-VP-3, VP-8, SRC-10). Steps: let
  the clip pass its end with Repeating on and off; note the loop seam and
  what stays on screen at the end. Sela now: seamless loop (`-stream_loop`);
  play once holds the last frame. Re-run: `video-windows.py` step 3,
  `cargo test --bin sela audience::video`.
- [ ] **PP-VP-06 Masks over a playing video** (EW8-OBS-006, EW8-OBS-VP-6).
  Steps: Black for 5 s, then off: does the video resume where it would have
  been, or where it was? Same for Logo and Clear (is the text hidden, the
  video still moving?). Listen for the ticks under each mask. Sela now:
  keeps running under every mask; Clear shows it without text. Re-run:
  `video-windows.py` steps 5-6.
- [ ] **PP-VP-07 Live media controls** (EW8-OBS-VP-7, VP-8). Steps: find EW's
  play/pause/restart/seek controls for a live video background (Live pane,
  right-click, toolbar), their shortcuts and what they show (position,
  length). Pause, then Go Live to the next slide: does it stay paused?
  Also with the clip on its own: its buttons, what dragging the position shows the
  audience meanwhile, whether a paused video stays paused, Stop, the time left. The
  speaker and volume under the output: whether they stay for the next video, after
  Live off and on and after a restart of EW, what moving the slider does while muted,
  and how loud half way is. Sela now: Play/Pause and Restart; on its own also Stop, a
  slider that moves the video on release, and the time left; no shortcuts; a new
  playback starts playing. Volume and Mute hold for every video until Sela closes,
  moving the slider ends Mute, gain is the square of the percentage. Re-run:
  `video-windows.py` step 4, `video-x11.py` step 8,
  `cargo test --bin sela tests::video_playback`.
- [ ] **PP-VP-08 Missing and replaced videos** (EW8-OBS-VP-9). Steps: delete
  the clip from EW's media folder (or rename it), open the service and Go
  Live; then replace it with another clip of the same name; also do both
  after the clip has already played once in the session, and while the
  song is live before pressing Next. Does EW ask before going live (as for
  images), show black, or keep the old picture? Sela now: every video cue
  re-reads the pin (also after an earlier successful play): black plus the
  warning, the transport hidden; a replaced file counts as changed
  (fingerprint); no Go Live dialog for videos. Re-run: `video-windows.py`
  step 7 covers only a slide whose video never existed (the Bridge); no
  native script deletes or replaces the clip after it played or while the
  song is live, so those cases are checked by hand as above and by
  `cargo test --locked --bin sela tests::video_playback::a_video_replaced_or_deleted_after_it_played_is_caught_on_the_next_go_live`.
- [ ] **PP-VP-09 Preview of a video slide** (EW8-OBS-VP-10, VP-2). Steps:
  select the song in Preview: does the Preview thumbnail play? Which frame
  shows? Sela now: never plays, first frame. Re-run: none (GPUI tests).
- [ ] **PP-VP-10 Select Media… categories** (EW8-OBS-VP-12, EW8-OBS-039).
  Steps: open Select Media… for a slide with no media, with an image and
  with a video; note the category shown first each time. Sela now: Videos,
  Images, Videos. Re-run:
  `cargo test --bin sela song_library::tests::slide_tab_sets_color_image`.
- [ ] **PP-VP-11 Video as logo** (SRC-10). Steps: right-click the clip ›
  Set as Logo Background; press Logo while a song is live. Sela now: not
  built (images only). Re-run: none yet (open, media.md "Open").
- [ ] **PP-VP-13 Audio of a background video** (EW8-OBS-VP-13, EW8-OBS-006,
  EW8-OBS-032 Volume; M2-04). Steps: use the clip with audible ticks; Go
  Live; note whether the sound plays by default and at which Volume; Pause,
  Play, Restart; Black, Clear, Logo on and off (does the sound stop, duck or
  continue?); EW's Audio mute (if any); Repeating off to the end. Measure the
  tick-to-flash offset on the audience with a capture (PP-REF-02). Also after a
  seek, and listen for a click when the volume jumps or Mute is pressed. Sela now:
  full volume until it is changed beside Previous and Next, follows the transport, never muted by masks; null output
  except on Windows (`cpal`, default device, unqualified). Re-run:
  `scripts/video-windows.py` (listen; step 2 checks "Sound on") and
  `cargo test --locked --bin sela audience::video::tests::a_videos_audio_follows_its_clock`.
- [ ] **PP-VP-14 Importing a large video from the song editor**
  (EW8-OBS-VP-9 note, EW8-OBS-039). Steps: in EW's slide editor open
  Select Media… › Videos › Import (or +) and pick a multi-GB clip; note
  whether a progress indicator and a Cancel appear, whether a second import
  can start meanwhile, and what happens when the editor closes during the
  copy; then check Media › Videos for the clip. Sela now: one import at a
  time ("Another import is still finishing"), "Importing NAME…" in the
  status line, the Import row becomes Cancel import, closing the editor
  cancels the copy, Media › Videos rescans when opened. Re-run:
  `cargo test --locked --bin sela song_library::tests::select_media_video_import_is_one_at_a_time_shown_and_cancellable`
  and `song_library::tests::closing_the_editor_during_a_select_media_import_cancels_it`
  (the flag the copy polls; a cancel during the chunked copy itself:
  `cargo test --locked --lib videos::tests::import_refuses_non_video_and_cancelled_imports_leave_no_file`
  with `SELA_REQUIRE_FFMPEG=1`).
- [ ] **PP-VP-12 Windows video playback and GPU tests**. Row 33 passed
  2026-11-07. Still verify `cargo test --locked --bin sela audience::video`
  with `SELA_REQUIRE_GPU=1 SELA_REQUIRE_FFMPEG=1` and record the separate
  `tests::video_playback` result. Speaker and sync checks belong to PP-VP-13.

## Stream: scripture

Observe each in EasyWorship 8.0.49 on a disposable profile with a
public-domain translation (KJV if the install has it; never save). Every item
is a Sela best guess recorded in docs/reference-observations.md
("Scriptures — UNOBSERVED best guesses").

- [ ] **PP-BIB-02 Scriptures tab layout** (M4-04). Steps: open Resources ›
  Scriptures; capture the left pane (translation list or tree?), the search
  box position, any mode switch, the verse list columns and the footer.
  Sela now: translations in the left column, Reference/Keyword switch and box
  above the verse list, footer Import Bible… / Add to Schedule / count.
  Re-run: `scripture-windows.py`, then compare captures.
- [ ] **PP-BIB-03 Keyword search** (M4-04). Steps: search "only begotten" and
  "light"; record whether a separate mode is needed, the minimum length, the
  match rule (all words, prefix, phrase in quotes), the hit order and the hit row
  format. Sela now: Keyword mode, all words with the last as a prefix, words in quotes as one phrase,
  canonical order, 200 hits, from two characters (owner decision).
  Re-run: `scripture-windows.py`.
- [ ] **PP-BIB-04 Verse selection and Go Live** (M4-04). Steps: type "John
  3:16-18"; click, Shift+click and Ctrl+click verses; double-click a verse;
  record what is selected, what Preview shows and what goes live. Sela now:
  click one, Shift range, Ctrl toggle, double-click sends the selection after
  the first click selected that verse alone. Re-run: `scripture-windows.py`,
  `cargo test --bin sela tests::scripture`.
- [ ] **PP-BIB-05 Slide flow and reference placement** (M4-04, EW8-OBS-056).
  Steps: send Psalm 119:1-24 live with the default Options › Scripture
  settings; count the slides, note where each break falls, the font size, and
  where and how the reference appears ("After Each Slide": per slide or the
  whole passage?). Also with Reference Location, Show Complete Passage,
  Reference Indent, Additional Line Spacing, Show Reference Only, Break on new
  verse and without Automatically Flow; is 48 the size on a 1080-line output?
  Which range does the size have? Sela now (M4-04a): as many verses as fit at 48
  pixels of 1080 lines, 24 to 120 to choose from, small raised numbers, the
  reference with the translation's short name at the right, smaller. Re-run: `cargo test --bin sela tests::scripture::long_passages_split_into_readable_slides_in_order`.
- [ ] **PP-BIB-06 Malformed or missing references** (VAL-BIBLE-009). Steps:
  type "John 3:99", "Hezekiah 1", "John 3:18-16"; record the message and
  whether the previous verses stay. Sela now: red note, previous list,
  selection and Preview kept. Re-run: `scripture-windows.py`.
- [ ] **PP-BIB-07 Translation switch** (M4-03). Steps: with John 3:16-18
  shown, pick another installed translation; then pick one lacking the book.
  Also: Ctrl+click every verse off, then switch; and switch after a keyword
  search with a hit selected. Sela now: the same verses in the new
  translation, missing ones named; a translation lacking the book or chapter
  is refused; with nothing selected the referenced verses are selected
  there; after a mode switch the box's text is looked up there. Re-run:
  `cargo test --bin sela tests::scripture::translation_switch` (both
  `translation_switch_*` tests) and
  `tests::scripture::a_switch_while_a_reply_is_in_flight_is_not_reverted_or_mislabelled`,
  `tests::scripture::a_switch_while_a_typed_reference_loads_over_a_shown_one_keeps_the_typed_one`.
- [ ] **PP-BIB-08 Scripture schedule items** (M4-04). Steps: add a passage to
  the schedule, save the schedule, reopen it; record the item title, whether
  the text is stored in the `.ews` and whether it follows a later Bible
  change. Sela now: a pinned snapshot titled "John 3:16-18 (KJV)",
  `.selaschedule` version 10, reopened and played without its translation
  file. Re-run: `python3 scripts/scripture-x11.py` (save/reopen through the
  portal dialogs), `scripture-windows.py` (save through the native dialog).
- [x] **PP-BIB-09 Windows run of the Sela check** (M4-03/M4-04).
  Row 29 passed 2026-11-07. Reviewed 1080p captures `03-audience-kjv.png`,
  `05-audience-web.png` and `06-keyword-live.png` on 2026-12-25. The
  reference and translation are visible below the verses in each.
- [ ] **PP-BIB-11 Edit Item… on a scripture** (M1-09d, EW8-OBS-115). Steps:
  add John 3:16-18 to the Schedule, choose Edit Item…, change a word, press OK;
  record what the editor shows (slides or verses, numbers, reference), whether
  the title changes, and what a later change of Options › Scripture does to the
  item. EW's manual also says that selecting a scripture in the Schedule shows
  the same scripture in the Resource Area. Sela now: a list of verses with the
  words of the chosen one; the title says "edited"; the options still apply; the
  Resource Area stays. Re-run: `scripture-x11.py`, `cargo test --bin sela
  tests::scripture::edit_item`.
- [ ] **PP-BIB-12 Short name of a translation** (M4-04b). Steps: in EW, look which name
  stands in the reference of a purchased and of an imported Bible, and whether it can be
  changed. Sela now: right-click an imported translation, Short Name…; an import drops a
  language before the name (IndTB is TB). On Windows also: rename while its verses are in
  Preview, close and reopen Sela, and look in the profile's Scripture folder for one file; and
  rename while a Song Editor's Scripture list is open: it should be refused with a reason, and
  work once the list is closed.
- [ ] **PP-BIB-13 Fonts of verses** (M4-04b, EW8-OBS-056). Steps: in EW, open Scripture Font,
  Verse Font and Reference Font in Options › Main Output › Scripture; record every control and
  its default, and the unit of the size. Give each another font, color and size, then use a
  scripture theme with a font of its own: which one do the words, the numbers and the reference
  have? Sela now: font, style and color for each, a size in percent of the words for the last
  two; a theme's font comes first for the words. On Windows also: verses and a song in Segoe UI
  and in Segoe UI Emoji (a color font).
  Re-run: `scripture-x11.py`, `cargo test --bin sela tests::scripture::scripture_fonts`.
- [ ] **PP-BIB-14 Enable Scripture Support** (M4-04b, EW8-OBS-056). Steps: in EW, put John 3:16
  in the Schedule and in Preview, clear Options › Main Output › Scripture › "Enable support for
  displaying scriptures" and press OK. Record whether the item, Preview and Live stay, whether
  the item still goes live, what a schedule with verses does on opening, whether the rest of the
  page is grayed, and which tab comes in place of an open Scripture tab. Sela now: only the tab
  goes; Songs takes its place; everything else stays. Re-run: `scripture-x11.py`,
  `cargo test --bin sela tests::scripture::scripture_support`.
- [ ] **PP-BIB-10 Bible import** (M4-03). Steps: in EW, import one
  public-domain OSIS/Zefania file if EW offers it; record the dialog and the
  rights wording, and whether the shown passage, selection or Preview change
  when the import finishes. Sela now: Import Bible… for OSIS/USFX/Zefania
  (one file, no folders), imported texts marked restricted, nothing else
  changes. Also: with no usable Bible (or before any import) type a
  reference, then import one; click Import Bible… twice quickly; look at how
  EW marks an unusable or rights-restricted translation in its list. Sela
  now: text typed while no translation was usable fills the list once an
  import makes one usable (Preview unchanged); a second click while the
  dialog is open does nothing; rows read "ID · Name (damaged)" /
  "(restricted)" (EN/ID, visible and spoken, damaged also red). Re-run:
  `cargo test --bin sela tests::scripture::importing_a_user_file_adds_a_restricted_translation`,
  `tests::scripture::a_catalog_refresh_after_an_import_leaves_preview_and_selection_alone`,
  `tests::scripture::text_typed_with_no_usable_translation_applies_once_an_import_adds_one`,
  `tests::scripture::corrupt_translation_files_are_rebuilt_or_listed_unusable`,
  `python3 scripts/scripture-x11.py`.

## Stream: themes

Sela behavior and every best guess: [themes](themes.md); best-guess IDs are in
reference-observations.md, "Themes — UNOBSERVED best guesses".

- [ ] **PP-TH-01 Themes tab layout and commands** (EW8-OBS-010 lists the tab;
  content unobserved; TH-BG-01). Steps: open Resources › Themes in 8.0.49 with
  the default profile; capture the tab (list or grid, thumbnails, columns,
  footer + / gear, right-click menu entries); right-click a theme and record
  every entry (Edit, Duplicate, Delete, "Set As Default Song Theme"…); note
  which theme carries a default marker. Sela now: list with 160x90 thumbnails
  and a footer New Theme / Edit… / Duplicate / Delete / Set as Default /
  Apply to Song / Apply to Item / Item: Song Theme. Re-run:
  `themes-windows.py`.
- [ ] **PP-TH-02 Applying a theme to a song and a schedule item** (TH-BG-02,
  TH-BG-03). Steps: with song A in the schedule and A live, change A's theme
  from the Songs list (or by dragging a theme onto it) and separately from
  the schedule item; record whether Preview/Live change before a new Go Live,
  whether the library song and the schedule item change together, and
  whether a saved .ews keeps the item's look. Sela now: library songs follow
  their library theme; schedule items keep a snapshot (captured when first
  shown or saved, explicit when applied); Live changes only on Go Live.
  Re-run: `themes-windows.py`, `schedule-windows.py`.
- [ ] **PP-TH-03 Editing a theme while it is live** (TH-BG-04; EW8-OBS-057).
  Steps: with a themed song live, edit the theme's background and font and
  save; record whether the audience changes immediately, on Next, or only on
  a new Go Live; whether other songs on the theme change. Sela now: nothing
  reaches the audience until a re-cue; library songs show the edit on their
  next Preview; schedule items keep their snapshot. Re-run:
  `themes-windows.py` (step 6 re-cues the Evening Navy song so the edited
  theme itself is live; `themes-x11.py` does the same and passes on Xvfb).
- [ ] **PP-TH-04 Theme editor controls** (EW8-OBS-030, -032, -043;
  TH-BG-05). Steps: open a theme's editor (Edit Theme or the Layouts tab
  theme selector), record its window title, whether margins (Text › Layout)
  and Theme Elements show there, how Reset works, and the Save/Cancel
  wording. Sela now: the Song Editor in theme mode, title "Theme Editor -
  name", margins under Text, Copyright under Slide › Theme Elements, Reset
  Look button, OK/Apply/Cancel. Re-run: `themes-windows.py`.
- [ ] **PP-TH-05 Default song theme and a deleted theme** (EW8-OBS-019;
  TH-BG-06). Steps: Set As Default Song Theme on a theme and check songs
  without their own theme; delete a theme a song uses and record what the
  song shows and any message, both for the library song and for that song
  already in the schedule (and in a saved .ews). Sela now: the default
  applies to songs without a theme; a deleted theme falls back to the
  default with a Preview note, for schedule items too, and the substitute is
  never captured or saved (TH-BG-10). Re-run: `themes-windows.py`; GPUI
  `tests::themes::a_schedule_item_whose_song_theme_is_missing_is_noted_and_never_frozen`.
- [ ] **PP-TH-06 Contrast/aspect/missing-font warnings** (TH-BG-07). Steps:
  look for any EW warning when a theme uses an uninstalled font, a 4:3 image
  on a 16:9 output, or white text on a near-white background. Sela now: row
  and editor warnings (font, image, WCAG contrast < 3:1, aspect mismatch >
  2%); EW is believed to show none. Re-run: `themes-windows.py`.
- [x] **PP-TH-07 Windows themes and editor runs**. Rows 27 and 17 passed
  2026-10-29/30. Applying and editing a theme kept Live unchanged until
  re-cued. This does not exercise S01's named theme across a restart.
- [ ] **PP-TH-08 Song Editor Layouts tab theme selector and Master edit scope**
  (EW8-OBS-057; TH-BG-09; backlog M1-08a). Steps: open a themed song in the
  Song Editor › Layouts; record the "Theme - name" selector (which themes it
  lists, whether changing it changes the song's theme); edit the Master
  background and save; check whether another song on the same theme changes,
  whether the theme in Resources › Themes changes, and whether EW copies the
  theme. Sela now: no selector; the song master is a song-local layer above
  the theme and never edits a theme; theme-wide edits only through the
  Themes tab. Re-run: none yet (M1-08a planned).
- [ ] **PP-TH-09 Themes of each kind and Copy to Theme** (EW8-OBS-019, EW8-OBS-113;
  TH-BG-09; M1-08b, M1-08c). Steps: right-click an image in Media › Images › Copy to Theme ▸
  Song Theme, then Scripture Theme; record the new theme's name, background mode, text format,
  whether it is selected or set as default, and where it appears. Add a scripture of three
  slides to the Schedule, set a default scripture theme and look at the item, at a new
  scripture and at Live. Drop a picture on its second slide, another on the row, then a theme
  on the row and one on a slide; record each slide. Hide each element of the theme. Sela now
  (best guess): the theme has the name of the file, fills the output and is selected, not the
  default; an item that was shown before keeps its look; a file for all goes behind every
  slide; a theme for all replaces every look; the copyright element hides the reference and
  the translation. Re-run: `themes-x11.py`, `theme-kinds-x11.py`, `cargo test --bin sela tests::verse_looks`.
- [ ] **PP-TH-10 A theme deleted while its editor is open; a theme busy or
  deleted elsewhere** (TH-BG-11, TH-BG-12). Steps: in 8.0.49 open a theme's
  editor, delete that theme from Resources › Themes (if EW allows it while
  the editor is open), then press OK in the editor; record the message, its
  styling, and whether EW re-creates the theme, saves a copy, or discards the
  edits. Separately, with two EW instances or a remote profile on the same
  library, delete a theme in one and apply it to a song in the other; record
  the message. Sela now: the editor shows "This theme was deleted in the
  Themes tab · it was not saved · OK saves it as a new theme" as a failure
  and the next OK saves a new theme under a fresh id; Apply to Song says
  "“name” no longer exists · no song was restyled" and drops the theme; a
  theme load blocked by another connection retries after 2 s. Re-run: GPUI
  `tests::themes::a_theme_editor_save_never_resurrects_a_deleted_theme`,
  `apply_to_song_reports_a_theme_deleted_meanwhile_and_drops_it`,
  `a_theme_load_blocked_by_another_connection_is_retried`; `themes-windows.py`.
- [ ] **PP-TH-11 Copyright element placement** (TH-BG-08; EW8-OBS-032
  Theme Elements, EW8-OBS-063 copyright strip; wave completeness check
  2026-10-23). Steps: open a song theme's editor in 8.0.49, select its
  Copyright element (Slide › Theme Elements) and record whether it can be
  dragged, resized or aligned freely on the slide, which position, size,
  font and alignment controls it has and their defaults, and whether
  hiding it also hides the copyright on song slides that use the theme;
  then send a song with copyright text live and capture where the strip
  sits at 1920x1080. Sela now: only the bottom strip, shown or hidden per
  theme, in the theme's copyright format; no free placement (UNOBSERVED
  best guess). Re-run: `themes-windows.py`; GPUI `tests::themes`.

## Stream: stage-display

Design note: [stage-display.md](stage-display.md). Linux evidence (GPUI tests,
`stage-display-x11.py`) closes none of these.

- [ ] **PP-STG-01 Foldback Options pages** (EW8-OBS-054/056, EW8-OBS-STG-7).
  Steps: Edit › Options › Foldback; read every control on General, Song,
  Scripture and Alerts and Clocks (scroll each page); note the default of
  "Enable support for Foldback Output", whether the monitor list offers the
  Main Output monitor, and what happens with only two monitors. Cancel.
  Sela now: General only (enable, Automatic or a named monitor, Show clock,
  Show next slide); no free monitor means no stage. Re-run:
  `stage-display-windows.py`, GPUI `options_foldback_enables_routes_and_persists_the_stage`.
- [ ] **PP-STG-02 Foldback content and layout** (EW8-OBS-STG-1). Steps: enable
  Foldback on a third monitor, put song A (three sections) live, photograph
  or capture the foldback for slide 1, 2 and 3: what is current, what is
  "next" (whole next slide or its first line), labels, colours, font sizes,
  margins, and how long text is fitted. Sela now: header label + clock,
  current slide large white, "Next · name" and next slide in sky blue; the
  slides in the live slide's own face, the label, clock, "Next ·" label and
  message in bundled DejaVu Sans unless only the song face draws them
  (stand-ins for characters the chosen face lacks); also check which font
  EW's foldback uses for the slide and for its clock/labels (song font or
  the Foldback Default Font) with a CJK song and with a symbol/script song.
  Re-run: `stage-display-x11.py`, `stage-display-windows.py`, unit
  `a_glyph_the_face_lacks_never_costs_the_current_slide`,
  `chrome_stays_in_the_bundled_face_whatever_the_song_face`.
- [ ] **PP-STG-03 Next at the end of an item and of the schedule**
  (EW8-OBS-STG-2). Steps: schedule A then B; show A's last slide; then B's
  last slide; then a library song not in the schedule; also an arrangement
  with a repeated chorus. Sela now: "Next item · <title>", "End of
  schedule", next follows the arrangement order of the live snapshot.
  Re-run: GPUI `the_last_slide_points_at_the_next_schedule_item`,
  `arrangement_changes_and_repeated_choruses_keep_next_deterministic`.
- [ ] **PP-STG-04 Foldback clock** (EW8-OBS-STG-3). Steps: read the clock's
  format (12/24 h, seconds), position, whether it is time of day or a
  service timer, and the Alerts and Clocks settings that change it; change
  the PC clock's minute boundary and watch it update. For the service interval:
  its first format and corner, both times in one corner, the texts before, during
  and after a service with and without Allow Overrun, and with no service. Sela now
  (best guess): local time, first `HH:NN` at the top right; the service interval is
  off, first `hh:nn{ss}` at the top left; a taken corner swaps the two; the corner is
  blank during a service until its end is counted. No fonts, background colors or
  message alerts on the stage. Re-run: `stage-display-windows.py` (clock region
  inked), unit `the_service_interval_goes_from_one_start_to_its_end_and_to_the_next`.
- [ ] **PP-STG-05 Masks and the foldback** (EW8-OBS-STG-4; PP-MASK-05). Steps:
  with a slide live and Foldback on, press Black, Clear and Logo; capture the
  foldback each time. Sela now: masks never touch the stage. Re-run:
  `stage-display-windows.py` (extend with mask captures if EW differs).
- [ ] **PP-STG-06 Foldback lifecycle and menus** (EW8-OBS-STG-5). Steps:
  toggle Live › Show Live Output with Foldback enabled and watch the
  foldback; look for any foldback-only toggle in the menus and toolbar;
  close the foldback window or unplug its monitor during Live. Sela now:
  follows Live output (also when settings or the monitor list land after
  Live output came on); Live › Show Stage Output is inert while Live output
  is off, stops a running stage, and restarts a lost one in one activation;
  it touches only the stage. Re-run: `stage-display-windows.py` steps 1, 5,
  6; GPUI `a_lost_stage_never_touches_the_audience_and_restarts_alone`,
  `the_stage_never_starts_without_live_output`,
  `a_late_monitor_list_still_starts_the_stage`.
- [ ] **PP-STG-07 Stage-only messages** (EW8-OBS-STG-6; M3-04). Steps: in
  Alerts, check whether a message can target the foldback only and how it
  looks there; confirm the audience never shows it. Sela now: Live › Stage
  Message…, one line, private until Show on Stage. Re-run: GPUI
  `the_stage_message_is_private_until_ok_and_never_reaches_the_audience`,
  `stage-display-windows.py` step 4.
- [x] **PP-STG-08 Windows stage run**. Row 30 passed 2026-10-29/30 with
  three monitors. `stage-display-windows/summary.json` records the stage
  message, loss and restart, with zero next-slide or note pixels on the
  audience capture. See PP-STG-09 for the remaining physical checks.
- [ ] **PP-STG-09 Physical stage monitor** (M3-01/M3-02 hardware). Steps: a
  real stage/confidence monitor at performer distance (3–6 m): readability
  of current/next/clock/message; mixed DPI and refresh between audience and
  stage; unplug/replug the stage monitor during Live (the audience must not
  change); sleep/resume. Sela now: untested on hardware. Re-run:
  `stage-display-windows.py`, then a manual rehearsal.

## Stream: fuzz-audit

No EasyWorship behavior changed in this stream (data safety, audits and
notices only), so there is nothing to observe in EW 8.0.49. Windows runs:

- [ ] **PP-FUZZ-01 Fuzz suites and audit on Windows** (M5-02). Steps: on
  the Windows host, `cargo test --locked --lib fuzz::` (default seeds), then
  `PROPTEST_CASES=20000 cargo test --locked --lib fuzz::`, then
  `bash scripts/audit.sh` from Git Bash (needs network for the advisory
  database; on Windows the script builds cargo-deny 0.20.2 with
  `cargo install`). Sela now: all pass on Linux; the Windows-only branches of
  `media::ffmpeg::check_input` (UNC shares, `\\?\` and `\\.\` device paths)
  are exercised only on Windows, and the Windows-only unsafe Job Object code
  (docs/security.md U-01, U-04) compiles in the mingw cross check but has no
  test run: confirm a decode started by `scripts/media-backend-windows.py`
  leaves no `ffmpeg.exe` behind after Sela is killed from Task Manager.
  Re-run: the same commands.
- [ ] **PP-FUZZ-02 Notices in the installed program** (M5-07). Steps: when
  the Inno Setup installer exists, install it and confirm `LICENSE`,
  `THIRD-PARTY-NOTICES` and FFmpeg's own license files are in the install
  folder and readable; decide the FFmpeg source offer (docs/security.md,
  "Third-party notices"). Sela now: `THIRD-PARTY-NOTICES` is generated and
  checked (`scripts/third_party_notices.py --check`); the installer (M1-16)
  installs `LICENSE`, `LICENSE-GPUI-APACHE`, `THIRD-PARTY-NOTICES`,
  `SOURCE.txt` and `ffmpeg\{LICENSE.txt,GPL-3.0.txt,README-FFmpeg.txt}`,
  checked byte for byte in the installed folder by
  `scripts/installer-smoke.ps1`. Open: a reader opening them on a clean
  machine, the source offer decision. Re-run: `scripts/audit.sh`,
  `scripts/installer-smoke.ps1`.

## Stream: presentations

- [ ] **PP-PRES-01 EW's Presentations tab** (EW8-OBS-PRES-1). Steps: in EW
  8.0.49 open the Presentations tab, import a `.pptx`; record the control that
  starts it, whether it needs PowerPoint, what a slide shows, whether
  animations play, what happens to hidden slides, and how the deck reaches the
  Schedule and Live. Sela now (best guess): **Import…**, **Add to Schedule** and
  **Delete** in the tab footer; still pictures; hidden slides left out. Re-run:
  `presentation-windows.py`.
- [ ] **PP-PRES-02 Import on Windows** (M4-06). Row 35 passed 2026-11-07
  with a fixture deck, including a bright audience frame. The review, tiles
  and audience slide were inspected. Still try a deck with an embedded
  video, a 4:3 deck and one with a missing font. Compare each output
  against the import warnings and documented still-slide policy.
- [ ] **PP-PRES-03 A PowerPoint the operator has open** (M4-06). Steps: with a
  deck open and unsaved in PowerPoint, import another file; confirm the open
  deck and its window stay, and that Cancel leaves them alone. Sela now: the
  script never quits a PowerPoint it did not start, untested with a real
  session. Re-run: none.

## Stream: operator timing

- [x] **PP-TIME-01 Black button lags on a heavy item** (M0-08, M1-10, found
  and fixed 2026-11-07). `prep-windows.py` failed its 250 ms bound: Go Live on
  the heavy song, then Ctrl+B at once, lit the button at 281-313 ms, while the
  audience went black at 125-157 ms. Cause: a div per text line in every tile
  (`467fc81`), rebuilt on every frame. One text element per tile brings it to
  141-156 ms. Evidence: work-log record "M1-10 — Black indicator". Re-run:
  `prep-windows.py`.

## Stream: output handover

- [ ] **PP-OUT-01 Handover from a renderer left behind** (M1-10, M3-01). Steps:
  with a video slide live and sound on, kill the operator (Task Manager), start
  Sela, turn Live output on, watch the projector and listen. Repeat with
  stage enabled. Row 34 passed 2026-11-07 for audience process handover.
  Still verify window stacking, a possible desktop flash, stale audio and
  stage behavior. The handover assertion checks process lifetime only.

## Stream: diagnostics

- [ ] **PP-DIAG-01 Help › Troubleshooting Logs in EW** (EW8-OBS-053 names the
  row with its ▸). Steps: open the submenu in EW 8.0.49; record its items,
  what each one does and where any file goes. Sela now (best guess): the row
  keeps EW's name and ▸ and opens one dialog with the report preview. Re-run:
  `diagnostics-windows.py`.
- [ ] **PP-DIAG-02 Report and logs on Windows** (M5-05). Row 34 passed
  2026-11-07. Manual review of `report-run-1.txt` on 2026-12-25 found
  masked paths and no account name. Still inspect the actual dialog at
  100% and 125% DPI. The saved report cannot demonstrate layout.
- [ ] **PP-DIAG-03 The renderer survives the operator with a file as stderr**
  (M5-05, M0-04). Steps: Live output on with a song live, kill the operator,
  confirm the audience keeps the scene; fill the disk under `Logs\` and send a
  video cue that fails. Sela now: renderer output goes through
  `diagnostics::stderr_line`, which ignores failed writes; no native check.
  Re-run: `live-output-windows.py`.

## Windows script run order

### Recorded Windows results

Latest passing run per Sela script at the 2026-12-25 audit, from local
`.amp/in/artifacts/<run>/summary.json` and the dated
[work log](work-log.md#session-records). These span three builds. Row 22
observes EasyWorship separately and is excluded. Re-run affected rows after
changes. Attach the date, revision, result and evidence path here.

| Run | Build | Date | Latest passing rows |
| --- | --- | --- | --- |
| `winrun-1029` | `1cd16bd` | 2026-10-29/30 | 01, 03–12, 16–20, 24, 26, 27, 30 |
| `winrun-1107-final` | `1606275` | 2026-11-07 | 02, 13, 15, 20a, 23, 28, 29, 31–35 |
| `winrun-1107-tile` | `12f54c7` | 2026-11-07 | 14, 21, 25 |
| `winrun-1228` | `ca9f0a2` | 2026-12-28 | 04, 06, 10–14, 19, 24, 25, 27, 29, 30, 36 (10, 25 and 36 also on the commit after it) |

Row 21 failed on `1606275` before the tile fix. The last run repeated
rows 14 and 25 alongside it. A pass covers only the tested options.

### Running the scripts

Prerequisites for every run: Windows 11 with Python 3 on PATH, the repository
root as the working directory, `cargo build --locked` and `cargo build --locked
--examples` (debug `target\debug\sela.exe` plus `seed_library.exe`,
`edit_song.exe`, `output_spike.exe`), the owner's keyboard and mouse idle for
the whole run (the scripts verify the foreground before each input and fail on
a theft), no other Sela instance, and the three-monitor setup of the latest
records (DISPLAY5 primary operator, DISPLAY1 laptop panel as the audience,
DISPLAY6 spare) unless noted. Each script seeds its own library into a
temporary folder and uses a private profile. Run them one at a time, in this
order (smoke first, then shell, then live/schedule flows, then editor, then
timing):

| # | Script | Extra prerequisites |
| --- | --- | --- |
| 1 | `native-smoke-windows.py target\debug\sela.exe` | none (one monitor is enough) |
| 2 | `audience-smoke-windows.py` | a non-primary monitor |
| 3 | `output-spike-windows.py` | `output_spike.exe`; two monitors |
| 4 | `a11y-windows.py` | seed (`--second-song`); audience on the secondary |
| 5 | `chrome-windows.py` | seed; a monitor that fits a 1600x1000 client |
| 6 | `menu-bar-windows.py` | seed; secondary monitor |
| 7 | `options-windows.py` | seed; spare monitor (`--target`, default the non-primary that is not DISPLAY1) |
| 8 | `i18n-windows.py` | seed; audience as a window (`SELA_AUDIENCE_MONITOR=window` set by the script) |
| 9 | `layout-windows.py` | seed; spare monitor for run 5 |
| 10 | `navigation-windows.py` | seed; secondary monitor |
| 11 | `live-output-windows.py` | seed (`--formatted-song`, `--background-song`); unobstructed secondary monitor |
| 12 | `schedule-windows.py` | seed (`--second-song`); secondary monitor; native Save/Open dialogs |
| 13 | `schedule-remainder-windows.py` | seed (`--second-song`, `--extra-songs`); `edit_song.exe`; secondary monitor |
| 14 | `arrangement-windows.py` | seed (`--arranged-song`); secondary monitor |
| 15 | `operator-menu-windows.py` | seed (`--second-song`); native Open dialog |
| 16 | `preflight-windows.py` | seed (`--vanished-schedule`); secondary monitor |
| 17 | `song-editor-windows.py` | none beyond `sela.exe` |
| 18 | `song-metadata-windows.py` | seed (`--metadata-songs`, `--vanished-schedule`); secondary monitor |
| 19 | `search-windows.py` | seed (`--second-song`); for latency also `cargo build --release` and a 20k library from `cargo run --locked --release --example search_bench -- --keep PATH` (`--binary target\release\sela.exe --latency-library PATH`) |
| 20 | `resource-browser-windows.py` | seed (`--second-song`, `--extra-songs`); release binary and a 20k library for the scrolling timings |
| 20a | `songs-browser-windows.py` | seed (`--sort-songs`); audience on the secondary monitor |
| 21 | `prep-windows.py` | release binary (`--binary target\release\sela.exe`); seed (`--heavy-song`); audience on the laptop panel (`--monitor name:\\.\DISPLAY1`, the default) |
| 22 | `reference-w03-windows.py` | not a Sela check: EasyWorship 8.0.49 open and maximized with one song previewed from the Songs tab; observation only |
| 23 | `song-import-windows.py` | seed; secondary monitor; native folder dialog; the batch fixtures in `tests\fixtures\import\batch` |
| 24 | `scenario-s01-windows.py` | none seeded (fresh profile); secondary monitor; native Save dialog |
| 25 | `scenario-s02-windows.py` | seed (`--second-song`); secondary monitor |
| 26 | `autosave-windows.py` | seed (`--second-song`); secondary monitor; no other Sela instance (it starts a second one on purpose) |
| 27 | `themes-windows.py` | seed (`--themes`); secondary monitor; native Save dialog (themes stream, PP-TH-07) |
| 28 | `media-backend-windows.py` | `scripts\fetch-ffmpeg.ps1` first; optional `--gpl-dir` (a GPL FFmpeg bin folder); runs `cargo test --test media_decode` unless `--skip-cargo` (PP-MC-03) |
| 29 | `scripture-windows.py` | seed only (the script seeds); secondary monitor; first run installs the bundled KJV/WEB |
| 30 | `stage-display-windows.py` | seed; three monitors (primary plus two non-primary); optional `--stage \\.\DISPLAYn` |
| 31 | `ew-import-windows.py` | seed; native folder dialog; writes its own synthetic EasyWorship library to a temporary folder (never point it at a real one; PP-EWL-07) |
| 32 | `bundle-windows.py` | seed (`--portable-song`, built with `cargo build --locked --examples`); native Save and Open dialogs; no audience output (bundle-backup-restore, PP-BUN-08) |
| 33 | `video-windows.py` | `scripts\fetch-ffmpeg.ps1` first (it makes its clip with the pinned FFmpeg); seed (`--video-song`, done by the script); secondary monitor (PP-VP-12) |
| 34 | `diagnostics-windows.py` | seed; secondary monitor; native Save dialog; kills the operator on purpose (PP-DIAG-02) |
| 35 | `presentation-windows.py` | seed; secondary monitor; Microsoft PowerPoint installed and closed; native Open dialog (PP-PRES-02) |
| 36 | `go-live-order-windows.py` | seed (`--second-song`, `--heavy-song`); secondary monitor (RUN-W08 rules) |
| 37 | `assistant-windows.py` | seed; hidden desktop, no use of the screen (M6-01) |
| 38 | `slide-views-windows.py` | seed (`--song` picks it); hidden desktop, no use of the screen; run it alone (PP-VIEW-01) |
| 39 | `profiles-windows.py` | seed (`--background-song`, `--second-song`); secondary monitor; no other Sela instance (it starts a second one on purpose); denies writing on its own temporary folder for one step (M1-12b). NOT RUN yet |

Linux counterparts, where they exist, are named `scripts/<feature>-x11.py`
(see [e2e-linux.md](e2e-linux.md)); a Linux pass does not replace these runs.
