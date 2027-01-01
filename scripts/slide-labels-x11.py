#!/usr/bin/env python3
"""Linux/X11 native check: Options › Slide Labels (M1-16a, THO-1004).

Usage: python3 scripts/slide-labels-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

A song with a verse and a chorus. By pointer and keyboard:

1. The row CHORUS gets a color and the key F, and a label Reff is added.
2. OK stores them, and the chorus has its color in the text view of Live.
3. V, 1 and Enter, and F and Enter change the slide on the output. C and Enter,
   the key before, does not.
4. A second start of Sela has the color and the key from what was stored, and
   so does the Song Editor.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-slide-labels-")
    library = nx.seed_library(scratch / "library.sqlite", seed=session.args.seed)
    settings = scratch / "settings.txt"
    settings.write_text(f"sela-settings 1\nlanguage={session.args.language}\n")
    width, height = map(int, session.args.size.split("x"))

    def start(name: str):
        app = session.app(["--operator-library", library], name=name, scratch=scratch)
        window = app.window()
        nx.activate(window)
        nx.resize(window, width, height)
        time.sleep(1.0)
        return app, window

    app, window = start("operator")

    def control(aid: str):
        return nx.wait_until(lambda: app.controls(window).get(aid), 20, aid)

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    def capture(name: str) -> nx.Image:
        time.sleep(0.5)
        image = nx.capture_stable(window)
        session.save(image, name)
        return image

    def live() -> int:
        click("song-0")
        click("live-output")
        found = app.audience(15)
        if not found:
            raise nx.Failure(f"no audience window: {app.log()}")
        _, screen = found
        time.sleep(1.5)
        nx.ensure_focus(window, "after Live output on")
        blank = nx.digest(screen)
        click("go-live")
        nx.wait_for_change(screen, blank, 8.0, "the verse live")
        time.sleep(1.0)
        return screen

    def jumps(screen: int) -> None:
        """Between the verse, which is live, and the chorus."""
        verse = nx.capture_stable(screen).digest()
        nx.press(window, "c", "Return")
        time.sleep(1.5)
        if nx.digest(screen) != verse:
            raise nx.Failure("the key that the chorus no longer has changed the slide")
        nx.press(window, "f", "Return")
        nx.wait_for_change(screen, verse, 8.0, "F and Enter")
        time.sleep(1.0)
        chorus = nx.capture_stable(screen)
        session.save(chorus, "audience-chorus")
        nx.press(window, "v", "1", "Return")
        nx.wait_for_change(screen, chorus.digest(), 8.0, "V, 1 and Enter")
        time.sleep(1.0)
        if nx.capture_stable(screen).digest() != verse:
            raise nx.Failure("V, 1 and Enter did not return to the verse")

    # 1. The table.
    nx.click(window, *control("song-0").center)
    nx.press(window, "alt+e")
    time.sleep(0.4)
    nx.press(window, "Up", "Return")
    time.sleep(0.6)
    click("options-section-slide-labels")
    capture("01-table")
    click("label-fill-row-1")
    capture("02-colors")
    swatch = control("label-fill-29")
    color = tuple(bytes.fromhex(swatch.name.removeprefix("#")))
    nx.click(window, *swatch.center)
    time.sleep(0.4)
    click("label-key-row-1")
    capture("03-keys")
    click("label-key-6")
    click("label-add")
    nx.type_text(window, "Reff")
    # To its color, by the keys.
    nx.press(window, "Tab", "Down", "Down")
    capture("04-added")
    click("dialog-confirm")
    stored = nx.wait_until(
        lambda: "Reff" in (text := settings.read_text()) and text, 10, "the labels"
    )
    rows = [line for line in stored.splitlines() if line.startswith("label=")]
    summary["stored"] = rows
    if f"label=f,{bytes(color).hex()},-,CHORUS" not in rows or len(rows) != 17:
        raise nx.Failure(f"stored: {rows}")

    def colored(name: str) -> None:
        """The chorus has its color in the list of Live."""
        if "live-view-text" in app.controls(window):
            click("live-view-text")
        found = capture(name).count(lambda rgb: rgb == color, step=1)
        summary[name] = found
        if found < 500:
            raise nx.Failure(f"{found} pixels in the color of the chorus")

    # 2. and 3.
    screen = live()
    colored("05-text-view")
    jumps(screen)
    nx.press(window, "ctrl+q")
    summary["exit"] = app.wait_exit()
    session.close_app(app)

    # 4.
    app, window = start("reopened")
    screen = live()
    colored("06-reopened")
    jumps(screen)
    known = app.windows()
    nx.right_click(window, *control("song-0").center)
    time.sleep(0.5)
    click("song-menu-edit")
    editor = nx.wait_until(
        lambda: next((w for w in app.windows() if w not in known), None), 15, "editor"
    )
    time.sleep(1.5)
    shown = nx.capture_stable(editor)
    session.save(shown, "07-editor")
    summary["editor"] = shown.count(lambda rgb: rgb == color, step=1)
    if summary["editor"] < 500:
        raise nx.Failure("the chorus has not its color in the Song Editor")
    nx.wm_close(editor)
    nx.wait_until(lambda: editor not in app.windows(), 10, "the editor closes")
    nx.activate(window)
    nx.press(window, "ctrl+q")
    summary["reopened_exit"] = app.wait_exit()
    if (summary["exit"], summary["reopened_exit"]) != (0, 0):
        raise nx.Failure("the operator did not end well")
    return (
        "a label takes the color and the key of Options, at once and after a second "
        "start; its key jumps on the output and the one before does not"
    )


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "slide-labels-x11", options=options))
