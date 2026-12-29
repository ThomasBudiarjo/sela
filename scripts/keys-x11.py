#!/usr/bin/env python3
"""Linux/X11 native E2E for the keys of a service and Go Back (M1-03b;
docs/operator-shell.md "Slide numbers, alert keys and Go Back").

Usage: python3 scripts/keys-x11.py [--display :123 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

A presentation of a red, a green and a blue slide, and a song over black, so
the audience's own pixels say what is live. Checks, in order:

1. 3 and Enter send the third slide, 9 and Enter nothing.
2. A song goes live and Live offers Go Back; the button returns to the third
   slide, and so does the row of the Live menu after another song.
3. Ctrl+N opens Alerts with the cursor in Nursery: a call reaches the audience.
4. Ctrl+M asks for a message; what is typed reaches the audience with OK only.
5. Ctrl+F says that Foldback is off, and the audience keeps its picture.
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

COLORS = {"A Red": (200, 20, 20), "B Green": (20, 140, 40), "C Blue": (20, 60, 200)}
RED, GREEN, BLUE = COLORS.values()
BLACK = (0, 0, 0)


def body(session: nx.Session) -> str:
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    profile.mkdir(parents=True)
    nx.seed_library(
        profile / "library.sqlite", "--second-song", seed=session.args.seed
    )
    images = profile / "Resources" / "Images"
    images.mkdir(parents=True, exist_ok=True)
    for name, color in COLORS.items():
        nx.solid_png(images / f"{name}.png", 320, 180, color)
    app = session.app([], name="keys", scratch=scratch)
    window = app.window()
    nx.resize(window, 1280, 800)
    time.sleep(1.5)

    def control(aid: str) -> nx.Control:
        return nx.wait_until(
            lambda: app.controls(window).get(aid), 15, f"control {aid}"
        )

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    def named(prefix: str, name: str) -> nx.Control:
        def find():
            found = app.controls(window).items()
            return next(
                (c for a, c in found if a.startswith(prefix) and c.name == name), None
            )

        return nx.wait_until(find, 15, f"{prefix}… {name}")

    def middle() -> tuple[int, int, int]:
        """Left of the words and between the alerts."""
        shot = nx.capture(screen)
        return shot.pixel(shot.width // 24, shot.height // 2)

    def audience(color, what: str) -> None:
        nx.wait_until(lambda: nx.near(middle(), color), 15, what)

    def song(title: str) -> None:
        nx.double_click(window, *named("song-", title).center)
        audience(BLACK, title)

    click("Media")
    for name in COLORS:
        nx.click(window, *named("image-", name).center)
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
    click("Songs")
    click("live-output")
    _, screen = app.audience(30)

    # 1. A number and Enter.
    click("schedule-item-0")
    click("go-live")
    audience(RED, "the first slide")
    nx.press(window, "3", "Return")
    audience(BLUE, "3 and Enter")
    nx.press(window, "9", "Return")
    time.sleep(1.5)
    audience(BLUE, "a number without a slide")
    if "live-go-back" in app.controls(window):
        raise nx.Failure("Go Back with nothing to go back to")

    # 2. Go Back.
    song("Quiet Canticle")
    button = control("live-go-back").name
    session.summary["button"] = button
    if "Slide 3 of 3" not in button:
        raise nx.Failure(f"the button says {button!r}")
    session.save(window, "01-go-back")
    click("live-go-back")
    audience(BLUE, "Go Back")
    nx.press(window, "Left")
    audience(GREEN, "Left after Go Back")
    song("Signal Hymn")
    click("bar-live")
    click("bar-live-go-back")
    audience(GREEN, "Go Back in the menu")
    nx.wait_until(
        lambda: "live-go-back" not in app.controls(window), 10, "no button any more"
    )

    # 3. and 4. Alerts, read as what differs from the slide.
    plain = nx.capture_stable(screen)
    nx.press(window, "ctrl+n")
    control("alerts-nursery-input")
    nx.type_text(window, "47")
    time.sleep(0.6)
    if nx.capture_stable(screen).rgb != plain.rgb:
        raise nx.Failure("typing a call changed the audience")
    nx.press(window, "Return")
    nx.wait_until(lambda: nx.capture(screen).rgb != plain.rgb, 10, "the nursery call")
    called = nx.capture_stable(screen)
    nx.press(window, "ctrl+m")
    control("alert-message-input")
    nx.type_text(window, "Blue car lights are on")
    time.sleep(0.6)
    if nx.capture_stable(screen).rgb != called.rgb:
        raise nx.Failure("typing a message changed the audience")
    session.save(window, "02-message")
    nx.press(window, "Return")
    nx.wait_until(lambda: nx.capture(screen).rgb != called.rgb, 10, "the message")
    audience(GREEN, "the slide stays under the alerts")

    # 5. The stage has no output here.
    nx.press(window, "Escape", "ctrl+f")
    time.sleep(0.8)
    if "stage-message-input" in app.controls(window):
        raise nx.Failure("a stage message without Foldback")
    session.save(window, "03-foldback-off")
    audience(GREEN, "the slide after Ctrl+F")
    session.close_app(app)
    return (
        "a number and Enter send that slide; Go Back returns to the slide a "
        "presentation was left at, from its button and the menu; Ctrl+N and Ctrl+M "
        "bring alerts to the audience, Ctrl+F says that Foldback is off"
    )


sys.exit(nx.main(body, __doc__, "keys-x11"))
