#!/usr/bin/env python3
"""Linux/X11 native check: the fonts of presentations in Options (M1-16a, THO-1004).

Usage: python3 scripts/presentation-fonts-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

By pointer and keyboard, with a 1920x1080 output:

1. A presentation is made: a title with a subtitle, and a title with a long line.
   It goes live in Sela's own look.
2. Options › Main Output › Presentations: Title Font in a color and in capitals,
   Subtitle Font in a color, Content Font in a color with Word wrap, an opacity and
   a sharp outline on the edge of the letters. OK leaves the output as it is.
3. Go Live shows the title and the subtitle in their colors, the title wider than
   it was. On the next slide the long line is on several lines, the background is
   seen through its letters and not through their outline.
4. A second start of Sela shows the same picture from what was stored.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

# Choices of the color lists, far apart.
COLORS = {"title": 41, "subtitle": 37, "content": 45, "outline": 41}


def light(pixel) -> bool:
    return min(pixel) > 200


def half(value: int) -> int:
    """Half of its light, as over black."""
    linear = value / 255
    linear = linear / 12.92 if linear <= 0.04045 else ((linear + 0.055) / 1.055) ** 2.4
    linear /= 2
    share = (
        linear * 12.92 if linear <= 0.0031308 else 1.055 * linear ** (1 / 2.4) - 0.055
    )
    return round(share * 255)


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-presentation-fonts-")
    library = scratch / "library.sqlite"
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
    operator = window

    def control(aid: str):
        return nx.wait_until(lambda: app.controls(window).get(aid), 20, aid)

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    def press(aid: str) -> None:
        """Clicks a control of Options, scrolled into view."""
        for _ in range(12):
            _, y = control(aid).center
            if 130 < y < height - 90:
                return click(aid)
            nx.scroll(window, width // 2 + 100, height // 2, 2 if y > 130 else -2)
            time.sleep(0.3)
        raise nx.Failure(f"{aid} is not reached by scrolling")

    def capture(name: str) -> None:
        time.sleep(0.5)
        session.save(nx.capture_stable(window), name)

    def choose_color(field: str, what: str) -> tuple[int, int, int]:
        press(field)
        swatch = control(f"{field}-{COLORS[what]}")
        nx.click(window, *swatch.center)
        time.sleep(0.4)
        return tuple(bytes.fromhex(swatch.name.removeprefix("#")))

    click("new-menu")
    click("new-presentation-menu")
    window = app.new_window([operator], 15)
    nx.activate(window)
    time.sleep(1.0)
    nx.type_text(window, "Welcome")
    nx.press(window, "Down")
    nx.type_text(window, "to all")
    click("editor-button-7")
    nx.type_text(window, "Notices")
    nx.press(window, "Down")
    nx.type_text(window, "choir at nine and after that coffee and cake for all in the hall")
    nx.click(window, 80, 20)
    nx.type_text(window, "Sunday notices")
    capture("00-editor")
    editor = window
    click("editor-button-15")
    nx.wait_until(lambda: editor not in app.windows(), 10, "the editor closes")
    nx.wait_until(lambda: written(library), 10, "the presentation")
    window = operator
    nx.activate(window)

    def live(name: str) -> tuple[int, list[nx.Image]]:
        click("Presentations")
        click("presentation-0")
        click("live-output")
        found = app.audience(15)
        if not found:
            raise nx.Failure(f"no audience window: {app.log()}")
        _, screen = found
        time.sleep(1.5)
        nx.ensure_focus(window, "after Live output on")
        return screen, show(screen, name)

    def show(screen: int, name: str) -> list[nx.Image]:
        """Sends the title, then the slide after it."""
        images = []
        for at, slide in enumerate(("title", "content")):
            before = nx.digest(screen)
            if at == 0:
                click("go-live")
            else:
                nx.press(window, "Right")
            nx.wait_for_change(screen, before, 8.0, f"{name} {slide}")
            time.sleep(1.0)
            images.append(nx.capture_stable(screen))
            session.save(images[-1], f"audience-{name}-{slide}")
        return images

    screen, plain = live("plain")
    unchanged = nx.digest(screen)

    nx.press(window, "alt+e")
    time.sleep(0.4)
    nx.press(window, "Up", "Return")
    time.sleep(0.6)
    click("options-tab-presentations")
    capture("01-page")
    press("options-title-font")
    colors = {"title": choose_color("font-color", "title")}
    capture("02-title-font")
    press("options-tab-format")
    press("capitals")
    click("capitals-3")
    press("options-title-font")
    press("options-subtitle-font")
    colors["subtitle"] = choose_color("font-color", "subtitle")
    press("options-subtitle-font")
    press("options-content-font")
    colors["content"] = choose_color("font-color", "content")
    press("font-size")
    click("font-size-1")
    press("font-opacity")
    click("font-opacity-5")
    press("options-tab-outline")
    press("outline-style")
    click("outline-style-3")
    press("outline-join")
    click("outline-join-2")
    colors["outline"] = choose_color("outline-color", "outline")
    capture("03-content-outline")
    press("options-tab-format")
    press("word-wrap")
    click("word-wrap-2")
    capture("04-content-format")
    click("dialog-confirm")
    stored = nx.wait_until(
        lambda: "font_content_wrap=1" in (text := settings.read_text()) and text,
        10,
        "the stored fonts",
    )
    summary["stored"] = [line for line in stored.splitlines() if "font_" in line]
    capture("05-preview")
    if nx.digest(screen) != unchanged:
        raise nx.Failure("Options changed the slide on the output")

    def box(image: nx.Image, is_ink) -> tuple[int, int, int, int]:
        ink = [(x, y) for x, y, rgb in image.samples(1) if is_ink(rgb)]
        if not ink:
            raise nx.Failure("nothing in the color is on the output")
        xs, ys = zip(*ink, strict=True)
        return min(xs), min(ys), max(xs), max(ys)

    # From another item, so that the first slide is sent again.
    click("presentation-0")
    shown = show(screen, "fonts")
    title, content = shown
    boxes = {
        "title": box(title, lambda rgb: rgb == colors["title"]),
        "subtitle": box(title, lambda rgb: rgb == colors["subtitle"]),
    }
    was = box(plain[0], light)
    summary["boxes"] = boxes | {"plain": was}
    if boxes["title"][3] >= boxes["subtitle"][1]:
        raise nx.Failure(f"the title is not above the subtitle: {boxes}")
    if boxes["title"][2] - boxes["title"][0] <= (was[2] - was[0]) * 1.1:
        raise nx.Failure(f"the title is not in capitals: {boxes['title']}, {was}")

    faint = tuple(half(value) for value in colors["content"])

    def clear(rgb) -> bool:
        return all(abs(a - b) <= 2 for a, b in zip(rgb, faint, strict=True))

    below = (0, 300, content.width, content.height)
    counts = {
        "letters": content.count(clear, step=1, region=below),
        "outline": content.count(colors["outline"], tolerance=0, step=1, region=below),
        "opaque": content.count(colors["content"], tolerance=0, step=1, region=below),
    }
    summary["content"] = counts
    if min(counts["letters"], counts["outline"]) < 2000 or counts["opaque"]:
        raise nx.Failure(f"opacity or outline are wrong: {counts}")
    _, top, _, bottom = box(content, clear)
    summary["content_rows"] = (top, bottom)
    if bottom - top < 400:
        raise nx.Failure(f"the long line was not broken: {top} to {bottom}")

    fonts = [image.digest() for image in shown]
    nx.press(window, "ctrl+q")
    summary["exit"] = app.wait_exit()
    session.close_app(app)
    app, window = start("reopened")
    _, again = live("reopened")
    if [image.digest() for image in again] != fonts:
        raise nx.Failure("the second start shows another picture")
    nx.press(window, "ctrl+q")
    summary["reopened_exit"] = app.wait_exit()
    if (summary["exit"], summary["reopened_exit"]) != (0, 0):
        raise nx.Failure("the operator did not end well")
    return (
        "Title, Subtitle and Content Font reach the boxes of a presentation with the "
        "next Go Live, and a second start shows the same"
    )


def written(library: Path) -> int:
    with nx.sqlite_ro(library) as db:
        return db.execute("SELECT count(*) FROM songs WHERE kind=1").fetchone()[0]


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")
    parser.set_defaults(kind="dual")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "presentation-fonts-x11", options=options))
