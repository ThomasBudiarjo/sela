#!/usr/bin/env python3
"""Linux/X11 native E2E for transitions (M0-07e; docs/delivery.md
"Transitions"): the audience's own pixels while a picture changes.

Usage: python3 scripts/transitions-x11.py [--display :123 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

Needs the pinned LGPL FFmpeg in the development folder (`scripts/fetch-ffmpeg`).
A red, a blue and a yellow picture and an original 6 s clip (green box moving
over navy) are in the profile. Checks, in order:

1. As installed, red blends into blue in about half a second: the red only
   falls, the blue only rises, and nothing else is ever seen.
2. Black blends too, and has begun with the first frame after the key.
3. Options: Slide becomes Push over two seconds, Black becomes None, Clear is
   a Wipe. The dialog keeps them; the page is captured while it plays.
4. Blue pushes red out to the left: one edge crosses the output, red before it
   and blue behind it, in about two seconds.
5. Yellow goes live in the middle of the next push: what was on the output is
   pushed out by yellow. The output never jumps to a picture it did not reach.
6. Black in the middle of a push is there at once.
7. The clip is pushed out by a picture and goes on playing on its way.
8. After a restart, before any slide, the logo blends in and out, and the
   renderer is at rest after it. The first change of slides is a push again.
9. With Live on, another profile is chosen whose slides change with None: the
   same renderer cuts from then on.

X11 differences: software Vulkan draws fewer frames a second than a graphics
card, so only times and orders are checked, not smoothness.
"""

from __future__ import annotations

import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

REPO = Path(__file__).resolve().parent.parent
FFMPEG = REPO / ".amp/in/ffmpeg/n8.1.3-lgpl/bin/ffmpeg"
NAVY = (0x20, 0x30, 0x60)
RED, BLUE, YELLOW = (200, 20, 20), (20, 60, 220), (230, 200, 20)
COLORS = {"Red": RED, "Blue": BLUE, "Yellow": YELLOW}
BLACK = (0, 0, 0)
# Share of one processor the renderer may use while nothing changes.
MAX_REST = 0.15


def make_clip(out: Path) -> Path:
    if not FFMPEG.is_file():
        raise nx.EnvironmentProblem(f"missing {FFMPEG}; run scripts/fetch-ffmpeg first")
    graph = (
        "color=c=0x203060:size=640x360:rate=30:d=6[bg];"
        "color=c=0x00ff00:size=640x40:rate=30[bar];"
        "[bg][bar]overlay=x=0:y='t*50':shortest=1"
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


def cpu(pid: int) -> float:
    """Seconds of processor time the process has used."""
    fields = Path(f"/proc/{pid}/stat").read_text().rpartition(")")[2].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def film(screen: int, seconds: float) -> list[tuple[float, nx.Image]]:
    """Everything the audience showed, with the time since the call."""
    shots, begun = [], time.monotonic()
    while (now := time.monotonic() - begun) < seconds:
        shots.append((now, nx.capture(screen)))
        time.sleep(0.01)
    return shots


def columns(shot: nx.Image) -> list[tuple[int, int, int]]:
    """Forty places from left to right, in the middle of the output."""
    return [
        shot.pixel(shot.width * (2 * n + 1) // 80, shot.height // 2) for n in range(40)
    ]


def moving(shots, before, after) -> list[tuple[float, nx.Image]]:
    """The shots between two pictures of one color each."""
    return [
        (at, shot)
        for at, shot in shots
        if not all(nx.near(c, before) for c in columns(shot))
        and not all(nx.near(c, after) for c in columns(shot))
    ]


def edge(shot: nx.Image, before, after) -> int:
    """How many of the forty places still show `before`; every other one has to
    show `after`, and all of one stand on the same side."""
    row = columns(shot)
    old = [nx.near(color, before, 16) for color in row]
    count = sum(old)
    # One place may lie on the edge itself.
    strange = [
        color
        for color, was in zip(row, old, strict=True)
        if not was and not nx.near(color, after, 16)
    ]
    if len(strange) > 1 or old[:count].count(False) > 1:
        raise nx.Failure(f"not {before} left of {after}: {row}")
    return count


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    profile.mkdir(parents=True)
    clip = make_clip(scratch / "motion.webm")
    nx.seed_library(
        profile / "library.sqlite", "--video-song", str(clip), seed=session.args.seed
    )
    (profile / "logo.txt").write_text("Yellow.png\n")
    cuts = scratch / "data" / "sela-profiles" / "Cuts"
    cuts.mkdir(parents=True)
    nx.seed_library(cuts / "library.sqlite", seed=session.args.seed)
    (cuts / "settings.txt").write_text(
        "sela-settings 1\ntransition_slide=none,500,50,left-down,0,0,0\n"
    )
    (cuts.parent / "profiles.txt").write_text(
        f"sela-profiles 1\ncurrent={profile}\n"
        f"profile={profile}\tDefault\nprofile={cuts}\tCuts\n"
    )
    for folder in (profile, cuts):
        images = folder / "Resources" / "Images"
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

    def tile(name: str) -> tuple[int, int]:
        def find():
            found = app.controls(window).items()
            return next(
                (
                    c
                    for a, c in found
                    # The logo's tile says so behind its name.
                    if a.startswith("image-") and c.name.split(" · ")[0] == name
                ),
                None,
            )

        return nx.wait_until(find, 15, f"the tile of {name}").center

    def steady(color, what: str) -> None:
        nx.wait_until(
            lambda: all(nx.near(c, color) for c in columns(nx.capture(screen))),
            15,
            what,
        )

    def live(name: str) -> None:
        nx.double_click(window, *places[name])

    # 1. As installed.
    app, window = start("first")
    click("Media")
    places = {name: tile(name) for name in COLORS}
    click("live-output")
    _, screen = app.audience(30)
    live("Red")
    steady(RED, "red")
    time.sleep(0.5)
    live("Blue")
    blend = moving(film(screen, 2.5), RED, BLUE)
    if len(blend) < 3:
        raise nx.Failure(f"only {len(blend)} frames between red and blue")
    length = blend[-1][0] - blend[0][0]
    summary["blend"] = {"frames": len(blend), "seconds": round(length, 2)}
    session.save(blend[len(blend) // 2][1], "01-blend")
    colors = [shot.center() for _, shot in blend]
    for channel, sign in ((0, -1), (2, 1)):
        values = [sign * color[channel] for color in colors]
        if values != sorted(values):
            raise nx.Failure(f"channel {channel} went back: {colors}")
    for (_, shot), color in zip(blend, colors, strict=True):
        if any(not nx.near(c, color, 6) for c in columns(shot)):
            raise nx.Failure(f"a blend is the same everywhere: {columns(shot)}")
    if not 0.2 <= length <= 0.9:
        raise nx.Failure(f"half a second took {length:.2f} s")
    steady(BLUE, "blue")

    # 2. Black, from the first frame on.
    nx.press(window, "ctrl+b", pause=0)
    dark = moving(film(screen, 1.5), BLUE, BLACK)
    if not dark:
        raise nx.Failure("Black must blend as well")
    summary["black_blend"] = [round(dark[0][0], 2), round(dark[-1][0], 2)]
    steady(BLACK, "black")
    nx.press(window, "ctrl+b")
    steady(BLUE, "blue again")

    # 3. The page.
    def pick(row: str, kind: int) -> None:
        click(f"options-transition-{row}")
        click("options-transition-kind")
        click(f"options-transition-kind-{kind}")

    nx.press(window, "alt+e", "up", "Return")
    click("options-tab-transitions")
    session.save(window, "02-page")
    pick("black", 0)
    pick("clear", 6)
    pick("slide", 4)
    # Its slider stands two stops behind the drop-down, 30 steps from 2 s.
    nx.press(window, "Tab", "Tab", *["Right"] * 30, pause=0.02)
    time.sleep(0.7)
    session.save(window, "03-playing")
    summary["rows"] = [
        control(f"options-transition-{row}").name
        for row in ("slide", "black", "clear", "logo")
    ]
    if summary["rows"] != [
        "Slide Transition, Push · 2.00 s",
        "Black Transition, None",
        "Clear Transition, Wipe · 0.50 s",
        "Logo Transition, Blend · 0.50 s",
    ]:
        raise nx.Failure(f"the page shows {summary['rows']}")
    click("dialog-confirm")
    time.sleep(0.5)

    def push(name: str, before, after, label: str) -> None:
        """All of one push to the left."""
        live(name)
        shots = moving(film(screen, 3.5), before, after)
        left = [edge(shot, before, after) for _, shot in shots]
        length = shots[-1][0] - shots[0][0]
        summary[label] = {"frames": len(shots), "seconds": round(length, 2)}
        session.save(shots[len(shots) // 2][1], label)
        if len(set(left)) < 5 or left != sorted(left, reverse=True):
            raise nx.Failure(f"{label}: the edge went {left}")
        if not 1.5 <= length <= 2.6:
            raise nx.Failure(f"{label}: two seconds took {length:.2f} s")

    # 4. One edge crosses the output.
    push("Red", BLUE, RED, "04-push")
    steady(RED, "red")

    # 5. Yellow comes before blue is there.
    live("Blue")
    nx.wait_until(
        lambda: 8 < edge(nx.capture(screen), RED, BLUE) < 30, 5, "half a push"
    )
    live("Yellow")
    shots = film(screen, 4)
    seen = [columns(shot) for _, shot in shots]
    named = [
        [next((n for n, c in COLORS.items() if nx.near(p, c, 16)), "?") for p in row]
        for row in seen
    ]
    both = [row for row in named if "Yellow" in row and set(row) - {"Yellow", "?"}]
    if not any({"Red", "Blue", "Yellow"} <= set(row) for row in both):
        raise nx.Failure(f"red and blue must go on from where they were: {both[:3]}")
    session.save(shots[named.index(both[len(both) // 3])][1], "05-interrupted")
    for row in named:
        if row.count("?") > 3:
            raise nx.Failure(f"a color that is none of the three: {row}")
        # Red, then blue, then yellow, each once.
        order = [name for name in dict.fromkeys(row) if name != "?"]
        if order != [name for name in COLORS if name in order]:
            raise nx.Failure(f"the output jumped: {row}")
    first = next(n for n, row in enumerate(named) if "Yellow" in row)
    if any("Yellow" not in row for row in named[first:]):
        raise nx.Failure("yellow went away again")
    steady(YELLOW, "yellow")

    # 6. Black does not wait for a push.
    live("Red")
    nx.wait_until(
        lambda: 8 < edge(nx.capture(screen), YELLOW, RED) < 30, 5, "half a push"
    )
    nx.press(window, "ctrl+b", pause=0)
    begun = time.monotonic()
    steady(BLACK, "black at once")
    summary["black_ms"] = round((time.monotonic() - begun) * 1000)
    if summary["black_ms"] > 400:
        raise nx.Failure(f"Black took {summary['black_ms']} ms")
    after = film(screen, 1)
    if any(shot.brightest() > 16 for _, shot in after):
        raise nx.Failure("the push came back over Black")
    nx.press(window, "ctrl+b")
    steady(RED, "red under it")

    # 7. The clip plays on while it goes.
    click("media-category-videos")
    nx.double_click(window, *control("video-0").center)
    nx.wait_until(
        lambda: (
            nx.near(nx.capture(screen).pixel(40, 8), NAVY, 24)
            and nx.near(nx.capture(screen).center(), NAVY, 24)
        ),
        15,
        "the clip",
    )
    click("media-category-images")
    places["Blue"] = tile("Blue")
    live("Blue")

    def bar(shot: nx.Image) -> int | None:
        """How low the green bar is where the clip still shows."""
        rows = range(shot.height)
        return next(
            (y for y in rows if nx.near(shot.pixel(4, y), (0, 255, 0), 60)), None
        )

    going = []
    for _, shot in film(screen, 3.5):
        row = [shot.pixel(shot.width * (2 * n + 1) // 80, 4) for n in range(40)]
        share = sum(nx.near(p, BLUE, 16) for p in row)
        if 4 < share < 38 and (low := bar(shot)) is not None:
            going.append((share, low))
            if len(going) == 4:
                session.save(shot, "06-clip-leaves")
    summary["clip_leaving"] = going
    lows = [low for _, low in going]
    if len(going) < 4 or lows != sorted(lows) or lows[-1] - lows[0] < 10:
        raise nx.Failure(f"the clip must play on its way out: {going}")
    steady(BLUE, "blue at the end")

    # 8. Kept.
    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)
    app, window = start("next")
    click("Media")
    places = {name: tile(name) for name in COLORS}
    click("live-output")
    renderer, screen = app.audience(30)
    time.sleep(1)
    nx.press(window, "ctrl+l")
    steady(YELLOW, "the logo")
    time.sleep(1)
    nx.press(window, "ctrl+l", pause=0)
    gone = moving(film(screen, 1.5), YELLOW, BLACK)
    steady(BLACK, "black without a slide")
    before = cpu(renderer)
    time.sleep(2)
    rest = (cpu(renderer) - before) / 2
    summary["logo_off_without_slide"] = {"frames": len(gone), "cpu": round(rest, 3)}
    if len(gone) < 3:
        raise nx.Failure(f"the logo must blend out, seen {len(gone)} frames")
    if rest > MAX_REST:
        raise nx.Failure(f"the renderer goes on drawing: {rest:.2f} of a processor")
    live("Red")
    steady(RED, "red after the restart")
    push("Blue", RED, BLUE, "07-after-restart")
    steady(BLUE, "blue")

    # 9. The rows of another profile reach the renderer that is running.
    nx.press(window, "alt+p")
    time.sleep(0.4)
    click("bar-profiles-1")
    time.sleep(2)
    if app.audience(5) != (renderer, screen):
        raise nx.Failure("the renderer must go on through the switch")
    steady(BLUE, "blue after the switch")
    click("Media")
    places = {name: tile(name) for name in COLORS}
    live("Yellow")
    between = moving(film(screen, 2.5), BLUE, YELLOW)
    summary["cut_after_switch"] = len(between)
    if between:
        raise nx.Failure(f"None must cut, yet {len(between)} frames lie between")
    steady(YELLOW, "yellow")
    nx.press(window, "ctrl+q")
    app.wait_exit()
    return (
        "slides blend, then push in two seconds, a new slide goes on from the "
        "middle of one, Black comes at once, a video plays while it leaves, and "
        "another profile brings its own transitions"
    )


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "transitions"))
