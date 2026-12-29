#!/usr/bin/env python3
"""Linux/X11 native E2E for presentations made of images and videos that play
one after another (M4-02, M2-06; docs/media.md "Playlists").

Usage: python3 scripts/playlist-x11.py [--display :123 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

Needs the pinned LGPL FFmpeg in the development folder (`scripts/fetch-ffmpeg`).
A red and a blue picture and an original 3 s clip (green box over navy) are in
the profile, whose slides change without a transition. Checks, in order:

1. The three are items of the Schedule. Selected together, their menu combines
   them into one, whose dialog opens.
2. In the dialog the pictures get two seconds each ("Use for All Images"), the
   video goes on when it ends, and the presentation loops.
3. Go Live once: the audience shows red, the whole clip, blue, and red again,
   for two and a half rounds, read from its own pixels about 25 times a second.
   The pictures stay two seconds and the clip its three, and the audience never
   shows anything else in between, not a moment of black either.
4. A picture dropped on the item becomes its fourth slide, and Live goes on
   with the three it has. The box goes to the far right in every round.
5. Another item goes live: nothing follows it by itself any more.
6. Saved, closed and started again, the item still has its times and loops.

X11 differences: software Vulkan (lavapipe) renders and FFmpeg decodes on the
CPU, so the times between two slides are longer here than with a graphics
card. The names, the dialog and the shortest time of a picture are best guesses
(docs/reference-observations.md EW8-OBS-105 and 106).
"""

from __future__ import annotations

import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

REPO = Path(__file__).resolve().parent.parent
FFMPEG = REPO / ".amp/in/ffmpeg/n8.1.3-lgpl/bin/ffmpeg"
NAVY = (0x20, 0x30, 0x60)
COLORS = {"Red": (200, 20, 20), "Blue": (20, 60, 220), "Yellow": (230, 200, 20)}


def make_clip(out: Path) -> Path:
    if not FFMPEG.is_file():
        raise nx.EnvironmentProblem(f"missing {FFMPEG}; run scripts/fetch-ffmpeg first")
    graph = (
        "color=c=0x203060:size=640x360:rate=30:d=3[bg];"
        "color=c=0x00ff00:size=80x80:rate=30[box];"
        "[bg][box]overlay=x='t*180':y=30:shortest=1"
    )
    command = [str(FFMPEG), "-loglevel", "error", "-nostdin", "-y"]
    command += ["-filter_complex", graph, "-c:v", "libvpx-vp9", "-deadline"]
    command += ["realtime", "-cpu-used", "8", "-b:v", "300k", str(out)]
    done = subprocess.run(
        command, check=False, capture_output=True, text=True, timeout=60
    )
    if done.returncode != 0:
        raise nx.EnvironmentProblem(f"making the clip failed: {done.stderr.strip()}")
    return out


def shown(shot: nx.Image) -> str:
    """What the lower half of the audience is, where the box never is."""
    pixel = shot.pixel(shot.width // 2, shot.height * 3 // 4)
    for name, color in {**COLORS, "clip": NAVY}.items():
        if nx.near(pixel, color, 24):
            return name
    return f"other {pixel}"


def box_x(shot: nx.Image) -> int:
    row = range(shot.width - 1, 0, -4)
    y = shot.height // 5
    return next((x for x in row if nx.near(shot.pixel(x, y), (0, 255, 0), 60)), 0)


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    profile.mkdir(parents=True)
    clip = make_clip(scratch / "motion.webm")
    nx.seed_library(
        profile / "library.sqlite", "--video-song", str(clip), seed=session.args.seed
    )
    # Cuts, so every color belongs to one slide and has a time of its own.
    (profile / "settings.txt").write_text(
        "sela-settings 1\ntransition_slide=none,500,50,left-down,0,0,0\n"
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
        time.sleep(0.4)

    def tile(name: str) -> nx.Control:
        def find():
            found = app.controls(window).items()
            return next(
                (c for a, c in found if a.startswith("image-") and c.name == name), None
            )

        return nx.wait_until(find, 15, f"the tile of {name}")

    def watch(screen: int, seconds: float) -> list[tuple[str, float, int]]:
        """(what, seconds, farthest box) of everything the audience showed."""
        seen: list[tuple[str, float, int]] = []
        begun = time.monotonic()
        since = begun
        while time.monotonic() - begun < seconds:
            shot = nx.capture(screen)
            now, what, box = time.monotonic(), shown(shot), box_x(shot)
            if seen and seen[-1][0] == what:
                seen[-1] = (what, now - since, max(seen[-1][2], box))
            else:
                since = now
                seen.append((what, 0.0, box))
            time.sleep(0.02)
        return seen

    # 1. Three items, one presentation.
    app, window = start("first")
    click("Media")
    nx.click(window, *tile("Red").center)
    click("add-to-schedule")
    click("media-category-videos")
    click("video-0")
    click("add-to-schedule")
    click("media-category-images")
    nx.click(window, *tile("Blue").center)
    click("add-to-schedule")
    control("schedule-item-2")
    click("schedule-item-0")
    nx.press(window, "shift+Down", "shift+Down")
    nx.right_click(window, *control("schedule-item-0").center)
    time.sleep(0.5)
    session.save(window, "01-menu")
    click("item-menu-combine")
    control("playlist-dialog")

    # 2. Times and the loop.
    nx.type_text(window, "Before the service")
    click("playlist-slide-0")
    click("playlist-advance")
    click("playlist-advance-2")
    for _ in range(3):
        click("playlist-shorter")
    click("playlist-all")
    click("playlist-slide-1")
    click("playlist-advance")
    click("playlist-advance-1")
    click("playlist-loop")
    time.sleep(0.5)
    session.save(window, "02-dialog")
    rows = [control(f"playlist-slide-{n}").name for n in range(3)]
    summary["slides"] = rows
    if rows != ["Red, 0:02", "sela-motion, Automatic", "Blue, 0:02"]:
        raise nx.Failure(f"the dialog lists {rows}")
    click("dialog-confirm")
    nx.wait_until(
        lambda: control("schedule-item-0").name == "Before the service",
        10,
        "one item under its new name",
    )
    if "schedule-item-1" in app.controls(window):
        raise nx.Failure("the combined items must leave the Schedule")

    # 3. Round and round.
    click("live-output")
    _, screen = app.audience(30)
    click("go-live")
    nx.wait_until(lambda: shown(nx.capture(screen)) == "Red", 20, "the first picture")
    seen = watch(screen, 20)
    summary["shown"] = [(what, round(length, 2)) for what, length, _ in seen]
    order = [what for what, _, _ in seen]
    round_trip = ["Red", "clip", "Blue"] * 4
    if order != round_trip[: len(order)] or len(order) < 7:
        raise nx.Failure(f"the audience showed {summary['shown']}")
    # The last one was still on, and the first had begun before.
    for what, length, box in seen[1:-1]:
        least, most = (2.7, 4.2) if what == "clip" else (1.9, 3.2)
        if not least <= length <= most:
            raise nx.Failure(f"{what} stayed {length:.2f} s: {summary['shown']}")
        if what == "clip" and box < nx.capture(screen).width * 0.85:
            raise nx.Failure(f"the clip did not play to its end (box {box})")
    session.save(window, "03-live")

    # 4. A fourth slide for the item, not for Live.
    nx.drag(window, tile("Yellow").center, control("schedule-item-0").center)
    nx.wait_until(
        lambda: "preview-slide-3" in app.controls(window), 10, "a fourth slide"
    )
    time.sleep(0.5)
    session.save(window, "04-fourth")
    if "schedule-item-1" in app.controls(window):
        raise nx.Failure("the picture must join the item, not stand beside it")
    after = [what for what, _, _ in watch(screen, 9)]
    if "Yellow" in after or not {"Red", "clip", "Blue"} <= set(after):
        raise nx.Failure(f"Live must go on with its own three, not {after}")

    # 5. Another item ends it.
    nx.double_click(window, *tile("Yellow").center)
    nx.wait_until(lambda: shown(nx.capture(screen)) == "Yellow", 15, "Yellow")
    still = [what for what, _, _ in watch(screen, 5)]
    if still != ["Yellow"]:
        raise nx.Failure(f"after another item went live the audience showed {still}")

    # 6. It comes back with its times after a restart.
    nx.press(window, "ctrl+s")
    saved = scratch / "service.selaschedule"
    app.drive_file_dialog(saved)
    nx.wait_until(saved.is_file, 10, "the schedule file")
    nx.activate(window)
    time.sleep(1)
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)
    app, window = start("next")
    nx.press(window, "ctrl+o")
    app.drive_file_dialog(saved)
    nx.activate(window)
    app.leave_schedule_check(window)
    click("schedule-item-0")
    nx.wait_until(lambda: "preview-slide-3" in app.controls(window), 10, "its slides")
    nx.press(window, "shift+F10")
    time.sleep(0.6)
    click("item-menu-edit")
    rows = [control(f"playlist-slide-{n}").name for n in range(4)]
    session.save(window, "05-reopened")
    if rows != [
        "Red, 0:02",
        "sela-motion, Automatic",
        "Blue, 0:02",
        "Yellow, On Click",
    ]:
        raise nx.Failure(f"after a restart the dialog lists {rows}")
    nx.press(window, "Escape", "ctrl+q")
    app.wait_exit()
    return "red, clip and blue went round by themselves until another item went live"


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "playlist"))
