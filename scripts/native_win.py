"""Win32 helpers for native Sela checks. Standard library only (ctypes).

Every helper is scoped to a launched PID or HWND; nothing searches by title or
sends input without first verifying that the target window owns the foreground.
"""

from __future__ import annotations

import ctypes
import os
import struct
import subprocess
import tempfile
import time
import zlib
from ctypes import wintypes as w
from pathlib import Path

user32 = ctypes.WinDLL("user32", use_last_error=True)
gdi32 = ctypes.WinDLL("gdi32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)

# Physical-pixel coordinates for every call below.
user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))

user32.GetForegroundWindow.restype = w.HWND
user32.GetDC.restype = w.HDC
user32.GetDC.argtypes = [w.HWND]
user32.ReleaseDC.argtypes = [w.HWND, w.HDC]
user32.GetDpiForWindow.argtypes = [w.HWND]
user32.GetDpiForWindow.restype = w.UINT
user32.IsWindow.argtypes = [w.HWND]
user32.IsWindowVisible.argtypes = [w.HWND]
user32.SetForegroundWindow.argtypes = [w.HWND]
user32.GetWindow.argtypes = [w.HWND, w.UINT]
user32.GetWindow.restype = w.HWND
user32.GetWindowThreadProcessId.argtypes = [w.HWND, ctypes.POINTER(w.DWORD)]
user32.GetWindowThreadProcessId.restype = w.DWORD
user32.AttachThreadInput.argtypes = [w.DWORD, w.DWORD, w.BOOL]
user32.BringWindowToTop.argtypes = [w.HWND]
user32.GetClientRect.argtypes = [w.HWND, ctypes.POINTER(w.RECT)]
user32.GetWindowRect.argtypes = [w.HWND, ctypes.POINTER(w.RECT)]
user32.ClientToScreen.argtypes = [w.HWND, ctypes.POINTER(w.POINT)]
user32.SetWindowPos.argtypes = [w.HWND, w.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, w.UINT]
user32.GetWindowTextW.argtypes = [w.HWND, w.LPWSTR, ctypes.c_int]
user32.GetClassNameW.argtypes = [w.HWND, w.LPWSTR, ctypes.c_int]
kernel32.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
kernel32.OpenProcess.restype = w.HANDLE
kernel32.QueryFullProcessImageNameW.argtypes = [w.HANDLE, w.DWORD, w.LPWSTR, ctypes.POINTER(w.DWORD)]
kernel32.CloseHandle.argtypes = [w.HANDLE]
user32.SetCursorPos.argtypes = [ctypes.c_int, ctypes.c_int]
user32.MonitorFromWindow.argtypes = [w.HWND, w.DWORD]
user32.MonitorFromWindow.restype = w.HMONITOR
gdi32.CreateCompatibleDC.argtypes = [w.HDC]
gdi32.CreateCompatibleDC.restype = w.HDC
gdi32.CreateCompatibleBitmap.argtypes = [w.HDC, ctypes.c_int, ctypes.c_int]
gdi32.CreateCompatibleBitmap.restype = w.HBITMAP
gdi32.SelectObject.argtypes = [w.HDC, w.HGDIOBJ]
gdi32.SelectObject.restype = w.HGDIOBJ
gdi32.BitBlt.argtypes = [w.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, w.HDC, ctypes.c_int, ctypes.c_int, w.DWORD]
gdi32.GetDIBits.argtypes = [w.HDC, w.HBITMAP, w.UINT, w.UINT, ctypes.c_void_p, ctypes.c_void_p, w.UINT]
gdi32.DeleteObject.argtypes = [w.HGDIOBJ]
gdi32.DeleteDC.argtypes = [w.HDC]

WNDENUMPROC = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
user32.EnumWindows.argtypes = [WNDENUMPROC, w.LPARAM]
user32.EnumChildWindows.argtypes = [w.HWND, WNDENUMPROC, w.LPARAM]
user32.SendMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPCWSTR]
user32.SendMessageW.restype = ctypes.c_ssize_t
user32.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]

WM_SETTEXT = 0x000C
BM_CLICK = 0x00F5


def child_windows(hwnd: int, cls: str) -> list[int]:
    """Descendant windows of `hwnd` with the given Win32 class."""
    found: list[int] = []

    def visit(child, _):
        buffer = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(child, buffer, 64)
        if buffer.value == cls:
            found.append(int(child))
        return True

    user32.EnumChildWindows(hwnd, WNDENUMPROC(visit), 0)
    return found


def dialog_filename_edit(dialog: int) -> int | None:
    """The File name/Folder edit box of a common file dialog (#32770).

    It sits in a FloatNotifySink. The first ComboBoxEx32 of a modern dialog is
    the address bar, whose edit takes the text and does nothing with it.
    """
    for host in child_windows(dialog, "FloatNotifySink"):
        for combo in child_windows(host, "ComboBox"):
            for edit in child_windows(combo, "Edit"):
                return edit
    edits = child_windows(dialog, "Edit")
    return edits[0] if edits else None


def set_dialog_text(edit: int, text: str) -> None:
    """WM_SETTEXT: reliable where injected keystrokes can be partly eaten by
    the file box's autocompletion."""
    if not user32.SendMessageW(edit, WM_SETTEXT, 0, text):
        raise Failure(f"WM_SETTEXT failed: {ctypes.get_last_error()}")


def dialog_text(edit: int) -> str:
    box = ctypes.create_unicode_buffer(512)
    user32.GetWindowTextW(edit, box, 512)
    return box.value


def click_dialog_button(dialog: int, *names: str) -> bool:
    """BM_CLICK the first dialog button whose label matches (sans '&').

    Posted, not sent: Save runs the "Confirm Save As" modal inside the click,
    so a sent message would not return until someone answered that prompt.
    """
    wanted = {name.lower() for name in names}
    for button in child_windows(dialog, "Button"):
        if title(button).replace("&", "").strip().lower() in wanted:
            user32.PostMessageW(button, BM_CLICK, 0, 0)
            return True
    return False

VK = {"ctrl": 0x11, "alt": 0x12, "shift": 0x10, "tab": 0x09, "enter": 0x0D, "space": 0x20,
      "pageup": 0x21, "pagedown": 0x22, "up": 0x26, "down": 0x28, "delete": 0x2E, "insert": 0x2D,
      "backspace": 0x08, "home": 0x24, "end": 0x23, "left": 0x25, "right": 0x27, "escape": 0x1B,
      "apps": 0x5D, "comma": 0xBC, "period": 0xBE, "minus": 0xBD, "equals": 0xBB,
      **{f"f{n}": 0x6F + n for n in range(1, 13)}}
KEYEVENTF_KEYUP = 0x0002
KEYEVENTF_UNICODE = 0x0004
SWP_NOMOVE, SWP_NOZORDER, SWP_NOACTIVATE = 0x0002, 0x0004, 0x0010


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", w.LONG), ("dy", w.LONG), ("mouseData", w.DWORD), ("dwFlags", w.DWORD),
                ("time", w.DWORD), ("dwExtraInfo", ctypes.c_size_t)]


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", w.WORD), ("wScan", w.WORD), ("dwFlags", w.DWORD), ("time", w.DWORD),
                ("dwExtraInfo", ctypes.c_size_t)]


class _INPUTUNION(ctypes.Union):
    _fields_ = [("mi", MOUSEINPUT), ("ki", KEYBDINPUT)]


class INPUT(ctypes.Structure):
    _fields_ = [("type", w.DWORD), ("u", _INPUTUNION)]


user32.SendInput.argtypes = [w.UINT, ctypes.POINTER(INPUT), ctypes.c_int]


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [("biSize", w.DWORD), ("biWidth", w.LONG), ("biHeight", w.LONG), ("biPlanes", w.WORD),
                ("biBitCount", w.WORD), ("biCompression", w.DWORD), ("biSizeImage", w.DWORD),
                ("biXPelsPerMeter", w.LONG), ("biYPelsPerMeter", w.LONG), ("biClrUsed", w.DWORD),
                ("biClrImportant", w.DWORD)]


class Failure(Exception):
    pass


def _send(inputs: list[INPUT]) -> None:
    array = (INPUT * len(inputs))(*inputs)
    if user32.SendInput(len(inputs), array, ctypes.sizeof(INPUT)) != len(inputs):
        raise Failure(f"SendInput failed: {ctypes.get_last_error()}")


def _key_input(vk: int, up: bool) -> INPUT:
    item = INPUT(type=1)
    item.u.ki = KEYBDINPUT(wVk=vk, dwFlags=KEYEVENTF_KEYUP if up else 0)
    return item


def _vk(name: str) -> int:
    name = name.lower()
    if name in VK:
        return VK[name]
    if len(name) == 1 and name.isalnum():
        return ord(name.upper())
    raise ValueError(name)


def top_windows(pid: int) -> list[int]:
    found: list[int] = []

    def visit(hwnd, _):
        owner = w.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd) and not user32.GetWindow(hwnd, 4):
            # winit keeps a visible, unowned 0x0 helper window; it is never a target.
            rect = w.RECT()
            if user32.GetClientRect(hwnd, ctypes.byref(rect)) and rect.right > rect.left and rect.bottom > rect.top:
                found.append(int(hwnd))
        return True

    user32.EnumWindows(WNDENUMPROC(visit), 0)
    return found


def title(hwnd: int) -> str:
    buffer = ctypes.create_unicode_buffer(512)
    user32.GetWindowTextW(hwnd, buffer, 512)
    return buffer.value


def activate(hwnd: int) -> None:
    for attempt in range(30):
        if user32.GetForegroundWindow() == hwnd:
            return
        if attempt < 10:
            # A zero-motion injected event makes this process the last input source,
            # which Windows requires before honoring SetForegroundWindow.
            _send([INPUT(type=0)])
            user32.SetForegroundWindow(hwnd)
        else:
            # Fallback: share the current foreground thread's input state briefly.
            foreground = user32.GetForegroundWindow()
            theirs = user32.GetWindowThreadProcessId(foreground, None) if foreground else 0
            ours = kernel32.GetCurrentThreadId()
            attached = bool(theirs) and theirs != ours and user32.AttachThreadInput(ours, theirs, True)
            try:
                user32.BringWindowToTop(hwnd)
                user32.SetForegroundWindow(hwnd)
            finally:
                if attached:
                    user32.AttachThreadInput(ours, theirs, False)
        time.sleep(0.1)
    raise Failure(f"window {hwnd:#x} never became foreground")


def describe_window(hwnd) -> str:
    """Class, title, PID and process image of a window, for foreground-thief logs."""
    if not hwnd:
        return "no foreground window"
    cls = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, cls, 256)
    pid = w.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    image = ""
    handle = kernel32.OpenProcess(0x1000, False, pid.value)
    if handle:
        size = w.DWORD(520)
        buffer = ctypes.create_unicode_buffer(520)
        if kernel32.QueryFullProcessImageNameW(handle, 0, buffer, ctypes.byref(size)):
            image = buffer.value
        kernel32.CloseHandle(handle)
    return f"hwnd={int(hwnd):#x} class={cls.value!r} title={title(hwnd)!r} pid={pid.value} image={image!r}"


THIEVES: list[str] = []


def ensure_foreground(hwnd: int, what: str, timeout: float = 2.0) -> None:
    """Verify (and, within a bounded retry, restore) the foreground before an input step.

    Every theft is recorded in THIEVES and printed, so a flaky run names the window.
    """
    current = user32.GetForegroundWindow()
    if current == hwnd:
        return
    thief = describe_window(current)
    THIEVES.append(f"before {what}: {thief}")
    print(f"[native_win] foreground thief before {what}: {thief}", flush=True)
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            activate(hwnd)
        except Failure:
            pass
        if user32.GetForegroundWindow() == hwnd:
            time.sleep(0.05)
            if user32.GetForegroundWindow() == hwnd:
                return
    raise Failure(
        f"window {hwnd:#x} lost the foreground before {what}; "
        f"foreground is {describe_window(user32.GetForegroundWindow())}"
    )


class _MONITORINFOEX(ctypes.Structure):
    _fields_ = [("cbSize", w.DWORD), ("rcMonitor", w.RECT), ("rcWork", w.RECT),
                ("dwFlags", w.DWORD), ("szDevice", ctypes.c_wchar * 32)]


user32.GetMonitorInfoW.argtypes = [w.HMONITOR, ctypes.POINTER(_MONITORINFOEX)]


def window_monitor(hwnd: int) -> dict:
    """Monitor that holds the window: device name, physical bounds, DPI, client extent."""
    info = _MONITORINFOEX(cbSize=ctypes.sizeof(_MONITORINFOEX))
    handle = user32.MonitorFromWindow(hwnd, 2)  # MONITOR_DEFAULTTONEAREST
    if not user32.GetMonitorInfoW(handle, ctypes.byref(info)):
        raise Failure("GetMonitorInfoW failed")
    box = w.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(box))
    width, height = client_size(hwnd)
    m = info.rcMonitor
    return {
        "device": info.szDevice,
        "bounds": [m.left, m.top, m.right, m.bottom],
        "window": [box.left, box.top, box.right, box.bottom],
        "dpi": dpi(hwnd),
        "client_extent": [width, height],
        "covers_monitor": [box.left, box.top, box.right, box.bottom] == [m.left, m.top, m.right, m.bottom],
    }


def chord(hwnd: int, keys: str) -> None:
    """Send e.g. 'ctrl+q' only while the PID window is verified foreground."""
    ensure_foreground(hwnd, repr(keys))
    codes = [_vk(k) for k in keys.split("+")]
    _send([_key_input(c, False) for c in codes] + [_key_input(c, True) for c in reversed(codes)])


def press(hwnd: int, keys: str) -> None:
    """Like chord, but re-asserts the foreground only after a logged theft."""
    ensure_foreground(hwnd, repr(keys))
    codes = [_vk(k) for k in keys.split("+")]
    _send([_key_input(c, False) for c in codes] + [_key_input(c, True) for c in reversed(codes)])


def click(hwnd: int, x: int, y: int) -> None:
    """Left click at physical client coordinates of the verified foreground window."""
    ensure_foreground(hwnd, "a click")
    point = w.POINT(x, y)
    user32.ClientToScreen(hwnd, ctypes.byref(point))
    user32.SetCursorPos(point.x, point.y)
    time.sleep(0.05)
    down, up = INPUT(type=0), INPUT(type=0)
    down.u.mi = MOUSEINPUT(dwFlags=0x0002)
    up.u.mi = MOUSEINPUT(dwFlags=0x0004)
    _send([down, up])


def press_dialog_button(dialog: int, *names: str) -> bool:
    """A real mouse click on a dialog button. The folder picker ignores BM_CLICK
    on Select Folder."""
    wanted = {name.lower() for name in names}
    for button in child_windows(dialog, "Button"):
        if title(button).replace("&", "").strip().lower() in wanted:
            box = w.RECT()
            user32.GetWindowRect(button, ctypes.byref(box))
            point = w.POINT((box.left + box.right) // 2, (box.top + box.bottom) // 2)
            user32.ScreenToClient(dialog, ctypes.byref(point))
            click(dialog, point.x, point.y)
            return True
    return False


def _mouse_button(flag: int) -> None:
    item = INPUT(type=0)
    item.u.mi = MOUSEINPUT(dwFlags=flag)
    _send([item])


def _screen_point(hwnd: int, x: int, y: int) -> tuple[int, int]:
    point = w.POINT(x, y)
    user32.ClientToScreen(hwnd, ctypes.byref(point))
    return point.x, point.y


def mouse_move(hwnd: int, x: int, y: int) -> None:
    """Move the pointer to client coordinates (works while a button is held)."""
    ensure_foreground(hwnd, "a pointer move")
    user32.SetCursorPos(*_screen_point(hwnd, x, y))
    # SetCursorPos alone does not raise a hardware mouse-move; a zero-delta
    # relative move does, so the app sees the new position.
    item = INPUT(type=0)
    item.u.mi = MOUSEINPUT(dwFlags=0x0001)
    _send([item])


def mouse_down(hwnd: int, x: int, y: int, right: bool = False) -> None:
    mouse_move(hwnd, x, y)
    time.sleep(0.05)
    _mouse_button(0x0008 if right else 0x0002)


def mouse_up(right: bool = False) -> None:
    _mouse_button(0x0010 if right else 0x0004)


def right_click(hwnd: int, x: int, y: int) -> None:
    mouse_down(hwnd, x, y, right=True)
    mouse_up(right=True)


def drag_to(hwnd: int, x: int, y: int, step: int = 12, pause: float = 0.02) -> None:
    """Move the held pointer to (x, y) through intermediate points."""
    start = w.POINT()
    user32.GetCursorPos(ctypes.byref(start))
    fx, fy = _screen_point(hwnd, 0, 0)
    sx, sy = start.x - fx, start.y - fy
    count = max(2, int(max(abs(x - sx), abs(y - sy)) / step))
    for i in range(1, count + 1):
        mouse_move(hwnd, sx + (x - sx) * i // count, sy + (y - sy) * i // count)
        time.sleep(pause)


def click_with(hwnd: int, modifiers: str, x: int, y: int) -> None:
    """Click with e.g. 'ctrl' or 'shift' held (modifier down, click, modifier up)."""
    codes = [_vk(k) for k in modifiers.split("+")]
    ensure_foreground(hwnd, "a modified click")
    _send([_key_input(c, False) for c in codes])
    try:
        time.sleep(0.05)
        click(hwnd, x, y)
    finally:
        _send([_key_input(c, True) for c in reversed(codes)])


def type_text(hwnd: int, text: str) -> None:
    """Unicode character input (no layout dependence); never re-activates."""
    ensure_foreground(hwnd, "typing")
    inputs = []
    for unit in struct.unpack(f"<{len(text.encode('utf-16-le')) // 2}H", text.encode("utf-16-le")):
        for up in (False, True):
            item = INPUT(type=1)
            item.u.ki = KEYBDINPUT(wScan=unit, dwFlags=KEYEVENTF_UNICODE | (KEYEVENTF_KEYUP if up else 0))
            inputs.append(item)
    _send(inputs)


def dpi(hwnd: int) -> int:
    return int(user32.GetDpiForWindow(hwnd))


def client_size(hwnd: int) -> tuple[int, int]:
    rect = w.RECT()
    if not user32.GetClientRect(hwnd, ctypes.byref(rect)):
        raise Failure("GetClientRect failed")
    return rect.right - rect.left, rect.bottom - rect.top


def resize_client(hwnd: int, width: int, height: int) -> tuple[int, int]:
    """Request a physical client size; returns the settled client size."""
    outer, inner = w.RECT(), w.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(outer))
    user32.GetClientRect(hwnd, ctypes.byref(inner))
    extra_w = (outer.right - outer.left) - (inner.right - inner.left)
    extra_h = (outer.bottom - outer.top) - (inner.bottom - inner.top)
    user32.SetWindowPos(hwnd, None, 0, 0, width + extra_w, height + extra_h,
                        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE)
    last, stable = None, 0
    for _ in range(50):
        time.sleep(0.1)
        size = client_size(hwnd)
        stable = stable + 1 if size == last else 0
        last = size
        if stable >= 3:
            break
    return last


def capture_client(hwnd: int) -> tuple[int, int, bytes]:
    """Screen BitBlt of the visible client area; returns top-down BGRA."""
    width, height = client_size(hwnd)
    origin = w.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(origin))
    screen = user32.GetDC(None)
    memory = gdi32.CreateCompatibleDC(screen)
    bitmap = gdi32.CreateCompatibleBitmap(screen, width, height)
    previous = gdi32.SelectObject(memory, bitmap)
    try:
        if not gdi32.BitBlt(memory, 0, 0, width, height, screen, origin.x, origin.y, 0x00CC0020 | 0x40000000):
            raise Failure("BitBlt failed")
        header = BITMAPINFOHEADER(biSize=ctypes.sizeof(BITMAPINFOHEADER), biWidth=width, biHeight=-height,
                                  biPlanes=1, biBitCount=32, biCompression=0)
        pixels = ctypes.create_string_buffer(width * height * 4)
        info = ctypes.create_string_buffer(bytes(header) + b"\0" * 16)
        if gdi32.GetDIBits(memory, bitmap, 0, height, pixels, info, 0) != height:
            raise Failure("GetDIBits failed")
        return width, height, pixels.raw
    finally:
        gdi32.SelectObject(memory, previous)
        gdi32.DeleteObject(bitmap)
        gdi32.DeleteDC(memory)
        user32.ReleaseDC(None, screen)


def bgra_to_rgb(bgra: bytes) -> bytes:
    rgb = bytearray(len(bgra) // 4 * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = bgra[2::4], bgra[1::4], bgra[0::4]
    return bytes(rgb)


def write_png(path: Path, width: int, height: int, bgra: bytes) -> None:
    rows = bytearray()
    stride = width * 4
    for y in range(height):
        row = bgra[y * stride:(y + 1) * stride]
        rgb = bytearray(width * 3)
        rgb[0::3], rgb[1::3], rgb[2::3] = row[2::4], row[1::4], row[0::4]
        rows += b"\0" + rgb

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b""))


def color_count(bgra: bytes, limit: int = 4096) -> int:
    seen = set()
    for i in range(0, len(bgra), 4 * 7):
        seen.add(bgra[i:i + 3])
        if len(seen) >= limit:
            break
    return len(seen)


class App:
    """One launched Sela process with a private profile; always reaped on exit."""

    def __init__(self, binary: Path, args: list[str] | None = None, scratch: Path | None = None):
        self.owned = scratch is None
        self.scratch = Path(tempfile.mkdtemp(prefix="sela-native-")) if scratch is None else scratch
        for name in ("local", "roaming", "temp"):
            (self.scratch / name).mkdir(exist_ok=True)
        env = dict(os.environ)
        env.update(LOCALAPPDATA=str(self.scratch / "local"), APPDATA=str(self.scratch / "roaming"),
                   TEMP=str(self.scratch / "temp"), TMP=str(self.scratch / "temp"),
                   RUST_LOG=os.environ.get("RUST_LOG", "info"))
        self.log_path = self.scratch / f"app-{time.time_ns()}.log"
        self._log = self.log_path.open("wb")
        self.process = subprocess.Popen([str(binary), *(args or [])], env=env, stdout=self._log,
                                        stderr=subprocess.STDOUT, creationflags=subprocess.CREATE_NO_WINDOW)
        self.hwnd = 0

    def window(self, timeout: float = 15.0) -> int:
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.process.poll() is not None:
                raise Failure(f"exited early ({self.process.returncode}): {self.log()}")
            found = top_windows(self.process.pid)
            if found:
                self.hwnd = found[0]
                return self.hwnd
            time.sleep(0.1)
        raise Failure("window startup timed out")

    def wait_exit(self, timeout: float = 10.0) -> int:
        try:
            code = self.process.wait(timeout)
        except subprocess.TimeoutExpired as error:
            raise Failure("process exit timed out") from error
        if self.hwnd and user32.IsWindow(self.hwnd):
            raise Failure("window survived process exit")
        return code

    def log(self) -> str:
        self._log.flush()
        return self.log_path.read_text(errors="replace")[-4000:]

    def close(self) -> None:
        # The operator owns a `sela --audience` child; terminating only the
        # operator orphans it with its fullscreen window, so reap the tree.
        if self.process.poll() is None:
            subprocess.run(["taskkill", "/PID", str(self.process.pid), "/T", "/F"],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)
            try:
                self.process.wait(5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        self._log.close()


def top_dialogs(pid: int) -> list[int]:
    """Every visible top-level dialog (#32770) of the process, oldest first."""
    found: list[int] = []

    def visit(hwnd, _):
        who = w.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(who))
        if who.value != pid or not user32.IsWindowVisible(hwnd):
            return True
        cls = ctypes.create_unicode_buffer(64)
        user32.GetClassNameW(hwnd, cls, 64)
        if cls.value == "#32770":
            found.append(int(hwnd))
        return True

    user32.EnumWindows(WNDENUMPROC(visit), 0)
    return found


def file_dialog(pid: int, owner: int, timeout: float = 10.0) -> int:
    """The native Save/Open common dialog owned by `owner` (class #32770)."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        found = top_dialogs(pid)
        if found:
            return found[0]
        time.sleep(0.1)
    raise Failure("the native file dialog did not appear")


def drive_file_dialog(pid: int, owner: int, path: str, cancel: bool = False) -> None:
    """Set `path` in the dialog's file-name box and confirm.

    Injected Unicode keystrokes are intermittently eaten by the file box's
    autocompletion (observed as a saved "C.selapackage": only the first
    character survived), so the path goes in with WM_SETTEXT and the dialog's
    own Save/Open button gets BM_CLICK; typing + Enter is the fallback.
    """
    dialog = file_dialog(pid, owner)
    time.sleep(0.6)
    activate(dialog)
    if cancel:
        press(dialog, "escape")
    else:
        edit = dialog_filename_edit(dialog)
        if edit is not None:
            set_dialog_text(edit, path)
            time.sleep(0.2)
            if not click_dialog_button(dialog, "Save", "Open"):
                press(dialog, "enter")
        else:
            type_text(dialog, path)
            time.sleep(0.2)
            press(dialog, "enter")
    start = time.monotonic()
    next_retry = start + 4
    while user32.IsWindow(dialog) and user32.IsWindowVisible(dialog):
        if time.monotonic() - start > 16:
            edit = dialog_filename_edit(dialog)
            box = ctypes.create_unicode_buffer(512)
            if edit is not None:
                user32.GetWindowTextW(edit, box, 512)
            raise Failure(
                "the native file dialog did not close "
                f"(title={title(dialog)!r}, edit={'None' if edit is None else hex(edit)}, "
                f"filename={box.value!r}, dialogs={[hex(h) for h in top_dialogs(pid)]})"
            )
        # "Confirm Save As" is a second #32770 of the same process; Yes is
        # part of confirming the save (the file dialog stays open beneath).
        prompt = next((h for h in top_dialogs(pid) if h != dialog), None)
        if prompt is not None:
            if not click_dialog_button(prompt, "Yes"):
                press(prompt, "enter")
            time.sleep(0.3)
        elif not cancel and time.monotonic() >= next_retry:
            # A confirmation can be lost while the dialog is still settling:
            # re-apply the whole deterministic path every few seconds.
            next_retry = time.monotonic() + 4
            edit = dialog_filename_edit(dialog)
            if edit is not None:
                set_dialog_text(edit, path)
                time.sleep(0.2)
                if not click_dialog_button(dialog, "Save", "Open"):
                    activate(dialog)
                    press(dialog, "enter")
            else:
                activate(dialog)
                press(dialog, "enter")
        time.sleep(0.1)
    time.sleep(0.4)
    activate(owner)


AUDIENCE_PANEL = r"\\.\DISPLAY1"


def spare_monitor(screens: list[dict]) -> dict:
    """Non-primary screen that is not the audience panel DISPLAY1.

    Windows renumbers external monitors after a reconnect, so pick by role.
    """
    for screen in screens:
        if not screen["primary"] and screen["name"] != AUDIENCE_PANEL:
            return screen
    raise Failure("no spare monitor (non-primary, not DISPLAY1)")
