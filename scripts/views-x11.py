#!/usr/bin/env python3
"""Linux/X11 native E2E for the views of the window and the dark interface
(M1-02f; docs/operator-shell.md "The views of the window").

Usage: python3 scripts/views-x11.py [--display :123 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

The Schedule has the hymn over blue, the canticle over black and the hymn over
red, so the audience's own pixels say which item is live. Checks, in order:

1. Preview and Live Combined: a click on a slide sends it, and the picture of
   the output above the Schedule has the same color as the audience. Another
   item is only shown: the audience keeps its color.
2. Contiguous: Right goes from the last slide of an item to the next one, to the
   end of the Schedule, and Left comes back to the last slide.
3. Dark interface: the window turns dark, the audience does not change.
4. Live with Resource Preview: a click on a theme shows the song in it beside
   the resources and leaves the audience alone; Play goes live with it.
5. Sela starts again in the same view and dark, from its first picture on.
6. A window of 720x440 still shows the live slide and a row of the Schedule.
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

RED, BLUE, BLACK = (200, 20, 20), (20, 60, 200), (0, 0, 0)
# "Evening Navy" of examples/seed_library.rs.
NAVY = (20, 30, 90)


def light(color: tuple[int, int, int]) -> bool:
    return sum(color) > 3 * 128


def body(session: nx.Session) -> str:
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    profile.mkdir(parents=True)
    nx.seed_library(
        profile / "library.sqlite",
        "--second-song",
        "--themes",
        seed=session.args.seed,
    )
    images = profile / "Resources" / "Images"
    images.mkdir(parents=True, exist_ok=True)
    for name, color in (("Red", RED), ("Blue", BLUE)):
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
        time.sleep(0.5)

    def named(prefix: str, name: str) -> nx.Control:
        def find():
            found = app.controls(window).items()
            return next(
                (c for a, c in found if a.startswith(prefix) and c.name == name), None
            )

        return nx.wait_until(find, 15, f"{prefix}… {name}")

    def corner(image: nx.Image) -> tuple[int, int, int]:
        """What is behind the words."""
        return image.pixel(image.width // 12, image.height // 12)

    def audience(color, what: str) -> None:
        nx.wait_until(lambda: nx.near(corner(nx.capture(screen)), color), 15, what)

    def keeps(color, what: str) -> None:
        time.sleep(1.0)
        if not nx.near(shown := corner(nx.capture(screen)), color):
            raise nx.Failure(f"{what}: the audience shows {shown}, not {color}")

    def picture(aid: str) -> tuple[int, int, int]:
        c = control(aid)
        shot = nx.capture(window)
        return shot.pixel(c.x + c.width // 12, c.y + c.height // 12)

    def pictured(aid: str, color, what: str) -> None:
        nx.wait_until(lambda: nx.near(picture(aid), color), 15, what)

    def header(text: str) -> None:
        """The pane says whether it shows what is live."""
        nx.wait_until(lambda: control("Combined").name == text, 10, text)

    def view(row: str) -> None:
        click("bar-view")
        click(row)

    def chrome() -> tuple[int, int, int]:
        """The menu bar right of its last menu."""
        return nx.capture(window).pixel(900, 13)

    app, window = start("first")
    for title in ("Signal Hymn", "Quiet Canticle", "Signal Hymn"):
        nx.click(window, *named("song-", title).center)
        time.sleep(0.4)
        click("add-to-schedule")
    click("Media")
    for name, row in (("Blue", 0), ("Red", 2)):
        rest = control(f"schedule-item-{row}").center
        nx.drag(window, named("image-", name).center, rest)
        time.sleep(1.2)
    click("Songs")
    click("live-output")
    _, screen = app.audience(30)

    # 1. One pane for both.
    view("bar-view-combined")
    click("schedule-item-0")
    keeps(BLACK, "selecting an item")
    click("combined-slide-1")
    audience(BLUE, "the hymn over blue")
    header("Live · Signal Hymn")
    pictured("output-picture", BLUE, "the picture of the output")
    click("schedule-item-2")
    keeps(BLUE, "looking at another item")
    header("Preview · Signal Hymn")
    session.save(window, "01-combined")

    # 2. The whole Schedule, slide by slide.
    click("schedule-view")
    click("schedule-view-contiguous")
    click("schedule-item-0")
    click("combined-slide-0-2")
    audience(BLUE, "the last slide over blue")
    nx.press(window, "right")
    audience(BLACK, "the canticle after the hymn")
    session.save(window, "02-contiguous")
    nx.press(window, "right")
    audience(RED, "the last item")
    nx.press(window, "right", "right")
    time.sleep(0.6)
    end = nx.capture_stable(screen)
    nx.press(window, "right")
    keeps(RED, "the end of the Schedule")
    if nx.capture_stable(screen).rgb != end.rgb:
        raise nx.Failure("Right went on after the last slide")
    nx.press(window, "left", "left", "left")
    audience(BLACK, "back to the canticle")
    nx.press(window, "left")
    audience(BLUE, "the last slide of the first item")

    # 3. Dark.
    if not light(chrome()):
        raise nx.Failure(f"the window starts light, not {chrome()}")
    before = nx.capture_stable(screen)
    view("bar-view-dark")
    nx.wait_until(lambda: not light(chrome()), 10, "the dark interface")
    if nx.capture_stable(screen).rgb != before.rgb:
        raise nx.Failure("the interface color reached the audience")
    session.save(window, "03-dark")

    # 4. Preview beside the resources.
    view("bar-view-resource")
    nx.click(window, *named("song-", "Quiet Canticle").center)
    time.sleep(0.8)
    pictured("resource-picture", BLACK, "the canticle beside the resources")
    click("Themes")
    nx.click(window, *named("theme-", "Evening Navy").center)
    pictured("resource-picture", NAVY, "the canticle in the theme")
    keeps(BLUE, "trying a theme")
    click("preview-play")
    audience(NAVY, "the canticle in the theme goes live")
    session.save(window, "04-resource")

    # 5. The same window after a restart.
    nx.press(window, "ctrl+q")
    time.sleep(1.0)
    nx.press(window, "shift+tab", "enter")  # Don't Save
    if (code := app.wait_exit()) != 0:
        raise nx.Failure(f"exit status {code}")
    session.close_app(app)
    app = session.app([], name="again", scratch=scratch)
    window = app.window()
    first = []
    until = time.monotonic() + 3
    while time.monotonic() < until:
        shot = nx.capture(window)
        first.append(shot.pixel(shot.width - 40, 13))
    if any(light(color) for color in first):
        raise nx.Failure(f"the window was light on its way: {first}")
    control("preview-add")
    if app.controls(window).get("combined-slide-0"):
        raise nx.Failure("another view than before")

    # 6. The smallest window.
    nx.resize(window, 720, 440)
    time.sleep(1.0)
    for title in ("Signal Hymn", "Quiet Canticle"):
        nx.click(window, *named("song-", title).center)
        time.sleep(0.4)
        click("add-to-schedule")
    click("live-output")
    _, screen = app.audience(30)
    view("bar-view-combined")  # Contiguous is still on.
    click("schedule-item-0")
    control("combined-slide-0-1")
    before = nx.capture_stable(screen)
    click("combined-slide-0-1")
    nx.wait_until(
        lambda: nx.capture(screen).rgb != before.rgb, 15, "words from the small window"
    )
    nx.wait_until(
        lambda: "schedule-item-0" in app.controls(window), 10, "a row of the Schedule"
    )
    session.save(window, "05-small")
    session.close_app(app)
    return (
        "one pane previews an item and sends the slide that is clicked; Contiguous goes "
        "through the Schedule and back; dark and the view survive a restart and never "
        "reach the audience; a theme is tried beside the resources and Play goes live"
    )


sys.exit(nx.main(body, __doc__, "views-x11"))
