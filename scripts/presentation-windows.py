"""Windows native check: PowerPoint import and the Presentations tab (M4-06).

Usage: python scripts/presentation-windows.py [--binary sela.exe]
       [--seed seed_library.exe] [--out DIR]

Uses a private profile and makes its own two-slide deck with the installed
PowerPoint, one slide hidden. Presentations › Import… through the native Open
dialog reaches the review, Import saves the deck, Live output on, and a
double-click on the row changes the audience output. Needs Microsoft PowerPoint
installed and closed, a secondary monitor, and exclusive keyboard and mouse.
Captures and summary.json go to --out.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import native_win as nw

ROOT = pathlib.Path(__file__).resolve().parents[1]


def _load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


a11y = _load("a11y_windows", "a11y-windows.py")
lo = _load("live_output_windows", "live-output-windows.py")

MAKE_DECK = """
$a = New-Object -ComObject PowerPoint.Application
$d = $a.Presentations.Add(0)
$s = $d.Slides.Add(1, 1)
$s.Shapes.Title.TextFrame.TextRange.Text = 'Original probe slide'
$h = $d.Slides.Add(2, 2)
$h.SlideShowTransition.Hidden = -1
$d.SaveAs($env:SELA_DECK)
$d.Close()
$a.Quit()
"""


def wait_node(hwnd: int, aid: str, timeout: float = 60.0) -> dict:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        found = a11y.nodes_by_id(a11y.uia(hwnd)).get(aid)
        if found:
            return found
        time.sleep(0.4)
    raise nw.Failure(f"timed out waiting for {aid}")


def lit_share(window: int) -> float:
    """The share of sampled pixels that are bright."""
    _, _, pixels = nw.capture_client(window)
    sample = pixels[::4001 * 4]
    return sum(1 for value in sample if value > 200) / max(1, len(sample))


def click(hwnd: int, aid: str) -> None:
    a11y.click_node(hwnd, wait_node(hwnd, aid))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=ROOT / "target/debug/sela.exe")
    parser.add_argument(
        "--seed", type=pathlib.Path, default=ROOT / "target/debug/examples/seed_library.exe"
    )
    parser.add_argument(
        "--out", type=pathlib.Path, default=ROOT / ".amp/in/artifacts/presentation-windows"
    )
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    summary: dict = {"binary": str(args.binary)}

    def shot(window: int, name: str) -> None:
        width, height, pixels = nw.capture_client(window)
        nw.write_png(args.out / f"{name}.png", width, height, pixels)

    status = 1
    with tempfile.TemporaryDirectory(prefix="sela-presentation-") as temp:
        root = pathlib.Path(temp)
        library = root / "library.sqlite"
        deck = root / "Probe Deck.pptx"
        subprocess.run([str(args.seed), str(library)], check=True)
        subprocess.run(
            ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", MAKE_DECK],
            check=True,
            env={**os.environ, "SELA_DECK": str(deck)},
        )
        app = None
        try:
            app = nw.App(args.binary, ["--operator-library", str(library)])
            hwnd = app.window()
            nw.activate(hwnd)
            time.sleep(1.2)
            click(hwnd, "Presentations")
            click(hwnd, "import-presentation")
            nw.drive_file_dialog(app.process.pid, hwnd, str(deck))
            wait_node(hwnd, "dialog-confirm", 120.0)
            review = wait_node(hwnd, "presentation-status")["name"]
            summary["review"] = review
            shot(hwnd, "review-dialog")
            if "1 slide" not in review or "hidden" not in review:
                raise nw.Failure(f"unexpected review: {review}")
            click(hwnd, "dialog-confirm")
            time.sleep(1.0)
            click(hwnd, "dialog-cancel")
            wait_node(hwnd, "presentation-0")
            a11y.show_live_output(hwnd)
            seen = lo.audience(app.process.pid, 15)
            if not seen:
                raise nw.Failure("no audience window after Live output on")
            _, audience = seen
            blank = lo.digest(audience)
            row = wait_node(hwnd, "presentation-0")
            origin = a11y.client_origin(hwnd)
            x = row["x"] + row["width"] // 2 - origin[0]
            y = row["y"] + row["height"] // 2 - origin[1]
            nw.click(hwnd, x, y)
            time.sleep(0.1)
            nw.click(hwnd, x, y)
            if not a11y.wait_for(8.0, lambda: lo.digest(audience) != blank):
                raise nw.Failure("the slide never reached the audience output")
            # A new deck's slide is white: black here means no picture.
            shown = a11y.wait_for(8.0, lambda: lit_share(audience) > 0.5)
            width, height, pixels = nw.capture_client(audience)
            nw.write_png(args.out / "audience-slide.png", width, height, pixels)
            shot(hwnd, "operator-live")
            summary["lit_share"] = round(lit_share(audience), 3)
            if not shown:
                raise nw.Failure("the audience shows no slide picture")
            summary["status"] = "PASS"
            status = 0
            print("PASS: import, review, Live")
        except nw.Failure as error:
            summary["status"] = "FAIL"
            summary["error"] = str(error)
            print(f"FAIL: {error}")
        finally:
            if app is not None:
                app.close()
            (args.out / "summary.json").write_text(
                json.dumps(summary, indent=2), encoding="utf-8"
            )
    return status


if __name__ == "__main__":
    raise SystemExit(main())
