#!/usr/bin/env python3
"""Linux/X11 native check: song collections in the Songs tab (M1-04,
EW8-OBS-087..091) with real pointer drags, while a song is live.

Built on the shared harness (scripts/native_x11.py, docs/e2e-linux.md).

Usage: python3 scripts/collections-x11.py [--display :122 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR] [--build]

The library holds "Signal Hymn", "Quiet Canticle" and four "Study Hymn" songs,
as many as the list shows without scrolling.
The + button makes the folder "Holiday" and in it the collection "Christmas".
Two selected songs are dragged there together, and the folder shows them too.
A second collection, "Quiet ones", is filled by a rule, refuses a dragged
song, and a search in it finds nothing from outside.

Quiet Canticle then goes live from its collection. Taking it out of Christmas
and deleting the folder leave the audience picture the same pixel for pixel
and every song in the library. After Ctrl+Q the next start shows the rest of
the tree and the same songs in it.
"""

from __future__ import annotations

import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx


def body(session):
    scratch = session.temp()
    default = scratch / "data" / "sela"
    default.mkdir(parents=True)
    nx.seed_library(
        default / "library.sqlite",
        "--second-song",
        "--extra-songs",
        "4",
        seed=session.args.seed,
    )

    def start(name):
        app = session.app([], name=name, scratch=scratch, portal=False)
        window = app.window()
        nx.resize(window, 1280, 800)
        return app, window

    def named(prefix):
        """Names of the rows `prefix`0, `prefix`1, ... from the top."""
        rows = app.controls(window).items()
        found = [
            (int(aid[len(prefix) :]), c.name)
            for aid, c in rows
            if re.fullmatch(prefix + r"\d+", aid)
        ]
        return [name for _, name in sorted(found)]

    def expect(what, read, wanted, timeout=15):
        end = time.monotonic() + timeout
        while (got := read()) != wanted:
            if time.monotonic() > end:
                raise nx.Failure(f"expected {what}: {wanted!r}, got {got!r}")
            time.sleep(0.2)

    def songs():
        return named("song-")

    def tree():
        return named("collection-row-")

    def at(aid):
        return app.control(aid, window).center

    def click(aid, **options):
        nx.click(window, *at(aid), **options)
        time.sleep(0.3)

    def row(name):
        return f"collection-row-{tree().index(name)}"

    def song(name):
        return f"song-{songs().index(name)}"

    def make(item, name):
        click("collection-add")
        click(item)
        nx.type_text(window, name)
        nx.press(window, "enter")
        expect(f"{name} in the tree", lambda: name in tree(), True)

    def message(wanted):
        def shown():
            found = app.controls(window).get("song-message")
            return found and found.name

        expect("the message", shown, wanted)

    app, window = start("first")
    expect("six songs", lambda: len(songs()), 6)
    everything = songs()
    make("collection-new-folder", "Holiday")
    make("collection-new", "Christmas")
    expect("the tree", tree, ["All Songs", "Holiday", "Christmas"])
    expect("an empty collection", songs, [])

    click("collection-row-0")
    expect("all songs", songs, everything)
    click(song("Quiet Canticle"))
    nx.click_with(window, "ctrl", *at(song("Signal Hymn")))
    nx.drag(window, at(song("Signal Hymn")), at(row("Christmas")))
    message("2 songs added to “Christmas”")
    pair = ["Quiet Canticle", "Signal Hymn"]
    for name in ("Christmas", "Holiday"):
        click(row(name))
        expect(f"both songs in {name}", songs, pair)
    session.save(window, "folder")

    click("collection-row-0")
    make("collection-new", "Quiet ones")
    click(row("Quiet ones"), repeat=2)
    click("collection-match")
    # Name, Match, All, field and condition come before the text.
    nx.press(window, "tab", "tab", "tab", "tab")
    nx.type_text(window, "quiet")
    session.save(window, "rules")
    nx.press(window, "enter")
    expect("the songs of the rule", songs, ["Quiet Canticle"])
    click("collection-row-0")
    expect("all songs again", songs, everything)
    nx.drag(window, at(song("Signal Hymn")), at(row("Quiet ones")))
    message("“Quiet ones” is filled by its rules")
    click(row("Quiet ones"))
    click("song-search")
    nx.type_text(window, "hymn")
    expect("no hit from outside the collection", songs, [])
    click("collection-row-0")
    expect("five hits in all songs", lambda: len(songs()), 5)
    click("song-search-clear")

    click("live-output")
    renderer, audience = app.audience(20)
    click(row("Christmas"))
    expect("both songs in Christmas", songs, pair)
    click(song("Quiet Canticle"), repeat=2)
    time.sleep(1.5)
    live = nx.capture_stable(audience)
    session.save(live, "audience")
    click(song("Quiet Canticle"))
    nx.press(window, "delete")
    time.sleep(0.4)
    session.save(window, "asks-to-remove")
    click("dialog-confirm")
    expect("one song left in Christmas", songs, ["Signal Hymn"])
    click(row("Holiday"))
    nx.press(window, "delete")
    time.sleep(0.4)
    click("dialog-confirm")
    expect("the folder gone", tree, ["All Songs", "Quiet ones"])
    expect("every song still in the library", songs, everything)
    if app.audience(5) != (renderer, audience):
        raise nx.Failure("the audience renderer must be the same process")
    if nx.capture_stable(audience).digest() != live.digest():
        raise nx.Failure("the audience picture changed with the collections")

    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)
    app, window = start("next")
    expect("the tree after a restart", tree, ["All Songs", "Quiet ones"])
    click(row("Quiet ones"))
    expect("its songs after a restart", songs, ["Quiet Canticle"])
    session.save(window, "restarted")
    nx.press(window, "ctrl+q")
    app.wait_exit()
    return {"songs": everything}


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "collections"))
