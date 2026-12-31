#!/usr/bin/env python3
"""Linux/X11 native check: the Masters of a presentation (M4-01b, THO-1006).

Usage: python3 scripts/presentation-masters-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

A new presentation has a Title, a Title & Content and a Blank slide. In its
Masters tab, by keyboard and pointer, reading the pixels of the slide:

1. The Master gets a blue background and a star, and its title is italic.
2. The master of Title slides gets no fill, and its title is dragged up. Delete
   does not take the title away.
3. Ctrl+S stores the presentation with its masters.

Then Sela starts again with the same library and the presentation goes live. The
title slide is black with its title where the master has it, the others are
blue, and all of them have the star.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

BLUE = (0, 0, 255)
STAR = (68, 114, 196)
STAR_AT = (1650, 850)
TITLE = (960, 480)
RAISED = (960, 280)


def light(pixel) -> bool:
    return min(pixel) > 200


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-masters-")
    library = scratch / "library.sqlite"
    (scratch / "settings.txt").write_text(
        f"sela-settings 1\nlanguage={session.args.language}\n"
    )
    app = session.app(["--operator-library", library], name="editor", scratch=scratch)
    operator = window = app.window()
    nx.activate(operator)
    time.sleep(1.0)

    def capture(name: str) -> nx.Image:
        # A changed slide is drawn a second later.
        time.sleep(2.0)
        return session.save(nx.capture_stable(window), name)

    def control(aid: str):
        return nx.wait_until(lambda: app.controls(window).get(aid), 20, aid)

    def reach(aid: str) -> tuple[int, int]:
        """The middle of a control, scrolled into view in a small window."""
        for _ in range(30):
            x, y = control(aid).center
            top = 200 if aid.startswith("master-") else 110
            bottom = nx.geometry(window).height - 90
            if window == operator or aid.startswith("editor-") or top < y < bottom:
                break
            nx.scroll(window, x, bottom - 60, 1 if y >= bottom else -1)
            time.sleep(0.2)
        return x, y

    def click(aid: str) -> None:
        nx.click(window, *reach(aid))
        time.sleep(0.4)

    slide = {}

    def at(x: float, y: float) -> tuple[int, int]:
        """Where a pixel of the 1920x1080 canvas is in the window."""
        left, top, wide = slide["box"]
        return round(left + x * wide / 1920), round(top + y * wide / 1920)

    def band(image: nx.Image, middle: tuple[float, float], color) -> int:
        """Samples of a color around a pixel of the canvas."""
        left, top = at(middle[0] - 150, middle[1] - 70)
        right, bottom = at(middle[0] + 150, middle[1] + 70)
        region = (left, top, right, bottom)
        if callable(color):
            return image.count(color, step=1, region=region)
        return image.count(color, tolerance=6, step=1, region=region)

    def drag(start: tuple[float, float], end: tuple[float, float]) -> None:
        nx.drag(window, at(*start), at(*end))
        time.sleep(0.3)

    click("new-menu")
    click("new-presentation-menu")
    window = app.new_window([operator], 15)
    nx.activate(window)
    time.sleep(1.0)
    width, height = map(int, session.args.size.split("x"))
    nx.resize(window, width, height)
    nx.type_text(window, "Welcome")
    click("editor-button-7")
    nx.type_text(window, "Notices")
    nx.press(window, "Down")
    nx.type_text(window, "Choir at nine")
    click("editor-button-7")
    click("editor-button-38")
    nx.press(window, *["Up"] * 5, *["Down"] * 3, "Return")

    click("editor-button-39")
    image = capture("01-masters")
    # Between the list and the pane: both have black pictures too.
    middle = (270, 0, control("format-Fill").x - 8, image.height)
    box = image.box((0, 0, 0), tolerance=0, step=1, region=middle)
    slide["box"] = (box[0], box[1], box[2] - box[0] + 1)
    click("format-Fill")
    capture("02-fill")
    nx.press(window, "Down", "Return")
    image = capture("03-blue")
    if not band(image, (960, 1000), BLUE):
        raise nx.Failure("the Master is not blue")
    click("editor-button-34")
    nx.type_text(window, "star" if session.args.language == "en" else "bintang")
    nx.press(window, "Return")
    drag((960, 540), STAR_AT)
    image = capture("04-star")
    if not band(image, STAR_AT, STAR):
        raise nx.Failure("the star is not on the Master")
    nx.click(window, *at(400, 150))
    click("format-TabText")
    click("format-Italic")
    capture("05-title-of-the-master")

    click("master-1")
    image = capture("06-title-master")
    if not band(image, STAR_AT, STAR) or not band(image, (960, 1000), BLUE):
        raise nx.Failure("the master of titles does not follow the Master")
    click("format-Fill")
    nx.press(window, "Down", "Return")
    drag(TITLE, RAISED)
    nx.press(window, "Delete")
    capture("07-title-raised")
    # Without its handles, which reach far in a small window.
    nx.press(window, "Escape")
    image = capture("07-title-left")
    if not band(image, RAISED, light) or band(image, TITLE, light):
        raise nx.Failure("the title of the master did not follow the pointer")
    if band(image, (960, 1000), BLUE):
        raise nx.Failure("the master of titles is still blue")

    # The pictures in the list follow, one after another.
    row = reach("master-0")
    nx.wait_until(
        lambda: nx.capture(window).count(
            BLUE,
            tolerance=6,
            step=2,
            region=(row[0] - 90, row[1] - 60, row[0] + 90, row[1]),
        ),
        30,
        "a blue picture of the Master",
    )
    time.sleep(6)
    capture("08-pictures")
    click("editor-button-17")
    time.sleep(3)
    capture("09-slides")
    nx.press(window, "ctrl+s")
    nx.click(window, 80, 20)
    nx.type_text(window, "Sunday notices")
    nx.press(window, "ctrl+s")
    summary["masters_bytes"] = nx.wait_until(
        lambda: stored_masters(library), 10, "the stored masters"
    )
    session.close_app(app)

    # The same presentation on the output of a new start.
    app = session.app(["--operator-library", library], name="operator", scratch=scratch)
    operator = window = app.window()
    nx.activate(window)
    time.sleep(1.0)
    click("Presentations")
    click("presentation-0")
    capture("10-tab")
    click("live-output")
    found = app.audience(15)
    if not found:
        raise nx.Failure(f"no audience window: {app.log()}")
    _, screen = found
    time.sleep(1.5)
    nx.ensure_focus(window, "after Live output on")
    before = nx.digest(screen)
    click("go-live")
    shown = {}
    for name in ("title", "content", "blank"):
        nx.wait_for_change(screen, before, 5.0, name)
        image = session.save(nx.capture_stable(screen), f"audience-{name}")
        slide["box"] = (0, 0, image.width)
        places = [(RAISED, light), (TITLE, light), ((960, 1000), BLUE), (STAR_AT, STAR)]
        shown[name] = [bool(band(image, *place)) for place in places]
        before = image.digest()
        nx.press(window, "Right")
    summary["raised_title_middle_blue_star"] = shown
    capture("11-operator-live")
    if shown["title"] != [True, False, False, True]:
        raise nx.Failure(f"the title slide is wrong on the output: {shown}")
    if shown["content"][2:] != [True, True] or shown["blank"] != [
        False,
        False,
        True,
        True,
    ]:
        raise nx.Failure(f"a slide does not follow the Master: {shown}")
    return (
        "a background, a star and the place of a title set on masters were "
        "stored and are on the slides of the output"
    )


def stored_masters(library: Path) -> int:
    with nx.sqlite_ro(library) as db:
        row = db.execute(
            "SELECT length(m.masters) FROM song_masters m JOIN songs s "
            "ON m.song=s.id AND m.revision=s.head WHERE s.kind=1"
        ).fetchone()
    return row[0] if row else 0


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "presentation-masters-x11", options=options))
