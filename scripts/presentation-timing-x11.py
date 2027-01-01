#!/usr/bin/env python3
"""Linux/X11 native check: slide timing, Loop Slide and Loop Presentation (M4-01b, THO-1006).

Usage: python3 scripts/presentation-timing-x11.py [--display :100 | --kind xvfb|dual]
       [--binary target/debug/sela] [--out DIR] [--build] [--language en|id]
       [--size 1180x740]

A new presentation gets three slides with words. By pointer and keyboard:

1. Masters, Animate: Fixed Duration on the Master, three seconds less than what
   it starts with. All slides show two seconds in Slides.
2. Presentation, Loop Presentation; then it is saved.
3. Live goes from slide to slide by itself and round again, each two seconds,
   by the pictures of the output.
4. Edit Presentation…, Loop Slide on the second slide, and saved. Live goes to
   that slide and stays there, until Right goes to the third.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

WORDS = ("Choir at nine", "Lunch at noon", "Welcome again")
STAY = 2.0


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp("sela-timing-")
    library = scratch / "library.sqlite"
    (scratch / "settings.txt").write_text(
        f"sela-settings 1\nlanguage={session.args.language}\n"
    )
    app = session.app(["--operator-library", library], name="operator", scratch=scratch)
    operator = window = app.window()
    nx.activate(operator)
    time.sleep(1.0)
    width, height = map(int, session.args.size.split("x"))

    def capture(name: str) -> nx.Image:
        time.sleep(1.5)
        return session.save(nx.capture_stable(window), name)

    def control(aid: str):
        return nx.wait_until(lambda: app.controls(window).get(aid), 20, aid)

    def click(aid: str) -> None:
        nx.click(window, *control(aid).center)
        time.sleep(0.4)

    def editor(others: list[int]) -> int:
        opened = app.new_window(others, 15)
        nx.activate(opened)
        time.sleep(1.0)
        nx.resize(opened, width, height)
        time.sleep(0.5)
        return opened

    click("new-menu")
    click("new-presentation-menu")
    window = editor([operator])
    nx.type_text(window, WORDS[0])
    for words in WORDS[1:]:
        click("editor-button-7")
        nx.type_text(window, words)
    click("editor-button-39")
    click("editor-button-40")
    capture("01-master-on-click")
    click("format-Advance")
    capture("02-advance")
    nx.press(window, "Down", "Down", "Return")
    time.sleep(0.4)
    for _ in range(3):
        click("delay-shorter")
    capture("03-master-timed")
    click("editor-button-17")
    capture("04-slides")
    click("editor-button-41")
    click("format-LoopPresentation")
    capture("05-loop-presentation")
    nx.click(window, 80, 20)
    nx.type_text(window, "Notices")
    nx.press(window, "ctrl+s")
    stored = nx.wait_until(lambda: head(library), 10, "the stored presentation")
    summary["stored"] = stored
    if stored != (3, 1):
        raise nx.Failure(f"stored slides with a time, and loops: {stored}")
    time.sleep(0.5)
    nx.press(window, "ctrl+q")

    window = operator
    nx.activate(window)
    click("Presentations")
    click("presentation-0")
    click("live-output")
    found = app.audience(15)
    if not found:
        raise nx.Failure(f"no audience window: {app.log()}")
    _, screen = found
    time.sleep(1.5)
    nx.ensure_focus(window, "after Live output on")

    def changes(last: str, count: int, least: float) -> list[tuple[float, str]]:
        """When the output shows another picture for good, and which."""
        seen: list[tuple[float, str]] = []
        end = time.monotonic() + 30
        while len(seen) < count and time.monotonic() < end:
            now = nx.digest(screen)
            if now != last:
                at = time.monotonic()
                time.sleep(least)  # A transition is over.
                last = nx.digest(screen)
                seen.append((at, last))
            time.sleep(0.02)
        return seen

    before = nx.digest(screen)
    click("go-live")
    shown = changes(before, 4, 1.0)
    pictures = [picture for _, picture in shown]
    stays = [round(b - a, 2) for (a, _), (b, _) in zip(shown, shown[1:])]
    # The first look comes after the click, so the first slide seems shorter.
    summary["stays"] = stays
    capture("06-live")
    if len(pictures) < 4 or len(set(pictures)) != 3 or pictures[3] != pictures[0]:
        raise nx.Failure(f"not three slides and the first again: {pictures}")
    if any(abs(stay - STAY) > 0.6 for stay in stays[1:]):
        raise nx.Failure(f"slides stay {stays} s, not {STAY}")

    nx.right_click(window, *control("presentation-0").center)
    time.sleep(0.5)
    click("presentation-menu-edit")
    window = editor([operator, screen])
    # From the title of the first slide to that of the second.
    nx.press(window, "Down", "Down")
    click("editor-button-40")
    click("format-LoopSlide")
    capture("07-loop-slide")
    nx.press(window, "ctrl+s")
    nx.wait_until(lambda: looped(library) == 1, 10, "the slide that loops")
    time.sleep(0.5)
    nx.press(window, "ctrl+q")
    window = operator
    nx.activate(window)
    time.sleep(1.0)
    click("presentation-0")
    click("go-live")
    time.sleep(STAY + 1.5)
    held = nx.digest(screen)
    end = time.monotonic() + 3 * STAY
    while time.monotonic() < end:
        if nx.digest(screen) != held:
            raise nx.Failure("the slide that loops gave way")
        time.sleep(0.05)
    if held != pictures[1]:
        raise nx.Failure("another slide than the second one stays")
    nx.press(window, "Right")
    nx.wait_for_change(screen, held, 5.0, "the third slide")
    time.sleep(0.8)
    if nx.digest(screen) != pictures[2]:
        raise nx.Failure("Right does not show the third slide")
    capture("08-after-right")
    return (
        "a time set on the Master moved three slides on the output and round again, "
        "and a slide that loops stayed until Right"
    )


HEAD = "song=(SELECT id FROM songs WHERE kind=1) AND revision=(SELECT head FROM songs WHERE kind=1)"


def formats(library: Path) -> list[bytes]:
    with nx.sqlite_ro(library) as db:
        rows = db.execute(f"SELECT format FROM section_formats WHERE {HEAD}").fetchall()
    return [data for (data,) in rows]


def head(library: Path) -> tuple[int, int] | None:
    """Slides with a time, and whether the presentation loops."""
    timed = formats(library)
    with nx.sqlite_ro(library) as db:
        loops = db.execute(f"SELECT count(*) FROM song_loops WHERE {HEAD}").fetchone()
    return (len(timed), loops[0]) if timed else None


def looped(library: Path) -> int:
    # Codec, two bytes for what is there, then the timing: its first byte.
    return sum(data[3] & 0x80 != 0 for data in formats(library))


def options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--language", choices=("en", "id"), default="en")
    parser.add_argument("--size", default="1180x740")


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "presentation-timing-x11", options=options))
