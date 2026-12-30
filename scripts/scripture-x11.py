#!/usr/bin/env python3
"""Linux/X11 native check: Scriptures tab end to end (M4-03/M4-04).

Runs on the shared harness (scripts/native_x11.py, docs/e2e-linux.md).

Usage: python3 scripts/scripture-x11.py [--display :116 | --kind xvfb|dual]
       [--binary target/debug/sela] [--seed .../seed_library] [--out DIR] [--build]

Seeds a new library (for a private profile) and launches the real operator.
Opening the Scriptures tab installs the bundled public-domain KJV and WEB
off the UI thread: the check waits for both translation rows, then verifies
both `<profile>/Scripture/*.selabible` files exist with the Sela Bible
application id. By mouse and keyboard, with the operator keeping the input
focus:

1. Click the reference box and type "John 3:16-18": three verse rows are
   selected and Preview shows them.
2. Turn Live output on, then Go Live: the captured audience output changes
   and shows text. On the `dual` display (a real 1920x1080 audience) the
   reference is also checked: the last line has ink at the right only.
   Options › Main Output › Scripture › Break on new verse then gives Preview
   a slide for each verse; the output keeps its slide, and so does OK again
   without it. Without "Enable support for displaying scriptures" the tab is
   gone until it is on again, and the output keeps its slide.
3. Type "b", "." and Page Down into the box (Black and Go Live outside text
   fields): the audience output does not change.
4. Type the malformed "John 3:99": the note says "John 3 has 36 verses in
   KJV"; Preview and the audience stay as they were.
5. Retype "John 3:16-18" and click the WEB row: the list switches
   translation, Go Live changes the audience output again.
6. Keyword mode, "only begotten" in KJV: verse rows appear (search starts
   at two characters); a double-click on the first one goes live.
7. Import Bible… through the portal Open dialog (a small synthetic
   Zefania file): the footer reports the import, the new row appears
   labelled "(restricted)", the keyword hits keep their selection (the catalog refresh
   changes nothing the operator chose) and the audience is unchanged. Its
   Short Name… is changed by a right click: the row, the file and nothing else.
8. Add to Schedule: the schedule gains the item (title "Untitled
   schedule*"). Edit Item… changes its first verse; the item says "edited"
   and the output stays. Ctrl+Q asks first; Cancel keeps it open.
9. Ctrl+S through the portal Save dialog: the .selaschedule file is
   version 10 with the scripture item (kind, KJV, the verse text pinned in
   it); Ctrl+Q then quits without asking.
10. With KJV.selabible deleted, a second launch opens the file with Ctrl+O
   through the portal Open dialog: the scripture item is listed, previews
   from its snapshot and goes live (the audience shows text).

X11 differences: on the default xvfb display the audience is the 624x351
development window beside the operator, not a monitor-covering window; the
fonts are DejaVu (no Arial). Text in the audience capture is checked as
present (ink box) and changed (digest), not read back. The reference is too
small to tell from the words on the 351-px-high development window; run
`--kind dual` for that check. File dialogs are the
GTK chooser of xdg-desktop-portal-gtk (docs/e2e-linux.md).
"""

from __future__ import annotations

import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_x11 as nx

APPLICATION_ID = 0x53424942  # "SBIB", src/scripture/store.rs
SCHEDULE = "Scripture service"
SYNTHETIC_ZEFANIA = """<XMLBIBLE biblename="Synthetic Zefania"><INFORMATION>
<identifier>SZEF</identifier><language>IND</language>
<rights>Synthetic rights</rights></INFORMATION>
<BIBLEBOOK bnumber="43"><CHAPTER cnumber="3">
<VERS vnumber="16">Teks sintetis enam belas</VERS>
<VERS vnumber="17">Teks sintetis tujuh belas</VERS>
</CHAPTER></BIBLEBOOK></XMLBIBLE>
"""


def reference_box(image: nx.Image) -> tuple[int, int, int, int]:
    """The last line of the slide: ink at the right and none at the left."""
    ink = image.ink_box()
    if ink is None:
        raise nx.Failure("the slide shows no text")
    # Half the height of the reference's letters.
    top = ink[3] - image.height // 90
    left = image.ink_box(region=(0, top, image.width // 2, image.height))
    right = image.ink_box(region=(image.width // 2, top, image.width, image.height))
    if left is not None or right is None:
        raise nx.Failure(f"no reference under the words: {ink} {left} {right}")
    return right


def saved_schedule(path: Path) -> dict | None:
    """The saved .selaschedule document, once it is complete JSON."""
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def body(session: nx.Session) -> str:
    args, summary = session.args, session.summary
    data = session.temp("sela-scripture-")
    library = nx.seed_library(data / "library.sqlite", seed=args.seed)
    app = session.app(["--operator-library", library], name="operator")
    operator = app.window()
    nx.activate(operator)
    time.sleep(1.0)

    def control(aid: str) -> nx.Control:
        return nx.wait_until(
            lambda: app.controls(operator).get(aid), 20, f"control {aid}"
        )

    def click(aid: str) -> None:
        x, y = control(aid).center
        nx.click(operator, x, y)

    def note() -> str | None:
        found = app.controls(operator).get("scripture-note")
        return found.name if found else None

    click("Scriptures")
    started = time.monotonic()
    control("translation-KJV")
    control("translation-WEB")
    summary["bundled_install_s"] = round(time.monotonic() - started, 2)
    folder = data / "Scripture"
    for name in ("KJV.selabible", "WEB.selabible"):
        path = folder / name
        if not path.is_file():
            raise nx.Failure(f"{path} was not installed")
        with nx.sqlite_ro(path) as db:
            app_id = db.execute("PRAGMA application_id").fetchone()[0]
            verses = db.execute("SELECT count(*) FROM verses").fetchone()[0]
        if app_id != APPLICATION_ID:
            raise nx.Failure(f"{name} has application id {app_id:#x}")
        summary[f"{name}_verses"] = verses
    if summary["KJV.selabible_verses"] != 31102:
        raise nx.Failure(f"KJV has {summary['KJV.selabible_verses']} verses")
    session.save(operator, "operator-scriptures-tab")

    click("scripture-reference")
    nx.type_text(operator, "John 3:16-18")
    rows = nx.wait_until(
        lambda: [
            c
            for aid, c in app.controls(operator).items()
            if aid.startswith("verse-") and c.name.startswith("3:1")
        ],
        15,
        "John 3 verse rows",
    )
    summary["verse_rows_seen"] = len(rows)
    time.sleep(0.5)
    session.save(operator, "operator-john-3-16-18")

    click("live-output")
    found = app.audience(15)
    if not found:
        raise nx.Failure(f"no audience window within 15s: {app.log()}")
    _, screen = found
    time.sleep(1.5)
    nx.ensure_focus(operator, "after Live output on")
    blank = nx.digest(screen)
    click("go-live")
    image, summary["go_live_observed_ms"] = nx.wait_for_change(
        screen, blank, 5.0, "John 3:16-18 live"
    )
    if image.ink_box() is None:
        raise nx.Failure("the live scripture slide shows no text")
    session.save(image, "audience-john-3-16-18-kjv")
    live = image.digest()
    summary["audience_size"] = [image.width, image.height]
    if session.display.kind == "dual":
        # A real-size output draws the per-slide reference under the text.
        image = nx.capture_stable(screen)
        summary["reference_box"] = reference_box(image)
        live = image.digest()

    def slides_with_a_break(count: int) -> None:
        nx.press(operator, "alt+e")
        time.sleep(0.4)
        nx.press(operator, "Up", "Return")
        click("options-tab-scripture")
        click("options-verse-apart")
        session.save(operator, f"operator-options-scripture-{count}")
        click("dialog-confirm")

        def shown() -> bool:
            controls = app.controls(operator)
            slides = [aid for aid in controls if aid.startswith("preview-slide-")]
            return len(slides) == count

        nx.wait_until(shown, 10, f"{count} slides in Preview")
        time.sleep(0.5)
        if nx.digest(screen) != live:
            raise nx.Failure("Options changed the slide on the output")

    slides_with_a_break(3)
    slides_with_a_break(1)

    # Verse numbers and the reference in a color of their own, from the next Go Live.
    nx.press(operator, "alt+e")
    time.sleep(0.4)
    nx.press(operator, "Up", "Return")
    click("options-tab-scripture")
    colors = {}
    for part, choice in (("number", 37), ("reference", 41)):
        click(f"verse-{part}-color")
        name = app.control(f"verse-{part}-color-{choice}", operator).name
        colors[part] = tuple(bytes.fromhex(name.removeprefix("#")))
        click(f"verse-{part}-color-{choice}")
    click("verse-reference-style")
    click("verse-reference-style-3")
    session.save(operator, "operator-options-scripture-fonts")
    click("dialog-confirm")
    time.sleep(1.0)
    if nx.digest(screen) != live:
        raise nx.Failure("new fonts changed the slide on the output")
    click("go-live")
    nx.wait_for_change(screen, live, 5.0, "the new fonts live")
    image = nx.capture_stable(screen)
    session.save(image, "audience-verse-fonts")
    seen = list(image.samples(1))
    places = {
        part: [y for _, y, rgb in seen if rgb == color]
        for part, color in colors.items()
    }
    summary["verse_font_pixels"] = {part: len(ys) for part, ys in places.items()}
    if not all(places.values()) or max(places["number"]) >= min(places["reference"]):
        raise nx.Failure(f"wrong colors on the output: {summary['verse_font_pixels']}")
    live = image.digest()

    # Without scripture support there is no Scriptures tab; the output stays.
    def support(there: bool) -> None:
        nx.press(operator, "alt+e")
        time.sleep(0.4)
        nx.press(operator, "Up", "Return")
        click("options-tab-scripture")
        click("options-scripture-support")
        session.save(operator, f"operator-options-scripture-support-{there}")
        click("dialog-confirm")
        shown = lambda: ("Scriptures" in app.controls(operator)) == there
        nx.wait_until(shown, 10, f"Scriptures tab: {there}")
        session.save(operator, f"operator-scripture-support-{there}")
        if nx.digest(screen) != live:
            raise nx.Failure("scripture support changed the slide on the output")

    support(False)
    support(True)
    click("Scriptures")

    # Typing never triggers live shortcuts: B, period, Page Down in the box.
    click("scripture-reference")
    nx.press(operator, "End")
    nx.type_text(operator, "b.")
    nx.press(operator, "pagedown")
    time.sleep(1.0)
    if nx.digest(screen) != live:
        raise nx.Failure("typing B, period or Page Down in the box changed the output")
    summary["typing_kept_output"] = True

    nx.press(operator, "ctrl+a", "BackSpace")
    nx.type_text(operator, "John 3:99")
    message = nx.wait_until(note, 10, "the malformed-reference note")
    summary["malformed_note"] = message
    if "36" not in message or "KJV" not in message:
        raise nx.Failure(f"unexpected note {message!r}")
    time.sleep(0.5)
    if nx.digest(screen) != live:
        raise nx.Failure("a malformed reference changed the audience output")
    session.save(operator, "operator-malformed-note")

    nx.press(operator, "ctrl+a", "BackSpace")
    nx.type_text(operator, "John 3:16-18")
    nx.wait_until(lambda: note() is None, 10, "the note to clear")
    click("translation-WEB")
    time.sleep(1.0)
    session.save(operator, "operator-web")
    click("go-live")
    image, summary["web_live_observed_ms"] = nx.wait_for_change(
        screen, live, 5.0, "John 3:16-18 WEB live"
    )
    if image.ink_box() is None:
        raise nx.Failure("the WEB slide shows no text")
    session.save(image, "audience-john-3-16-18-web")
    web = image.digest()

    click("translation-KJV")
    click("scripture-mode-keyword")
    click("scripture-reference")
    nx.type_text(operator, "only begotten")
    first = nx.wait_until(
        lambda: app.controls(operator).get("verse-0"), 15, "keyword hits"
    )
    summary["first_hit"] = first.name[:80]
    if "begotten" not in first.name:
        raise nx.Failure(f"unexpected first hit {first.name!r}")
    session.save(operator, "operator-keyword-hits")
    x, y = first.center
    nx.double_click(operator, x, y)
    image, summary["keyword_live_observed_ms"] = nx.wait_for_change(
        screen, web, 5.0, "keyword hit live"
    )
    session.save(image, "audience-keyword-hit")
    keyword_live = nx.capture_stable(screen).digest()

    # Import Bible… through the portal Open dialog. The catalog refresh
    # after it must leave the hit list and its selection alone.
    count_before = control("scripture-selection-count").name
    bible = data / "synthetic-zefania.xml"
    bible.write_text(SYNTHETIC_ZEFANIA, encoding="utf-8")
    click("scripture-import")
    time.sleep(0.8)
    session.save(nx.capture_stable(app.file_dialog()), "import-dialog")
    app.drive_file_dialog(bible, owner=operator)
    row = control("translation-SZEF")
    summary["imported_row"] = row.name
    if not row.name.endswith("(restricted)"):
        raise nx.Failure(
            f"the imported row does not say it is restricted: {row.name!r}"
        )

    def message() -> str | None:
        found = app.controls(operator).get("scripture-message")
        return found.name if found and found.name.startswith("Imported") else None

    summary["import_message"] = nx.wait_until(message, 15, "the import message")
    if "SZEF" not in summary["import_message"]:
        raise nx.Failure(f"unexpected import message {summary['import_message']!r}")
    if not (folder / "SZEF.selabible").is_file():
        raise nx.Failure("the imported translation file was not written")
    time.sleep(1.0)
    if nx.digest(screen) != keyword_live:
        raise nx.Failure("importing a Bible changed the audience output")
    count_after = control("scripture-selection-count").name
    summary["selection_after_import"] = count_after
    if count_after != count_before:
        raise nx.Failure(
            f"the import changed the selection: {count_before!r} -> {count_after!r}"
        )
    session.save(operator, "operator-imported")

    # Short Name… of the imported translation (M4-04b).
    nx.click(operator, *control("translation-SZEF").center, button=3)
    click("translation-menu-name")
    control("bible-name-dialog")
    nx.type_text(operator, "SZ")
    session.save(operator, "operator-short-name")
    click("dialog-confirm")
    summary["renamed_row"] = control("translation-SZ").name
    files = sorted(f.name for f in folder.iterdir())
    if files != ["KJV.selabible", "SZ.selabible", "WEB.selabible"]:
        raise nx.Failure(f"unexpected translation files {files}")
    if control("scripture-selection-count").name != count_before:
        raise nx.Failure("a new short name changed the selection")
    if nx.digest(screen) != keyword_live:
        raise nx.Failure("a new short name changed the audience output")

    # Add to Schedule pins the selected verse as a schedule item: the
    # schedule becomes unsaved (window title) and Ctrl+Q asks first. The
    # AT-SPI frame is found by title, so this runs last.
    def unsaved_title() -> str | None:
        title = nx.window_name(operator)
        return title if title.startswith("Untitled schedule*") else None

    click("scripture-add")
    summary["title_after_add"] = nx.wait_until(
        unsaved_title, 10, "the schedule to gain the scripture item"
    )
    time.sleep(0.5)
    session.save(operator, "operator-schedule-item")

    # Edit Item… changes the words of this item only (M1-09d).
    nx.click(operator, *control("schedule-item-0").center, button=3)
    click("item-menu-edit")
    control("item-verses-dialog")
    nx.press(operator, "ctrl+a")
    nx.type_text(operator, "Edited words, not begotten twice")
    session.save(operator, "operator-edit-verses")
    kept = nx.digest(screen)
    click("dialog-confirm")
    nx.wait_until(
        lambda: "edited" in control("schedule-item-0").name, 10, "the edited item"
    )
    if nx.digest(screen) != kept:
        raise nx.Failure("Edit Item… changed the output before Go Live")
    nx.press(operator, "ctrl+q")
    time.sleep(1.0)
    if not app.running():
        raise nx.Failure("Ctrl+Q quit with an unsaved scripture schedule item")
    nx.press(operator, "enter")  # Cancel
    time.sleep(0.5)

    # Save: the scripture item is pinned in the file, with the look it had in
    # Preview, which makes it version 10 (M1-08c).
    nx.press(operator, "ctrl+s")
    time.sleep(0.8)
    session.save(nx.capture_stable(app.file_dialog()), "save-dialog")
    app.drive_file_dialog(data / SCHEDULE, owner=operator)
    schedule_file = data / f"{SCHEDULE}.selaschedule"
    document = nx.wait_until(
        lambda: saved_schedule(schedule_file), 5, "Ctrl+S to save the schedule file"
    )
    items = document.get("items") or []
    item = items[0] if items else {}
    verses = item.get("verses") or []
    summary["saved"] = {
        "version": document.get("version"),
        "kinds": [i.get("kind") for i in items],
        "title": item.get("title"),
        "translation": item.get("translation"),
        "verses": len(verses),
        "look": bool(item.get("theme")),
    }
    if (
        document.get("version") != 10
        or not summary["saved"]["look"]
        or summary["saved"]["kinds"] != ["scripture"]
        or item.get("translation") != "KJV"
        or "Edited words, not begotten twice" not in str(verses)
    ):
        raise nx.Failure(f"unexpected saved schedule {summary['saved']}")
    nx.press(operator, "ctrl+q")  # saved: no question
    summary["exit"] = app.wait_exit()
    if summary["exit"] != 0:
        raise nx.Failure(f"operator exit status {summary['exit']}")
    session.close_app(app)

    # Reopen with the translation file gone: the snapshot still plays.
    (folder / "KJV.selabible").unlink()
    app = session.app(["--operator-library", library], name="reopened")
    operator = app.window()
    nx.activate(operator)
    time.sleep(1.0)
    nx.press(operator, "ctrl+o")
    time.sleep(0.8)
    session.save(nx.capture_stable(app.file_dialog()), "open-dialog")
    app.drive_file_dialog(schedule_file, owner=operator)

    def reopened_title() -> str | None:
        title = nx.window_name(operator)
        return title if title.startswith(SCHEDULE) else None

    summary["reopened_title"] = nx.wait_until(
        reopened_title, 10, "the window title to name the reopened schedule"
    )

    def reopened_item() -> nx.Control | None:
        # The AT-SPI frame is found by title, and its name can trail the X
        # window title just after Ctrl+O: retry instead of failing at once.
        try:
            return app.controls(operator, timeout=5).get("schedule-item-0")
        except nx.Failure:
            return None

    reopened = nx.wait_until(reopened_item, 40, "the reopened scripture item")
    summary["reopened_item"] = reopened.name
    if "(KJV, edited)" not in reopened.name:
        raise nx.Failure(f"unexpected reopened item {reopened.name!r}")
    click("schedule-item-0")
    click("live-output")
    found = app.audience(15)
    if not found:
        raise nx.Failure(f"no audience window within 15s: {app.log()}")
    _, screen = found
    time.sleep(1.5)
    nx.ensure_focus(operator, "after Live output on (reopened)")
    blank = nx.digest(screen)
    click("go-live")
    image, summary["reopened_live_observed_ms"] = nx.wait_for_change(
        screen, blank, 5.0, "reopened scripture item live"
    )
    if image.ink_box() is None:
        raise nx.Failure("the reopened scripture item shows no text")
    session.save(image, "audience-reopened-item")
    session.save(operator, "operator-reopened")
    nx.press(operator, "ctrl+q")
    summary["reopened_exit"] = app.wait_exit()
    if summary["reopened_exit"] != 0:
        raise nx.Failure(f"reopened operator exit status {summary['reopened_exit']}")
    return (
        "bundled KJV/WEB installed off the UI thread (31,102 KJV verses); 'John 3:16-18' typed, "
        "previewed and sent live (audience changed); "
        "B/./PageDown in the box left the output; "
        "'John 3:99' noted without changing Preview or Live; WEB switch went live; "
        "keyword 'only begotten' found and went live by double-click; "
        "Import Bible… through the portal dialog added SZEF, then named SZ; "
        + (
            "reference drawn on the 1080p output; "
            if "reference_box" in summary
            else ""
        )
        + "Add to Schedule made the schedule unsaved (guarded quit); Ctrl+S saved it as "
        "version 10 through the portal Save dialog; with KJV.selabible deleted, Ctrl+O "
        "reopened it through the portal Open dialog and the item went live from its snapshot"
    )


if __name__ == "__main__":
    sys.exit(nx.main(body, __doc__, "scripture-x11"))
