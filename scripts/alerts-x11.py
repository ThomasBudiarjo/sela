#!/usr/bin/env python3
"""Linux/X11 native check: public alerts over the audience output (M3-04) with
the real renderer, next to a stage output that must never show them.

Built on the shared harness (scripts/native_x11.py, docs/e2e-linux.md).

Usage: python3 scripts/alerts-x11.py [--display :122 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR] [--build]

The profile gives nursery calls a blue box that goes after 12 seconds, and
messages a yellow band at the fastest speed. With a song live:

1. Typing a call changes no audience pixel; Enter puts it in its corner and
   leaves the slide alone. A message moves along the bottom edge.
2. Clear takes the slide and leaves the alerts. Black covers everything, and
   both are back after it. The stage shows neither color at any time.
3. The operator process is stopped with SIGSTOP: the message ends its last
   pass and the call its time on the audience all the same. After SIGCONT the
   panel is empty.
4. Live off and on again brings no alert back.
5. A template is made: red, standing still, until removed. Making it changes no
   audience pixel. Picked from the menu it shows and does not move. After a
   restart it is still in the menu, and nothing is on the audience until it is
   picked again.
6. A message with a 12 second countdown token, until the token expires. With the
   operator stopped by SIGSTOP the time goes on and the message ends with it.
7. A service that starts in 3 minutes is set in Options. A countdown to its start
   goes on second by second over an unchanged slide, and the service is in the
   settings file.
8. In a 720 px window with Indonesian labels every toolbar and panel control
   lies inside the window.
"""

from __future__ import annotations

import os
import signal
import sys
import time
from datetime import datetime, timedelta
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

BLUE = (29, 78, 216)
YELLOW = (250, 204, 21)
SETTINGS = """sela-settings 1
stage_enabled=1
alert_nursery_box=1d4ed8,100
alert_message_box=facc15,100
alert_speed=10
alert_remove_after=12
"""


def body(session):
    def new_profile(settings):
        scratch = session.temp()
        profile = scratch / "data" / "sela"
        profile.mkdir(parents=True)
        nx.seed_library(profile / "library.sqlite", seed=session.args.seed)
        (profile / "settings.txt").write_text(settings)
        return scratch

    def start(name, scratch):
        env = {"SELA_STAGE_MONITOR": "window"}
        app = session.app([], name=name, scratch=scratch, portal=False, env=env)
        return app, app.window()

    def click(aid):
        nx.click(window, *app.control(aid, window).center)
        time.sleep(0.3)

    def seen(wid, wanted, what, timeout=10):
        """Waits until `wid` shows (blue box, yellow band) as `wanted`."""

        def probe():
            image = nx.capture(wid)
            colors = [image.count(c, tolerance=12) > 50 for c in (BLUE, YELLOW)]
            return image if colors == list(wanted) else None

        return nx.wait_until(probe, timeout, what)

    def slide(image):
        """The middle of the picture, clear of both alerts."""
        third = image.height // 3
        return image.crop(0, third, image.width, third).digest()

    def go_live():
        """The first song on both outputs: audience, stage, its picture."""
        nx.resize(window, 1280, 800)
        nx.wait_until(lambda: "song-0" in app.controls(window), 15, "the song list")
        click("live-output")
        _, audience = app.audience(20) or (0, 0)
        _, stage = app.stage(20) or (0, 0)
        if not audience or not stage:
            raise nx.Failure(f"both outputs must open: {app.log()}")
        click("song-0")
        time.sleep(1)
        click("go-live")
        time.sleep(1.5)
        live = nx.capture_stable(audience)
        if live.brightest() < 200:
            raise nx.Failure("no slide on the audience output")
        return audience, stage, live

    app, window = start("alerts", new_profile(SETTINGS))
    audience, stage, live = go_live()

    click("alerts")
    nx.type_text(window, "214")
    time.sleep(0.5)
    if nx.capture(audience).digest() != live.digest():
        raise nx.Failure("typing a nursery call changed the audience")
    session.save(window, "typed")
    nx.press(window, "enter")
    called = seen(audience, (True, False), "the call on the audience")
    if slide(called) != slide(live):
        raise nx.Failure("the call changed the slide")
    click("alerts-message-menu")
    click("alerts-new-message")
    nx.type_text(window, "Please move the blue car")
    if nx.capture(audience).count(YELLOW, tolerance=12):
        raise nx.Failure("typing a message changed the audience")
    nx.press(window, "enter")
    both = seen(audience, (True, True), "the message on the audience")
    session.save(both, "audience-both")
    session.save(window, "panel")
    time.sleep(0.5)
    if nx.capture(audience).digest() == both.digest():
        raise nx.Failure("the message does not move")

    click("mask-clear")
    cleared = seen(audience, (True, True), "alerts over Clear")
    nx.wait_until(
        lambda: slide(nx.capture(audience)) != slide(live), 5, "the slide cleared"
    )
    session.save(cleared, "audience-clear")
    click("mask-black")
    black = seen(audience, (False, False), "Black over the alerts")
    if black.brightest() > 8:
        raise nx.Failure("Black is not black")
    if nx.capture(stage).count(BLUE, tolerance=12):
        raise nx.Failure("the stage shows a public alert")
    click("mask-black")
    seen(audience, (True, True), "the alerts back after Black")
    click("mask-clear")

    # The renderer keeps time while the operator hangs.
    click("alerts-fewer")
    click("alerts-fewer")
    os.kill(app.pid, signal.SIGSTOP)
    try:
        for _ in range(10):
            on_stage = nx.capture(stage)
            for color in (BLUE, YELLOW):
                if on_stage.count(color, tolerance=12) > 50:
                    raise nx.Failure("the stage shows a public alert")
            time.sleep(0.1)
        ended = seen(audience, (False, False), "both alerts ended", 30)
    finally:
        os.kill(app.pid, signal.SIGCONT)
    if slide(ended) != slide(live):
        raise nx.Failure("the slide did not survive the alerts")
    nx.wait_until(
        lambda: (
            "alerts-no-nursery" in (found := app.controls(window))
            and "alerts-no-messages" in found
        ),
        10,
        "an empty panel after the stall",
    )

    click("alerts-nursery-input")
    nx.type_text(window, "77")
    nx.press(window, "enter")
    seen(audience, (True, False), "a new call")
    click("live-output")
    time.sleep(1)
    click("live-output")
    _, audience = app.audience(20) or (0, 0)
    end = time.monotonic() + 3
    while time.monotonic() < end:
        if nx.capture(audience).count(BLUE, tolerance=12):
            raise nx.Failure("an alert of the old session came back")
        time.sleep(0.2)
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)

    scratch = new_profile(SETTINGS)
    app, window = start("template", scratch)
    audience, stage, live = go_live()
    click("alerts")
    click("alerts-message-menu")
    click("alerts-templates")
    click("template-add")
    nx.type_text(window, "Lunch")
    click("template-text")
    nx.type_text(window, "Lunch is ready in the hall")
    click("template-color")
    # The color's name is its value, such as "#E83030".
    name = app.control("template-color-37", window).name
    red = tuple(bytes.fromhex(name.removeprefix("#")))
    click("template-color-37")
    click("template-method")
    click("template-method-0")
    click("template-count")
    click("template-count-9")
    session.save(window, "template-edit")
    click("dialog-confirm")
    nx.wait_until(
        lambda: "template-edit" in app.controls(window), 10, "the saved template"
    )
    session.save(window, "template-list")
    click("dialog-cancel")
    if nx.capture(audience).digest() != live.digest():
        raise nx.Failure("making a template changed the audience")

    def pick_template():
        click("alerts-message-menu")
        click("alerts-template-0")
        seen(audience, (False, True), "the template on the audience")
        shown = nx.capture_stable(audience)
        if shown.count(red, tolerance=12) < 50:
            raise nx.Failure(f"the template is not drawn in {name}")
        time.sleep(1)
        if nx.capture(audience).digest() != shown.digest():
            raise nx.Failure("a static template moves")
        if slide(shown) != slide(live):
            raise nx.Failure("the template changed the slide")
        if nx.capture(stage).count(YELLOW, tolerance=12) > 50:
            raise nx.Failure("the stage shows a template")
        return shown

    session.save(pick_template(), "audience-template")
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the template run must exit cleanly")
    session.close_app(app)

    app, window = start("template-again", scratch)
    audience, stage, live = go_live()
    if live.count(YELLOW, tolerance=12):
        raise nx.Failure("an alert came back after a restart")
    click("alerts")
    pick_template()
    click("alerts-message-remove-0")
    seen(audience, (False, False), "the template taken away")

    click("alerts-message-menu")
    click("alerts-templates")
    click("template-add")
    nx.type_text(window, "Start")
    click("template-text")
    nx.type_text(window, "Starts in ")
    click("template-tokens")
    click("template-token-add")
    nx.type_text(window, "Timer")
    click("token-type")
    click("token-type-6")
    click("token-period")
    nx.press(window, "ctrl+a")
    nx.type_text(window, "00:12")
    session.save(window, "token")
    click("dialog-confirm")
    nx.wait_until(
        lambda: "template-tokens" in app.controls(window), 10, "the saved token"
    )
    click("template-method")
    click("template-method-0")
    click("template-count")
    click("template-count-10")
    session.save(window, "countdown-edit")
    click("dialog-confirm")
    nx.wait_until(
        lambda: "template-edit" in app.controls(window), 10, "the saved countdown"
    )
    click("dialog-cancel")
    click("alerts-message-menu")
    begun = time.monotonic()
    click("alerts-template-1")
    seen(audience, (False, True), "the countdown on the audience")
    os.kill(app.pid, signal.SIGSTOP)
    try:
        first = nx.capture(audience)
        session.save(first, "audience-countdown")
        for _ in range(3):
            before = nx.capture(audience).digest()
            nx.wait_until(
                lambda before=before: nx.capture(audience).digest() != before,
                2,
                "the next second",
            )
        if slide(nx.capture(audience)) != slide(live):
            raise nx.Failure("the countdown changed the slide")
        seen(audience, (False, False), "the end of the countdown", 20)
        lasted = time.monotonic() - begun
    finally:
        os.kill(app.pid, signal.SIGCONT)
    if not 11.5 < lasted < 15:
        raise nx.Failure(f"12 seconds took {lasted:.1f}")
    nx.wait_until(
        lambda: "alerts-no-messages" in app.controls(window), 10, "an empty panel"
    )

    begins = datetime.now() + timedelta(minutes=3)
    times = [f"{at:%H:%M:%S}" for at in (begins, begins + timedelta(hours=1))]
    nx.press(window, "alt+e")
    nx.press(window, "up")
    nx.press(window, "Return")
    nx.wait_until(
        lambda: "options-section-service-intervals" in app.controls(window),
        10,
        "Options",
    )
    click("options-section-service-intervals")
    click("service-add")
    click("service-day-0")
    click(f"service-day-0-{begins.weekday()}")
    for field, text in zip(("service-start-0", "service-stop-0"), times, strict=True):
        click(field)
        nx.press(window, "ctrl+a")
        nx.type_text(window, text)
    session.save(window, "services")
    click("dialog-confirm")
    line = f"service={begins:%a} {times[0]} {times[1]}"
    settings = scratch / "data" / "sela" / "settings.txt"
    nx.wait_until(
        lambda: line in settings.read_text().splitlines(), 10, "the stored service"
    )
    click("alerts-message-menu")
    click("alerts-templates")
    click("template-add")
    nx.type_text(window, "Worship")
    click("template-text")
    nx.type_text(window, "Service in ")
    click("template-tokens")
    click("template-token-add")
    nx.type_text(window, "Service")
    click("token-type")
    click("token-type-2")
    session.save(window, "service-token")
    click("dialog-confirm")
    nx.wait_until(
        lambda: "template-tokens" in app.controls(window), 10, "the service token"
    )
    click("template-method")
    click("template-method-0")
    click("dialog-confirm")
    nx.wait_until(
        lambda: "template-use" in app.controls(window), 10, "the service template"
    )
    click("template-use")
    seen(audience, (False, True), "the service countdown on the audience")
    session.save(nx.capture(audience), "audience-service")
    for _ in range(3):
        before = nx.capture(audience).digest()
        nx.wait_until(
            lambda before=before: nx.capture(audience).digest() != before,
            2,
            "the next second to the service",
        )
    if slide(nx.capture(audience)) != slide(live):
        raise nx.Failure("the service countdown changed the slide")
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the second template run must exit cleanly")
    session.close_app(app)

    app, window = start("indonesian", new_profile(SETTINGS + "language=id\n"))
    nx.resize(window, 1280, 800)
    nx.wait_until(lambda: "song-0" in app.controls(window), 15, "the song list")
    click("live-output")
    if not app.audience(20):
        raise nx.Failure(f"no audience output: {app.log()}")
    click("song-0")
    click("alerts")
    nx.type_text(window, "214")
    nx.press(window, "enter")
    width, _ = nx.resize(window, 720, 440)
    time.sleep(0.5)
    session.save(window, "narrow-indonesian")
    found = app.controls(window)
    inside = [
        "new-menu",
        "assistant",
        "go-live",
        "mask-clear",
        "live-output",
        "alerts-panel",
        "alerts-hide",
        "alerts-next",
    ]
    edges = {aid: (found[aid].x, found[aid].x + found[aid].width) for aid in inside}
    out = {aid: e for aid, e in edges.items() if e[0] < 0 or e[1] > width}
    panel = edges["alerts-panel"]
    if out or edges["alerts-next"][1] > panel[1]:
        raise nx.Failure(f"controls outside the window or panel: {edges}")
    nx.press(window, "ctrl+q")
    app.wait_exit()
    return {"narrow": edges, "countdown": round(lasted, 1)}


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "alerts"))
