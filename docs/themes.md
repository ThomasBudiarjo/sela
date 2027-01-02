# Themes and background resolution (M1-08)

Status **implemented-unqualified**. Windows rows 17 and 27 passed.
EasyWorship observation of the Themes tab and screen-reader checks
remain open (see [parity pending](parity-pending.md#stream-themes)).

## What a theme is

`sela::theme::Theme` (framework-free, `src/theme.rs`):

| Field | Meaning | Reference |
| --- | --- | --- |
| `id`, `name` | 16-byte id (`ThemeId::BUILT_IN` is all zeros), name 1..128 bytes, no control characters | Sela |
| `format` | a full `SlideFormat` (font, size Auto/Fixed, color, B/I/U, H/V alignment, Outer outline, shadow) plus **margins** | EW8-OBS-028..030 |
| `background` | the theme's Master background (none/color/image with Maintain/Stretch/Zoom); `None` is black | EW8-OBS-037..043 |
| `elements` | text boxes, verses, shapes, pictures and one video that stand on every slide (M4-01a) | EW8-OBS-116 |
| `masters` | of a presentation theme: the Master and that of each kind of slide (M4-01b); `elements` and `format` are then what the Master says, but size, vertical place and margins in `format` stay the theme's own, for words that are in no box. The editor of such a theme keeps these three but does not show them, and Reset Look clears them | EW8-OBS-118 |
| `show_copyright` | Theme Elements › copyright: draw the copyright strip | EW8-OBS-032, EW8-OBS-063 |

The built-in theme (`Theme::built_in()`, shown as "Default (built-in)") has
no format, no background and shows the copyright, i.e. exactly Sela's look
before themes, so an untouched library renders byte-identically. Margins
(`SlideFormat.margins`, codec field 10) are 1080-reference points per side
(0..=400), scaled to the output height like outline and shadow; without them
the renderer keeps its fixed 32 px inset. Copyright *position* is not a theme
setting: only "bottom, shown or hidden" is observed (EW8-OBS-032, -063).

A theme also has a **kind**: song, scripture or presentation (`theme::Kind`, M1-08c,
EW8-OBS-113). The kind says where the Themes tab lists it and what it can be the default of;
any theme can be dropped on any item. Song themes keep their stored bytes (codec 1), so an
older Sela still reads them; the others are codec 2 with a byte for the kind. A theme of any
kind with elements is codec 3: the kind and `Elements::encode` at the end. A presentation theme
with masters is codec 4, which has those at the end and only size, vertical place and margins as its
format.

## Inheritance (explicit, field by field)

1. **Which theme**: a schedule item's theme snapshot; else, for a library
   song, the song's library theme (`song_themes`, by song id); else the
   library default song theme (`theme_default`, EW8-OBS-019 "Set As Default
   Song Theme"); else the built-in theme. A song naming a deleted theme uses
   the default and the Preview pane says so ("This song's theme is missing"),
   for a library song and for a schedule item alike. Until the library's
   themes have loaded, or when loading them failed, every item shows the
   default look with the note "Themes are not loaded" (TH-BG-10). A load
   that failed on a lock held by another connection (an editor window's
   write, another instance; `storage::Error::Locked`) or a full worker queue
   is retried after 2 s (`THEME_RETRY`, "Themes could not be loaded (Locked)
   · retrying"); other failures (a corrupt theme row) wait for the next
   library change (TH-BG-11).
2. **Text format**: each `SlideFormat` field of the slide wins; every unset
   field takes the theme's value (`SlideFormat::over`); unset in both keeps
   the built-in default. An explicit "off" on the slide (outline disabled)
   is never re-enabled by a theme. Between the theme and the built-in default are the fonts of
   Options › Main Output (M1-16a): for songs the Song Font, then the Default Font
   (`output_fonts::OutputFonts::dress`); for verses the Scripture font, then the Default Font.
   For presentations the Title, Subtitle or Content Font of each box, then how the Default Font looks
   (`OutputFonts::dress_presentation`; rules in [operator shell](operator-shell.md)). They are not part of a theme or a snapshot: they belong to the
   profile, so a schedule opened elsewhere has the fonts of that computer. `Item::fonts_stamp`
   loads Preview and the Schedule's slides again when they change; Live keeps what it has.
3. **Background**: slide's own → song master (M1-05h) → theme background →
   black (`theme::apply` fills the master from the theme only when the song
   has none). This keeps the M1-05h resolution and adds the theme step.
4. **Elements** (M4-01a): the theme's are on every slide, also on every slide of verses, behind
   the slide's own on each side of its words (`Elements::over`). A slide plays one video: its own
   rather than the theme's. A slide that is only a picture has none, and neither has one that says
   so (`Elements::alone`): Song Editor › Format › Slide › Theme Elements. The Song Editor does
   not show them, as it shows nothing of the theme (M1-08a); Preview does.
5. **Title and content of a presentation** (M4-01b): a box that is as the masters of the
   presentation have it looks and stands as the theme has that kind of box, on a slide of each
   kind (`Theme::masters`). A theme without masters, also one of songs, has its one look on all
   boxes. What a master of the theme has behind it is there too. A theme that is **in** the
   presentation is part of its masters, and then no other theme shows
   ([presentations](presentations.md#themes)).
6. **Copyright strip**: drawn when the song has copyright text **and** the
   theme shows the copyright element (`theme::copyright_strip`). In a presentation with a theme in
   it, that one says so.

`theme::apply(song, theme)` returns the song as it renders (never changing
the stored song); the operator projects slides from it, so fonts, image
preparation, preflight-style substitution and cues use the existing paths.

## Snapshots and Live

- **Library songs** follow the library: Apply to Song, a theme edit or a new
  default restyle the *Preview* of a library song on its next load (the
  preview reloads when its theme's whole-value stamp or its notes change, so
  a rename, or another theme of the same look, also updates the "Theme:"
  label and the In Preview badge). After Apply to Song, a previewed
  schedule item of a restyled song that has no snapshot (for example one
  whose song named a deleted theme) follows the new theme at once and
  captures it; items with a snapshot keep it. Apply to Song naming a theme
  deleted through another connection restyles nothing, says "“name” no
  longer exists · no song was restyled" and drops the theme from the list
  (`storage::Reply::ThemeGone`); a deleted song says "A selected song no
  longer exists".
- **Schedule items snapshot** their theme (`schedule::ItemTheme`): the first
  time an item is shown (or saved) it captures its song's library theme;
  Apply to Item stores an *explicit* snapshot. Later library edits never
  reach a snapshot; "Item: Song Theme" drops it so the item captures the
  library theme again. Only explicit snapshots make the schedule dirty.
  A substitute is never captured (`Operator::capturable_theme`): while the
  themes are not loaded (or failed to load), or while the song names a theme
  the library no longer has, the item shows the default look with its note
  and keeps no snapshot until the theme resolves or one is applied to it.
- **`.selaschedule` version 4** stores each item's snapshot (`theme`, hex
  of `Theme::encode`, and `theme_explicit`), so a file reopens with the same
  theme on another library; versions 1-3 open without snapshots. An item
  that has no trustworthy snapshot (see above) is saved without one and
  takes its library theme when the file is reopened. Version 5 (scripture
  integration) adds scripture items, and version 10 their looks, also those of
  single slides (`theme_verses`), and themes of other kinds (M1-08c). It is written
  only when there is one, since an older Sela would lose or refuse it. Image backgrounds in a
  snapshot are references (file name and SHA-256), not embedded images: on a
  machine without that image the item renders black with the usual missing
  image warning, so "same look" holds only where the images are present.
  A damaged snapshot makes the file corrupt (never silently restyled).
- **Live never changes on a theme action.** The Live pane keeps its own item
  copy; applying or editing a theme sends nothing; the new look reaches the
  audience only through Go Live (or Next/Previous of a re-cued item). The
  font-resolution key (`Projected`) includes the theme key, so a late font job
  for another look of the same revision never lands on the slides.

## Storage: schema 8

Behind the existing verified-backup migration (`.schema7-backup`, abort hook
`SELA_ABORT_MIGRATION_SCHEMA8`; developed as schema 7 and renumbered to 8 at
integration, since schema 7 is the songs-browser search index reshape):

```sql
CREATE TABLE themes(id BLOB PRIMARY KEY CHECK(length(id)=16), revision INTEGER NOT NULL CHECK(revision>0), payload BLOB NOT NULL CHECK(length(payload)<=1024));
CREATE TABLE song_themes(song BLOB PRIMARY KEY REFERENCES songs(id), theme BLOB NOT NULL CHECK(length(theme)=16));
CREATE TABLE theme_default(slot INTEGER PRIMARY KEY CHECK(slot=1), theme BLOB NOT NULL CHECK(length(theme)=16));
```

At most 256 themes (`Error::Budget` past it); a save bumps `revision`;
deleting the default theme returns to the built-in default; the built-in
theme is never stored but may be named by a song (`song_themes` row of
zeros) so a library default never overrides it. Applying a theme to a song
does not create a song revision (`song_themes` is keyed by song id), so
pinned schedule revisions and search are untouched. Applying a theme to
several songs is one transaction (`Repository::set_song_themes`): a song
deleted meanwhile, or a theme gone, leaves every song as it was and the
operator says "A selected song no longer exists"; one command takes at most
`MAX_SONG_THEME_BATCH` (10 000) songs and the operator refuses a larger
selection with its own message. Worker commands: `ThemedSong`, `ThemedSongs`
(schedule save), `Themes`, `SaveTheme` (insert or replace), `UpdateTheme`
(replace a theme that must still exist), `DeleteTheme`, `SetDefaultTheme`,
`SetSongTheme`.

## Rendering: margins on the wire

`PreparedCue` carries optional `Insets` (output pixels) set from the slide's
margins; `slides::lyrics_box` is the one box both the cue fit and the
audience raster use (the copyright strip keeps the fixed inset box's bottom,
and the lyrics end above it). The resource frame appends an optional trailing
block (tag 1 + four `u32`) after the copyright text; cues without margins are
byte-identical to before. A box that leaves no room is refused, never drawn
elsewhere.

**Schema 17** (M1-08c) gives `theme_default` a row for each kind (slots 1 to 3; the one
there was stays the default of songs). `SetDefaultTheme` takes the kind, and refuses a theme
of another one.

## Operator: Themes tab

`src/operator/resources/themes.rs`. Rows: the built-in theme first, then
library themes by name; each row has a 160x90 thumbnail (sample lyrics over
the theme background, rendered off the UI thread by the editor's audience
raster twin, one at a time, cached by theme stamp and output size; before
each render the cache is pruned to the listed themes at the current output
size and every dropped image is released with `cx.drop_image(image,
Some(window))`: the prune runs while the operator window renders, when GPUI
has leased that window out of `App` (`App::update_window_erased`), so
`drop_image(.., None)` would skip the one window whose sprite atlas holds the
thumbnails; the cache holds at most one thumbnail per row and the atlas
releases each dropped one) and badges (Default, In Preview) and warnings. The
accessible name of a row is "name · badges · warnings". Footer (one line,
stable positions): New Theme, Edit…, Duplicate, Delete (press twice:
Confirm Delete), Set as Default, Apply to Song (selected Songs rows or the
library preview), Apply to Item (selected schedule items), Item: Song Theme,
and a status line. The built-in theme cannot be edited or deleted. A double
click on a row tries the theme on what Preview shows (below); **Edit…** opens the editor.

### On an item or a slide (M1-09b, 2026-12-29)

Implemented-unqualified, on Linux only (EW8-OBS-109, best guesses in PP-MED-10). Code:
`src/look.rs` makes the changed song, `change_look` in `src/operator/playlist.rs` stores it.

| Dropped | On a row | On one slide in Preview |
| --- | --- | --- |
| A theme | The item follows it. What its slides had of their own goes, except their times and slides that are only a picture | Only that slide has its look and background, whatever the others follow |
| An image or a video | Behind all slides, except slides that are only a picture | Behind that slide |
| An image or a video with Ctrl | The last slide, also of each arrangement | The same |

- Beside the slides, Preview takes a drop as the row does. Items of images and videos take a
  file as a slide in every case (M4-02) and no theme. Verses: see below.
- The changed song is stored as a hidden one for that item, as Edit Item… does. The library
  song, other copies and Live stay as they are. When only the theme changes, nothing is
  stored and the item still follows its library song. A changed item is no longer found by
  Update Items; its copy names the theme its song had (`Repository::import_item`), so
  **Item: Song Theme** still leads back to that.
- What is dropped on an item is done in that order, also when a file takes longer to read than
  what follows it; other items do not wait for that file. A slide is remembered by its part of the song, so another arrangement chosen
  meanwhile changes nothing. Words that are stored for the item meanwhile get the change too;
  words still being typed in the Schedule Editor hold it back, and the editor comes forward.
- A Go Live right after a theme waits until Preview shows it. When the change is refused or
  cannot be stored, nothing goes live and the message says why. Go Live does not wait for a
  file that is still being read, nor for a theme that has to wait for such a file.
- A file behind words fills the output and repeats, unless its properties say otherwise. Its
  part and its volume belong to the file as an item and are not used.
- A slide of several pages is one slide.
- The elements of a theme come with it. On a row they are those of the item's theme. On one slide
  they are stored with that slide, marked as the theme's (`Element::themed`), so the next theme
  takes them away again and the slide's own stay. A theme that would make more than 32
  elements on that slide, or more than 32 KiB, is refused, and the message says so.
- A theme on the row also takes back a slide's choice to do without theme elements: that is part of
  its look, as its own background is.
- **Compose**: a double-click on a theme changes the item in Preview. On a library song it is
  only tried, in place of the look the song has of its own: Go Live and Add to Schedule use
  it, another selection ends it, and the library never has it (`ThemeState::composed`). The
  chosen slide stays.

### Kinds, verses and Copy to Theme (M1-08c, 2026-12-29)

Implemented-unqualified, on Linux only (EW8-OBS-113, best guesses in PP-TH-09).

- Beside the list are **Songs**, **Scriptures** and **Presentations**. New Theme, Duplicate and
  Set as Default work on the kind that is chosen.
- **Verses** have the default scripture theme: at once in the Scriptures tab, and in the
  Schedule from the moment Preview shows them, as songs have theirs. The item keeps that look
  when the default changes later.
- A theme or a file dropped on a scripture is for all its slides; on one slide it is for that
  slide (`ItemTheme::verses`, by the first verse on it). A theme for all replaces every look
  before it; a file for all goes behind every slide and leaves their text as it is. With Ctrl a
  file would be a slide, which verses do not take.
- A theme tried on verses of the Scriptures tab is only tried, as on a library song.
- Theme Elements › Copyright off hides the reference and the translation under verses.
- Verses are restyled in the Schedule and not in the library: `Operator::dress` gives an item
  its look, and `dress_verses` does so again on the next poll after anything it depends on
  changed. Slides are divided as before, whatever the size of the text.
- A new presentation starts with the default presentation theme in it. One that was made before
  has none in it and follows the default of the library. PowerPoint slides are pictures: no theme shows on them.
- **Copy to Song, Scripture or Presentation Theme** in the menu of a file makes a theme with
  that file behind the words, named after it. The Themes tab opens on it.

Warnings (`song_library::theme_preview`, also shown in the editor footer):

- font: a named family that is not installed ("Font “X” is not installed ·
  showing DejaVu Sans"); the operator Preview pane shows the same note for a
  themed or formatted slide whose face fell back;
- image: missing, changed, unreadable or too large (`Substitute`), rendered
  black as on the audience;
- elements: a font that is not installed, and a picture or a video that is missing or changed;
- contrast (not when elements are behind the text, which may stand on one): WCAG 2 contrast below 3:1 between the text color and the mean
  background luminance (image backgrounds included), unless an enabled outline
  of enough contrast separates the text;
- aspect: an image whose aspect differs from the output (connected output, or
  1920x1080) by more than 2%: Stretch distortion %, Maintain bars, Zoom crop %.

## Theme editor

The Song Editor in theme mode (`src/song_library/theme_mode.rs`): the draft
is a one-slide sample song carrying the theme's format and background, so the
Format pane's Text and Slide tabs, undo/redo, the unsaved-changes prompt and
the off-thread preview are reused unchanged. The title field is the theme
name; the Slide tab adds Theme Elements › Copyright; the Text tab adds margins
(EW keeps them under Text › Layout, which is still inert, M1-05k): four
fields with accessible names ("Left margin" … "Bottom margin", ids
`theme-margin-<side>-field`) and a "Use default" button reachable with Tab and
Enter/Space; the footer has Reset Look (one undo step back to the built-in
look) and the warnings. Song-only controls (New, Library, Inspector,
Arrangement, +/−, Edit Slide Layouts) are hidden. OK/Apply store the theme
and notify the operator, which reloads its themes: a new theme with
`Command::SaveTheme`, a library theme (opened by Edit…, or a new one after
its first save) with `Command::UpdateTheme`, so a theme deleted in the
Themes tab while its editor is open is not re-inserted (the editor says, as
a failure, "This theme was deleted in the Themes tab · it was not saved · OK
saves it as a new theme"). The edits stay; the next OK or Apply saves them
as a new theme under a fresh id, so songs that named the deleted theme are
not restyled by it (TH-BG-12). Cancel with
changes asks Yes/No/Cancel. **Text**, **Scripture**, **Shape** and **Media** put elements on the
theme as they do on a slide ([song-library.md](song-library.md#m4-01a--elements-of-a-slide));
Reset Look takes them away too. A theme for presentations is edited on its masters: its editor is
that of presentations with only the Masters tab, and Theme, Animate and Presentation are off. The
copyright is in the Slide tab there too. The sample lyrics can be edited to try long or short text and
are not saved. Window title: "Theme Editor - <name>".

## Divergences from EasyWorship and missing workflows

- **Song master vs. theme (EW8-OBS-057, TH-BG-09).** EW8-OBS-057 records an
  implementation rule for Sela: a Song Editor Master edit is a theme-level
  edit of the theme named by the Layouts tab's "Theme - name" selector, with
  copy-on-write to keep it song-local. This stream does **not** implement
  that rule: the song master (M1-05h) stays a song-local layer *above* the
  theme (slide → song master → theme → black), and theme-wide edits go only
  through the Themes tab editor. The rule is replaced, not dropped silently:
  it is tracked as M1-08a in the backlog and PP-TH-08 in parity pending.
- **Missing: the Layouts tab "Theme - name" selector (EW8-OBS-057).** The
  Song Editor cannot pick or show a song's theme; Apply to Song in the
  Themes tab is the only way. Tracked as M1-08a / PP-TH-08.
- **Missing: the default for Alternate Output, Import and Export Theme File…, Update Themes in
  Schedule, sizes and order of the list** (EW8-OBS-113). Copy to Theme is three rows and no
  submenu.

## GPUI patterns used

No new GPUI pattern: list rows with `track_focus`/`ActivateControl` and
AccessKit `role`/`aria_label`/`accessibility_id` as the image list
(zed `a846890`, `crates/gpui/src/elements/div.rs`), thumbnails as
`img(Arc<RenderImage>)` released with `cx.drop_image(image, Some(window))`
(`crates/gpui/src/elements/img.rs`; `App::drop_image` in
`crates/gpui/src/app.rs` visits only windows in `App.windows`, and
`update_window_erased` takes the rendering window out of it), off-thread work with
`cx.background_executor().spawn` (`crates/gpui/src/executor.rs`), all as the
song editor already does.

## Tests

- U: `theme::tests` (codec, inheritance order, copyright element, keys,
  resolution, WCAG contrast, aspect issues), `format::tests` (margins codec,
  `over`), `slides::tests` (margins box and cue insets; long/short text on
  1920x1080, 1280x720, 1024x768, 1920x1200 and 2560x1080 with Auto and Fixed
  themes), `schedule::tests` (captured vs explicit snapshots, dirty rules,
  duplicate, reopen), `schedule_file::tests` (v4 snapshots, v3 files,
  damaged snapshots), `transport::tests` (insets round trip and rejection),
  `audience::text::tests` (lyrics inside the margin box).
- Presentation themes: `song_library::theme_list` (the list, its keys, the default in a new
  presentation, the editor), `src/tests/presentations.rs` (Apply to Song, Apply to Item, the label
  under Preview) and `scripts/presentation-themes-x11.py`.
- I: `storage::tests` (schema 7→8 migration with verified backup, abort
  keeps schema 7, CRUD, default, song themes, bounds, corruption).
- I: `storage::tests::song_themes_apply_to_every_song_or_to_none`,
  `a_theme_update_never_resurrects_a_deleted_theme`,
  `apply_to_song_tells_a_deleted_theme_from_a_deleted_song`.
- GPUI: `tests::themes` (16 tests: tab rows/thumbnails/warnings/default;
  apply to song restyles Preview while Live waits for Go Live; a theme edit
  while live reaches Live only when re-cued; item snapshots and schedule
  files; editor preview/undo/reset/cancel/OK; missing font and missing theme
  notes; a schedule item whose song theme is missing is noted and never
  frozen or saved; a failed theme load is noted and captures nothing; Apply
  to Song with a song deleted meanwhile changes nothing; another theme of
  the same look relabels Preview; thumbnails keep one per row at the current
  output size, and the operator window's sprite atlas releases the dropped
  ones; an editor save never resurrects a deleted theme, is shown as a
  failure and the next OK saves the edits as a new theme; Apply to Song
  reaches a previewed schedule item without a snapshot; Apply to Song with a
  theme deleted meanwhile names the theme and drops it; a theme load blocked
  by another connection is retried; margin fields are named and Use default
  works from the keyboard).
- R: none. Long/short text and landscape sizes are covered by raster/fit
  unit tests only. Golden images and physical qualification remain open.
- N: `scripts/themes-x11.py` (PASS on Xvfb; step 6 puts Evening Navy itself
  on the audience before editing that theme), `scripts/themes-windows.py`
  (PASS, row 27, PP-TH-07).
