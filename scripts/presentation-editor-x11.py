#!/usr/bin/env python3
"""Linux/X11 native check: the Presentation Editor (M4-01b, THO-1006).

Usage: python3 scripts/presentation-editor-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

New, New Presentation opens an editor with a Title slide. By keyboard and
pointer, reading the pixels of the slide:

1. The title and the subtitle are typed in Words and are on the slide.
2. + adds a Title & Content slide after it, with a title and content.
3. Another slide becomes Blank and a last one Scripture from the Theme list.
   A double click on its box opens the Scripture list, and John 3:16 of the
   bundled KJV goes into the box.
4. Slides shows all of them.
5. Ctrl+S stores a presentation of four slides, each with its kind.

Then Sela starts again with the same library. The Presentations tab lists it,
Go Live shows its title and its subtitle where the editor had them, the next
slide its content, the blank slide nothing, and the last one the verse. The
menu of its row opens it again with Edit Presentation….
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

TITLE = (960, 480)
SUBTITLE = (960, 630)
CONTENT = (960, 330)


def light(pixel) -> bool:
    return min(pixel) > 200


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-presentation-")
    library = scratch / "library.sqlite"
    (scratch / "settings.txt").write_text(
        f"sela-settings 1\nlanguage={session.args.language}\n"
    )
    app = session.app(["--operator-library", library], name="editor", scratch=scratch)
    operator = window = app.window()
    nx.activate(operator)
    time.sleep(1.0)

    def capture(name: str) -> nx.Image:
        time.sleep(0.8)
        return session.save(nx.capture_stable(window), name)

    def control(aid: str):
        return nx.wait_until(lambda: app.controls(window).get(aid), 20, aid)

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    slide = {}

    def at(x: float, y: float) -> tuple[int, int]:
        """Where a pixel of the 1920x1080 canvas is in the window."""
        left, top, wide = slide["box"]
        return round(left + x * wide / 1920), round(top + y * wide / 1920)

    def ink(image: nx.Image, middle: tuple[float, float]) -> int:
        """Light samples in a band of the slide."""
        left, top = at(middle[0] - 700, middle[1] - 70)
        right, bottom = at(middle[0] + 700, middle[1] + 70)
        return image.count(light, step=1, region=(left, top, right, bottom))

    def wait_for_words(*places: tuple[float, float]) -> None:
        """The picture of the slide comes a second after the last key."""
        try:
            nx.wait_until(
                lambda: all(ink(nx.capture(window), place) for place in places), 10, ""
            )
        except nx.Failure:
            pass  # The check below says what is missing.

    def pick(row: int) -> None:
        """A row of the Theme list, from its first one."""
        click("editor-button-38")
        nx.press(window, *["Up"] * 5, *["Down"] * row, "Return")
        time.sleep(0.5)

    click("new-menu")
    capture("00-new-menu")
    click("new-presentation-menu")
    window = app.new_window([operator], 15)
    nx.activate(window)
    time.sleep(1.0)
    width, height = map(int, session.args.size.split("x"))
    nx.resize(window, width, height)
    image = capture("01-title-slide")
    box = image.box((0, 0, 0), tolerance=0, step=1)
    slide["box"] = (box[0], box[1], box[2] - box[0] + 1)

    nx.type_text(window, "Welcome")
    nx.press(window, "Down")
    nx.type_text(window, "Sunday service")
    wait_for_words(TITLE, SUBTITLE)
    image = capture("02-title-written")
    if not ink(image, TITLE) or not ink(image, SUBTITLE):
        raise nx.Failure("the title and the subtitle are not on the slide")
    click("editor-button-7")
    nx.type_text(window, "Notices")
    nx.press(window, "Down")
    nx.type_text(window, "Choir at nine")
    nx.press(window, "Return")
    nx.type_text(window, "Lunch at noon")
    wait_for_words((960, 150), CONTENT)
    image = capture("03-content")
    if not ink(image, (960, 150)) or not ink(image, CONTENT):
        raise nx.Failure("the title and the content are not on the second slide")
    if ink(image, (960, 620)):
        raise nx.Failure("the content is also below its two lines")

    click("editor-button-7")
    click("editor-button-38")
    capture("04-kinds")
    nx.press(window, "Escape")
    pick(3)
    capture("05-blank")
    click("editor-button-7")
    pick(4)
    capture("06-scripture")
    nx.double_click(window, *at(960, 540))
    control("verse-search")
    nx.type_text(window, "John 3:16")
    nx.press(window, "Return")
    nx.wait_until(lambda: ink(nx.capture(window), (960, 540)), 20, "John 3:16")
    capture("07-verse")

    click("editor-button-17")
    capture("08-slides")
    nx.press(window, "ctrl+s")
    nx.click(window, 80, 20)
    nx.type_text(window, "Sunday notices")
    nx.press(window, "ctrl+s")
    stored = nx.wait_until(lambda: stored_kinds(library), 10, "the stored slides")
    summary["kinds"] = stored
    if stored != [1, 2, 4, 5]:
        raise nx.Failure(f"the stored kinds are {stored}")
    session.close_app(app)

    # The same presentation on the output of a new start.
    app = session.app(["--operator-library", library], name="operator", scratch=scratch)
    operator = window = app.window()
    nx.activate(window)
    time.sleep(1.0)
    click("Presentations")
    click("presentation-0")
    capture("09-tab")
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
    for name in ("title", "content", "blank", "verse"):
        nx.wait_for_change(screen, before, 5.0, name)
        image = session.save(nx.capture_stable(screen), f"audience-{name}")
        slide["box"] = (0, 0, image.width)
        shown[name] = [ink(image, place) for place in (TITLE, SUBTITLE, CONTENT)]
        before = image.digest()
        nx.press(window, "Right")
    summary["audience_samples"] = shown
    capture("10-operator-live")
    if not all(shown["title"][:2]) or not shown["content"][2]:
        raise nx.Failure(f"words missing on the output: {shown}")
    if any(shown["blank"]) or not any(shown["verse"]):
        raise nx.Failure(f"the blank slide or the verse is wrong: {shown}")

    nx.right_click(window, *control("presentation-0").center)
    time.sleep(0.5)
    capture("11-row-menu")
    click("presentation-menu-edit")
    window = app.new_window([operator, screen], 15)
    nx.activate(window)
    capture("12-edit-again")
    if "Sunday notices" not in nx.window_name(window):
        raise nx.Failure(f"Edit opened {nx.window_name(window)!r}")
    return (
        "a presentation of a Title, a Title & Content, a Blank and a Scripture "
        "slide was written, stored, shown on the output and opened again"
    )


def stored_kinds(library: Path) -> list[int]:
    """The kind of each slide of the presentation's head revision."""
    with nx.sqlite_ro(library) as db:
        rows = db.execute(
            "SELECT e.elements FROM section_elements e JOIN songs s "
            "ON e.song=s.id AND e.revision=s.head WHERE s.kind=1 ORDER BY e.position"
        ).fetchall()
    # Codec, count, behind, alone, kind.
    return [data[4] for (data,) in rows if data[0] == 3]


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "presentation-editor-x11", options=options))
