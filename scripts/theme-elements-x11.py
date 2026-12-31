#!/usr/bin/env python3
"""Linux/X11 native check: text boxes and media on a theme (M4-01a, THO-1005).

Usage: python3 scripts/theme-elements-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build] [--language en|id] [--size 1180x740]

A song of three slides and a theme made in the Theme Editor, by pointer and
keyboard, reading the pixels of the editor and of the audience:

1. New Theme, Text adds a box, which is typed into and dragged to the top. Media
   adds a video, which is dragged to the lower right and set to repeat. OK stores
   both with the theme.
2. Apply to Song changes nothing on the audience before Go Live. Then both are on
   the first slide with its words, where the editor had them.
3. On the next slide both are there again, and the video goes on instead of
   beginning again.
4. In the Song Editor, Slide, the second slide does without what its theme has:
   after Go Live it has its words alone, and the first slide still has both.
"""

from __future__ import annotations

import argparse
import importlib.util
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

LIME = (0, 255, 0)
# The box of `video-x11.make_clip` goes this far in a second, and the clip lasts
# this long.
SPEED, LASTS = 60, 8


def moving_clip(out: Path) -> None:
    """640x360 of navy with a lime box that goes right for eight seconds."""
    file = Path(__file__).with_name("video-x11.py")
    spec = importlib.util.spec_from_file_location("video_x11", file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.make_clip(out)


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-theme-elements-")
    library = nx.seed_library(scratch / "library.sqlite", seed=session.args.seed)
    waves = scratch / "Resources" / "Videos" / "Waves.webm"
    waves.parent.mkdir(parents=True)
    moving_clip(waves)
    (scratch / "settings.txt").write_text(
        f"sela-settings 1\nlanguage={session.args.language}\n"
        "transition_slide=none,500,50,left-down,0,0,0\n"
        "transition_background=none,500,50,left-down,0,0,0\n"
    )
    app = session.app(["--operator-library", library], name="operator", scratch=scratch)
    operator = window = app.window()
    nx.activate(operator)
    time.sleep(1.0)
    width, height = map(int, session.args.size.split("x"))
    nx.resize(operator, width, height)
    time.sleep(1.0)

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

    def capture(name: str) -> nx.Image:
        time.sleep(0.8)
        return session.save(nx.capture_stable(window), name)

    slide = {}

    def at(x: float, y: float) -> tuple[int, int]:
        """Where a pixel of the 1920x1080 canvas is in the window."""
        left, top, wide = slide["box"]
        return round(left + x * wide / 1920), round(top + y * wide / 1920)

    def light(image: nx.Image, middle: tuple[float, float]) -> int:
        """Samples of light words around a pixel of the canvas."""
        (left, top), (right, bottom) = (
            at(middle[0] - 200, middle[1] - 60),
            at(middle[0] + 200, middle[1] + 60),
        )
        region = (left, top, right, bottom)
        return image.count(lambda p: min(p) > 200, step=1, region=region)

    def lime(image: nx.Image) -> int | None:
        """How far right the box in the video is, in pixels of the slide."""
        region = (*at(0, 0), *at(1920, 1080))
        box = image.box(LIME, tolerance=40, step=1, region=region)
        if box is None:
            return None
        (left, top), (right, bottom) = (at(1040, 660), at(1680, 780))
        if box[0] < left - 2 or box[2] > right + 2 or not top <= box[1] <= bottom:
            raise nx.Failure(f"the video is not where the editor had it: {box}")
        return round((box[0] - left) * 1920 / slide["box"][2])

    top, middle = (960, 120), (960, 540)

    # The song on the audience in the built-in look.
    click("song-0")
    click("live-output")
    found = app.audience(15)
    if not found:
        raise nx.Failure(f"no audience window: {app.log()}")
    _, screen = found
    time.sleep(1.5)
    nx.ensure_focus(operator, "after Live output on")
    blank = nx.digest(screen)
    click("go-live")
    nx.wait_for_change(screen, blank, 5.0, "the song live")
    plain = nx.capture_stable(screen).digest()

    # 1. The theme.
    click("Themes")
    known = app.windows()
    click("theme-new")
    window = app.new_window(known, 15)
    nx.activate(window)
    time.sleep(1.0)
    nx.resize(window, width, height)
    image = capture("01-new-theme")
    box = image.box((0, 0, 0), tolerance=0, step=1)
    slide["box"] = (box[0], box[1], box[2] - box[0] + 1)
    click("editor-button-33")
    nx.type_text(window, "Church of Hope")
    nx.press(window, "Escape")
    capture("02-text")
    nx.drag(window, at(*middle), at(*top))
    time.sleep(0.3)
    click("editor-button-35")
    control("media-images")
    nx.press(window, "Left")
    control("media-videos")
    nx.press(window, "Return")
    capture("03-video")
    nx.drag(window, at(1100, 600), at(1500, 880))
    time.sleep(0.3)
    if app.controls(window).get("format-TabMedia") is None:
        click("editor-button-18")
    click("format-TabMedia")
    click("format-Repeat")
    image = capture("04-theme")
    if not light(image, top) or lime(image) is None:
        raise nx.Failure("the text box or the video is not where it was dragged")
    nx.click(window, 80, 20)
    nx.press(window, "ctrl+a")
    nx.type_text(window, "Church")
    click("editor-button-15")
    editor = window
    nx.wait_until(lambda: not nx.window_exists(editor), 10, "the Theme Editor to close")
    window = operator
    nx.activate(operator)

    def row():
        found = app.controls(operator).items()
        return next(
            (c.center for a, c in found if a[:6] == "theme-" and c.name[:6] == "Church"),
            None,
        )

    nx.click(operator, *nx.wait_until(row, 15, "the theme in the list"))
    capture("05-themes")
    click("theme-apply-song")
    time.sleep(1.5)
    if nx.digest(screen) != plain:
        raise nx.Failure("the theme reached the audience before Go Live")

    # 2. On the first slide.
    slide["box"] = (0, 0, nx.capture(screen).width)

    def show(what: str) -> tuple[int, float]:
        """Where the video is as soon as it plays, and when that was."""

        def seen():
            when = time.monotonic()
            place = lime(nx.capture(screen))
            return None if place is None else (place, when)

        return nx.wait_until(seen, 10, what)

    click("preview-slide-0")
    click("go-live")
    show("the video on the output")
    following = control("live-next").center
    # Some way from the beginning and the end.
    place, when = nx.wait_until(
        lambda: (seen := show("the video"))[0] in range(150, 300) and seen, 12, "150"
    )
    # 3. On the second.
    nx.click(operator, *following)
    time.sleep(1.0)
    image = nx.capture(screen)
    session.save(image, "audience-second")
    after, then = show("the video on the second slide")
    expected = place + SPEED * (then - when)
    away = (after - expected) % (SPEED * LASTS)
    away = min(away, SPEED * LASTS - away)
    summary["video"] = [place, round(then - when, 2), after, round(away)]
    if away > 60:
        raise nx.Failure(f"the video did not go on: {summary['video']}")
    if not light(image, top) or not light(image, middle):
        raise nx.Failure("the text box or the words are not on the second slide")
    session.save(operator, "operator-second")
    click("live-previous")
    time.sleep(1.0)
    image = session.save(nx.capture(screen), "audience-first")
    if not light(image, top) or lime(image) is None:
        raise nx.Failure("the text box or the video is not on the first slide")

    # 4. The second slide without them.
    click("Songs")
    nx.right_click(operator, *control("song-0").center)
    time.sleep(0.5)
    known = app.windows()
    click("song-menu-edit")
    window = app.new_window(known, 15)
    nx.activate(window)
    time.sleep(1.0)
    nx.resize(window, width, height)
    capture("06-song")
    nx.press(window, *["Down"] * 3)
    if app.controls(window).get("format-TabSlide") is None:
        click("editor-button-18")
    click("format-TabSlide")
    click("theme-elements")
    capture("07-slide-without")
    click("editor-button-15")
    editor = window
    nx.wait_until(lambda: not nx.window_exists(editor), 10, "the Song Editor to close")
    window = operator
    nx.activate(operator)
    click("song-0")
    time.sleep(1.5)
    session.save(operator, "operator-without")
    click("go-live")
    time.sleep(1.0)
    click("live-next")
    nx.wait_until(lambda: lime(nx.capture(screen)) is None, 10, "the slide without it")
    image = session.save(nx.capture_stable(screen), "audience-without")
    if light(image, top) or not light(image, middle):
        raise nx.Failure("the second slide should have its words alone")
    click("live-previous")
    show("the video on the first slide again")
    if not light(nx.capture(screen), top):
        raise nx.Failure("the text box is not on the first slide any more")
    return (
        "a text box and a repeating video put on a new theme in its editor are on "
        "the slides of a song after Go Live, the video goes on over the next slide, "
        "and a slide that does without them has its words alone"
    )


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "theme-elements-x11", options=options))
