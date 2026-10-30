#!/usr/bin/env python3
"""Unit checks for scripts/check_installer_files.py (M1-16).

Run: python3 scripts/test_check_installer_files.py
"""

import hashlib
import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "check_installer_files.py"
SPEC = importlib.util.spec_from_file_location("check_installer_files", SCRIPT)
assert SPEC and SPEC.loader
layout = importlib.util.module_from_spec(SPEC)
sys.modules["check_installer_files"] = layout
SPEC.loader.exec_module(layout)

LGPL_README = b"""FFmpeg source commit 29e619e767
Sela refuses builds configured with --enable-gpl or --enable-nonfree.
Build configuration (ffmpeg -hide_banner -buildconf):
  configuration:
    --enable-version3
    --enable-shared
"""
FFMPEG_FILES = {
    "LICENSE.txt": b"   GNU LESSER GENERAL PUBLIC LICENSE\n   Version 3\n",
    "bin/ffmpeg.exe": b"ffmpeg",
    "bin/ffprobe.exe": b"ffprobe",
    "bin/avcodec-62.dll": b"avcodec",
}
REPO_FILES = {
    "LICENSE": b"GNU AFFERO GENERAL PUBLIC LICENSE\n",
    "LICENSE-GPUI-APACHE": b"Copyright Zed\n  Licensed under the Apache License, Version 2.0\n",
    "THIRD-PARTY-NOTICES": b"THIRD-PARTY\nFFmpeg 8.1\n  License: LGPL-3.0-or-later\n",
    "installer/GPL-3.0.txt": b"\n\t\tGNU GENERAL PUBLIC LICENSE\n",
}


class Fixture:
    def __init__(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        base = Path(self.temp.name)
        self.root, self.stage = base / "repo", base / "stage"
        for name, data in REPO_FILES.items():
            self.write(self.root / name, data)
        self.manifest = self.root / "installer" / "ffmpeg.sha256"
        self.write(
            self.manifest,
            b"# comment\n\n"
            + b"".join(
                f"{hashlib.sha256(data).hexdigest()}  {name}\n".encode()
                for name, data in FFMPEG_FILES.items()
            ),
        )
        self.write(self.stage / "sela.exe", b"MZ")
        for name, source in layout.REPO_COPIES.items():
            self.write(self.stage / name, REPO_FILES[source])
        for name, data in FFMPEG_FILES.items():
            self.write(self.stage / "ffmpeg" / name, data)
        self.write(self.stage / "ffmpeg" / "README-FFmpeg.txt", LGPL_README)
        self.write(self.stage / "SOURCE.txt", b"Commit: " + b"a" * 40 + b"\n")

    @staticmethod
    def write(path: Path, data: bytes) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)

    def check(self, folder: Path | None = None, installed: bool = False) -> list[str]:
        return layout.check(
            folder or self.stage, installed=installed, root=self.root, manifest=self.manifest
        )

    def close(self) -> None:
        self.temp.cleanup()


class Layout(unittest.TestCase):
    def setUp(self) -> None:
        self.f = Fixture()

    def tearDown(self) -> None:
        self.f.close()

    def test_a_complete_stage_passes(self) -> None:
        self.assertEqual(self.f.check(), [])

    def test_a_missing_notice_fails(self) -> None:
        (self.f.stage / "THIRD-PARTY-NOTICES").unlink()
        self.assertEqual(self.f.check(), ["missing: THIRD-PARTY-NOTICES"])

    def test_a_changed_license_copy_fails(self) -> None:
        (self.f.stage / "LICENSE").write_bytes(b"GNU AFFERO GENERAL PUBLIC LICENSE\nedited\n")
        self.assertEqual(self.f.check(), ["LICENSE: differs from the repository's LICENSE"])

    def test_a_gpl_or_nonfree_build_configuration_fails(self) -> None:
        for flag in ("--enable-gpl", "--enable-nonfree"):
            readme = self.f.stage / "ffmpeg" / "README-FFmpeg.txt"
            readme.write_bytes(LGPL_README + f"    {flag}\n".encode())
            self.assertEqual(
                self.f.check(),
                [f"ffmpeg/README-FFmpeg.txt: the build is configured with {flag}"],
            )

    def test_a_replaced_ffmpeg_file_fails(self) -> None:
        (self.f.stage / "ffmpeg" / "bin" / "ffmpeg.exe").write_bytes(b"other build")
        self.assertEqual(
            self.f.check(), ["ffmpeg/bin/ffmpeg.exe: SHA-256 differs from ffmpeg.sha256"]
        )

    def test_ffplay_and_gpl_only_libraries_are_refused(self) -> None:
        self.f.write(self.f.stage / "ffmpeg" / "bin" / "postproc-59.dll", b"gpl")
        problems = self.f.check()
        self.assertIn("unexpected file: ffmpeg/bin/postproc-59.dll", problems)
        self.assertTrue(any(p.startswith("forbidden file") for p in problems), problems)

    def test_the_uninstaller_is_allowed_and_required_only_when_installed(self) -> None:
        self.f.write(self.f.stage / "unins000.exe", b"MZ")
        self.f.write(self.f.stage / "unins000.dat", b"data")
        self.assertEqual(self.f.check(installed=True), [])
        self.assertEqual(
            self.f.check(),
            ["unexpected file: unins000.dat", "unexpected file: unins000.exe"],
        )
        (self.f.stage / "unins000.dat").unlink()
        self.assertIn(
            "missing: the uninstaller (unins000.exe, unins000.dat)", self.f.check(installed=True)
        )

    def test_compare_finds_changed_and_missing_files(self) -> None:
        other = Path(self.f.temp.name) / "installed"
        for name, path in layout.files(self.f.stage).items():
            self.f.write(other / name, path.read_bytes())
        self.f.write(other / "unins000.exe", b"MZ")
        self.assertEqual(layout.compare(other, self.f.stage), [])
        (other / "sela.exe").write_bytes(b"MZ changed")
        (other / "SOURCE.txt").unlink()
        self.assertEqual(
            layout.compare(other, self.f.stage),
            [f"not in {other}: SOURCE.txt", f"sela.exe: differs from {self.f.stage}"],
        )


class Program(unittest.TestCase):
    @unittest.skipUnless(sys.platform == "win32", "needs a Windows python.exe")
    def test_a_program_linked_to_the_vc_runtime_is_refused(self) -> None:
        # python.exe is built with the dynamic Visual C++ runtime.
        imports = [name.lower() for name in layout.pe_imports(Path(sys.executable))]
        self.assertIn("kernel32.dll", imports)
        problems = layout.check_program(Path(sys.executable))
        self.assertTrue(problems and all("vcruntime" in p.lower() for p in problems), problems)

    def test_a_file_that_is_not_a_program_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sela.exe"
            for data in (b"", b"MZ", b"MZ" + b"\0" * 62):
                path.write_bytes(data)
                problems = layout.check_program(path)
                self.assertEqual(len(problems), 1, problems)
                self.assertIn("not a readable PE file", problems[0])


class InstallerScript(unittest.TestCase):
    def check(self, text: str) -> list[str]:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sela.iss"
            path.write_text(text, encoding="utf-8")
            return layout.check_iss(path)

    GOOD = "[Setup]\nPrivilegesRequired=lowest\nDefaultDirName={userpf}\\Sela\n"

    def test_the_repository_script_passes(self) -> None:
        self.assertEqual(layout.check_iss(), [])

    def test_a_per_user_script_without_deletions_passes(self) -> None:
        self.assertEqual(self.check(self.GOOD + "; [UninstallDelete] in a comment\n"), [])

    def test_deleting_sections_and_admin_installs_are_refused(self) -> None:
        self.assertEqual(
            self.check(self.GOOD + "[UninstallDelete]\nType: filesandordirs; Name: x\n"),
            ["sela.iss: has a [UninstallDelete] section"],
        )
        self.assertEqual(
            self.check("[Setup]\nPrivilegesRequired=admin\nDefaultDirName={autopf}\\Sela\n"),
            [
                "sela.iss: missing PrivilegesRequired=lowest",
                "sela.iss: missing DefaultDirName={userpf}\\Sela",
            ],
        )
        self.assertEqual(
            self.check(self.GOOD + "PrivilegesRequiredOverridesAllowed=dialog\n"),
            ["sela.iss: allows an administrative install override"],
        )

    def test_a_manifest_with_a_bad_line_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "m.sha256"
            path.write_text("not-a-hash  bin/ffmpeg.exe\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                layout.read_manifest(path)


if __name__ == "__main__":
    unittest.main()
