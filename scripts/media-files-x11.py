#!/usr/bin/env python3
"""Linux/X11 native check: several files into the Media tab at once, and
deleting one while another is live, and a collection (M2-06, EW8-OBS-100..103).

Built on the shared harness (scripts/native_x11.py, docs/e2e-linux.md).

Usage: python3 scripts/media-files-x11.py [--display :122 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR] [--build]

Import image… opens the file chooser on a folder of five files, and all of
them are chosen together: three pictures, a file that only claims to be one,
and a document. The three come in, the other two are named with the reason,
and the files in the folder stay as they were. Each tile shows its own picture,
the arrow keys go from tile to tile with Preview following, and the search
field leaves only the names that match.

"Blue" then goes live. Its own menu refuses to delete it. "Green" is deleted
from its menu: No keeps it, Yes removes the file from the profile and selects
its neighbour. "Blue" and "Red" are then dragged to the collection "Easter",
and "Blue" is taken out of it, which keeps the file. A second collection finds
"Red" by a rule. "Red" gets the title "A sunset" and is stretched, which moves
its tile to the front. The audience picture stays the same pixel for pixel, and the
next start lists what is left, in the collections too.

X11 differences: the chooser is the GTK one of xdg-desktop-portal-gtk.
Dropping files from a file manager is covered by a GPUI test only.
"""

from __future__ import annotations

import re
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

COLORS = {"Blue": (20, 40, 200), "Green": (20, 160, 60), "Red": (200, 30, 30)}


def choose_all(app, folder: Path) -> None:
    """Every file of `folder` in the GTK chooser."""
    dialog = app.file_dialog()
    time.sleep(0.6)
    nx.activate(dialog)
    nx.press(dialog, "ctrl+l")
    time.sleep(0.3)
    nx.press(dialog, "ctrl+a", "backspace")
    nx.tool("xdotool", "type", "--clearmodifiers", "--delay", "0", f"{folder}/")
    time.sleep(0.8)
    nx.press(dialog, "enter")
    time.sleep(1.2)
    size = nx.geometry(dialog)
    nx.click(dialog, size.width // 2, size.height // 2)
    nx.press(dialog, "ctrl+a")
    time.sleep(0.3)
    nx.press(dialog, "enter")
    nx.wait_until(lambda: not nx.viewable(dialog), 12, "the chooser to close")


def body(session):
    folder = session.temp() / "from"
    folder.mkdir()
    for name, color in COLORS.items():
        nx.solid_png(folder / f"{name}.png", 320, 180, color)
    (folder / "Damaged.png").write_bytes(b"not a picture")
    (folder / "Notes.docx").write_bytes(b"words")
    before = {path.name: path.read_bytes() for path in folder.iterdir()}

    scratch = session.temp()
    default = scratch / "data" / "sela"
    default.mkdir(parents=True)
    nx.seed_library(default / "library.sqlite", seed=session.args.seed)
    stored = default / "Resources" / "Images"

    def start(name):
        app = session.app([], name=name, scratch=scratch)
        window = app.window()
        nx.resize(window, 1280, 800)
        return app, window

    def click(aid):
        nx.click(window, *app.control(aid, window).center)
        time.sleep(0.4)

    def images():
        found = [
            (int(aid[6:]), control.name)
            for aid, control in app.controls(window).items()
            if re.fullmatch(r"image-\d+", aid)
        ]
        return [name for _, name in sorted(found)]

    def previews(name):
        """Waits until Preview shows the picture of that color."""

        def shown():
            slide = app.controls(window).get("preview-slide-0")
            return slide and nx.near(
                nx.capture(window).pixel(*slide.center), COLORS[name], 12
            )

        nx.wait_until(shown, 15, f"{name} in Preview")

    def tile_color(aid):
        tile = app.control(aid, window)
        # The picture is above the name.
        x, y = tile.center
        return nx.capture(window).pixel(x, y - 12)

    def expect(what, read, wanted, timeout=15):
        end = time.monotonic() + timeout
        while (got := read()) != wanted:
            if time.monotonic() > end:
                raise nx.Failure(f"expected {what}: {wanted!r}, got {got!r}")
            time.sleep(0.2)

    def says(aid):
        control = app.controls(window).get(aid)
        return control.name if control else None

    def menu(name, item):
        row = app.control(f"image-{images().index(name)}", window)
        nx.right_click(window, *row.center)
        time.sleep(0.4)
        click(item)

    app, window = start("first")
    click("Media")
    click("import-image")
    choose_all(app, folder)
    nx.activate(window)
    expect("the pictures", images, ["Blue", "Green", "Red"])
    expect("the count", lambda: says("media-message"), "Imported 3 of 5 files")
    notes = says("import-notes") or ""
    if "Damaged.png: " not in notes or "Notes.docx: " not in notes:
        raise nx.Failure(f"both refused files must be named, got {notes!r}")
    if {path.name: path.read_bytes() for path in folder.iterdir()} != before:
        raise nx.Failure("the chosen files must stay as they were")
    for index, color in enumerate(COLORS.values()):
        nx.wait_until(
            lambda aid=f"image-{index}", color=color: nx.near(
                tile_color(aid), color, 12
            ),
            20,
            f"the picture in tile {index}",
        )
    session.save(window, "imported")

    # The arrow keys go from tile to tile, and Preview follows.
    click("image-0")
    nx.press(window, "Right")
    previews("Green")
    nx.press(window, "Left")
    previews("Blue")

    # The search finds part of a name; Escape empties it.
    click("media-search")
    nx.press(window, "e", "e")
    expect("the picture found", images, ["Green"])
    session.save(window, "searched")
    nx.press(window, "x")
    expect("nothing found", images, [])
    nx.press(window, "Escape")
    expect("every picture again", images, ["Blue", "Green", "Red"])

    click("live-output")
    renderer, audience = app.audience(30)
    nx.double_click(window, *app.control("image-0", window).center)
    nx.wait_until(
        lambda: nx.near(nx.capture(audience).center(), COLORS["Blue"], 12),
        20,
        "Blue on the audience",
    )
    live = nx.capture_stable(audience)

    menu("Blue", "media-menu-delete")
    if "dialog-confirm" in app.controls(window):
        raise nx.Failure("a live picture must not be offered for deletion")
    if not (stored / "Blue.png").is_file():
        raise nx.Failure("the live picture must stay in the profile")
    session.save(window, "live-stays")

    menu("Green", "media-menu-delete")
    session.save(window, "asks")
    click("dialog-cancel")
    if not (stored / "Green.png").is_file():
        raise nx.Failure("No must keep the file")
    menu("Green", "media-menu-delete")
    click("dialog-confirm")
    expect("Green gone", images, ["Blue", "Red"])
    if (stored / "Green.png").exists():
        raise nx.Failure("Yes must remove the file from the profile")
    session.save(window, "deleted")

    def tree():
        found = [
            (int(aid[15:]), control.name)
            for aid, control in app.controls(window).items()
            if re.fullmatch(r"collection-row-\d+", aid)
        ]
        return [name for _, name in sorted(found)]

    def make(name):
        click("collection-add")
        click("collection-new")
        nx.type_text(window, name)
        nx.press(window, "enter")
        expect(f"{name} in the tree", lambda: name in tree(), True)

    make("Easter")
    expect("an empty collection", images, [])
    click("media-category-images")
    for name in ("Red", "Blue"):
        tile = app.control(f"image-{images().index(name)}", window)
        nx.drag(
            window,
            tile.center,
            app.control(f"collection-row-{tree().index('Easter')}", window).center,
        )
        expect("the message", lambda: says("media-message"), "Added to “Easter”")
    click(f"collection-row-{tree().index('Easter')}")
    expect("both pictures in Easter", images, ["Blue", "Red"])
    session.save(window, "collection")
    click("image-0")
    nx.press(window, "delete")
    time.sleep(0.4)
    session.save(window, "asks-to-take-out")
    click("dialog-confirm")
    expect("one picture in Easter", images, ["Red"])
    if not (stored / "Blue.png").is_file():
        raise nx.Failure("a picture taken out must stay in the profile")

    make("Ruled")
    row = app.control(f"collection-row-{tree().index('Ruled')}", window)
    nx.double_click(window, *row.center)
    time.sleep(0.4)
    click("collection-match")
    # Name, Match, All, the media types, field and condition come before the text.
    nx.press(window, "tab", "tab", "tab", "tab", "tab")
    nx.type_text(window, "RED")
    session.save(window, "rules")
    nx.press(window, "enter")
    expect("the picture of the rule", images, ["Red"])

    click("media-category-images")
    menu("Red", "media-menu-properties")
    nx.type_text(window, "A sunset")
    click("media-aspect")
    click("media-aspect-1")
    session.save(window, "properties")
    click("dialog-confirm")
    expect("the title in the list", images, ["A sunset", "Blue"])
    previews("Red")
    if not (stored / "Red.png").is_file():
        raise nx.Failure("the file must keep its name")
    if app.audience(5) != (renderer, audience):
        raise nx.Failure("the audience renderer must be the same process")
    if nx.capture_stable(audience).digest() != live.digest():
        raise nx.Failure("the audience picture changed with the deletion")

    nx.press(window, "ctrl+q")
    if app.wait_exit() != 0:
        raise nx.Failure("the first run must exit cleanly")
    session.close_app(app)
    app, window = start("next")
    click("Media")
    expect("the rest after a restart", images, ["A sunset", "Blue"])
    expect("the collections after a restart", tree, ["Easter", "Ruled"])
    for name in ("Easter", "Ruled"):
        # The rule looks at the file name too.
        click(f"collection-row-{tree().index(name)}")
        expect(f"the picture in {name}", images, ["A sunset"])
    nx.press(window, "ctrl+q")
    app.wait_exit()
    return {"notes": notes}


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "media-files"))
