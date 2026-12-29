"""Windows native check: switching local profiles while the audience output
runs, and Profiles Manager... (M1-12b, EW8-OBS-077). Windows counterpart of
scripts/profiles-x11.py; NOT RUN yet (written on Linux without a Windows host).

Usage: python scripts/profiles-windows.py [--binary sela.exe] [--seed seed_library.exe]
       [--monitor secondary] [--out DIR]

Sela starts without arguments, as from its icon, on a private LOCALAPPDATA:
the default profile holds "Backdrop Hymn", "Youth" on the list beside it
holds "Signal Hymn" and "Quiet Canticle". Controls are found by UI Automation
id (scripts/uia-names-windows.ps1 through a11y-windows.py's helpers):

1. With slide 1 live and one unsaved schedule entry, Profiles > Youth asks to
   save. Cancel changes nothing.
2. Don't Save switches: Songs shows the other library, the Schedule is empty,
   and the audience picture is the same pixel for pixel, from the same
   renderer process. Next still steps through the song that was left.
3. A second Sela on either folder shows "Sela is already running" (LockFileEx).
4. After Ctrl+Q the next start opens Youth. Profiles Manager... makes "Choir",
   which opens empty, and Switch To goes back to Default.
5. Choir's folder can then be renamed, which Windows refuses while any file in
   it is open. Choosing Choir then changes nothing and does not make the folder
   again; look at 06-folder-gone.png for the reason in the Schedule pane.
6. Edit... refuses a taken name and renames Youth. The minus button refuses
   Youth, which this run started with. With writing denied on the list's folder, New says why
   and changes nothing.
7. The minus button asks about Choir: Enter is No, Yes takes it off the list, and its library
   stays. After Ctrl+Q the list on disk holds Default and the renamed Youth.

Steps 3, 5 and the denied folder are what the Linux run cannot show. Takes
over the real keyboard and mouse; never run with EasyWorship open.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import native_win as nw


def _load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


lo = _load("live_output_windows", "live-output-windows.py")
a11y = _load("a11y_windows", "a11y-windows.py")

ALREADY_RUNNING_TITLE = "Sela is already running"
EVERYONE = "*S-1-1-0"


def deny_writing(folder: pathlib.Path) -> None:
    """No new files or folders in `folder`; reading stays allowed. Not the
    simple right W, which also denies SYNCHRONIZE and with it every open."""
    icacls(folder, "/deny", f"{EVERYONE}:(WD,AD)")


def allow_writing(folder: pathlib.Path) -> None:
    icacls(folder, "/remove:d", EVERYONE)


def icacls(folder: pathlib.Path, *args: str) -> None:
    done = subprocess.run(
        ["icacls", str(folder), *args], capture_output=True, text=True, check=False
    )
    if done.returncode != 0:
        raise nw.Failure(f"icacls {args} failed: {done.stdout} {done.stderr}")


def listed(file: pathlib.Path) -> tuple[str, list[str]]:
    """The current folder and the names in the list. Read it only while no
    Sela runs: an open handle here could make Sela's own rename fail."""
    rows = file.read_text(encoding="utf-8").splitlines()
    current = next(r.split("=", 1)[1] for r in rows if r.startswith("current="))
    return current, [r.split("\t", 1)[1] for r in rows if r.startswith("profile=")]


class Operator:
    """One launched operator and the UIA helpers the steps share."""

    def __init__(self, app: nw.App, out: pathlib.Path):
        self.app, self.out = app, out
        self.hwnd = app.window()
        nw.activate(self.hwnd)
        time.sleep(1.2)

    def nodes(self) -> dict[str, dict]:
        return a11y.nodes_by_id(a11y.uia(self.hwnd))

    def wait(self, what: str, probe, timeout: float = 20.0):
        deadline = time.monotonic() + timeout
        while True:
            found = probe(self.nodes())
            if found:
                return found
            if time.monotonic() >= deadline:
                raise nw.Failure(f"timed out waiting for {what}")
            time.sleep(0.3)

    def click(self, aid: str) -> None:
        node = self.wait(aid, lambda n: n.get(aid), 10)
        a11y.click_node(self.hwnd, node)
        a11y.park_cursor(self.hwnd)

    def press(self, *keys: str) -> None:
        for key in keys:
            nw.press(self.hwnd, key)
            time.sleep(0.15)

    def type(self, text: str) -> None:
        nw.type_text(self.hwnd, text)
        time.sleep(0.3)

    def choose(self, row: str) -> None:
        """A row of the Profiles menu."""
        self.press("alt+p")
        time.sleep(0.4)
        self.click(row)

    def wait_songs(self, titles: list[str]) -> None:
        self.wait(f"the songs {titles}", lambda n: songs(n) == titles)

    def message(self, needle: str) -> str:
        """The reason Profiles Manager... gives for a refused change."""

        def probe(found: dict[str, dict]):
            text = found.get("profiles-message", {}).get("name", "")
            return text if needle in text else None

        return self.wait(f"the message {needle!r}", probe, 10)

    def save(self, name: str) -> None:
        width, height, pixels = nw.capture_client(self.hwnd)
        nw.write_png(self.out / f"{name}.png", width, height, pixels)

    def quit(self) -> int:
        self.press("ctrl+q")
        return self.app.wait_exit()


def songs(found: dict[str, dict]) -> list[str]:
    return sorted(
        n["name"] for aid, n in found.items() if re.fullmatch(r"song-\d+", aid)
    )


def profile_names(found: dict[str, dict]) -> list[str]:
    """The rows of Profiles Manager... in order."""
    rows = []
    while (row := found.get(f"profile-row-{len(rows)}")) is not None:
        rows.append(row["name"])
    return rows


def run(
    args, scratch: pathlib.Path, summary: dict, check, apps: list, pids: set
) -> None:
    default = scratch / "local" / "sela"
    others = scratch / "local" / "sela-profiles"
    youth, choir = others / "Youth", others / "Choir"
    for folder, flag in ((default, "--background-song"), (youth, "--second-song")):
        folder.mkdir(parents=True)
        library = str(folder / "library.sqlite")
        subprocess.run([str(args.seed), library, flag], check=True)
    list_file = others / "profiles.txt"
    list_file.write_bytes(
        (
            f"sela-profiles 1\ncurrent={default}\n"
            f"profile={default}\tDefault\nprofile={youth}\tYouth\n"
        ).encode()
    )
    in_default, in_youth = ["Backdrop Hymn"], ["Quiet Canticle", "Signal Hymn"]

    def start(*arguments: str) -> nw.App:
        app = nw.App(args.binary, list(arguments), scratch=scratch)
        apps.append(app)
        return app

    # 1. One slide live, one unsaved entry; Cancel changes nothing.
    op = Operator(start(), args.out)
    op.wait_songs(in_default)
    op.click("song-0")
    op.click("add-to-schedule")
    op.click("live-output")
    audience = lo.audience(op.app.process.pid, 20)
    if not audience:
        raise nw.Failure(f"no audience window within 20s: {op.app.log()}")
    renderer, screen = audience
    pids.add(renderer)
    nw.activate(op.hwnd)
    time.sleep(1.0)
    blank = a11y.stable_digest(screen)
    op.click("schedule-item-0")
    op.click("go-live")
    if not a11y.wait_for(10, lambda: lo.digest(screen) != blank):
        raise nw.Failure("Go Live did not change the audience")
    shown = a11y.stable_digest(screen)
    op.press("alt+p")
    time.sleep(0.4)
    op.save("01-menu")
    op.click("bar-profiles-1")
    op.wait("the save question", lambda n: "dialog-save" in n)
    op.save("02-asks-to-save")
    op.click("dialog-cancel")
    found = op.nodes()
    check.expect(
        songs(found) == in_default and "schedule-item-0" in found,
        "Cancel at the save question changes nothing",
    )

    # 2. Don't Save switches; the audience sees nothing of it.
    op.choose("bar-profiles-1")
    op.click("dialog-confirm")
    op.wait_songs(in_youth)
    time.sleep(1.0)
    op.save("03-switched")
    check.expect("schedule-item-0" not in op.nodes(), "the Schedule is empty")
    check.expect(
        lo.audience(op.app.process.pid, 5) == audience,
        "the audience is the same window of the same process",
    )
    check.expect(
        a11y.stable_digest(screen) == shown, "the audience picture is unchanged"
    )
    op.click("live-next")
    check.expect(
        a11y.wait_for(10, lambda: lo.digest(screen) != shown),
        "Next still steps through the song that was left",
    )

    # 3. Both folders are locked: the one left holds the renderers' logs.
    for folder in (default, youth):
        second = start("--operator-library", str(folder / "library.sqlite"))
        notice = second.window()
        nw.activate(notice)
        name = nw.title(notice)
        check.expect(
            name == ALREADY_RUNNING_TITLE,
            f"a second Sela on {folder.name} is refused: {name!r}",
        )
        nw.press(notice, "enter")
        check.expect(second.wait_exit() == 0, f"the notice for {folder.name} exits 0")
        nw.activate(op.hwnd)
    summary["first_exit"] = op.quit()
    check.expect(summary["first_exit"] == 0, "the first run exits 0")
    check.expect(lo.wait_dead(renderer, 10), "the renderer ends with the first run")

    # 4. The next start opens Youth; New opens an empty profile.
    op = Operator(start(), args.out)
    op.wait_songs(in_youth)
    op.choose("bar-profiles-manager")
    op.save("04-manager")
    op.click("profile-new")
    op.save("05-new")
    op.type("Choir")
    op.press("enter")
    op.wait_songs([])
    check.expect((choir / "library.sqlite").is_file(), "Choir has its own library")
    op.choose("bar-profiles-manager")
    names = profile_names(op.nodes())
    check.expect(names == ["Default", "Youth", "Choir"], f"the list has {names}")
    op.click("profile-row-0")
    op.click("profile-switch")
    op.wait_songs(in_default)
    check.expect(
        not any(aid.startswith("dialog-") for aid in op.nodes()),
        "a clean switch leaves nothing to recover",
    )

    # 5. Nothing of Choir is still open, so Windows lets its folder be renamed.
    away = others / "Unplugged"

    def moved() -> bool:
        try:
            choir.rename(away)
        except PermissionError as error:
            summary["choir_still_open"] = str(error)
            return False
        return True

    if not a11y.wait_for(10, moved):
        raise nw.Failure(f"files in Choir stay open: {summary['choir_still_open']}")
    op.choose("bar-profiles-2")
    # The reason is in the Schedule pane, which UI Automation does not name:
    # read it in the capture.
    time.sleep(1.5)
    op.save("06-folder-gone")
    check.expect(songs(op.nodes()) == in_default, "a missing folder changes nothing")
    check.expect(not choir.exists(), "a missing folder is not made again")
    if not choir.exists():
        away.rename(choir)

    # 6. Refusals, each with its reason, and a new name.
    op.choose("bar-profiles-manager")
    op.click("profile-row-1")
    op.click("profile-delete")
    summary["delete_held"] = op.message("Sela still uses Youth")
    op.click("profile-edit")
    op.type("Default")
    op.press("enter")
    summary["name_taken"] = op.message("This profile name already exists")
    op.save("07-name-taken")
    op.press("ctrl+a")
    op.type("Teens")
    op.press("enter")
    op.wait("the new name", lambda n: profile_names(n) == ["Default", "Teens", "Choir"])
    deny_writing(others)
    try:
        op.click("profile-new")
        op.type("Refused")
        op.press("enter")
        summary["denied"] = op.message("The list of profiles was not changed")
        op.save("08-denied")
    finally:
        allow_writing(others)
    check.expect(
        "not allowed to write" in summary["denied"], "the reason is the rights"
    )
    check.expect(not (others / "Refused").exists(), "a refused New leaves no folder")
    op.press("escape")
    names = profile_names(op.nodes())
    check.expect(names == ["Default", "Teens", "Choir"], f"the list keeps {names}")

    # 7. Deleting takes Choir off the list and keeps its files.
    op.click("profile-row-2")
    op.click("profile-delete")
    op.wait("the delete question", lambda n: "dialog-confirm" in n)
    op.save("09-delete")
    op.press("enter")
    names = op.wait("the list after No", profile_names)
    check.expect(len(names) == 3, f"Enter on the question is No: {names}")
    op.click("profile-delete")
    op.click("dialog-confirm")
    op.wait("Choir to leave", lambda n: profile_names(n) == ["Default", "Teens"])
    op.save("10-deleted")
    check.expect(
        (choir / "library.sqlite").is_file(), "a deleted profile keeps its files"
    )
    op.press("escape")
    summary["second_exit"] = op.quit()
    check.expect(summary["second_exit"] == 0, "the second run exits 0")
    current, names = listed(list_file)
    summary["list"] = {"current": current, "names": names}
    check.expect(
        pathlib.Path(current) == default and names == ["Default", "Teens"],
        f"the list on disk: {names}, next start {current}",
    )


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
        "--out", type=pathlib.Path, default=ROOT / ".amp/in/artifacts/profiles-windows"
    )
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for path in (args.binary, args.seed):
        if not path.is_file():
            print(f"FAIL: missing {path} (cargo build && cargo build --examples)")
            return 1
    summary: dict = {
        "status": "FAIL",
        "binary": str(args.binary.resolve()),
        "monitor": args.monitor,
    }
    check = a11y.Check(summary)
    os.environ["SELA_AUDIENCE_MONITOR"] = args.monitor
    scratch = pathlib.Path(tempfile.mkdtemp(prefix="sela-profiles-"))
    apps: list[nw.App] = []
    pids: set[int] = set()
    try:
        run(args, scratch, summary, check, apps, pids)
        summary["status"] = "FAIL" if check.failures else "PASS"
    except Exception as error:  # noqa: BLE001
        summary["error"] = str(error)
        print(f"FAIL: {error}")
        for index, app in enumerate(apps):
            if app.hwnd and nw.user32.IsWindow(app.hwnd):
                width, height, pixels = nw.capture_client(app.hwnd)
                nw.write_png(args.out / f"failure-{index}.png", width, height, pixels)
    finally:
        for app in apps:
            app.close()
        for pid in pids:
            if lo.alive(pid):
                lo.kill(pid)
        (args.out / "summary.json").write_text(
            json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8"
        )
        print(json.dumps(summary, indent=2))
        # Only after every Sela process is gone: Windows keeps open files.
        shutil.rmtree(scratch, ignore_errors=True)
    return 0 if summary["status"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
