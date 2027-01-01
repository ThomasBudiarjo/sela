#!/usr/bin/env python3
"""Linux/X11 native check: themes of a presentation (M4-01b, THO-1006).

Usage: python3 scripts/presentation-themes-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

By keyboard and pointer, reading the pixels of the slide:

1. In the Themes tab a theme for presentations is made on its masters: blue with a
   star and an italic title on the Master, no fill on the master of titles.
2. A new presentation has Sela's own theme and is black. The Theme list finds the
   new one by its name, and the presentation has it: a blue slide with the star.
3. It is stored, and it goes live as the theme has it.
4. Apply to Song puts Sela's own theme in its place: Preview is black.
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
LOW = (960, 1040)


def light(pixel) -> bool:
    return min(pixel) > 200


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-presentation-themes-")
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

    def find_slide(image: nx.Image, left: int) -> None:
        """The slide is black, between the list and the pane."""
        middle = (left, 104, image.width - 290, image.height)
        box = image.box((0, 0, 0), tolerance=0, step=1, region=middle)
        slide["box"] = (box[0], box[1], box[2] - box[0] + 1)

    def sized() -> None:
        nx.activate(window)
        time.sleep(1.0)
        width, height = map(int, session.args.size.split("x"))
        nx.resize(window, width, height)
        time.sleep(0.5)

    # A theme for presentations is its masters.
    click("Themes")
    click("theme-kind-presentations")
    click("theme-new")
    window = app.new_window([operator], 15)
    sized()
    nx.press(window, "ctrl+a")
    nx.type_text(window, "Church")
    image = capture("01-theme-editor")
    for gone in ("editor-button-14", "editor-button-17"):
        if gone in app.controls(window):
            raise nx.Failure(f"a theme has no slides to show: {gone}")
    find_slide(image, 270)
    click("format-Fill")
    nx.press(window, "Down", "Return")
    image = capture("02-blue")
    if not band(image, LOW, BLUE):
        raise nx.Failure("the Master of the theme is not blue")
    click("editor-button-34")
    nx.type_text(window, "star" if session.args.language == "en" else "bintang")
    nx.press(window, "Return")
    drag((960, 540), STAR_AT)
    nx.click(window, *at(400, 150))
    click("format-TabText")
    click("format-Italic")
    capture("03-star")
    click("master-1")
    click("format-Fill")
    nx.press(window, "Down", "Return")
    image = capture("04-title-master")
    if band(image, LOW, BLUE) or not band(image, STAR_AT, STAR):
        raise nx.Failure("the master of titles is not black with the star")
    click("editor-button-15")
    nx.wait_until(lambda: window not in app.windows(), 10, "the theme editor closes")
    window = operator
    nx.activate(window)
    summary["theme_bytes"] = nx.wait_until(
        lambda: stored(library, "SELECT length(payload) FROM themes"), 10, "the theme"
    )
    nx.wait_until(
        lambda: nx.capture(window).count(
            BLUE, tolerance=6, step=2, region=row_box(control("theme-1"))
        ),
        30,
        "the picture of the theme",
    )
    capture("05-themes-tab")

    click("new-menu")
    click("new-presentation-menu")
    window = app.new_window([operator], 15)
    sized()
    nx.type_text(window, "Welcome")
    click("editor-button-7")
    nx.type_text(window, "Notices")
    nx.press(window, "Down")
    nx.type_text(window, "Choir at nine")
    click("editor-button-18")
    find_slide(capture("06-own-theme"), 0)
    click("editor-button-38")
    time.sleep(3)
    capture("07-theme-list")
    nx.press(window, "Right", "Up")
    nx.type_text(window, "chu")
    time.sleep(0.5)
    capture("08-found")
    nx.press(window, "Return")
    image = capture("09-church")
    if not band(image, LOW, BLUE) or not band(image, STAR_AT, STAR):
        raise nx.Failure("the slide does not have the theme")
    click("editor-button-38")
    time.sleep(1)
    capture("10-in-use")
    nx.press(window, "Escape")
    click("editor-button-17")
    time.sleep(4)
    capture("11-slides")
    nx.click(window, 80, 20)
    nx.type_text(window, "Sunday notices")
    nx.press(window, "ctrl+s")
    summary["masters_bytes"] = nx.wait_until(
        lambda: stored(library, MASTERS), 10, "the stored masters"
    )
    session.close_app(app)

    # The same presentation on the output of a new start.
    app = session.app(["--operator-library", library], name="operator", scratch=scratch)
    operator = window = app.window()
    nx.activate(window)
    time.sleep(1.0)
    click("Presentations")
    click("presentation-0")
    capture("12-tab")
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
    for name in ("title", "content"):
        nx.wait_for_change(screen, before, 5.0, name)
        image = session.save(nx.capture_stable(screen), f"audience-{name}")
        slide["box"] = (0, 0, image.width)
        shown[name] = [
            bool(band(image, *place)) for place in [(LOW, BLUE), (STAR_AT, STAR)]
        ]
        before = image.digest()
        nx.press(window, "Right")
    summary["blue_star"] = shown
    if shown != {"title": [False, True], "content": [True, True]}:
        raise nx.Failure(f"the output is not as the theme has it: {shown}")

    # Another theme for it, from the Themes tab.
    click("presentation-0")
    click("Themes")
    click("theme-kind-presentations")
    click("theme-0")
    click("theme-apply-song")
    nx.wait_until(
        lambda: stored(library, "SELECT max(head) FROM songs WHERE kind=1") == 2,
        10,
        "a revision without the theme",
    )
    capture("13-default-again")
    if stored(library, MASTERS):
        raise nx.Failure("the theme is still in the presentation")
    return (
        "a theme with masters was made, found in the Theme list, stored in a "
        "presentation, shown on the output, and replaced from the Themes tab"
    )


MASTERS = (
    "SELECT length(m.masters) FROM song_masters m JOIN songs s "
    "ON m.song=s.id AND m.revision=s.head WHERE s.kind=1"
)


def row_box(row) -> tuple[int, int, int, int]:
    x, y = row.center
    return (row.x, y - 27, x, y + 27)


def stored(library: Path, query: str) -> int:
    with nx.sqlite_ro(library) as db:
        row = db.execute(query).fetchone()
    return (row[0] or 0) if row else 0


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "presentation-themes-x11", options=options))
