#!/usr/bin/env python3
"""Linux/X11 native check: switching local profiles from the Profiles menu
(M1-12b, EW8-OBS-077) while the audience output runs.

Built on the shared harness (scripts/native_x11.py, docs/e2e-linux.md).

Usage: python3 scripts/profiles-x11.py [--display :122 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR] [--build]

Sela starts without arguments, as from its icon, on a private data folder:
the default profile holds "Backdrop Hymn" (slide 1 shows a profile image),
"Youth" on the list beside it holds "Signal Hymn" and "Quiet Canticle".

With slide 1 live and one unsaved schedule entry, Profiles > Youth asks to
save. Cancel changes nothing; Don't Save switches: Songs shows the other
library, the Schedule is empty, and the audience picture is the same pixel
for pixel, from the same renderer process. Live then steps on in the song
of the profile that was left. A second Sela opened on either folder shows
"Sela is already running". After Ctrl+Q the next start opens Youth, and
choosing Default there brings the first library back with no recovery
question.

Profiles Manager... there makes "Choir", which opens empty, switches back to
Default, renames Youth and deletes Choir, whose folder stays. A profile whose
folder is gone is refused with a message.
"""

from __future__ import annotations

import re
import shutil
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx


def body(session):
    scratch = session.temp()
    data = scratch / "data"
    default = data / "sela"
    youth = data / "sela-profiles" / "Youth"
    for folder, flags in ((default, ["--background-song"]), (youth, ["--second-song"])):
        folder.mkdir(parents=True)
        nx.seed_library(folder / "library.sqlite", *flags, seed=session.args.seed)
    listed = data / "sela-profiles" / "profiles.txt"
    listed.write_text(
        f"sela-profiles 1\ncurrent={default}\n"
        f"profile={default}\tDefault\nprofile={youth}\tYouth\n"
    )

    def start(name, *args):
        app = session.app(list(args), name=name, scratch=scratch, portal=False)
        return app, app.window()

    def titles(app, window):
        rows = app.controls(window).items()
        return sorted(c.name for aid, c in rows if re.fullmatch(r"song-\d+", aid))

    def expect(what, check, timeout=15):
        end = time.monotonic() + timeout
        while not check():
            if time.monotonic() > end:
                raise nx.Failure(f"expected {what}")
            time.sleep(0.2)

    def click(app, window, aid):
        nx.click(window, *app.control(aid, window).center)
        time.sleep(0.3)

    def choose(app, window, row):
        nx.press(window, "alt+p")
        time.sleep(0.4)
        click(app, window, row)

    def ids(app, window):
        return set(app.controls(window))

    app, window = start("first")
    nx.resize(window, 1280, 800)
    expect("the default library", lambda: len(titles(app, window)) == 1)
    before = titles(app, window)
    click(app, window, "song-0")
    click(app, window, "add-to-schedule")
    click(app, window, "live-output")
    renderer, audience = app.audience(20)
    time.sleep(1.0)
    click(app, window, "schedule-item-0")
    click(app, window, "go-live")
    time.sleep(1.5)
    shown = nx.capture_stable(audience)
    session.save(shown, "audience-before")
    nx.press(window, "alt+p")
    time.sleep(0.4)
    session.save(window, "menu")
    click(app, window, "bar-profiles-1")
    session.save(window, "asks-to-save")
    click(app, window, "dialog-cancel")
    if titles(app, window) != before or "schedule-item-0" not in ids(app, window):
        raise nx.Failure("Cancel must change nothing")

    choose(app, window, "bar-profiles-1")
    click(app, window, "dialog-confirm")
    expect("the Youth library", lambda: len(titles(app, window)) == 2)
    after = titles(app, window)
    if "schedule-item-0" in ids(app, window):
        raise nx.Failure("the Schedule must be empty after a switch")
    time.sleep(1.0)
    session.save(window, "switched")
    if app.audience(5) != (renderer, audience):
        raise nx.Failure("the audience renderer must be the same process")
    if nx.capture_stable(audience).digest() != shown.digest():
        raise nx.Failure("the audience picture changed with the switch")
    click(app, window, "live-next")
    time.sleep(1.5)
    stepped = nx.capture_stable(audience)
    session.save(stepped, "audience-stepped")
    if stepped.digest() == shown.digest():
        raise nx.Failure("Live must still step through its song")

    for folder in (default, youth):
        other, notice = start("second", "--operator-library", folder / "library.sqlite")
        name = nx.window_name(notice)
        if (
            "already-running-ok" not in ids(other, notice)
            and "running" not in name.lower()
        ):
            raise nx.Failure(f"a second Sela on {folder} must refuse: {name!r}")
        nx.press(notice, "enter")
        other.wait_exit()
        session.close_app(other)

    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)

    app, window = start("next")
    expect("Youth at the next start", lambda: titles(app, window) == after)
    choose(app, window, "bar-profiles-0")
    expect("the default library again", lambda: titles(app, window) == before)
    if any(a.startswith("dialog-") for a in ids(app, window)):
        raise nx.Failure("a clean switch must leave nothing to recover")

    def names():
        rows = listed.read_text().splitlines()
        return [r.split("\t")[1] for r in rows if r.startswith("profile=")]

    choose(app, window, "bar-profiles-manager")
    session.save(window, "manager")
    click(app, window, "profile-new")
    session.save(window, "manager-new")
    nx.type_text(window, "Choir")
    nx.press(window, "enter")
    expect("the empty Choir library", lambda: titles(app, window) == [])
    if names() != ["Default", "Youth", "Choir"]:
        raise nx.Failure(f"Choir must be on the list: {names()}")
    choose(app, window, "bar-profiles-manager")
    click(app, window, "profile-row-0")
    click(app, window, "profile-switch")
    expect("Default by Switch To", lambda: titles(app, window) == before)
    choose(app, window, "bar-profiles-manager")
    click(app, window, "profile-row-1")
    click(app, window, "profile-edit")
    nx.type_text(window, "Default")
    nx.press(window, "enter")
    time.sleep(0.5)
    session.save(window, "manager-name-taken")
    reason = app.control("profiles-message", window).name
    if "already exists" not in reason:
        raise nx.Failure(f"screen readers must get the reason: {reason!r}")
    nx.press(window, "ctrl+a")
    nx.type_text(window, "Teens")
    nx.press(window, "enter")
    expect("the new name", lambda: names() == ["Default", "Teens", "Choir"])
    click(app, window, "profile-row-2")
    click(app, window, "profile-delete")
    session.save(window, "manager-delete")
    click(app, window, "dialog-confirm")
    expect("Choir off the list", lambda: names() == ["Default", "Teens"])
    if not (data / "sela-profiles" / "Choir" / "library.sqlite").is_file():
        raise nx.Failure("a deleted profile must keep its files")
    nx.press(window, "escape")

    shutil.move(youth, scratch / "unplugged")
    choose(app, window, "bar-profiles-1")
    time.sleep(1.0)
    session.save(window, "folder-gone")
    if titles(app, window) != before or youth.exists():
        raise nx.Failure("a missing folder must change nothing and not be made")
    nx.press(window, "ctrl+q")
    app.wait_exit()
    return {"default": before, "youth": after, "list": listed.read_text()}


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "profiles"))
