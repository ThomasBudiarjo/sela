#!/usr/bin/env python3
"""Linux/X11 native E2E for items of the Schedule that open into their slides, the
sizes of its pictures, Add Item and Check Schedule for changes… (M1-09c;
docs/operator-shell.md).

Usage: python3 scripts/open-items-x11.py [--display :123 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

A hymn and a canticle are in the Schedule; the profile has a red picture, and
slides change without a transition. Checks, in order:

1. The arrow of the hymn opens it. A double-click on its second slide in the
   Schedule goes live there, read from the audience's own pixels.
2. The red picture dropped on that slide in the Schedule is behind it with the
   next double-click, and not behind the first slide.
3. With Auto-Expand Items When Dragging a closed item opens under a dragged
   picture, which then lands on one of its slides.
4. Small, medium and large icons change the height of a row; so does Summary.
5. Add Item adds a file from disk and then the items of a schedule file, behind
   the ones that are there.
6. Started again, the size chosen last is still there, and opening the file
   brings up the items that differ from the library. Compare shows both; the
   hymn goes into the library, and from the Songs tab it now goes live with the
   red picture on its second slide. The canticle was skipped and is untouched.
7. The check in the menu lists only the canticle. With "Show this window when a
   schedule opens" off it stays away when the file is opened again.

X11 differences: software Vulkan (lavapipe) renders. Menu, sizes and what is
added where: docs/reference-observations.md EW8-OBS-110.
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

RED, GREEN = (200, 20, 20), (20, 160, 60)
# Rows of the Songs list, by title; the hymn has several slides.
CANTICLE, HYMN = "song-0", "song-1"


def body(session: nx.Session) -> str:
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    nx.seed_library(profile / "library.sqlite", "--second-song", seed=session.args.seed)
    (profile / "settings.txt").write_text(
        "sela-settings 1\ntransition_slide=none,500,50,left-down,0,0,0\n"
        "transition_background=none,500,50,left-down,0,0,0\n"
    )
    images = profile / "Resources" / "Images"
    images.mkdir(parents=True, exist_ok=True)
    nx.solid_png(images / "Red.png", 320, 180, RED)
    outside = scratch / "Green.png"
    nx.solid_png(outside, 320, 180, GREEN)

    def start(name: str) -> tuple[nx.App, int]:
        app = session.app([], name=name, scratch=scratch)
        window = app.window()
        nx.resize(window, 1280, 800)
        time.sleep(1.5)
        return app, window

    def has(aid: str) -> bool:
        return aid in app.controls(window)

    def control(aid: str) -> nx.Control:
        return nx.wait_until(
            lambda: app.controls(window).get(aid), 15, f"control {aid}"
        )

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.5)

    def picture() -> tuple[int, int]:
        """The red one; the list also has a picture of `seed_library`."""

        def find():
            found = app.controls(window).items()
            return next(
                (c.center for a, c in found if a.startswith("image-") and c.name == "Red"),
                None,
            )

        return nx.wait_until(find, 15, "the red picture")

    def live(slide: str) -> nx.Image:
        nx.double_click(window, *control(slide).center)
        time.sleep(1.2)
        return nx.capture_stable(screen)

    def expect(shot: nx.Image, color: tuple[int, int, int], what: str) -> nx.Image:
        corner = shot.pixel(4, 4)
        if not nx.near(corner, color, 24):
            raise nx.Failure(f"{what}: {corner} is behind it, not {color}")
        return shot

    def rows() -> int:
        found = app.controls(window)
        return sum(f"schedule-item-{n}" in found for n in range(12))

    # 1. The slides of an item.
    app, window = start("first")
    for song in (HYMN, CANTICLE):
        nx.click(window, *control(song).center)
        click("add-to-schedule")
    nx.wait_until(lambda: rows() == 2, 10, "two items")
    if has("schedule-slide-0-0"):
        raise nx.Failure("an item that nobody opened shows its slides")
    click("live-output")
    _, screen = app.audience(30)
    nx.activate(window)
    arrow = control("schedule-item-0")
    nx.click(window, arrow.x + 18, arrow.center[1])
    control("schedule-slide-0-1")
    first = expect(live("schedule-slide-0-0"), (0, 0, 0), "slide 1")
    second = expect(live("schedule-slide-0-1"), (0, 0, 0), "slide 2")
    if first.digest() == second.digest():
        raise nx.Failure("both slides look the same on the audience")
    session.save(window, "01-open")

    # 2. A picture on one of them.
    click("Media")
    nx.drag(window, picture(), control("schedule-slide-0-1").center)
    time.sleep(1.2)
    if nx.capture_stable(screen).digest() != second.digest():
        raise nx.Failure("the picture reached the audience before Go Live")
    expect(live("schedule-slide-0-1"), RED, "slide 2 with the picture")
    if live("schedule-slide-0-0").digest() != first.digest():
        raise nx.Failure("the picture on slide 2 changed slide 1")

    # 3. A closed item opens under a drag.
    nx.right_click(window, *control("schedule-item-1").center)
    time.sleep(0.4)
    click("item-menu-auto-expand")
    start_at, over = picture(), control("schedule-item-1").center
    nx.mouse_down(window, *start_at)
    for step in range(1, 9):
        nx.mouse_move(
            window,
            start_at[0] + (over[0] - start_at[0]) * step // 8,
            start_at[1] + (over[1] - start_at[1]) * step // 8,
        )
        time.sleep(0.03)
    slide = control("schedule-slide-1-0").center
    session.save(window, "02-opened-by-a-drag")
    nx.mouse_move(window, *slide)
    time.sleep(0.2)
    nx.mouse_up()
    time.sleep(1.2)
    expect(live("schedule-slide-1-0"), RED, "the slide of the item that opened")
    if rows() != 2:
        raise nx.Failure("the picture became an item of its own")

    # 4. The sizes.
    click("schedule-more")
    click("item-menu-collapse")
    heights = {}
    for view in ("small", "medium", "large", "summary"):
        click("schedule-view")
        click(f"schedule-view-{view}")
        heights[view] = control("schedule-item-0").height
        session.save(window, f"03-{view}")
    session.summary["heights"] = heights
    if not heights["summary"] <= heights["small"] < heights["medium"] < heights["large"]:
        raise nx.Failure(f"heights of a row: {heights}")

    # 5. Add Item.
    click("schedule-item-0")
    nx.press(window, "ctrl+s")
    saved = scratch / "service.selaschedule"
    app.drive_file_dialog(saved)
    nx.wait_until(lambda: nx.read_schedule(saved), 10, "the schedule file")
    for choice, path, count in (
        ("item-add-media", outside, 3),
        ("item-add-schedule", saved, 5),
    ):
        nx.activate(window)
        click("schedule-more")
        click("item-menu-add")
        click(choice)
        app.drive_file_dialog(path)
        nx.wait_until(lambda: rows() == count, 15, f"{count} items after {choice}")
    nx.activate(window)
    session.save(window, "04-added")
    names = [control(f"schedule-item-{n}").name for n in range(5)]
    session.summary["items"] = names
    if names[2] != "Green" or names[3:] != names[:2]:
        raise nx.Failure(f"the items are {names}")
    nx.press(window, "ctrl+s")
    nx.wait_until(
        lambda: len(nx.read_schedule(saved)["items"]) == 5, 10, "five items saved"
    )

    # 6. Sela started again.
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)
    app, window = start("next")
    nx.press(window, "ctrl+o")
    app.drive_file_dialog(saved)
    nx.activate(window)
    nx.wait_until(lambda: rows() == 5, 10, "the reopened Schedule")
    if control("schedule-item-0").height != heights["summary"]:
        raise nx.Failure("the size of the pictures was forgotten")

    def differing() -> list[str]:
        found = app.controls(window)
        return [
            found[aid].name
            for n in range(12)
            if (aid := f"check-row-{n}") in found
        ]

    control("check-row-0")
    session.save(window, "05-check")
    session.summary["differing"] = differing()
    if [name.split(",")[0] for name in differing()] != names[:2]:
        raise nx.Failure(f"the check lists {differing()}, not {names[:2]} once each")
    click("check-compare")
    control("compare-library-1")
    time.sleep(1)
    session.save(window, "06-compare")
    click("compare-use-schedule")
    control("compare-schedule-0")
    click("compare-skip")
    control("check-row-0")
    click("dialog-confirm")
    nx.wait_until(lambda: not has("check-dialog"), 10, "the check to close")
    click("live-output")
    _, screen = app.audience(30)
    nx.activate(window)
    click("Songs")
    click(HYMN)
    time.sleep(1)
    expect(live("preview-slide-1"), RED, "slide 2 of the hymn from the library")
    expect(live("preview-slide-0"), (0, 0, 0), "slide 1 of the hymn from the library")
    click(CANTICLE)
    time.sleep(1)
    expect(live("preview-slide-0"), (0, 0, 0), "the canticle that was skipped")

    # 7. Only what still differs, and not by itself any more.
    click("schedule-more")
    click("item-menu-check")
    control("check-row-0")
    if [name.split(",")[0] for name in differing()] != names[1:2]:
        raise nx.Failure(f"the second check lists {differing()}")
    click("check-on-open")
    click("dialog-cancel")
    nx.press(window, "ctrl+o")
    app.drive_file_dialog(saved)
    nx.activate(window)
    time.sleep(3)
    if has("check-dialog"):
        raise nx.Failure("the window came up although that is off")
    nx.press(window, "ctrl+q")
    app.wait_exit()
    return "slides go live and take files in the Schedule; sizes, added items and the library follow"


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "open-items"))
