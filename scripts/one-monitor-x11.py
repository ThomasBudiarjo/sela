#!/usr/bin/env python3
"""Linux/X11 native check: Live output on the only monitor, and Ctrl+Space (M1-03c, THO-1023).

Usage: python3 scripts/one-monitor-x11.py [--display :100] [--binary target/debug/sela]
       [--seed .../seed_library] [--out DIR] [--build] [--language en|id]
       [--size 1280x800]

Xvfb has one monitor, and the output gets the placement of the released app. A
red, a green and a blue picture say by the pixels of the whole screen what is
seen. Checks, in order:

1. Live output on and a picture live: the operator window stays in view.
2. Ctrl+Space covers the whole screen; the operator window keeps the keyboard,
   and a click on the output reaches nothing below it.
3. Right and Black work in front.
4. Ctrl+Space steps aside. A slide sent meanwhile is the first thing seen when
   the output comes back: never the one before it.
5. Ctrl+Space works from a text field and from the editor's window.
6. An output that hangs in front is ended after Ctrl+Space.
7. An output in front ends with an operator that is killed.
"""

from __future__ import annotations

import argparse
import os
import signal
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

COLORS = {"A Red": (200, 20, 20), "B Green": (20, 140, 40), "C Blue": (20, 60, 200)}
RED, GREEN, BLUE = COLORS.values()
BLACK = (0, 0, 0)


def body(session: nx.Session) -> str:
    args, summary = session.args, session.summary
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    profile.mkdir(parents=True)
    nx.seed_library(profile / "library.sqlite", seed=args.seed)
    (profile / "settings.txt").write_text(
        f"sela-settings 1\nlanguage={args.language}\n"
        # Slow enough for the captures of check 4 to catch a change under way.
        "transition_slide=blend,3000,50,left-down,0,0,0\n"
    )
    images = profile / "Resources" / "Images"
    images.mkdir(parents=True, exist_ok=True)
    for name, color in COLORS.items():
        nx.solid_png(images / f"{name}.png", 320, 180, color)
    app = session.app(
        [], name="one-monitor", scratch=scratch, audience_monitor="secondary"
    )
    if len(app.display.monitors) != 1:
        raise nx.EnvironmentProblem("this check needs a display with one monitor")
    window = app.window()
    nx.resize(window, *map(int, args.size.split("x")))
    time.sleep(1.5)

    def control(aid: str) -> nx.Control:
        return nx.wait_until(
            lambda: app.controls(window).get(aid), 15, f"control {aid}"
        )

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    def covered(color) -> bool:
        """The whole screen has this color, corner to corner."""
        shot = nx.capture_root()
        right, bottom = shot.width - 3, shot.height - 3
        spots = [(2, 2), (right, 2), (2, bottom), (right, bottom)]
        spots.append((shot.width // 2, shot.height // 2))
        return all(nx.near(shot.pixel(*spot), color) for spot in spots)

    def output(color, what: str, keyboard: int = window) -> None:
        nx.wait_until(lambda: covered(color), 10, what)
        if nx.focused() != keyboard:
            raise nx.Failure(f"{what}: Sela's own window lost the keyboard")

    def operator(what: str) -> None:
        nx.wait_until(lambda: app.audience(0) is None, 10, what)
        if any(covered(color) for color in (*COLORS.values(), BLACK)):
            raise nx.Failure(f"{what}: the screen is still covered")

    def switch(source: int = window) -> None:
        time.sleep(0.4)  # Sooner after the last press it counts as held down.
        nx.press(source, "ctrl+space")

    click("Media")
    for name in COLORS:
        found = nx.wait_until(
            lambda name=name: next(
                (
                    c
                    for a, c in app.controls(window).items()
                    if a.startswith("image-") and c.name == name
                ),
                None,
            ),
            15,
            name,
        )
        nx.click(window, *found.center)
        click("add-to-schedule")
    control("schedule-item-2")
    click("schedule-item-0")
    nx.press(window, "shift+Down", "shift+Down")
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
    time.sleep(3)
    click("go-live")
    time.sleep(1.5)
    operator("1. Live output on")
    session.save(nx.capture_root(), "01-aside")

    place = control("live-output").center
    switch()
    output(RED, "2. in front")
    session.save(nx.capture_root(), "02-in-front")
    nx.tool("xdotool", "mousemove", *map(str, nx._screen(window, *place)))
    nx.tool("xdotool", "click", "1")
    time.sleep(1)
    output(RED, "2. after a click")

    nx.press(window, "Right")
    output(GREEN, "3. Right")
    nx.press(window, "ctrl+b")
    output(BLACK, "3. Black")
    nx.press(window, "ctrl+b")
    output(GREEN, "3. Black off")

    switch()
    operator("4. aside")
    nx.press(window, "Right")
    time.sleep(1)
    shot = nx.capture_root()
    aside = shot.pixel(shot.width // 2, shot.height // 2)
    switch()
    seen = []
    end = time.monotonic() + 1.5
    while time.monotonic() < end:
        shot = nx.capture_root()
        seen.append(shot.pixel(shot.width // 2, shot.height // 2))
    summary["captures while coming in front"] = len(seen)
    if any(not nx.near(color, aside) and not nx.near(color, BLUE) for color in seen):
        raise nx.Failure("4. the slide before flashed")
    output(BLUE, "4. the slide sent meanwhile")
    switch()
    operator("4. aside again")

    click("Songs")
    click("song-search")
    switch()
    output(BLUE, "5. from the search box")
    switch()
    operator("5. aside from the search box")
    nx.press(window, "Escape")
    click("new-menu")
    click("new-presentation-menu")
    editor = app.new_window([window], 15)
    nx.activate(editor)
    time.sleep(1)
    switch(editor)
    output(BLUE, "5. from the editor", editor)
    switch(editor)
    operator("5. aside from the editor")
    nx.press(editor, "ctrl+q")
    nx.wait_until(lambda: not nx.window_exists(editor), 10, "the editor closes")
    nx.activate(window)

    pid, _ = (switch(), app.audience(10))[1]
    output(BLUE, "6. in front")
    os.kill(pid, signal.SIGSTOP)
    asked = time.monotonic()
    switch()
    operator("6. a hung output")
    summary["hung output gone after seconds"] = round(time.monotonic() - asked, 1)
    time.sleep(1)
    session.save(nx.capture_root(), "03-hung-ended")

    click("live-output")
    click("live-output")
    time.sleep(3)
    click("go-live")
    time.sleep(1)
    switch()
    found = app.audience(10)
    if not found:
        raise nx.Failure("7. no output in front")
    app.process.kill()
    app.process.wait(10)
    if not nx.wait_dead(found[0], 10):
        raise nx.Failure("7. the output outlived its operator")
    return "one monitor: in front and aside, with the keyboard kept"


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1280x800")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "one-monitor-x11", options=options))
