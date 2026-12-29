#!/usr/bin/env python3
"""Linux/X11 native E2E for changing items of the Schedule (M1-09a;
docs/operator-shell.md "Items of the Schedule").

Usage: python3 scripts/schedule-items-x11.py [--display :123 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

A song is in the Schedule twice and another once. Checks, in order:

1. The first copy goes live; the audience's pixels are kept.
2. Edit Item… on it opens the Schedule Editor. Its words are changed and OK
   closes it: the audience still shows the same pixels until the item goes live
   again, and then others. The second copy, live after it, gives the pixels of
   step 1 again, and the library still has its two songs.
3. Edit Note… and Edit Title… by keyboard: the note makes its row taller, the
   audience shows neither.
4. Move Item Down, then Cut and Paste from the keyboard put the items in
   another order; Ctrl+C on a row clears the screen instead of copying.
5. The saved file has version 9, the title, the note and the changed words of
   that one item. Started again, Sela opens it with all of them, and the
   changed item gives the pixels of step 2.
6. With words typed in the item's editor, Ctrl+Q closes nothing: the editor asks
   about them. Discarded there, the next Ctrl+Q ends Sela.

X11 differences: software Vulkan (lavapipe) renders, and the file dialogs are
the GTK file chooser behind the portal. The order of the menu follows
EasyWorship's pictures; what Paste selects and where it puts the items are
best guesses (docs/reference-observations.md EW8-OBS-108).
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

NOTE, TITLE = "Band only, softly", "Opening song"


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    library = nx.seed_library(
        profile / "library.sqlite", "--second-song", seed=session.args.seed
    )
    songs = nx.catalog_song_ids(library)
    # Cuts, so a captured frame belongs to one slide. Small icons, because beside
    # a larger picture a note needs no higher row.
    (profile / "settings.txt").write_text(
        "sela-settings 1\nschedule_view=small\ntransition_slide=none,500,50,left-down,0,0,0\n"
        "transition_background=none,500,50,left-down,0,0,0\n"
    )

    def start(name: str) -> tuple[nx.App, int]:
        app = session.app([], name=name, scratch=scratch)
        window = app.window()
        nx.resize(window, 1280, 800)
        time.sleep(1.5)
        return app, window

    def control(aid: str, wid: int | None = None) -> nx.Control:
        return nx.wait_until(
            lambda: app.controls(wid or window).get(aid), 15, f"control {aid}"
        )

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    def menu(row: int, item: str) -> None:
        nx.right_click(window, *control(f"schedule-item-{row}").center)
        time.sleep(0.8)
        click(item)

    def rows() -> list[str]:
        found = app.controls(window)
        names = (found.get(f"schedule-item-{n}") for n in range(8))
        return [row.name for row in names if row]

    def expect(what: list[str], why: str) -> None:
        nx.wait_until(lambda: rows() == what, 10, f"{why}: {what}, not {rows()}")

    def live(row: int, screen: int) -> nx.Image:
        """The audience's picture of a row's first slide."""
        click(f"schedule-item-{row}")
        time.sleep(0.8)
        click("go-live")
        time.sleep(1.5)
        return nx.capture_stable(screen)

    # 1. The first copy as the library has it.
    app, window = start("first")
    click("song-0")
    click("add-to-schedule")
    click("add-to-schedule")
    click("song-1")
    click("add-to-schedule")
    control("schedule-item-2")
    original = rows()
    song, other = original[0], original[2]
    summary["items"] = original
    if original != [song, song, other] or song == other:
        raise nx.Failure(f"the Schedule has {original}")
    click("live-output")
    _, screen = app.audience(30)
    before = live(0, screen)
    if before.ink_box() is None:
        raise nx.Failure("the first item shows no words")
    session.save(before, "01-before")

    # 2. Its words, changed in this item only.
    known = app.all_windows()
    menu(0, "item-menu-edit")
    editor = app.new_window(known)
    heading = nx.wait_until(
        lambda: song in nx.window_name(editor) and nx.window_name(editor),
        10,
        "the editor's title",
    )
    summary["editor"] = heading
    if heading != f"Schedule Editor - {song}":
        raise nx.Failure(f"the editor is called {heading}")
    time.sleep(1)
    nx.activate(editor)
    # From the label of slide 1 into its words.
    nx.press(editor, "Down", "Home")
    nx.type_text(editor, "Changed here ")
    time.sleep(0.8)
    session.save(editor, "02-editor")
    nx.click(editor, *control("editor-button-15", editor).center)
    nx.wait_until(lambda: not nx.window_exists(editor), 15, "OK closes the editor")
    nx.activate(window)
    if nx.capture_stable(screen).digest() != before.digest():
        raise nx.Failure("the edit reached the audience before Go Live")
    changed = live(0, screen)
    session.save(changed, "03-changed")
    if changed.digest() == before.digest():
        raise nx.Failure("the audience shows the words from before the edit")
    if live(1, screen).digest() != before.digest():
        raise nx.Failure("the other copy of the song must keep its words")
    if nx.catalog_song_ids(library) != songs:
        raise nx.Failure("the edit must not appear among the library's songs")

    # 3. A note and a title, for the operator only.
    height = control("schedule-item-0").height
    menu(0, "item-menu-note")
    control("item-remarks-dialog")
    nx.type_text(window, NOTE)
    nx.press(window, "Return")
    nx.wait_until(
        lambda: control("schedule-item-0").height > height, 10, "a taller row"
    )
    nx.press(window, "shift+F10")
    time.sleep(0.6)
    click("item-menu-title")
    nx.type_text(window, TITLE)
    session.save(window, "04-dialog")
    nx.press(window, "Return")
    expect([TITLE, song, other], "the item under its own title")
    if live(0, screen).digest() != changed.digest():
        raise nx.Failure("a title or note of the item changed the audience")

    # 4. Another order: down by the menu, then cut and pasted at the end.
    menu(0, "item-menu-down")
    expect([song, TITLE, other], "Move Item Down")
    nx.press(window, "ctrl+x")
    expect([song, other], "Cut")
    click("schedule-item-1")
    nx.press(window, "ctrl+v")
    expect([song, other, TITLE], "Paste after the selected item")
    session.save(window, "05-pasted")
    click("schedule-item-0")
    nx.press(window, "ctrl+c")
    nx.wait_until(
        lambda: nx.capture(screen).ink_box() is None, 10, "Ctrl+C to clear the words"
    )
    nx.press(window, "ctrl+v")
    expect([song, TITLE, other, TITLE], "Ctrl+C copied nothing")
    nx.press(window, "ctrl+Delete")
    expect([song, other, TITLE], "Ctrl+Delete")

    # 5. The file, and Sela started again.
    nx.press(window, "ctrl+s")
    saved = scratch / "service.selaschedule"
    app.drive_file_dialog(saved)
    document = nx.wait_until(lambda: nx.read_schedule(saved), 10, "the schedule file")
    items = document["items"]
    summary["version"] = document["version"]
    marked = [(item.get("own_title"), item.get("note")) for item in items]
    edited = ["Changed here" in str(item) for item in items]
    if document["version"] != 9 or marked != [(None, None)] * 2 + [(TITLE, NOTE)]:
        raise nx.Failure(f"version {document['version']} with {marked}")
    if edited != [False, False, True]:
        raise nx.Failure(f"the changed words are in {edited}")
    nx.activate(window)
    time.sleep(1)
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)
    app, window = start("next")
    nx.press(window, "ctrl+o")
    app.drive_file_dialog(saved)
    nx.activate(window)
    expect([song, other, TITLE], "the reopened Schedule")
    app.leave_schedule_check(window)
    if control("schedule-item-2").height <= control("schedule-item-0").height:
        raise nx.Failure("the note is gone after a restart")
    click("live-output")
    _, screen = app.audience(30)
    if live(2, screen).digest() != changed.digest():
        raise nx.Failure("after a restart the item shows other words")
    session.save(window, "06-reopened")

    # 6. Words that only this Schedule can take hold Sela open.
    known = app.all_windows()
    menu(2, "item-menu-edit")
    editor = app.new_window(known)
    nx.wait_until(lambda: song in nx.window_name(editor), 10, "the editor's title")
    time.sleep(1)
    nx.activate(editor)
    nx.press(editor, "Down", "Home")
    nx.type_text(editor, "Not stored ")
    time.sleep(0.8)
    nx.activate(window)
    nx.press(window, "ctrl+q")
    discard = control("editor-button-10", editor)
    time.sleep(1)
    session.save(window, "07-held-back")
    session.save(editor, "08-question")
    nx.click(editor, *discard.center)
    nx.wait_until(lambda: not nx.window_exists(editor), 15, "the editor to close")
    if not nx.window_exists(window):
        raise nx.Failure("Ctrl+Q closed Sela over words that were not stored")
    nx.activate(window)
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the second run must exit cleanly")
    return "one item got its own words, title and note; its copy and the library kept theirs"


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "schedule-items"))
