#!/usr/bin/env python3
"""Linux/X11 native check: the font menus of Options › Main Output (M1-16a, THO-1004).

Usage: python3 scripts/output-fonts-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

A song with copyright text goes to a 1920x1080 output. By pointer and keyboard:

1. Default Font: a color and an outline. Song Font: a smaller size by the keys.
   Show Verse/Chorus Label with a color and a size. Copyright Font: a color.
2. OK stores them, Preview has them, and the output keeps its slide.
3. Go Live shows all: the label in its color above the words in theirs, and the
   copyright strip in its color below them.
4. Song Font, Format: all letters as capitals, and a word typed in the list. The
   words on the output are wider in the same size, the label is as before.
5. A second start of Sela shows the same picture from what was stored.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

# Choices of the color lists, far apart.
COLORS = {"words": 41, "label": 37, "strip": 45}


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-output-fonts-")
    library = nx.seed_library(
        scratch / "library.sqlite", "--sort-songs", seed=session.args.seed
    )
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

    def capture(name: str) -> None:
        time.sleep(0.5)
        session.save(nx.capture_stable(window), name)

    def reach(aid: str) -> None:
        """Scrolls the page until the control is inside the window."""
        for _ in range(12):
            _, y = control(aid).center
            if 130 < y < height - 90:
                return
            nx.scroll(window, width // 2 + 100, height // 2, 2 if y > 130 else -2)
            time.sleep(0.3)
        raise nx.Failure(f"{aid} is not reached by scrolling")

    def press(aid: str) -> None:
        reach(aid)
        click(aid)

    def choose_color(field: str, what: str) -> tuple[int, int, int]:
        press(field)
        swatch = control(f"{field}-{COLORS[what]}")
        nx.click(window, *swatch.center)
        time.sleep(0.4)
        return tuple(bytes.fromhex(swatch.name.removeprefix("#")))

    def live() -> tuple[int, nx.Image]:
        click("song-1")
        click("live-output")
        found = app.audience(15)
        if not found:
            raise nx.Failure(f"no audience window: {app.log()}")
        _, screen = found
        time.sleep(1.5)
        nx.ensure_focus(window, "after Live output on")
        blank = nx.digest(screen)
        click("go-live")
        nx.wait_for_change(screen, blank, 8.0, "the song live")
        time.sleep(1.0)
        return screen, nx.capture_stable(screen)

    screen, plain = live()
    session.save(plain, "audience-before")
    before = plain.digest()

    nx.click(window, *control("song-1").center)
    nx.press(window, "alt+e")
    time.sleep(0.4)
    nx.press(window, "Up", "Return")
    time.sleep(0.6)
    press("options-default-font")
    colors = {"words": choose_color("font-color", "words")}
    capture("01-default-font")
    press("options-tab-outline")
    press("outline-style")
    capture("02-outline-list")
    click("outline-style-2")
    capture("03-outline")
    click("options-tab-song")
    capture("04-song-page")
    press("options-song-font")
    reach("font-size")
    nx.click(window, *control("font-size").center)
    nx.press(window, "Escape", *["Down"] * 7)
    capture("05-song-font")
    press("options-song-font")
    press("options-label-show")
    press("options-label-font")
    colors["label"] = choose_color("font-color", "label")
    press("font-size")
    click("font-size-4")
    capture("06-label-font")
    press("options-label-font")
    press("options-copyright-font")
    colors["strip"] = choose_color("font-color", "strip")
    capture("07-copyright-font")
    click("dialog-confirm")
    stored = nx.wait_until(
        lambda: (text := settings.read_text()).count("font_") >= 5 and text,
        10,
        "the stored fonts",
    )
    summary["stored"] = [line for line in stored.splitlines() if "font_" in line]
    capture("08-preview")
    if nx.digest(screen) != before:
        raise nx.Failure("Options changed the slide on the output")

    click("go-live")
    nx.wait_for_change(screen, before, 8.0, "the new fonts live")
    time.sleep(1.0)
    shown = nx.capture_stable(screen)
    session.save(shown, "audience-fonts")
    rows: dict[str, list[int]] = {what: [] for what in colors}
    for _, y, rgb in shown.samples(1):
        for what, color in colors.items():
            if rgb == color:
                rows[what].append(y)
    summary["rows"] = {
        what: (min(ys), max(ys), len(ys)) for what, ys in rows.items() if ys
    }
    if not all(rows.values()):
        raise nx.Failure(f"a color is missing on the output: {summary['rows']}")
    if not (
        max(rows["label"]) < min(rows["words"])
        and max(rows["words"]) < min(rows["strip"])
    ):
        raise nx.Failure(f"label, words and strip are mixed: {summary['rows']}")

    def box(image: nx.Image, what: str) -> tuple[int, int, int, int]:
        ink = [(x, y) for x, y, rgb in image.samples(1) if rgb == colors[what]]
        xs, ys = zip(*ink, strict=True)
        return min(xs), min(ys), max(xs), max(ys)

    nx.press(window, "alt+e")
    time.sleep(0.4)
    nx.press(window, "Up", "Return")
    time.sleep(0.6)
    click("options-tab-song")
    press("options-song-font")
    press("options-tab-format")
    press("capitals")
    capture("09-capitals")
    click("capitals-3")
    press("options-listed")
    reach("options-listed-words")
    nx.click(window, *control("options-listed-words").center)
    nx.press(window, "End")
    nx.type_text(window, ", Yesus")
    capture("10-listed-words")
    click("dialog-confirm")
    nx.wait_until(lambda: "Yesus" in settings.read_text(), 10, "the stored words")
    small = nx.digest(screen)
    click("go-live")
    nx.wait_for_change(screen, small, 8.0, "the capitals live")
    time.sleep(1.0)
    capitals = nx.capture_stable(screen)
    session.save(capitals, "audience-capitals")
    boxes = {what: (box(shown, what), box(capitals, what)) for what in colors}
    summary["boxes"] = boxes
    was, now = boxes["words"]
    if now[2] - now[0] <= (was[2] - was[0]) * 1.1:
        raise nx.Failure(f"the words are not in capitals: {boxes['words']}")
    if boxes["label"][0] != boxes["label"][1]:
        raise nx.Failure(f"the label changed with the words: {boxes['label']}")
    fonts = capitals.digest()
    nx.press(window, "ctrl+q")
    summary["exit"] = app.wait_exit()
    session.close_app(app)

    app, window = start("reopened")
    _, again = live()
    session.save(again, "audience-reopened")
    if again.digest() != fonts:
        raise nx.Failure("the second start shows another picture")
    nx.press(window, "ctrl+q")
    summary["reopened_exit"] = app.wait_exit()
    if (summary["exit"], summary["reopened_exit"]) != (0, 0):
        raise nx.Failure("the operator did not end well")
    return (
        "Default, Song, Label and Copyright Font and capitals reach the output with the next Go Live, "
        "the slide on it stays until then, and a second start shows the same"
    )


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")
    # A small output has no copyright strip.
    parser.set_defaults(kind="dual")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "output-fonts-x11", options=options))
