"""Windows startup and idle cost of the operator (M5-01), without the desktop.

Usage: python scripts/startup-windows.py [--binary sela.exe] [--library DB]
       [--runs N] [--idle SECONDS] [--out FILE]

Starts Sela on a private Win32 desktop, so no window appears, no input is sent
and the foreground does not change. Per run it records, from process creation:
the operator window becoming visible, the first render and the first render with
the song list (both from SELA_FRAME_LOG), and after `--idle` seconds the memory
and the CPU time used while idle. Every run gets its own copy of
the library, or an empty profile without `--library`.

What it does not measure: a present reaching the screen (a hidden desktop is
never scanned out), a cold file cache, the audience process, or GPU memory.
"""

from __future__ import annotations

import argparse
import ctypes
import json
import os
import pathlib
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from ctypes import wintypes as w

ROOT = pathlib.Path(__file__).resolve().parents[1]
user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
psapi = ctypes.WinDLL("psapi", use_last_error=True)

GENERIC_ALL = 0x10000000
WM_CLOSE = 0x0010
WAIT_OBJECT_0 = 0
EPOCH_1601_MS = 11_644_473_600_000


class STARTUPINFO(ctypes.Structure):
    _fields_ = [("cb", w.DWORD), ("lpReserved", w.LPWSTR), ("lpDesktop", w.LPWSTR), ("lpTitle", w.LPWSTR),
                ("dwX", w.DWORD), ("dwY", w.DWORD), ("dwXSize", w.DWORD), ("dwYSize", w.DWORD),
                ("dwXCountChars", w.DWORD), ("dwYCountChars", w.DWORD), ("dwFillAttribute", w.DWORD),
                ("dwFlags", w.DWORD), ("wShowWindow", w.WORD), ("cbReserved2", w.WORD),
                ("lpReserved2", ctypes.c_void_p), ("hStdInput", w.HANDLE), ("hStdOutput", w.HANDLE),
                ("hStdError", w.HANDLE)]


class PROCESS_INFORMATION(ctypes.Structure):
    _fields_ = [("hProcess", w.HANDLE), ("hThread", w.HANDLE), ("dwProcessId", w.DWORD), ("dwThreadId", w.DWORD)]


class MEMORY(ctypes.Structure):
    _fields_ = [("cb", w.DWORD), ("PageFaultCount", w.DWORD),
                *[(name, ctypes.c_size_t) for name in (
                    "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage",
                    "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage", "PagefileUsage",
                    "PeakPagefileUsage", "PrivateUsage")]]


WNDENUMPROC = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
user32.CreateDesktopW.argtypes = [w.LPCWSTR, w.LPCWSTR, ctypes.c_void_p, w.DWORD, w.DWORD, ctypes.c_void_p]
user32.CreateDesktopW.restype = w.HANDLE
user32.CloseDesktop.argtypes = [w.HANDLE]
user32.SetThreadDesktop.argtypes = [w.HANDLE]
user32.EnumDesktopWindows.argtypes = [w.HANDLE, WNDENUMPROC, w.LPARAM]
user32.GetWindowThreadProcessId.argtypes = [w.HWND, ctypes.POINTER(w.DWORD)]
user32.IsWindowVisible.argtypes = [w.HWND]
user32.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
kernel32.CreateProcessW.argtypes = [w.LPCWSTR, w.LPWSTR, ctypes.c_void_p, ctypes.c_void_p, w.BOOL, w.DWORD,
                                    ctypes.c_void_p, w.LPCWSTR, ctypes.POINTER(STARTUPINFO),
                                    ctypes.POINTER(PROCESS_INFORMATION)]
kernel32.WaitForSingleObject.argtypes = [w.HANDLE, w.DWORD]
kernel32.TerminateProcess.argtypes = [w.HANDLE, w.UINT]
kernel32.CloseHandle.argtypes = [w.HANDLE]
kernel32.GetProcessTimes.argtypes = [w.HANDLE, *[ctypes.POINTER(ctypes.c_uint64)] * 4]
psapi.GetProcessMemoryInfo.argtypes = [w.HANDLE, ctypes.POINTER(MEMORY), w.DWORD]


def times(process) -> tuple[float, float]:
    """Creation time (Unix ms) and CPU time used so far (ms)."""
    values = [ctypes.c_uint64() for _ in range(4)]
    if not kernel32.GetProcessTimes(process, *map(ctypes.byref, values)):
        raise OSError("GetProcessTimes failed")
    return values[0].value / 10_000 - EPOCH_1601_MS, (values[2].value + values[3].value) / 10_000


def memory(process) -> MEMORY:
    info = MEMORY(cb=ctypes.sizeof(MEMORY))
    if not psapi.GetProcessMemoryInfo(process, ctypes.byref(info), info.cb):
        raise OSError("GetProcessMemoryInfo failed")
    return info


def visible_window(desktop, pid: int) -> int | None:
    found: list[int] = []

    def visit(hwnd, _):
        owner = w.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            found.append(int(hwnd))
        return True

    user32.EnumDesktopWindows(desktop, WNDENUMPROC(visit), 0)
    return found[0] if found else None


def run(desktop, name: str, binary: pathlib.Path, library: pathlib.Path | None, idle: float) -> dict:
    data = pathlib.Path(tempfile.mkdtemp(prefix="sela-startup-"))
    process = None
    try:
        copy = data / "library.sqlite"
        if library:
            shutil.copyfile(library, copy)
        log = data / "frames.log"
        os.environ["SELA_FRAME_LOG"] = str(log)
        startup = STARTUPINFO(cb=ctypes.sizeof(STARTUPINFO), lpDesktop=name)
        info = PROCESS_INFORMATION()
        command = ctypes.create_unicode_buffer(
            subprocess.list2cmdline([str(binary), "--operator-library", str(copy)])
        )
        # CREATE_NO_WINDOW: a console build must not open a console either.
        if not kernel32.CreateProcessW(None, command, None, None, False, 0x08000000, None, None,
                                       ctypes.byref(startup), ctypes.byref(info)):
            raise ctypes.WinError(ctypes.get_last_error())
        kernel32.CloseHandle(info.hThread)
        process = info.hProcess
        created, _ = times(process)
        deadline = time.monotonic() + 15
        while (hwnd := visible_window(desktop, info.dwProcessId)) is None:
            if time.monotonic() > deadline:
                raise RuntimeError("no window within 15 s")
            time.sleep(0.002)
        window = time.time() * 1000 - created
        time.sleep(3)  # library open, font scan, FFmpeg check and thumbnails
        settled, settled_at = times(process)[1], time.time() * 1000 - created
        time.sleep(idle)
        used, idle_until = times(process)[1] - settled, time.time() * 1000 - created
        info_memory = memory(process)
        user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
        if kernel32.WaitForSingleObject(process, 10_000) != WAIT_OBJECT_0:
            raise RuntimeError("did not close within 10 s")
        frames = [line.split() for line in log.read_text().splitlines()]
        renders = [float(frame[0]) - created for frame in frames]
        starting = [at for at in renders if at < settled_at]
        listed = [at for at, frame in zip(renders, frames) if frame[3] != "0"]
        if library and not listed:
            raise RuntimeError("the song list never appeared")
        return {
            "window_ms": round(window, 1),
            "first_render_ms": round(renders[0], 1),
            **({"first_render_with_songs_ms": round(listed[0], 1)} if listed else {}),
            "last_startup_render_ms": round(starting[-1], 1),
            "startup_cpu_ms": round(settled, 1),
            "idle_renders": sum(settled_at <= at < idle_until for at in renders),
            "idle_cpu_percent_of_a_core": round(used / (idle * 10), 2),
            "working_set_mb": round(info_memory.WorkingSetSize / 2**20, 1),
            "peak_working_set_mb": round(info_memory.PeakWorkingSetSize / 2**20, 1),
            "private_mb": round(info_memory.PrivateUsage / 2**20, 1),
        }
    finally:
        if process:
            if kernel32.WaitForSingleObject(process, 0) != WAIT_OBJECT_0:
                kernel32.TerminateProcess(process, 1)
                kernel32.WaitForSingleObject(process, 5000)
            kernel32.CloseHandle(process)
        shutil.rmtree(data, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=ROOT / "target/release/sela.exe")
    parser.add_argument("--library", type=pathlib.Path)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--idle", type=float, default=5)
    parser.add_argument("--out", type=pathlib.Path)
    args = parser.parse_args()
    results: list[dict] = []
    errors: list[BaseException] = []

    def work() -> None:
        # Window messages only reach windows of the calling thread's desktop.
        name = f"sela-startup-{os.getpid()}"
        desktop = user32.CreateDesktopW(name, None, None, 0, GENERIC_ALL, None)
        if not desktop or not user32.SetThreadDesktop(desktop):
            errors.append(ctypes.WinError(ctypes.get_last_error()))
            return
        try:
            for _ in range(args.runs):
                results.append(run(desktop, name, args.binary.resolve(), args.library, args.idle))
                print(json.dumps(results[-1]), flush=True)
        except (OSError, RuntimeError) as error:
            errors.append(error)

    thread = threading.Thread(target=work)
    thread.start()
    thread.join()
    if errors:
        print(f"FAIL: {errors[0]}", file=sys.stderr)
        return 1
    summary = {
        key: {"median": round(statistics.median(r[key] for r in results), 2), "max": max(r[key] for r in results)}
        for key in results[0]
    }
    print(json.dumps(summary, indent=1))
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(json.dumps({"summary": summary, "runs": results}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
