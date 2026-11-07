"""Windows native check: logs and the support report (M5-05).

Usage: python scripts/diagnostics-windows.py [--binary sela.exe]
       [--seed seed_library.exe] [--out DIR]

Uses a private profile. Run 1: Live output on, then Help › Troubleshooting
Logs previews the report; Save Report… through the native dialog writes a file
without the profile path or the account name, and `sela.log` and
`audience.log` exist. The operator is then killed. Run 2: the report says the
previous run did not end cleanly. Needs a secondary monitor and exclusive
keyboard and mouse. Reports and summary.json go to --out.
"""

from __future__ import annotations

import argparse
import getpass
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


def wait_node(hwnd: int, aid: str, timeout: float = 15.0) -> dict:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        found = a11y.nodes_by_id(a11y.uia(hwnd)).get(aid)
        if found:
            return found
        time.sleep(0.3)
    raise nw.Failure(f"timed out waiting for {aid}")


def open_report(hwnd: int) -> None:
    nw.press(hwnd, "alt+h")
    time.sleep(0.4)
    a11y.click_node(hwnd, wait_node(hwnd, "bar-help-logs"))
    wait_node(hwnd, "diagnostics-preview")
    time.sleep(1.0)


def save_report(app: nw.App, hwnd: int, path: pathlib.Path) -> str:
    a11y.click_node(hwnd, wait_node(hwnd, "dialog-confirm"))
    nw.drive_file_dialog(app.process.pid, hwnd, str(path))
    deadline = time.monotonic() + 10
    while not path.exists():
        if time.monotonic() > deadline:
            raise nw.Failure(f"{path.name} was not written")
        time.sleep(0.2)
    return path.read_text(encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=ROOT / "target/debug/sela.exe")
    parser.add_argument(
        "--seed", type=pathlib.Path, default=ROOT / "target/debug/examples/seed_library.exe"
    )
    parser.add_argument(
        "--out", type=pathlib.Path, default=ROOT / ".amp/in/artifacts/diagnostics-windows"
    )
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    summary: dict = {"binary": str(args.binary)}
    status = 1
    with tempfile.TemporaryDirectory(prefix="sela-diagnostics-") as temp:
        profile = pathlib.Path(temp)
        library = profile / "library.sqlite"
        logs = profile / "Logs"
        subprocess.run([str(args.seed), str(library)], check=True)
        app = None
        try:
            app = nw.App(args.binary, ["--operator-library", str(library)])
            hwnd = app.window()
            nw.activate(hwnd)
            time.sleep(1.2)
            a11y.show_live_output(hwnd)
            time.sleep(3.0)

            open_report(hwnd)
            first = save_report(app, hwnd, args.out / "report-run-1.txt")
            summary["report_bytes"] = len(first)
            for secret in (str(profile), getpass.getuser(), os.environ.get("USERPROFILE", "")):
                if secret and secret.lower() in first.lower():
                    raise nw.Failure(f"the report holds {secret!r}")
            for wanted in ("output audience: Connected", "== Log, newest last =="):
                if wanted not in first:
                    raise nw.Failure(f"the report lacks {wanted!r}")
            for name in ("sela.log", "audience.log"):
                if not (logs / name).is_file():
                    raise nw.Failure(f"{name} is missing")
            summary["audience_log"] = (logs / "audience.log").read_text(encoding="utf-8")
            app.process.kill()
            app.process.wait(10)
            app.close()
            time.sleep(1.0)

            app = nw.App(args.binary, ["--operator-library", str(library)])
            hwnd = app.window()
            nw.activate(hwnd)
            time.sleep(1.5)
            # The Recovery prompt only opens with work to offer; none here.
            open_report(hwnd)
            second = save_report(app, hwnd, args.out / "report-run-2.txt")
            if "previous run: did not end cleanly" not in second:
                raise nw.Failure("the report does not name the unclean end")
            summary["status"] = "PASS"
            status = 0
            print("PASS: report preview, redaction, logs and the unclean end")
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
