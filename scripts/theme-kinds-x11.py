#!/usr/bin/env python3
"""Linux/X11 native E2E for themes of scriptures (M1-08c; docs/themes.md "Kinds,
verses and Copy to Theme").

Usage: python3 scripts/theme-kinds-x11.py [--display :124 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

A song, a psalm of the bundled Bible and three pictures of one color, so the
audience's own pixels say what is behind the words. Checks, in order:

1. A psalm from the Scriptures tab goes live on black, and is added to the
   Schedule.
2. A picture becomes a scripture theme from its right-click menu. As the default
   it is behind the verses of the Scriptures tab; the item that Preview
   showed before and the song stay black, and the audience changes only with
   Go Live.
3. A picture dropped on one slide of the scheduled psalm is behind that slide
   only; dropped on the row, a picture is behind all of them.
4. The Schedule is saved, Sela closed and started again, and the file opened:
   the verses still have their picture.

X11 differences: software Vulkan (lavapipe) renders. Which look wins on a slide is
a best guess (docs/parity-pending.md PP-TH-09).
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

COLORS = {"Red": (200, 20, 20), "Blue": (20, 60, 220), "Yellow": (230, 200, 20)}
BLACK = (0, 0, 0)


def body(session: nx.Session) -> str:
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    nx.seed_library(profile / "library.sqlite", seed=session.args.seed)
    (profile / "settings.txt").write_text(
        "sela-settings 1\ntransition_slide=none,500,50,left-down,0,0,0\n"
        "transition_background=none,500,50,left-down,0,0,0\n"
        # A psalm of several slides.
        "scripture_min_size=120\n"
    )
    images = profile / "Resources" / "Images"
    images.mkdir(parents=True, exist_ok=True)
    for name, color in COLORS.items():
        nx.solid_png(images / f"{name}.png", 320, 180, color)

    def start(name: str) -> tuple[nx.App, int]:
        app = session.app([], name=name, scratch=scratch)
        window = app.window()
        nx.resize(window, 1280, 800)
        time.sleep(1.5)
        return app, window

    def control(aid: str) -> nx.Control:
        return nx.wait_until(
            lambda: app.controls(window).get(aid), 15, f"control {aid}"
        )

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.6)

    def picture(name: str) -> tuple[int, int]:
        def find():
            found = app.controls(window).items()
            named = (c for a, c in found if a.startswith("image-"))
            return next(
                (c.center for c in named if c.name.split(" · ")[0] == name), None
            )

        return nx.wait_until(find, 15, f"the picture {name}")

    def look(color: tuple[int, int, int], what: str) -> nx.Image:
        """The audience with words over `color`."""
        shot = nx.capture_stable(screen)
        corner = shot.pixel(4, 4)
        if not nx.near(corner, color, 24):
            raise nx.Failure(f"{what}: {corner} is behind it, not {color}")
        if not any(not nx.near(p, color, 40) for _, _, p in shot.samples(4)):
            raise nx.Failure(f"{what}: no words")
        return shot

    def live(color: tuple[int, int, int], what: str, slide: int = 0) -> nx.Image:
        click(f"preview-slide-{slide}")
        click("go-live")
        time.sleep(1.2)
        return look(color, what)

    def psalm(reference: str) -> None:
        click("Scriptures")
        click("scripture-reference")
        nx.press(window, "ctrl+a", "BackSpace")
        nx.type_text(window, reference)
        time.sleep(1.2)

    # 1. Without a theme.
    app, window = start("first")
    nx.click(window, *control("song-0").center)
    click("add-to-schedule")
    click("live-output")
    _, screen = app.audience(30)
    psalm("Psalm 119:1-16")
    control("preview-slide-2")
    before = live(BLACK, "the psalm without a theme")
    session.save(before, "01-black")
    click("scripture-add")
    click("schedule-item-1")  # From its first Preview on it keeps its look.
    time.sleep(1.0)

    # 2. The default for scriptures, from a picture.
    click("Media")
    nx.click(window, *picture("Blue"), button=3)
    time.sleep(0.6)
    session.save(window, "02-menu")
    click("media-menu-scripture-theme")
    time.sleep(1.0)
    click("Themes")
    session.save(window, "03-themes")
    if not control("theme-1").name.startswith("Blue"):
        raise nx.Failure(f"the theme is called {control('theme-1').name!r}")
    click("theme-set-default")
    time.sleep(1.0)
    if nx.capture_stable(screen).digest() != before.digest():
        raise nx.Failure("the default reached the audience before Go Live")
    psalm("Psalm 119:1-15")
    blue = live(COLORS["Blue"], "the default theme behind other verses")
    session.save(blue, "04-blue")
    session.save(window, "05-operator")
    click("schedule-item-1")
    live(BLACK, "the psalm that Preview showed before")
    click("schedule-item-0")
    live(BLACK, "the song")

    # 3. Pictures on the scheduled psalm.
    click("Media")
    click("schedule-item-1")
    nx.drag(window, picture("Red"), control("preview-slide-1").center)
    time.sleep(1.2)
    live(COLORS["Red"], "the picture on slide 2", 1)
    live(BLACK, "slide 1 beside it")
    session.save(window, "06-one-slide")
    nx.drag(window, picture("Yellow"), control("schedule-item-1").center)
    time.sleep(1.2)
    for slide in (0, 1, 2):
        yellow = live(COLORS["Yellow"], f"the picture on the row, {slide + 1}", slide)
    session.save(yellow, "07-yellow")

    # 4. From its file.
    path = scratch / "Sunday.selaschedule"
    nx.press(window, "ctrl+s")
    app.drive_file_dialog(path, owner=window)
    nx.wait_until(path.exists, 10, "the schedule file")
    time.sleep(1.0)
    nx.press(window, "ctrl+q")
    app.wait_exit()
    app, window = start("second")
    click("live-output")
    _, screen = app.audience(30)
    nx.press(window, "ctrl+o")
    app.drive_file_dialog(path, owner=window)
    click("schedule-item-1")
    time.sleep(1.0)
    live(COLORS["Yellow"], "the psalm from the file", 1)
    session.save(window, "08-opened")
    nx.press(window, "ctrl+q")
    return (
        "verses follow the default scripture theme made from a picture, one slide or "
        "all take a picture of their own, songs and earlier items stay as they were, "
        "and the saved schedule keeps it"
    )


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "theme-kinds-x11"))
