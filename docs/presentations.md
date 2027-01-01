# Presentations (M4-06, M4-01b)

A presentation is written in Sela's [Presentation Editor](#presentation-editor-m4-01b), put
together from pictures and videos ([media](media.md#playlists)), or imported from PowerPoint.

Sela imports a PowerPoint file as a set of still slides. It asks the PowerPoint
installed on the same computer to draw each slide as a PNG. Sela does not read
presentation contents itself, and PDF import is out of scope (Mission 2026-10).

## Fidelity

An imported presentation is **pictures of slides**. It is not PowerPoint running
on the audience output.

| In the file | What the audience sees |
| --- | --- |
| Text, shapes, pictures, charts, tables | As PowerPoint draws them, in the first state of the slide |
| Fonts | As PowerPoint draws them on this computer; a missing font is replaced by PowerPoint at import, and the picture keeps that result |
| Animations and builds | Not shown: everything appears at once |
| Slide transitions | Not shown |
| Video and audio on a slide | Not played: the slide shows the poster picture |
| Hidden slides | Left out |
| Macros | Never run |
| Links to other files | Not updated |

The import preview counts the slides with animations and with media, so the
operator knows before the service which slides lose something.

## What the import needs

- Windows with Microsoft PowerPoint installed. Without it the import says so
  and nothing else changes.
- `.pptx`, `.ppsx`, `.ppt` or `.pps`, up to 1 GiB and 500 slides, of which at
  most 128 show. A deck that shows more is refused; it is not cut short.

Once imported, a presentation needs PowerPoint no longer: the slides are images
in the profile, and they travel in bundles and backups as images do.

## In Sela

The Presentations tab lists the presentations of the library. **Import…** picks a file, and a
dialog runs in three steps: PowerPoint exports, the operator reviews the slide
count and what the stills lose, and Import copies the slides and saves. Cancel
works in every step. Up to the review, nothing has reached the profile.

Click a deck to preview it, double-click to go live, drag it to the Schedule or
use **Add to Schedule**. **Delete** works as it does for a song: schedules that
hold the deck keep their item. The placement and commands are best guesses of
EasyWorship's tab (EW8-OBS-PRES-1, PP-PRES-01).

### Storage

An imported presentation is a song in storage: one section per slide with empty lyrics
and an image background (`Aspect::Maintain`, so a 4:3 deck is not cropped), and
`songs.kind = 1` (schema 9). Schedules, Preview, Go Live, preflight, autosave
and bundles therefore need no code of their own. The Songs list, search, import
duplicates and `Repository::heads` leave presentations out. `kind` is a column
and not a `Song` field, because a schedule snapshot compares songs by content.

Slides are stored in `Resources/Images` as `sela-slide-<digest>-<number>.png`.
The digest comes from the slides' bytes, so importing the same deck again reuses
the files and two decks never collide. Media › Images leaves this prefix out.

Known limits:

- Deleting a deck leaves its pictures in the profile, since a schedule may still
  name them.
- A failed or canceled copy takes back the pictures it added. A failed save or
  a crash can leave some behind, and no command removes them yet. A later import
  of the same deck reuses them.
- A slide PNG over the 8 MiB image limit fails the import and names the slide.
- A schedule holding over 256 distinct slides has the rest reported as unchecked
  by preflight, and a standalone bundle refuses over 512 images.
- The stage display shows the title and slide label of an imported deck with an empty body:
  performers do not see the picture.
- Update items never offers an imported deck: until it is edited in Sela it has one revision.
- Quit waits while an import runs: finish it or press Cancel first.
- A 128-slide deck in Preview holds about 32 MiB of decoded tiles (336 x 188 RGBA
  each); no budget beyond the 128-tile cap applies to them yet (M2-05).

## Presentation Editor (M4-01b)

What EasyWorship documents is EW8-OBS-118; what Sela guessed is in PP-ED-10.

**New ▾ › New Presentation**, **File › New Presentation**, **New…** in the Presentations tab and
the menu of a row (right-click, `Shift+F10` or the Menu key) open it. It is the Song Editor (`song_library.rs`) in presentation mode
(`song_library/presentation_mode.rs`): the slide, Format, Text, Scripture, Shape, Media, undo and
closing are the same code. It has no arrangements, song properties, Library list or whole-song
selection.

Every slide is of a kind, chosen in **Theme ▾**:

| Kind | Boxes |
| --- | --- |
| Title | Title, subtitle |
| Title & Content | Title, content |
| Content Only | Content |
| Blank | None |
| Scripture | Scripture |

- A new presentation starts with a Title slide. **+** and `Ctrl+Enter` put a Title & Content slide
  after the one shown.
- The boxes are text boxes ([elements](song-library.md)) with a `Role`, so they move, turn and are
  styled as any other. Words has a cell for each of them, the title first and bold. What is typed on
  the slide is in Words and the other way round. The words of another text box are not in Words.
- An empty box says what it is for in the editor. The audience never sees that.
- A double-click, or Enter, on an empty Scripture box opens the Scripture list, and the verses go into the box.
- Another kind keeps the title as the title and the other words as the other words, in one undo
  step. Words without a place there stay on the slide as a text box. A box that was moved or styled
  keeps its place and look. The same kind again brings back a box that was deleted.
- A cut or copied title is the title again on a slide that has none, else a plain text box.
- `Ctrl+A` in Words selects the words of one box.
- A slide with words over a picture of its own follows a theme as a slide of a song does. One without
  words keeps its picture.
- A box holds 2048 bytes of words. A presentation with more in one is not saved, and the editor says so.

The Schedule keeps the revision it has. **Update items in Schedule**, in the menu of a presentation
and of a song, moves the items of both to the newest one after a review.

The slide's own `lyrics` stay empty. `Slide::said` and `Section::said` give the words of the boxes,
title first, to the stage display, tiles, Text view, rows of the Schedule, Schedule check, Update items and
the assistant. The Songs search does not find presentations.

A slide of an imported deck or of an older presentation has no kind and stays as it is until it is
given one in Theme ▾; its words then go into the content box, or a text box on a Blank slide. It is saved as before, so an older Sela still opens it
([storage](storage.md#elements-of-slides-schema-18-m4-01a)).

### Masters

The third tab holds the **Master** and one master for each kind (`element::Masters`,
`song_library/master_mode.rs`). They belong to this presentation. Each has its boxes with sample words
and is worked on as a slide is: background, look and place of the boxes, text boxes, shapes, pictures
and a video. **Edit Slide Layouts** in the Slide tab goes to the master of the slide shown.

- What a slide shows comes from the slide, else the master of its kind, else the Master, else the
  theme (`Song::laid_out`). What stands on a master is behind the boxes of its slides, and a theme's
  elements are behind that. A slide with Theme Elements off shows neither, and so does one that a theme
  was dropped on by itself. A slide without a kind that is only a picture stays that, also with a text
  box on it.
- The boxes themselves are on the slides. A change on a master is passed on when it is made
  (`Masters::reach`): the box of a slide takes a changed property where it still had the old value,
  so what was changed on a slide stays. One undo step takes all of it back. A drag, a run of arrow
  keys and a run of steps of one number count as one change, so a slide whose own value is only passed
  on the way keeps it. Between separate choices it does not: a slide with the value a master has at
  the time follows it from then on.
- A locked box, on a slide or on the master of a kind, stays as it is.
- A new look on the Master goes to the masters of all kinds, also where they had another. A new
  place goes only to boxes that stood in the same place. The title of the Master is that of all
  titles, its content that of all other words. The size of verses is only
  that of the Scripture master, so they keep filling their box.
- A new slide, and one that is given another kind, has the boxes as the master has them.
- A click on a master takes the smallest element there, because the boxes are in front of all else
  and mostly empty.
- An undo shows the master it changed. One that changed a slide only leaves the tab and shows the slide.
- A picture or video that is read after another master or slide is shown is not placed, and the editor
  says so.
- The boxes of a master cannot be deleted, and nothing is written in them. Slides are added and
  removed in Words and Slides only.
- A picture, video or theme dropped on a whole item of the Schedule also takes the place of the
  backgrounds of the masters. What stands on them stays, unless it came with a theme
  ([below](#themes)).

### Themes

**Theme ▾** has the theme in use with the kinds of slide at the left, and **More Themes** at the
right: the presentation themes of the library with a picture of their Master, Sela's own first, and
a search (`song_library/theme_list.rs`).

- A theme that is chosen is put into the presentation (`look::with_own_theme`), in one undo step. Its
  masters become those of the presentation and its background that of the Master. Every slide
  follows them: what its boxes and its background had of their own goes. Words, times, locked boxes
  and whatever else stands on a slide stay, and so does a slide that is only a picture.
- The presentation keeps the theme as it was. A later edit of the theme in the Themes tab does not
  reach it; choosing the theme again does. Its masters can be changed in the Masters tab without
  changing the theme.
- No other theme shows on such a presentation, neither the library's default nor one the item has.
  The line under Preview names the one in it.
- **Apply to Song**, **Apply to Item** and a theme that is dropped on the item take it out again, so
  the theme that was just chosen shows. Its masters go with it, **also what was changed on them since**;
  what the slides have of their own stays. Sela's own theme has nothing to take along: there
  everything that was put on the masters stays. Apply to Song stores a new revision for that, and the
  Schedule keeps the one it has until **Update items in Schedule**. **Item: Song Theme** neither takes
  a theme out nor brings back one that Apply to Item took out.
- In the Themes tab, an editor with words nobody stored comes forward first, and nothing is applied
  until they are stored or discarded (`song_library::ask_presentation_editors`). One without closes,
  since the presentation has another revision. The assistant does not ask: an editor that is open on a
  presentation whose theme it changes can no longer store its words.
- Whether the copyright shows is what the theme in the presentation says.
- A theme with so much on it that the boxes do not fit beside it is not put into a new presentation. It
  shows as the library's default then.
- The list stays as it was when it was opened.
- New Presentation and New Blank Presentation start with the default theme for presentations in them,
  also when that is Sela's own. An older presentation, and an imported deck, has none.
- A theme that is dropped on one slide is for that slide, title and content apart.
- Keys: `Down` and `Up` go through the kinds, `Right` goes to the themes, `Up` from their first row
  goes to the search field, Enter chooses.

### Slide timing and loops

**Animate** and **Presentation**, beside Format, open panes of their own
(`song_library/times_pane.rs`), also for songs and for items of the Schedule. How slides go on is in
[media](media.md#playlists), and a slide with words goes on as a picture does.

- Animate has Advance, Delay and **Loop Slide** for the slide shown, or for all slides of a song
  that are selected with `Ctrl+A`. **Use for All Slides** gives the others the same.
- On a master, the time goes to its slides where they had the same as the master, like the rest of
  its look. That of the Master goes to the masters of all kinds. A new slide has the time of its
  master, and one that is given another kind takes that of the other master if it had its own
  master's. A run of steps with the arrows is one undo step.
- A delay that is typed is for the slide it was typed for, also when another one is chosen before
  Enter. A step, a save, closing and any button take it too. What is no time is refused: Save
  and OK then do nothing, and the window stays open the first time.
- A slide with Loop Slide does not give way by itself. It keeps its Advance and Delay for when Loop
  Slide is turned off. Masters have no Loop Slide in the pane, since only one slide can loop.
- Presentation has **Loop Presentation**, for songs too.
- Slides shows the time of a slide at the end of its name.

Open in M4-01b: more than one theme in a presentation, as EW's list may allow, song and scripture
themes in More Themes, and a theme made from the masters of a presentation. The theme editor has no
Animate, and Animate no transition for a slide yet (M4-02a). Checks:
`element::kinds`, `element::masters`, `song_library::presentation_mode`,
`song_library::master_mode`, `song_library::theme_list`, `song_library::times_pane`, the last tests
of `src/tests/presentations.rs`, `scripts/presentation-editor-x11.py`,
`scripts/presentation-masters-x11.py`, `scripts/presentation-themes-x11.py` and
`scripts/presentation-timing-x11.py`.

## How the export runs

`src/import/powerpoint.rs` starts `powerpoint-export.ps1` in a child PowerShell
inside the same supervised Job Object as FFmpeg. Arguments go in `SELA_PPT_*`
variables, so no path passes through a command line, and the script sits in the
private staging folder. Each stdout line is one report (`deck`, `slide`, `done`,
`fail`).

A presentation is untrusted input, and PowerPoint is what parses it. The limits
are therefore these:

- Sela reads only the first four bytes itself, to tell a ZIP package from the
  OLE container of an encrypted file and from a renamed file.
- `AutomationSecurity` is forced to disable macros and `DisplayAlerts` is off.
- PowerPoint gets a private copy, read-only, with no window. Given the original
  path it would return a deck the operator already has open, and closing that
  would lose their unsaved edits.
- A `::sela-no-password::` suffix on the name makes a protected file fail. It
  would otherwise open a password prompt nobody could see. A protected `.pptx`
  is recognized before PowerPoint starts; a protected `.ppt` fails to open.
- The child is ended after 120 s without a report, or at once on Cancel.

### PowerPoint's own process

PowerPoint is a COM server, so it runs outside the Job Object. Three cases:

- The operator already has PowerPoint open: the export shares that process and
  never quits it.
- The export started PowerPoint: the script quits it. It leaves once its client
  process has ended.
- The export timed out or was canceled: PowerPoint may hang, so a process this
  run started is ended with `taskkill`, but only while it has no window. A deck
  the operator opened since joins the same process and gives it one.

Any other failure lets the script finish, since its cleanup is what quits
PowerPoint. A hang inside a PowerPoint the operator has open is not ended: their
unsaved work comes first.
