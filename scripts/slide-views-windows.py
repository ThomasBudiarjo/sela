"""Windows native check: Preview's slide pictures and text view.

Usage: python scripts/slide-views-windows.py [--binary sela.exe]
       [--seed seed_library.exe] [--song heavy] [--out DIR]

Runs Sela on a private Win32 desktop, like assistant-windows.py: nothing shows
on the owner's screen and no real mouse or keyboard is used. It puts a song in
Preview, captures the slides, switches Preview to text and back, and checks
that the pane changed, that the choice was saved and that both slide captures
are the same. Look at the captures in --out for the rest.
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
import threading
import time

from PIL import Image, ImageChops

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
_spec = importlib.util.spec_from_file_location(
    "assistant_windows", ROOT / "scripts" / "assistant-windows.py"
)
aw = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(aw)
st, rw, user32, kernel32 = aw.st, aw.rw, aw.user32, aw.kernel32


def changed(first: pathlib.Path, second: pathlib.Path, box) -> int:
    """How many pixels of `box` differ clearly."""
    images = [Image.open(p).convert("L").crop(box) for p in (first, second)]
    return sum(ImageChops.difference(*images).histogram()[32:])


def check(desktop, name: str, args, summary: dict) -> None:
    data = pathlib.Path(tempfile.mkdtemp(prefix="sela-views-"))
    library = data / "library.sqlite"
    subprocess.run([str(args.seed), str(library), f"--{args.song}-song"], check=True)
    startup = st.STARTUPINFO(cb=ctypes.sizeof(st.STARTUPINFO), lpDesktop=name)
    info = st.PROCESS_INFORMATION()
    command = ctypes.create_unicode_buffer(
        subprocess.list2cmdline(
            [str(args.binary.resolve()), "--operator-library", str(library)]
        )
    )
    if not kernel32.CreateProcessW(
        None,
        command,
        None,
        None,
        False,
        0x08000000,
        None,
        None,
        ctypes.byref(startup),
        ctypes.byref(info),
    ):
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        deadline = time.monotonic() + 15
        while (hwnd := st.visible_window(desktop, info.dwProcessId)) is None:
            if time.monotonic() > deadline:
                raise RuntimeError("no operator window")
            time.sleep(0.05)
        time.sleep(2.5)
        width, height, scale = aw.client(hwnd)
        summary["client"] = [width, height, scale]
        # The default layout: Schedule 24%, then Preview half of the rest; the
        # upper area is 62% high; the first song is under the resource tabs.
        left = 0.24 * width
        right = left + 0.5 * (width - left)
        shots = [args.out / n for n in ("01-slides.png", "02-text.png", "03-back.png")]
        aw.click(hwnd, left + 200 * scale, 0.73 * height)
        time.sleep(3)
        rw.capture(hwnd, shots[0])
        header = (28 + 40 + 16) * scale
        aw.click(hwnd, right - 37 * scale, header)
        time.sleep(0.8)
        rw.capture(hwnd, shots[1])
        saved = (data / "settings.txt").read_text(encoding="utf-8")
        summary["saved"] = "preview_text=1" in saved
        aw.click(hwnd, right - 85 * scale, header)
        time.sleep(1.5)
        rw.capture(hwnd, shots[2])
        # The list only, without the header whose buttons change too.
        box = [round(v) for v in (left + 20, header + 40, right - 20, 0.55 * height)]
        summary["text_differs"] = changed(shots[0], shots[1], box)
        summary["back_differs"] = changed(shots[0], shots[2], box)
        if not summary["saved"]:
            raise RuntimeError("the text view was not saved")
        if summary["text_differs"] < 1000 or summary["back_differs"] > 100:
            raise RuntimeError("the views did not switch")
    finally:
        kernel32.TerminateProcess(info.hProcess, 1)
        kernel32.WaitForSingleObject(info.hProcess, 5000)
        kernel32.CloseHandle(info.hProcess)
        kernel32.CloseHandle(info.hThread)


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
    parser.add_argument(
        "--song", default="heavy", help="heavy, formatted, background or arranged"
    )
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        default=ROOT / ".amp/in/artifacts/slide-views-windows",
    )
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    summary: dict = {"status": "FAIL"}

    def work() -> None:
        # Window messages only reach windows of the calling thread's desktop.
        name = f"sela-views-{os.getpid()}"
        desktop = user32.CreateDesktopW(name, None, None, 0, st.GENERIC_ALL, None)
        if not desktop or not user32.SetThreadDesktop(desktop):
            summary["error"] = str(ctypes.WinError(ctypes.get_last_error()))
            return
        try:
            check(desktop, name, args, summary)
            summary["status"] = "PASS"
        except (OSError, RuntimeError, KeyError, ValueError) as error:
            summary["error"] = repr(error)

    thread = threading.Thread(target=work)
    thread.start()
    thread.join()
    (args.out / "summary.json").write_text(
        json.dumps(summary, indent=2), encoding="utf-8"
    )
    print(json.dumps(summary))
    return 0 if summary["status"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
