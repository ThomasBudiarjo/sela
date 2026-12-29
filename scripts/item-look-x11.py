#!/usr/bin/env python3
"""Linux/X11 native E2E for files and themes dropped on an item of the Schedule
or on one of its slides (M1-09b; docs/themes.md "On an item or a slide").

Usage: python3 scripts/item-look-x11.py [--display :123 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR]
       [--build]

A song is in the Schedule twice; the profile has a red, a blue and a yellow
picture and the themes of `seed_library --themes`, and slides change without a
transition. Checks, in order, all from the audience's own pixels:

1. The first copy goes live. The red picture dropped on its row changes nothing
   there; with the next Go Live red is behind its words. The other copy still
   gives the pixels it had.
2. The blue picture dropped on the second slide in Preview is behind that slide
   only.
3. The yellow picture dropped on the row with Ctrl is its last slide, without
   words. Between two rows it is an item of its own.
4. The theme Evening Navy dropped on the first slide in Preview is behind that
   slide only; dropped on the row it replaces the red picture, too.
5. A double-click on the theme tries it on a library song in Preview: it goes
   live like that, and selected again the song looks as before.
6. Saved, closed and started again, the first copy still gives the pixels of
   step 4.

X11 differences: software Vulkan (lavapipe) renders. Which part of a row takes a
file, and what Ctrl does with a song, are best guesses
(docs/reference-observations.md EW8-OBS-109).
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

COLORS = {"Red": (200, 20, 20), "Blue": (20, 60, 220), "Yellow": (230, 200, 20)}
NAVY = (20, 30, 90)
# Rows of the Songs list, by title; the hymn has several slides.
CANTICLE, HYMN = "song-0", "song-1"


def body(session: nx.Session) -> str:
    summary = session.summary
    scratch = session.temp()
    profile = scratch / "data" / "sela"
    library = nx.seed_library(
        profile / "library.sqlite", "--second-song", "--themes", seed=session.args.seed
    )
    songs = nx.catalog_song_ids(library)
    (profile / "settings.txt").write_text(
        "sela-settings 1\ntransition_slide=none,500,50,left-down,0,0,0\n"
        "transition_background=none,500,50,left-down,0,0,0\n"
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
        time.sleep(0.5)

    def named(kind: str, name: str) -> tuple[int, int]:
        """The tile of a picture, or the row of a theme with its badges."""

        def find():
            found = app.controls(window).items()
            return next(
                (
                    c.center
                    for a, c in found
                    if a.startswith(kind) and c.name.split(" · ")[0] == name
                ),
                None,
            )

        return nx.wait_until(find, 15, f"{kind}{name}")

    def drop(start_at: tuple[int, int], end: tuple[int, int], ctrl=False) -> None:
        if ctrl:
            nx.tool("xdotool", "keydown", "ctrl", timeout=5)
        try:
            nx.drag(window, start_at, end)
        finally:
            if ctrl:
                nx.tool("xdotool", "keyup", "ctrl", timeout=5)
        time.sleep(1.2)

    def rows() -> int:
        found = app.controls(window)
        return sum(f"schedule-item-{n}" in found for n in range(8))

    def live(slide: int = 0) -> nx.Image:
        """The audience once the slide chosen in Preview is live."""
        click(f"preview-slide-{slide}")
        click("go-live")
        time.sleep(1.2)
        return nx.capture_stable(screen)

    def item(row: int, slide: int = 0) -> nx.Image:
        click(f"schedule-item-{row}")
        time.sleep(0.8)
        return live(slide)

    def expect(shot: nx.Image, color: tuple[int, int, int], what: str) -> nx.Image:
        corner = shot.pixel(4, 4)
        if not nx.near(corner, color, 24):
            raise nx.Failure(f"{what}: {corner} is behind it, not {color}")
        return shot

    def words(shot: nx.Image, color: tuple[int, int, int]) -> int:
        """Pixels that are not the background."""
        return sum(not nx.near(pixel, color, 40) for _, _, pixel in shot.samples(4))

    # 1. A picture on the row.
    app, window = start("first")
    nx.click(window, *control(HYMN).center)
    click("add-to-schedule")
    click("add-to-schedule")
    control("schedule-item-1")
    click("live-output")
    _, screen = app.audience(30)
    before = expect(item(0), (0, 0, 0), "the song as it was")
    session.save(before, "01-before")
    click("Media")
    drop(named("image-", "Red"), control("schedule-item-0").center)
    if nx.capture_stable(screen).digest() != before.digest():
        raise nx.Failure("the picture reached the audience before Go Live")
    red = expect(item(0), COLORS["Red"], "the picture on the row")
    session.save(red, "02-red")
    session.save(window, "03-operator")
    if not words(red, COLORS["Red"]):
        raise nx.Failure("the words are gone")
    if item(1).digest() != before.digest():
        raise nx.Failure("the other copy changed too")

    # 2. A picture on one slide.
    click("schedule-item-0")
    drop(named("image-", "Blue"), control("preview-slide-1").center)
    expect(item(0, 1), COLORS["Blue"], "the picture on slide 2")
    if item(0).digest() != red.digest():
        raise nx.Failure("the picture on slide 2 changed slide 1")

    # 3. A picture as a slide, and as an item.
    slides = sum(a.startswith("preview-slide-") for a in app.controls(window))
    click("schedule-item-0")
    drop(named("image-", "Yellow"), control("schedule-item-0").center, ctrl=True)
    yellow = expect(item(0, slides), COLORS["Yellow"], "the picture as a slide")
    if words(yellow, COLORS["Yellow"]):
        raise nx.Failure("the picture's own slide has words")
    if rows() != 2:
        raise nx.Failure(f"with Ctrl on a row there are {rows()} items, not 2")
    second = control("schedule-item-1")
    drop(named("image-", "Yellow"), (second.center[0], second.y + 2))
    nx.wait_until(lambda: rows() == 3, 10, "an item of its own between two rows")

    # 4. A theme on one slide, then on the item.
    click("Themes")
    click("schedule-item-0")
    drop(named("theme-", "Evening Navy"), control("preview-slide-0").center)
    expect(item(0), NAVY, "the theme on slide 1")
    expect(item(0, 1), COLORS["Blue"], "slide 2 beside a theme on slide 1")
    drop(named("theme-", "Evening Navy"), control("schedule-item-0").center)
    session.save(window, "04-theme")
    navy = expect(item(0), NAVY, "the theme on the row")
    session.save(navy, "05-navy")
    expect(item(0, 1), NAVY, "slide 2 after a theme on the row")
    expect(item(0, slides), COLORS["Yellow"], "the slide that is only a picture")
    if item(2).digest() != before.digest():
        raise nx.Failure("the theme changed the other copy")

    # 5. A theme tried on a library song.
    click("Songs")
    nx.click(window, *control(HYMN).center)
    time.sleep(0.8)
    click("Themes")
    nx.double_click(window, *named("theme-", "Evening Navy"))
    time.sleep(1)
    session.save(window, "06-tried")
    expect(live(), NAVY, "the theme tried in Preview")
    click("Songs")
    nx.click(window, *control(CANTICLE).center)
    time.sleep(0.8)
    nx.click(window, *control(HYMN).center)
    time.sleep(0.8)
    if live().digest() != before.digest():
        raise nx.Failure("the library song kept the theme that was only tried")
    if nx.catalog_song_ids(library) != songs:
        raise nx.Failure("the library lists other songs than before")

    # 6. The file, and Sela started again.
    click("schedule-item-0")
    nx.press(window, "ctrl+s")
    saved = scratch / "service.selaschedule"
    app.drive_file_dialog(saved)
    nx.wait_until(lambda: nx.read_schedule(saved), 10, "the schedule file")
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
    nx.wait_until(lambda: rows() == 3, 10, "the reopened Schedule")
    app.leave_schedule_check(window)
    click("live-output")
    _, screen = app.audience(30)
    if item(0).digest() != navy.digest():
        raise nx.Failure("after a restart the item looks different")
    summary["slides"] = slides
    nx.press(window, "ctrl+q")
    app.wait_exit()
    return (
        "files and themes changed one item or one slide; copy and library kept theirs"
    )


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "item-look"))
