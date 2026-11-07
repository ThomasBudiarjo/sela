# Presentations (M4-06)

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

The Presentations tab lists imported decks. **Import…** picks a file, and a
dialog runs in three steps: PowerPoint exports, the operator reviews the slide
count and what the stills lose, and Import copies the slides and saves. Cancel
works in every step. Up to the review, nothing has reached the profile.

Click a deck to preview it, double-click to go live, drag it to the Schedule or
use **Add to Schedule**. **Delete** works as it does for a song: schedules that
hold the deck keep their item. The placement and commands are best guesses of
EasyWorship's tab (EW8-OBS-PRES-1, PP-PRES-01).

### Storage

A presentation is a song in storage: one section per slide with empty lyrics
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
- The stage display shows the deck's title and slide label with an empty body:
  performers do not see the picture.
- Update items never offers a deck: a deck has one revision.
- Quit waits while an import runs: finish it or press Cancel first.
- A 128-slide deck in Preview holds about 32 MiB of decoded tiles (336 x 188 RGBA
  each); no budget beyond the 128-tile cap applies to them yet (M2-05).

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
