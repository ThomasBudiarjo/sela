#!/usr/bin/env python3
"""Linux/X11 native check: Screen Margins, Custom Position and Live at start (M1-16a, THO-1004).

Usage: python3 scripts/output-place-x11.py [--display :100] [--binary target/debug/sela]
       [--out DIR] [--build] [--language en|id] [--size 1180x740]

Two monitors, and the output goes where Options says. A red and a blue picture
say by the pixels of the whole desktop where it is:

1. Margins leave the picture in its place, black around it, to the pixel. Live
   output stays on, and red is seen all the while.
2. The next slide, Black and a change between two slides keep to the margins.
3. A position no monitor shows is refused, with the reason in sight.
4. With a custom position the output is there, its margins within it.
5. "Show live screen on startup": the output is there when Sela starts again.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

RED, BLUE, BLACK = (200, 20, 20), (20, 60, 200), (0, 0, 0)
# Left, top, right, bottom: 16:9 is left of the whole monitor and of PLACE.
MARGINS = (200, 100, 120, 80)
MONITOR = (1920, 0, 1920, 1080)
PLACE = (2200, 150, 800, 450)
POSITION = ("output-left", "output-top", "output-width", "output-height")
SIDES = ("screen-left", "screen-top", "screen-right", "screen-bottom")


def body(session: nx.Session) -> str:
    args, summary = session.args, session.summary
    scratch = session.temp("sela-output-place-")
    profile = scratch / "data" / "sela"
    images = profile / "Resources" / "Images"
    images.mkdir(parents=True)
    settings = profile / "settings.txt"
    settings.write_text(
        f"sela-settings 1\nlanguage={args.language}\n"
        "transition_slide=blend,1000,50,left-down,0,0,0\n"
    )
    for name, color in (("A Red", RED), ("B Blue", BLUE)):
        nx.solid_png(images / f"{name}.png", 320, 180, color)
    width, height = map(int, args.size.split("x"))

    def start(name: str):
        app = session.app([], name=name, scratch=scratch, audience_monitor="")
        if len(app.display.monitors) != 2:
            raise nx.EnvironmentProblem("this check needs a display with two monitors")
        window = app.window()
        nx.activate(window)
        nx.resize(window, width, height)
        time.sleep(1.0)
        return app, window

    app, window = start("operator")

    def control(aid: str) -> nx.Control:
        return nx.wait_until(lambda: app.controls(window).get(aid), 20, aid)

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    def press(aid: str) -> None:
        """Scrolls the page until the control is inside the window."""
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

    def options() -> None:
        nx.press(window, "alt+e")
        time.sleep(0.4)
        nx.press(window, "Up", "Return")
        control("options-dialog")
        time.sleep(0.4)

    def fill(fields, numbers) -> None:
        for field, number in zip(fields, numbers):
            press(field)
            nx.press(window, "ctrl+a")
            nx.type_text(window, str(number))

    def placed(shot: nx.Image, output, color) -> bool:
        """The picture is within the margins of `output`, and black around it."""
        x, y, across, down = output
        left, top = x + MARGINS[0], y + MARGINS[1]
        right, bottom = x + across - MARGINS[2] - 1, y + down - MARGINS[3] - 1
        middle = ((left + right) // 2, (top + bottom) // 2)
        inside = [(left, top), (right, top), (left, bottom), (right, bottom), middle]
        outside = [(left - 1, middle[1]), (right + 1, middle[1])]
        outside += [(middle[0], top - 1), (middle[0], bottom + 1)]
        outside += [(x, y), (x + across - 1, y + down - 1)]
        return all(nx.near(shot.pixel(*at), color) for at in inside) and all(
            nx.near(shot.pixel(*at), BLACK) for at in outside
        )

    def output(where, color, what: str, name: str | None = None) -> None:
        nx.wait_until(lambda: placed(nx.capture_root(), where, color), 10, what)
        if nx.focused() != window:
            raise nx.Failure(f"{what}: the operator window lost the keyboard")
        if name:
            session.save(nx.capture_root(), name)

    def audience() -> tuple[int, int]:
        found = app.audience(15)
        if not found:
            raise nx.Failure(f"no audience window: {app.log()}")
        return found

    click("Media")
    for name in ("A Red", "B Blue"):
        found = nx.wait_until(
            lambda name=name: next(
                (
                    c
                    for aid, c in app.controls(window).items()
                    if aid.startswith("image-") and c.name == name
                ),
                None,
            ),
            15,
            name,
        )
        nx.click(window, *found.center)
        click("add-to-schedule")
    click("schedule-item-0")
    nx.press(window, "shift+Down")
    nx.right_click(window, *control("schedule-item-0").center)
    time.sleep(0.5)
    click("item-menu-combine")
    control("playlist-dialog")
    click("dialog-confirm")
    nx.wait_until(
        lambda: "schedule-item-1" not in app.controls(window), 10, "one presentation"
    )
    click("schedule-item-0")
    click("live-output")
    process, _ = audience()
    time.sleep(1.5)
    click("go-live")
    center = (MONITOR[0] + 960, 540)
    nx.wait_until(
        lambda: nx.near(nx.capture_root().pixel(*center), RED), 10, "red on the output"
    )

    options()
    fill(SIDES, MARGINS)
    capture("01-margins")
    nx.click(window, *control("dialog-confirm").center)
    seen, end = [], time.monotonic() + 2.5
    while time.monotonic() < end:
        seen.append(nx.capture_root().pixel(*center))
    summary["captures while the margins change"] = len(seen)
    if not all(nx.near(color, RED) for color in seen):
        raise nx.Failure("1. the picture was gone while the margins changed")
    output(MONITOR, RED, "1. within the margins", "02-output-margins")
    if audience()[0] != process:
        raise nx.Failure("1. Live output was started again")
    # Each one leaves the output for a moment with a picture of another size.
    for left in (201, 200, 201, 200):
        options()
        fill(SIDES[:1], (left,))
        nx.click(window, *control("dialog-confirm").center)
        time.sleep(1.5)
    output(MONITOR, RED, "1. margins changed again and again")
    if audience()[0] != process:
        raise nx.Failure("1. Live output was lost")

    nx.press(window, "Right")
    shot = nx.wait_until(
        lambda: (
            (shot := nx.capture_root())
            and not nx.near(shot.pixel(*center), RED, 25)
            and not nx.near(shot.pixel(*center), BLUE, 25)
            and shot
        ),
        5,
        "a change under way",
    )
    if not placed(shot, MONITOR, shot.pixel(*center)):
        raise nx.Failure("2. a change leaves the margins")
    output(MONITOR, BLUE, "2. the next slide")
    nx.press(window, "ctrl+b")
    output(MONITOR, BLACK, "2. Black")
    nx.press(window, "ctrl+b")
    output(MONITOR, BLUE, "2. Black off")

    options()
    press("options-monitor-3")
    fill(POSITION, (9000, *PLACE[1:]))
    nx.scroll(window, width // 2 + 100, height // 2, -20)
    click("dialog-confirm")
    message = control("output-message")
    if not 100 < message.center[1] < height - 60:
        raise nx.Failure(f"3. the reason is out of sight: {message}")
    capture("03-nowhere")
    fill(POSITION, PLACE)
    capture("04-custom-position")
    click("dialog-confirm")
    nx.wait_until(
        lambda: (found := app.audience(0)) and found[0] != process, 15, "moved"
    )
    time.sleep(1.5)
    nx.press(window, "Home")
    click("go-live")
    nx.wait_until(
        lambda: any(placed(nx.capture_root(), PLACE, color) for color in (RED, BLUE)),
        10,
        "4. a picture at the custom position",
    )
    place = nx.geometry(audience()[1])
    summary["window at the custom position"] = str(place)
    if (place.x, place.y, place.width, place.height) != PLACE:
        raise nx.Failure(f"4. the output is at {place}, not at {PLACE}")
    if nx.focused() != window:
        raise nx.Failure("4. the operator window lost the keyboard")
    session.save(nx.capture_root(), "05-output-custom-position")

    options()
    click("options-section-advanced")
    click("options-live-on-start")
    capture("06-advanced")
    click("dialog-confirm")
    stored = nx.wait_until(
        lambda: "live_on_start=1" in (text := settings.read_text()) and text,
        10,
        "the stored choice",
    )
    wanted = [
        f"output_place={','.join(map(str, PLACE))}",
        f"screen_margins={','.join(map(str, MARGINS))}",
    ]
    if any(line not in stored.splitlines() for line in wanted):
        raise nx.Failure(f"5. stored: {stored}")
    app.process.terminate()
    app.process.wait(10)
    app, window = start("again")
    place = nx.geometry(audience()[1])
    if (place.x, place.y, place.width, place.height) != PLACE:
        raise nx.Failure(f"5. Live output started at {place}")
    nx.ensure_focus(window, "after Live output came on by itself")
    capture("07-started-live")
    return "margins to the pixel, a custom position, and Live output at start"


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")
    parser.set_defaults(kind="dual")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "output-place-x11", options=options, seed=False))
