#!/usr/bin/env python3
"""Linux/X11 native check: text boxes, shapes and pictures on a slide (M4-01a, THO-1005).

Usage: python3 scripts/elements-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

In the operator's Song Editor, by pointer and keyboard, reading the pixels of
the slide:

1. Shape, "star", Enter adds a blue star in the middle of the slide.
2. It is dragged, made larger by its corner and turned by its round handle;
   Ctrl+Z takes the turn back and Ctrl+Shift+Z turns it again.
3. The Format pane shows the element's Style, Text and Arrange tabs. In
   Arrange, Lock keeps the star where it is while it is dragged.
4. Text adds a box, and what is typed is on the slide. The box is dragged
   to the bottom.
5. A third slide has no words, only a copied star and a picture. Media lists
   the picture, Enter puts it in the middle, and it is dragged to the right.
6. Ctrl+S stores the elements for the first and the third slide only.

Then Sela starts again with the same library. Go Live shows the star and the box
on the audience where the editor had them, Clear takes them away with the
words, and Clear again brings them back. The slide without words goes live too.
Last, its picture's file is gone: Preview says so, and Go Live asks first.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

BLUE = (68, 114, 196)
GREEN = (20, 160, 60)


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-elements-")
    library = scratch / "library.sqlite"
    leaf = scratch / "Resources" / "Images" / "Leaf.png"
    leaf.parent.mkdir(parents=True)
    nx.solid_png(leaf, 320, 180, GREEN)
    (scratch / "settings.txt").write_text(
        f"sela-settings 1\nlanguage={session.args.language}\n"
    )
    app = session.app(["--operator-library", library], name="editor", scratch=scratch)
    operator = app.window()
    nx.activate(operator)
    time.sleep(1.0)
    nx.click(operator, *app.control("new-menu", operator).center)
    time.sleep(0.5)
    nx.click(operator, *app.control("new-song-menu", operator).center)
    window = app.new_window([operator], 15)
    nx.activate(window)
    time.sleep(1.0)
    width, height = map(int, session.args.size.split("x"))
    nx.resize(window, width, height)

    def capture(name: str) -> nx.Image:
        time.sleep(0.8)
        return session.save(nx.capture_stable(window), name)

    def control(aid: str):
        return nx.wait_until(lambda: app.controls(window).get(aid), 20, aid)

    def click(aid: str) -> None:
        x, y = control(aid).center
        # Below the footer in a small window: scroll its pane.
        bottom = nx.geometry(window).height - 70
        if window != operator and y > bottom:
            nx.scroll(window, x, bottom - 60, 10)
            time.sleep(0.4)
            x, y = control(aid).center
        nx.click(window, x, y)
        time.sleep(0.4)

    slide = {}

    def at(x: float, y: float) -> tuple[int, int]:
        """Where a pixel of the 1920x1080 canvas is in the window."""
        left, top, wide = slide["box"]
        return round(left + x * wide / 1920), round(top + y * wide / 1920)

    def find_slide(image: nx.Image) -> None:
        """The slide: the box of pure black in a window without any other."""
        box = image.box((0, 0, 0), tolerance=0, step=1)
        slide["box"] = (box[0], box[1], box[2] - box[0] + 1)

    def drag(start: tuple[float, float], end: tuple[float, float], turn: float = 0):
        x, y = at(*start)
        nx.drag(window, (x, round(y - turn)), at(*end))
        time.sleep(0.3)

    def ink(image: nx.Image, middle: tuple[float, float], color) -> int:
        """Samples of a color around a pixel of the canvas."""
        (left, top), (right, bottom) = (
            at(middle[0] - 150, middle[1] - 90),
            at(middle[0] + 150, middle[1] + 90),
        )
        return image.count(
            color, tolerance=6, step=1, region=(left, top, right, bottom)
        )

    def color_box(image: nx.Image, color) -> tuple[int, int, int, int]:
        left, top, wide = slide["box"]
        region = (left, top, left + wide, top + wide * 9 // 16)
        box = image.box(color, tolerance=6, step=1, region=region)
        if box is None:
            raise nx.Failure(f"nothing of {color} on the slide")
        return box

    def blue_box(image: nx.Image) -> tuple[int, int, int, int]:
        return color_box(image, BLUE)

    nx.type_text(window, "Verse 1")
    nx.press(window, "Return")
    nx.type_text(window, "Amazing grace")
    nx.press(window, "ctrl+Return")
    nx.type_text(window, "How sweet the sound")
    nx.press(window, "Up", "Up")
    click("editor-button-34")
    capture("01-shapes")
    nx.type_text(window, "star" if session.args.language == "en" else "bintang")
    capture("02-search")
    nx.press(window, "Return")
    image = capture("03-star")
    find_slide(image)
    if not ink(image, (960, 540), BLUE):
        raise nx.Failure("the star is not in the middle of the slide")
    drag((960, 540), (400, 400))
    image = capture("04-moved")
    if ink(image, (960, 540), BLUE) or not ink(image, (400, 400), BLUE):
        raise nx.Failure("the star did not follow the pointer")
    small = blue_box(image)
    drag((600, 600), (800, 900))
    image = capture("05-larger")
    large = blue_box(image)
    grown = (large[2] - large[0]) / (small[2] - small[0])
    summary["grown"] = round(grown, 2)
    if not 1.4 < grown < 1.6 or abs(large[0] - small[0]) > 2:
        raise nx.Failure(f"the star grew from {small} to {large}")
    drag((500, 200), (1200, 550), turn=24)
    turned = blue_box(capture("06-turned"))
    nx.press(window, "ctrl+z")
    if blue_box(capture("06-turn-undone")) != large or turned == large:
        raise nx.Failure(f"turning and undoing it: {large} {turned}")
    nx.press(window, "ctrl+shift+z")
    click("editor-button-18")
    capture("07-style")
    click("format-TabArrange")
    image = capture("08-arrange")
    find_slide(image)
    middle = (500, 550)
    if not ink(image, middle, BLUE):
        raise nx.Failure("the star is not where it was turned")
    before = blue_box(image)
    click("format-Lock")
    drag(middle, (1300, 550))
    after = blue_box(capture("08-locked"))
    # The handles that covered some of its points are gone.
    if any(abs(a - b) > 8 for a, b in zip(before, after)):
        raise nx.Failure("a locked star was moved")
    click("format-Unlock")
    click("format-TabText")
    capture("09-text")
    click("editor-button-33")
    nx.type_text(window, "Welcome home")
    capture("10-writing")
    nx.press(window, "Escape")
    drag((960, 540), (1300, 900))
    image = capture("11-written")
    light = lambda p: min(p) > 200
    if not ink(image, (1300, 900), light):
        raise nx.Failure("the typed words are not in the box")
    # The star again, alone on a new slide.
    nx.click(window, *at(*middle))
    nx.press(window, "ctrl+c")
    click("editor-button-7")
    nx.click(window, *at(200, 900))
    nx.press(window, "ctrl+v")
    image = capture("12-star-alone")
    if not ink(image, middle, BLUE) or ink(image, (1300, 900), light):
        raise nx.Failure("the copied star is not alone on the new slide")
    click("editor-button-35")
    control("media-images")
    capture("13-media")
    nx.press(window, "Return")
    image = capture("14-picture")
    # In its own size, in the middle, for a slide of 1920 pixels.
    box = color_box(image, GREEN)
    corners = (*at(800, 450), *at(1120, 630))
    if any(abs(a - b) > 3 for a, b in zip(box, corners)):
        raise nx.Failure(f"the picture is at {box}, not at {corners}")
    drag((960, 540), (1400, 300))
    click("format-TabMedia")
    image = capture("15-picture-moved")
    if not ink(image, (1400, 300), GREEN) or ink(image, (960, 640), GREEN):
        raise nx.Failure("the picture did not follow the pointer")
    nx.click(window, 80, 20)
    nx.type_text(window, "Star Song")
    nx.press(window, "ctrl+s")
    stored = nx.wait_until(lambda: stored_elements(library), 10, "the stored elements")
    summary["stored"] = [(position, len(data)) for position, data in stored]
    if [position for position, _ in stored] != [0, 2]:
        raise nx.Failure(f"elements stored for the slides {summary['stored']}")
    session.close_app(app)

    # The same song on the output of a new start.
    app = session.app(["--operator-library", library], name="operator", scratch=scratch)
    window = app.window()
    nx.activate(window)
    time.sleep(1.0)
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
    nx.wait_for_change(screen, blank, 5.0, "the slide live")
    image = session.save(nx.capture_stable(screen), "audience")
    session.save(window, "operator-live")
    slide["box"] = (0, 0, image.width)
    shown = {
        "star": ink(image, middle, BLUE),
        "text box": ink(image, (1300, 900), light),
        "words": ink(image, (960, 540), light),
    }
    summary["audience_samples"] = shown
    if not all(shown.values()):
        raise nx.Failure(f"missing on the output: {shown}")
    live = image.digest()
    click("mask-clear")
    nx.wait_for_change(screen, live, 5.0, "Clear")
    image = session.save(nx.capture_stable(screen), "audience-clear")
    if image.count(BLUE, tolerance=6) or image.ink_box() is not None:
        raise nx.Failure("Clear left something of the slide on the output")
    cleared = image.digest()
    click("mask-clear")
    nx.wait_for_change(screen, cleared, 5.0, "Clear off")
    if nx.capture_stable(screen).digest() != live:
        raise nx.Failure("the slide came back different after Clear")
    nx.double_click(window, *control("preview-slide-2").center)
    nx.wait_for_change(screen, live, 5.0, "the slide without words")
    image = session.save(nx.capture_stable(screen), "audience-star-alone")
    if not ink(image, middle, BLUE) or ink(image, (1300, 900), light):
        raise nx.Failure("the star of the slide without words is not on the output")
    if not ink(image, (1400, 300), GREEN):
        raise nx.Failure("the picture is not on the output")
    # Without the file, a new start knows nothing of it.
    session.close_app(app)
    leaf.unlink()
    app = session.app(["--operator-library", library], name="missing", scratch=scratch)
    window = app.window()
    nx.activate(window)
    time.sleep(1.0)
    click("song-0")
    click("live-output")
    found = app.audience(15)
    if not found:
        raise nx.Failure(f"no audience window: {app.log()}")
    _, screen = found
    time.sleep(1.5)
    nx.ensure_focus(window, "after Live output on")
    blank = nx.digest(screen)
    click("preview-slide-2")
    control("Preview-status")
    time.sleep(1.0)
    session.save(window, "operator-missing")
    click("go-live")
    control("dialog-confirm")
    session.save(window, "operator-asks")
    if nx.digest(screen) != blank:
        raise nx.Failure("the output changed before the answer")
    click("dialog-confirm")
    nx.wait_for_change(screen, blank, 5.0, "the slide without its picture")
    image = session.save(nx.capture_stable(screen), "audience-missing")
    session.save(window, "operator-without")
    if not ink(image, middle, BLUE) or image.count(GREEN, tolerance=6):
        raise nx.Failure("the rest of the slide is not on the output")
    return (
        "a star added, dragged, resized, turned, undone, locked; a text box typed "
        "and dragged; both stored, shown on the output "
        "and hidden by Clear; a slide of a star and a picture went live, "
        "and without the file only after a question"
    )


def stored_elements(library: Path) -> list[tuple[int, bytes]]:
    """The elements of the head revision's slides, by position."""
    with nx.sqlite_ro(library) as db:
        return db.execute(
            "SELECT e.position, e.elements FROM section_elements e JOIN songs s "
            "ON e.song=s.id AND e.revision=s.head ORDER BY e.position"
        ).fetchall()


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "elements-x11", options=options))
