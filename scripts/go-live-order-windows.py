"""Windows native check: Go Live order, focus and auto-follow (RUN-W08 rules).

Usage: python scripts/go-live-order-windows.py [--binary sela.exe]
       [--seed seed_library.exe] [--monitor secondary] [--out DIR]

Private profile; Signal Hymn, Quiet Canticle and a 200-slide Heavy Hymn. Drives
the real mouse and keyboard and reads the operator through UIA:

1. Go Live on a schedule item selects the next one; Page Down walks the
   schedule, the last item stays, two quick Page Downs reach the second item,
   Page Up goes back (EW8-OBS-082).
2. N, Space, P and Backspace step slides in Live, not in Preview; Home and End
   on a Preview slide stay in Preview (EW8-OBS-080, -086).
3. Double-clicks on a schedule item, a Songs row and a Preview slide, and the
   pane that has the keys afterwards (EW8-OBS-081).
4. Alt+L from the Songs box opens Live and types nothing (EW8-OBS-083).
5. A Live click made while a double-clicked song still loads wins
   (EW8-OBS-066b); the song only reaches Preview.
6. Preview and Live scroll to the last of 200 slides and back (EW8-OBS-084).

Captures and summary.json go to --out. Takes over the real keyboard and mouse.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import pathlib
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import native_win as nw

ROOT = pathlib.Path(__file__).resolve().parents[1]
HYMN, QUIET, HEAVY = "Signal Hymn", "Quiet Canticle", "Heavy Hymn"
# Each of its 100 verses fills two slides.
LAST = 199


def load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


lo = load("live_output_windows", "live-output-windows.py")
a11y = load("a11y_windows", "a11y-windows.py")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--binary", type=pathlib.Path, default=ROOT / "target/debug/sela.exe"
    )
    parser.add_argument(
        "--seed",
        type=pathlib.Path,
        default=ROOT / "target/debug/examples/seed_library.exe",
    )
    parser.add_argument("--monitor", default="secondary")
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        default=ROOT / ".amp/in/artifacts/go-live-order-windows",
    )
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    summary: dict = {"status": "FAIL", "checks": {}}
    app = None
    hwnd = 0

    def nodes() -> dict[str, dict]:
        return a11y.nodes_by_id(a11y.uia(hwnd))

    def shot(name: str) -> None:
        width, height, pixels = nw.capture_client(hwnd)
        nw.write_png(args.out / f"{name}.png", width, height, pixels)

    def at(node: dict) -> tuple[int, int]:
        x, y = a11y.client_origin(hwnd)
        return (
            node["x"] + node["width"] // 2 - x,
            node["y"] + node["height"] // 2 - y,
        )

    def click(name: str, times: int = 1) -> None:
        # Apart from the click before it: never a double-click by accident.
        time.sleep(0.7)
        point = at(nodes()[name])
        for _ in range(times):
            nw.click(hwnd, *point)
        time.sleep(0.3)

    def song(title: str) -> str:
        return next(
            aid
            for aid, node in nodes().items()
            if aid.startswith("song-")
            and aid[5:].isdigit()
            and node["name"].startswith(title)
        )

    def selected(prefix: str) -> list[int]:
        return [
            int(aid.rsplit("-", 1)[1])
            for aid, node in nodes().items()
            if aid.startswith(prefix) and node["selected"]
        ]

    def expect(name: str, got, want) -> None:
        summary["checks"][name] = got
        if got != want:
            raise nw.Failure(f"{name}: {got!r}, expected {want!r}")

    def on_screen(name: str, title: str, slide: str) -> None:
        summary["checks"][name] = a11y.wait_live_status(
            hwnd, f"On screen: {title} · {slide}", 15, name
        )

    def stays(name: str, title: str, slide: str) -> None:
        time.sleep(1.0)
        status = a11y.live_status(hwnd)
        summary["checks"][name] = status
        if f"On screen: {title} · {slide}" not in status:
            raise nw.Failure(f"{name}: {status!r}")

    def schedule(name: str, index: int) -> None:
        a11y.wait_for(5, lambda: selected("schedule-item-") == [index])
        expect(name, selected("schedule-item-"), [index])

    def in_view(prefix: str, pane: str, index: int) -> bool:
        found = nodes()
        tile, area = found[f"{prefix}-{index}"], found[pane]
        return (
            tile["y"] >= area["y"]
            and tile["y"] + tile["height"] <= area["y"] + area["height"]
        )

    def follows(name: str, prefix: str, pane: str, index: int) -> None:
        expect(name, a11y.wait_for(8, lambda: in_view(prefix, pane, index)), True)

    try:
        data = pathlib.Path(tempfile.mkdtemp(prefix="sela-order-"))
        library = data / "library.sqlite"
        subprocess.run(
            [str(args.seed), str(library), "--second-song", "--heavy-song"], check=True
        )
        os.environ["SELA_AUDIENCE_MONITOR"] = args.monitor
        app = nw.App(args.binary, ["--operator-library", str(library)])
        hwnd = app.window()
        nw.activate(hwnd)
        time.sleep(1.5)
        for title in (HYMN, QUIET, HYMN):
            click(song(title))
            click("add-to-schedule")
        a11y.show_live_output(hwnd)
        found = lo.audience(app.process.pid, 20)
        if not found:
            raise nw.Failure("no audience window after Live output on")
        a11y.wait_live_status(hwnd, "×", 30, "audience output never became ready")

        # 1. Go Live moves the Schedule on.
        click("schedule-item-0")
        time.sleep(0.5)
        nw.press(hwnd, "pagedown")
        on_screen("first_item_live", HYMN, "Verse 1")
        schedule("schedule_moved_to_second", 1)
        nw.press(hwnd, "pagedown")
        on_screen("second_item_live", QUIET, "Verse 1")
        schedule("schedule_moved_to_third", 2)
        nw.press(hwnd, "pagedown")
        on_screen("third_item_live", HYMN, "Verse 1")
        nw.press(hwnd, "pagedown")
        schedule("last_item_stays", 2)
        nw.press(hwnd, "pageup")
        on_screen("page_up_goes_back", QUIET, "Verse 1")
        schedule("page_up_moves_on_from_there", 2)
        shot("01-schedule-walk")
        click("schedule-item-0")
        time.sleep(0.5)
        nw.press(hwnd, "pagedown")
        nw.press(hwnd, "pagedown")
        on_screen("two_quick_page_downs", QUIET, "Verse 1")
        schedule("two_quick_page_downs_selection", 2)

        # 2. Plain keys, in Live and in Preview.
        click("schedule-item-0")
        time.sleep(0.5)
        nw.press(hwnd, "pagedown")
        on_screen("hymn_again", HYMN, "Verse 1")
        for key, slide in (
            ("n", "Chorus"),
            ("space", "Bridge"),
            ("p", "Chorus"),
            ("backspace", "Verse 1"),
        ):
            nw.press(hwnd, key)
            on_screen(f"live_{key}", HYMN, slide)
        click("schedule-item-0")
        click("preview-slide-1")
        for key in ("n", "space", "right", "end"):
            nw.press(hwnd, key)
        expect("end_in_preview", selected("preview-slide-"), [2])
        stays("preview_keys_leave_live", HYMN, "Verse 1")

        # 3. Double-clicks and the focus they leave.
        click("preview-slide-1", times=2)
        on_screen("preview_double_click", HYMN, "Chorus")
        schedule("preview_double_click_keeps_schedule", 0)
        nw.press(hwnd, "right")
        stays("keys_stay_in_preview", HYMN, "Chorus")
        click("schedule-item-1", times=2)
        on_screen("schedule_double_click", QUIET, "Verse 1")
        schedule("schedule_double_click_moves_on", 2)
        click(song(HYMN), times=2)
        on_screen("songs_double_click", HYMN, "Verse 1")
        time.sleep(0.5)
        nw.press(hwnd, "right")
        on_screen("songs_double_click_focuses_live", HYMN, "Chorus")
        shot("02-double-clicks")

        # 4. Alt+L from the Songs box.
        found = nodes()
        box = next(
            node
            for aid, node in found.items()
            if aid.startswith("song-search") and node["controlType"].endswith("Edit")
        )
        nw.click(hwnd, *at(box))
        time.sleep(0.3)
        nw.press(hwnd, "alt+l")
        expect(
            "alt_l_from_the_box",
            a11y.wait_for(5, lambda: "bar-live-show" in nodes()),
            True,
        )
        nw.press(hwnd, "escape")
        nw.press(hwnd, "q")
        time.sleep(0.8)
        shot("03-box-after-alt-l")
        nw.press(hwnd, "escape")
        time.sleep(0.8)

        # 5. A newer Live click against a Songs Go Live that is still loading:
        # an exclusive lock on the library holds the song back meanwhile.
        found = nodes()
        row, tile = at(found[song(HEAVY)]), at(found["live-slide-0"])
        lock = sqlite3.connect(library, isolation_level=None)
        try:
            lock.execute("BEGIN EXCLUSIVE")
            nw.click(hwnd, *row)
            nw.click(hwnd, *row)
            nw.click(hwnd, *tile)
            on_screen("click_while_the_song_loads", HYMN, "Verse 1")
            expect("song_still_loading", f"preview-slide-{LAST}" in nodes(), False)
        finally:
            lock.close()
        expect(
            "song_reaches_preview",
            a11y.wait_for(15, lambda: f"preview-slide-{LAST}" in nodes()),
            True,
        )
        stays("newer_live_click_wins", HYMN, "Verse 1")
        locked = [n["name"] for n in a11y.uia(hwnd)["nodes"] if "Locked" in n["name"]]
        expect("no_stale_library_error", locked, [])
        shot("04-newer-click")

        # 6. Lists follow the current slide.
        click("preview-slide-0")
        nw.press(hwnd, "end")
        follows("preview_follows_to_the_end", "preview-slide", "Preview", LAST)
        shot("05-preview-end")
        nw.press(hwnd, "home")
        follows("preview_follows_back", "preview-slide", "Preview", 0)
        nw.press(hwnd, "pagedown")
        on_screen("heavy_live", HEAVY, "")
        nw.press(hwnd, "end")
        follows("live_follows_to_the_end", "live-slide", "Live", LAST)
        shot("06-live-end")
        nw.press(hwnd, "home")
        follows("live_follows_back", "live-slide", "Live", 0)
        summary["status"] = "PASS"
        print("PASS: Go Live order, focus, plain keys, Alt+L and auto-follow")
    except (nw.Failure, KeyError, StopIteration) as failure:
        summary["error"] = repr(failure)
        print(f"FAIL: {failure!r}")
        if hwnd and nw.user32.IsWindow(hwnd):
            shot("failure-operator")
    finally:
        if app is not None:
            app.close()
        (args.out / "summary.json").write_text(
            json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8"
        )
    return 0 if summary["status"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
