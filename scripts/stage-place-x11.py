#!/usr/bin/env python3
"""Linux/X11 native check: Custom Position and Screen Margins of Foldback (M1-16a, THO-1004).

Usage: python3 scripts/stage-place-x11.py [--display :100] [--binary target/debug/sela]
       [--seed .../seed_library] [--out DIR] [--build] [--language en|id] [--size 1180x740]

Three monitors: the operator, the audience and the stage. The stage has a color
of its own behind its words and a clock that counts seconds, so the pixels of
the whole desktop say where it is:

1. Margins leave the stage in its place, black around it, to the pixel. It is the
   same process, its clock goes on, and not one pixel of the audience changes.
2. The next slide reaches both, within the margins.
3. A position no monitor shows is refused, with the reason in sight.
4. With a custom position the stage alone starts again, there, with its margins.
5. Sela starts again with the same place and margins.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

STAGE, BLACK = (16, 17, 20), (0, 0, 0)
# Left, top, right, bottom.
MARGINS = (200, 100, 120, 80)
AUDIENCE = (1920, 0, 1920, 1080)
MONITOR = (3840, 0, 1920, 1080)
PLACE = (4100, 150, 960, 600)
POSITION = ("stage-left", "stage-top", "stage-width", "stage-height")
SIDES = (
    "stage-margin-left",
    "stage-margin-top",
    "stage-margin-right",
    "stage-margin-bottom",
)


def body(session: nx.Session) -> str:
    args, summary = session.args, session.summary
    scratch = session.temp("sela-stage-place-")
    library = nx.seed_library(scratch / "library.sqlite", seed=args.seed)
    settings = scratch / "settings.txt"
    settings.write_text(
        f"sela-settings 1\nlanguage={args.language}\nstage_enabled=1\n"
        "stage_clock_format=HH:NN:SS\n"
    )
    width, height = map(int, args.size.split("x"))

    def start(name: str):
        app = session.app(
            ["--operator-library", library], name=name, audience_monitor=""
        )
        if len(app.display.monitors) != 3:
            raise nx.EnvironmentProblem(
                "this check needs a display with three monitors"
            )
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
        click("options-section-foldback")

    def fill(fields, numbers) -> None:
        for field, number in zip(fields, numbers):
            press(field)
            nx.press(window, "ctrl+a")
            nx.type_text(window, str(number))

    def part(shot: nx.Image, place) -> nx.Image:
        return shot.crop(*place)

    def inside(place) -> tuple[int, int, int, int]:
        x, y, across, down = place
        left, top, right, bottom = MARGINS
        return x + left, y + top, across - left - right, down - top - bottom

    def placed(shot: nx.Image, place) -> bool:
        """The stage is within the margins of `place`, and black around it."""
        x, y, across, down = inside(place)
        last, low = x + across - 1, y + down - 1
        corners = [(x, y), (last, y), (x, low), (last, low)]
        middle = (x + across // 2, y + down // 2)
        around = [(x - 1, middle[1]), (last + 1, middle[1])]
        around += [(middle[0], y - 1), (middle[0], low + 1), place[:2]]
        around += [(place[0] + place[2] - 1, place[1] + place[3] - 1)]
        # Near: black and the color of the stage are not far apart.
        return all(nx.near(shot.pixel(*at), STAGE, 3) for at in corners) and all(
            nx.near(shot.pixel(*at), BLACK, 3) for at in around
        )

    def words(shot: nx.Image, place, live: bool) -> bool:
        """The slide is there, below the clock; with nothing live the clock is."""
        x, y, across, down = inside(place)
        top = down // 8
        below = (x, y + top, across, down - top)
        slide = part(shot, below).count((255, 255, 255), tolerance=40) > 200
        clock = part(shot, (x, y, across, top)).count((255, 255, 255), tolerance=40)
        return clock > 50 and slide == live

    def stage(place, what: str, name: str | None = None, live: bool = True) -> nx.Image:
        def there() -> nx.Image | None:
            shot = nx.capture_root()
            return shot if placed(shot, place) and words(shot, place, live) else None

        shot = nx.wait_until(there, 15, what)
        if nx.focused() != window:
            raise nx.Failure(f"{what}: the operator window lost the keyboard")
        if name:
            session.save(shot, name)
        return shot

    def process(find) -> int:
        found = find(15)
        if not found:
            raise nx.Failure(f"an output is missing: {app.log()}")
        return found[0]

    click("live-output")
    before = process(app.audience), process(app.stage)
    time.sleep(1.5)
    nx.activate(window)
    click("song-0")
    time.sleep(0.5)
    click("go-live")
    nx.wait_until(
        lambda: part(nx.capture_root(), AUDIENCE).ink_box() is not None,
        10,
        "words on the audience output",
    )
    time.sleep(1.5)
    shown = part(nx.capture_root(), AUDIENCE).digest()

    options()
    click("options-stage-enabled")
    capture("00-off")
    click("options-stage-enabled")
    capture("01-foldback")
    fill(SIDES, MARGINS)
    capture("02-margins")
    nx.click(window, *control("dialog-confirm").center)
    end, seen = time.monotonic() + 2.5, 0
    while time.monotonic() < end:
        shot = nx.capture_root()
        seen += 1
        if part(shot, AUDIENCE).digest() != shown:
            raise nx.Failure("1. the audience output changed with the stage")
        # Below the clock, in the middle: the slide is never gone.
        if part(shot, MONITOR).count((255, 255, 255), tolerance=40) < 200:
            raise nx.Failure("1. the stage was empty while its margins changed")
    summary["captures while the margins change"] = seen
    shot = stage(MONITOR, "1. within the margins", "03-stage-margins")
    if (process(app.audience), process(app.stage)) != before:
        raise nx.Failure("1. an output was started again")
    x, y, across, _ = inside(MONITOR)
    clock = (x + across * 2 // 3, y, across // 3, 90)
    first = part(shot, clock).digest()
    nx.wait_until(
        lambda: (
            part(shot := nx.capture_root(), clock).digest() != first
            and placed(shot, MONITOR)
        ),
        5,
        "1. the clock goes on",
    )

    old = part(nx.capture_root(), (x, y + 200, across, 400)).digest()
    nx.press(window, "Right")
    nx.wait_until(
        lambda: part(nx.capture_root(), AUDIENCE).digest() != shown, 10, "2. audience"
    )
    nx.wait_until(
        lambda: part(nx.capture_root(), (x, y + 200, across, 400)).digest() != old,
        10,
        "2. the next slide on the stage",
    )
    stage(MONITOR, "2. the next slide")

    options()
    press("options-stage-custom")
    fill(POSITION, (9000, *PLACE[1:]))
    nx.scroll(window, width // 2 + 100, height // 2, -20)
    click("dialog-confirm")
    message = control("output-message")
    if not 100 < message.center[1] < height - 60:
        raise nx.Failure(f"3. the reason is out of sight: {message}")
    capture("04-nowhere")
    fill(POSITION, PLACE)
    capture("05-custom-position")
    time.sleep(0.5)
    shown = part(nx.capture_root(), AUDIENCE).digest()
    click("dialog-confirm")
    nx.wait_until(
        lambda: (found := app.stage(0)) and found[0] != before[1], 15, "4. moved"
    )
    time.sleep(1.5)
    nx.activate(window)
    shot = stage(PLACE, "4. the stage at its position", "06-stage-custom-position")
    place = nx.geometry(app.stage(5)[1])
    if (place.x, place.y, place.width, place.height) != PLACE:
        raise nx.Failure(f"4. the stage is at {place}, not at {PLACE}")
    if process(app.audience) != before[0] or part(shot, AUDIENCE).digest() != shown:
        raise nx.Failure("4. the audience output changed with the stage")

    wanted = [
        f"stage_place={','.join(map(str, PLACE))}",
        f"stage_margins={','.join(map(str, MARGINS))}",
    ]
    nx.wait_until(
        lambda: all(line in settings.read_text().splitlines() for line in wanted),
        10,
        "5. the stored place",
    )
    app.process.terminate()
    app.process.wait(10)
    app, window = start("again")
    click("live-output")
    process(app.stage)
    time.sleep(1.5)
    nx.activate(window)
    stage(PLACE, "5. after a second start", live=False)
    return "the stage keeps to its margins and its position, and the audience never changes"


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")
    parser.set_defaults(kind="triple")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "stage-place-x11", options=options))
