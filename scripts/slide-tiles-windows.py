"""Windows native check: scrolling a 200-slide item in Preview and Live (M5-01).

Usage: python scripts/slide-tiles-windows.py [--binary sela.exe]
       [--seed seed_library.exe] [--out DIR] [--measure-only]

Puts the heavy song of prep-windows.py in Preview and Live with Live output
off, turns the wheel over Preview at a steady rate and reads the operator's
render-to-render times from SELA_FRAME_LOG and its CPU time. Then checks what only drawing the
visible tiles could break: blank tiles after a scroll, the accessibility tree,
and the keyboard on a focused slide that scrolled out. `--measure-only` stops
after the timing, to compare an older binary. Use a release build. Needs
exclusive use of the keyboard and mouse.
"""

from __future__ import annotations

import argparse
import ctypes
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
CLIENT = (1600, 1000)
NOTCHES = 160
INTERVAL = 0.016
SLIDES = 200


def load(name: str):
    spec = importlib.util.spec_from_file_location(
        name.replace("-", "_"), ROOT / "scripts" / f"{name}.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


lo = load("live-output-windows")
a11y = load("a11y-windows")


def wheel(notches: int) -> None:
    item = nw.INPUT(type=0)
    item.u.mi = nw.MOUSEINPUT(mouseData=(notches * 120) & 0xFFFFFFFF, dwFlags=0x0800)
    nw._send([item])


def turn(hwnd: int, notches: int) -> tuple[float, float]:
    """Steady single notches; returns the wall-clock window in ms."""
    nw.ensure_foreground(hwnd, "wheel input")
    started = time.time() * 1000
    due = time.perf_counter()
    for _ in range(abs(notches)):
        wheel(1 if notches > 0 else -1)
        due += INTERVAL
        time.sleep(max(0.0, due - time.perf_counter()))
    return started, time.time() * 1000


def cpu_ms(process: subprocess.Popen) -> float:
    """CPU time the operator process has used, all threads."""
    times = [ctypes.c_uint64() for _ in range(4)]
    if not ctypes.windll.kernel32.GetProcessTimes(
        ctypes.c_void_p(int(process._handle)), *map(ctypes.byref, times)
    ):
        raise nw.Failure("GetProcessTimes failed")
    return (times[2].value + times[3].value) / 10_000


def pacing(log: pathlib.Path, window: tuple[float, float]) -> dict:
    frames = [tuple(map(float, line.split())) for line in log.read_text().splitlines()]
    gaps = sorted(gap for at, gap, *_ in frames if window[0] + 50 <= at <= window[1])
    if len(gaps) < 10:
        raise nw.Failure(f"only {len(gaps)} renders while scrolling")
    pick = lambda p: round(gaps[min(len(gaps) - 1, int(len(gaps) * p))], 1)
    seconds = (window[1] - window[0] - 50) / 1000
    return {
        "renders": len(gaps),
        "renders_per_s": round(len(gaps) / seconds, 1),
        "gap_p50_ms": pick(0.5),
        "gap_p95_ms": pick(0.95),
        "gap_max_ms": round(gaps[-1], 1),
    }


def tiles(doc: dict) -> dict[int, dict]:
    return {
        int(node["automationId"].rsplit("-", 1)[1]): node
        for node in doc["nodes"]
        if node["automationId"].startswith("preview-slide-")
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--binary", type=pathlib.Path, default=ROOT / "target/release/sela.exe"
    )
    parser.add_argument(
        "--seed",
        type=pathlib.Path,
        default=ROOT / "target/release/examples/seed_library.exe",
    )
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        default=ROOT / ".amp/in/artifacts/slide-tiles-windows",
    )
    parser.add_argument("--measure-only", action="store_true")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    summary: dict = {"status": "FAIL", "binary": str(args.binary)}
    data = pathlib.Path(tempfile.mkdtemp(prefix="sela-tiles-"))
    library = data / "library.sqlite"
    log = data / "frames.log"
    subprocess.run([str(args.seed), str(library), "--heavy-song"], check=True)
    os.environ["SELA_FRAME_LOG"] = str(log)
    app = nw.App(args.binary, ["--operator-library", str(library)])
    exit_code = 1

    def expect(ok: bool, what: str) -> None:
        summary.setdefault("checks", []).append([bool(ok), what])
        if not ok:
            raise nw.Failure(what)

    try:
        operator = app.window()
        run = lo.Run(operator, args.out, summary)
        nw.activate(operator)
        summary["client"] = nw.resize_client(operator, *CLIENT)
        summary["dpi"] = nw.dpi(operator)
        time.sleep(1.0)
        # No UIA before the timing: an attached client makes frames dearer.
        run.keys(*["tab"] * lo.TABS_TO_FIRST_SONG, "enter", *["tab"] * 3, "enter")
        time.sleep(1.5)
        run.keys(*["shift+tab"] * 22, "enter")  # Live output on
        if not lo.audience(app.process.pid, 15):
            raise nw.Failure("no audience window")
        time.sleep(2.0)
        nw.activate(operator)
        nw.press(operator, "pagedown")  # Go Live, so both panes hold 200 tiles
        time.sleep(2.0)
        width, height = nw.client_size(operator)
        nw.mouse_move(operator, round(width * 0.4), round(height * 0.4))
        time.sleep(0.5)
        run.save(operator, "01-top")
        windows, cpu = {}, {}
        for name, notches in (("down", -NOTCHES), ("up", NOTCHES)):
            used = cpu_ms(app.process)
            windows[name] = turn(operator, notches)
            cpu[name] = cpu_ms(app.process) - used
            time.sleep(0.8)
            run.save(operator, f"02-after-{name}")

        if not args.measure_only:
            before = tiles(a11y.uia(operator))
            expect(len(before) == SLIDES, f"UIA lists every slide: {len(before)}")
            expect(all(n["name"] for n in before.values()), "every slide has a name")
            origin = a11y.client_origin(operator)
            node = before[1]
            nw.click(
                operator,
                node["x"] + node["width"] // 2 - origin[0],
                node["y"] + node["height"] // 2 - origin[1],
            )
            time.sleep(0.3)
            nw.mouse_move(operator, round(width * 0.4), round(height * 0.4))
            for step in range(4):
                turn(operator, -12)
                time.sleep(0.3)
                run.save(operator, f"03-scrolled-{step}")
            moved = tiles(a11y.uia(operator))
            expect(moved[1]["y"] < before[1]["y"], "the clicked slide scrolled away")
            run.keys("down", "down")
            selected = [i for i, n in tiles(a11y.uia(operator)).items() if n["selected"]]
            expect(selected == [3], f"Down still moves from the hidden slide: {selected}")
            summary["resized"] = nw.resize_client(operator, 2000, 1100)
            run.save(operator, "04-resized")
        nw.activate(operator)
        run.keys("ctrl+q")
        summary["operator_exit"] = app.wait_exit()
        for name, window in windows.items():
            result = summary[f"scroll_{name}"] = pacing(log, window)
            result["cpu_ms_per_render"] = round(cpu[name] / result["renders"], 2)
        summary["status"] = "PASS"
        exit_code = 0
    except nw.Failure as failure:
        summary["failure"] = str(failure)
        print(f"FAIL: {failure}")
    finally:
        (args.out / "summary.json").write_text(json.dumps(summary, indent=2))
        print(json.dumps(summary, indent=2))
        app.close()
    return exit_code


if __name__ == "__main__":
    sys.exit(main())
