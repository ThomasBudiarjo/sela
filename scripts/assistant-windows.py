"""Windows native check: the assistant panel against a local stand-in provider.

Usage: python scripts/assistant-windows.py [--binary sela.exe]
       [--seed seed_library.exe] [--out DIR]

Runs Sela on a private Win32 desktop: no window on the owner's screen, no real
mouse or keyboard, no foreground change. A small HTTP server on this computer
plays an OpenAI-compatible provider that streams a scripted answer, so the real
network client, agent thread, library and window tools run; nothing is sent
outside. The script types a request, presses Send and checks that the song the
"model" saved reached the Schedule and Preview, that its tools were answered in order and
that the reply is on screen (captures in --out).
"""

from __future__ import annotations

import argparse
import ctypes
import ctypes.wintypes as w
import http.server
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import threading
import time
from typing import ClassVar

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))


def load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


st = load("startup_windows", "startup-windows.py")
rw = load("reference_win", "reference_win.py")
user32, kernel32 = st.user32, st.kernel32
WM_CHAR = 0x0102
WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP = 0x0200, 0x0201, 0x0202
SONG = {
    "title": "Assistant Test Hymn",
    "authors": "Sela",
    "slides": [
        {
            "label": "Verse 1",
            "lyrics": "A line the model wrote\nfor this check only",
            "format": {"color": "#ffcc00", "bold": True},
        },
        {"label": "Chorus", "lyrics": "Another test line"},
    ],
}


class Provider(http.server.BaseHTTPRequestHandler):
    """Answers in three steps: save the song, schedule it, say so."""

    asked: ClassVar[list[dict]] = []

    def log_message(self, *_args) -> None:
        pass

    def do_POST(self) -> None:
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        self.asked.append(body)
        results = [m["content"] for m in body["messages"] if m["role"] == "tool"]
        if not results:
            events = [
                self.text("I will add it. "),
                self.call("search_songs", {"query": "assistant test"}),
                self.call("save_song", SONG, 1),
            ]
        elif len(results) == 2:
            song = json.loads(results[1])["song_id"]
            events = [
                self.call("schedule_add", {"song_ids": [song]}),
                self.call("show_in_preview", {"item": 1}, 1),
            ]
        else:
            events = [
                self.text(part)
                for part in (
                    "I added “Assistant Test Hymn” ",
                    "and put it on the schedule.",
                )
            ]
        done = "tool_calls" if len(results) < 3 else "stop"
        events.append({"choices": [{"delta": {}, "finish_reason": done}]})
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.end_headers()
        for event in events:
            self.wfile.write(f"data: {json.dumps(event)}\n\n".encode())
            self.wfile.flush()
            time.sleep(0.15)
        self.wfile.write(b"data: [DONE]\n\n")

    @staticmethod
    def text(text: str) -> dict:
        return {"choices": [{"delta": {"content": text}}]}

    @staticmethod
    def call(name: str, arguments: dict, index: int = 0) -> dict:
        function = {"name": name, "arguments": json.dumps(arguments)}
        call = {"index": index, "id": f"{name}-{index}", "function": function}
        return {"choices": [{"delta": {"tool_calls": [call]}}]}


def client(hwnd: int) -> tuple[int, int, float]:
    rect = w.RECT()
    user32.GetClientRect(w.HWND(hwnd), ctypes.byref(rect))
    return rect.right, rect.bottom, user32.GetDpiForWindow(w.HWND(hwnd)) / 96


def click(hwnd: int, x: float, y: float) -> None:
    point = (int(y) << 16) | int(x)
    user32.PostMessageW(hwnd, WM_MOUSEMOVE, 0, point)
    time.sleep(0.1)
    user32.PostMessageW(hwnd, WM_LBUTTONDOWN, 1, point)
    user32.PostMessageW(hwnd, WM_LBUTTONUP, 0, point)
    time.sleep(0.4)


def check(desktop, name: str, args, summary: dict) -> None:
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    data = pathlib.Path(tempfile.mkdtemp(prefix="sela-assistant-"))
    library = data / "library.sqlite"
    subprocess.run([str(args.seed), str(library), "--second-song"], check=True)
    address = f"http://127.0.0.1:{server.server_address[1]}/v1"
    choice = {"base_url": address, "model": "stand-in"}
    settings = {
        "provider": "openai-compatible",
        "open": True,
        "choices": {"openai-compatible": choice},
    }
    (data / "assistant.json").write_text(json.dumps(settings))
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
        width, height, scale = client(hwnd)
        summary["client"] = [width, height, scale]
        rw.capture(hwnd, args.out / "01-open.png")
        # The message box fills the bottom of the 380-wide panel.
        click(hwnd, width - 190 * scale, height - 80 * scale)
        for letter in "add the test hymn":
            user32.PostMessageW(hwnd, WM_CHAR, ord(letter), 1)
        time.sleep(0.5)
        rw.capture(hwnd, args.out / "02-typed.png")
        # Posted virtual keys do not reach GPUI on a hidden desktop; Enter is
        # covered by the GPUI tests.
        click(hwnd, width - 32 * scale, height - 21 * scale)
        time.sleep(0.6)
        rw.capture(hwnd, args.out / "03-working.png")
        deadline = time.monotonic() + 20
        while len(Provider.asked) < 3:
            if time.monotonic() > deadline:
                raise RuntimeError(
                    f"the provider was asked {len(Provider.asked)} times"
                )
            time.sleep(0.1)
        time.sleep(1.5)
        rw.capture(hwnd, args.out / "04-done.png")
        click(hwnd, width - 50 * scale, 44 * scale)
        time.sleep(0.5)
        rw.capture(hwnd, args.out / "05-settings.png")
        asked = Provider.asked[-1]["messages"]
        summary["asked"] = asked[1]["content"]
        if summary["asked"] != "add the test hymn":
            raise RuntimeError(f"the message was {summary['asked']!r}")
        state = json.loads(asked[-1]["content"])
        summary["schedule"] = state["schedule"]["items"]
        summary["preview"] = state["preview"]["title"]
        if summary["preview"] != SONG["title"] or len(summary["schedule"]) != 1:
            raise RuntimeError(f"unexpected state {state}")
        if not (data / "Assistant").is_dir():
            raise RuntimeError("the conversation was not saved")
    finally:
        kernel32.TerminateProcess(info.hProcess, 1)
        kernel32.WaitForSingleObject(info.hProcess, 5000)
        kernel32.CloseHandle(info.hProcess)
        kernel32.CloseHandle(info.hThread)
        server.shutdown()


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
        "--out", type=pathlib.Path, default=ROOT / ".amp/in/artifacts/assistant-windows"
    )
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    summary: dict = {"status": "FAIL"}

    def work() -> None:
        # Window messages only reach windows of the calling thread's desktop.
        name = f"sela-assistant-{os.getpid()}"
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
