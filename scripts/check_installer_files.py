#!/usr/bin/env python3
"""Check a staged or installed Sela folder against the installer layout (M1-16).

The folder must hold exactly the files the installer ships (docs/install.md):
sela.exe, the Sela and GPUI licenses, THIRD-PARTY-NOTICES, SOURCE.txt and the
unmodified LGPL FFmpeg build in ffmpeg/ with its notices. Every FFmpeg file
must match installer/ffmpeg-win64-lgpl.sha256, the build configuration in
ffmpeg/README-FFmpeg.txt must not be GPL or nonfree, and the license and
notice files must be byte-for-byte the ones in this repository, and sela.exe
must not need the Visual C++ runtime DLLs. The script
also checks that installer/sela.iss is per-user and deletes nothing at
uninstall beyond what it installed.

Usage:
    python scripts/check_installer_files.py STAGE_DIR
    python scripts/check_installer_files.py INSTALL_DIR --installed --compare STAGE_DIR
    python scripts/check_installer_files.py DIR --list      # "sha256  size  path" lines

Exit codes: 0 pass, 1 a check failed, 2 usage.
"""
from __future__ import annotations

import argparse
import hashlib
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "installer" / "ffmpeg-win64-lgpl.sha256"
ISS = ROOT / "installer" / "sela.iss"
PROGRAM = "sela.exe"
# Installed path -> repository path; the installed copy must be identical.
REPO_COPIES = {
    "LICENSE": "LICENSE",
    "LICENSE-GPUI-APACHE": "LICENSE-GPUI-APACHE",
    "THIRD-PARTY-NOTICES": "THIRD-PARTY-NOTICES",
    "ffmpeg/GPL-3.0.txt": "installer/GPL-3.0.txt",
}
GENERATED = ("SOURCE.txt", "ffmpeg/README-FFmpeg.txt")
UNINSTALLER = re.compile(r"^unins\d{3}\.(exe|dat|msg)$")
# Programs and libraries that only GPL or nonfree FFmpeg builds carry, and
# ffplay, which Sela does not use.
FORBIDDEN = re.compile(r"ffplay|postproc|x264|x265|xvid|fdk", re.IGNORECASE)
# The Visual C++ runtime is not part of Windows; the UCRT (api-ms-win-crt-*)
# is, from Windows 10 on.
VC_RUNTIME = re.compile(r"^(vcruntime|msvcp|concrt|vccorlib)\d+.*\.dll$|^ucrtbased\.dll$", re.IGNORECASE)
SOURCE_COMMIT = "29e619e767"
# Text each license file must contain; the first three are their titles.
LICENSE_TEXTS = {
    "LICENSE": "GNU AFFERO GENERAL PUBLIC LICENSE",
    "LICENSE-GPUI-APACHE": "Licensed under the Apache License, Version 2.0",
    "ffmpeg/LICENSE.txt": "GNU LESSER GENERAL PUBLIC LICENSE",
    "ffmpeg/GPL-3.0.txt": "GNU GENERAL PUBLIC LICENSE",
}


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def read_manifest(path: Path) -> dict[str, str]:
    """`<sha256>  <relative path>` lines; `#` comments and blank lines skipped."""
    entries: dict[str, str] = {}
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        match = re.fullmatch(r"([0-9a-f]{64})  ([\w.\-/]+)", line)
        if not match or match[2] in entries:
            raise ValueError(f"{path}:{number}: not a unique '<sha256>  <path>' line")
        entries[match[2]] = match[1]
    if not entries:
        raise ValueError(f"{path}: no entries")
    return entries


def files(folder: Path) -> dict[str, Path]:
    return {
        path.relative_to(folder).as_posix(): path
        for path in sorted(folder.rglob("*"))
        if path.is_file()
    }


def check(
    folder: Path,
    *,
    installed: bool = False,
    root: Path = ROOT,
    manifest: Path = MANIFEST,
) -> list[str]:
    """Problems found in `folder`; an empty list passes."""
    ffmpeg = {f"ffmpeg/{name}": digest for name, digest in read_manifest(manifest).items()}
    expected = {PROGRAM, *REPO_COPIES, *GENERATED, *ffmpeg}
    found = files(folder)
    problems = [f"missing: {name}" for name in sorted(expected - found.keys())]
    for name in sorted(found.keys() - expected):
        if installed and UNINSTALLER.match(name):
            continue
        problems.append(f"unexpected file: {name}")
    if installed and not {"unins000.exe", "unins000.dat"} <= found.keys():
        problems.append("missing: the uninstaller (unins000.exe, unins000.dat)")
    for name in found:
        if FORBIDDEN.search(name):
            problems.append(f"forbidden file (GPL/nonfree or unused FFmpeg program): {name}")
    for name, digest in ffmpeg.items():
        if name in found and sha256(found[name]) != digest:
            problems.append(f"{name}: SHA-256 differs from {manifest.name}")
    for name, source in REPO_COPIES.items():
        if name in found and found[name].read_bytes() != (root / source).read_bytes():
            problems.append(f"{name}: differs from the repository's {source}")
    for name, wording in LICENSE_TEXTS.items():
        if name in found and wording not in found[name].read_text(encoding="utf-8", errors="replace"):
            problems.append(f"{name}: does not contain {wording!r}")
    if "THIRD-PARTY-NOTICES" in found:
        notices = found["THIRD-PARTY-NOTICES"].read_text(encoding="utf-8", errors="replace")
        if "FFmpeg 8.1" not in notices or "LGPL-3.0-or-later" not in notices:
            problems.append("THIRD-PARTY-NOTICES: no FFmpeg LGPL-3.0-or-later entry")
    readme = found.get("ffmpeg/README-FFmpeg.txt")
    if readme:
        text = readme.read_text(encoding="utf-8", errors="replace")
        # Only the -buildconf output counts; the prose above it may name flags.
        flags = text.partition("configuration:")[2].split()
        if "configuration:" not in text.split() or "--enable-version3" not in flags:
            problems.append("ffmpeg/README-FFmpeg.txt: no LGPLv3 build configuration")
        for flag in ("--enable-gpl", "--enable-nonfree"):
            if flag in flags:
                problems.append(f"ffmpeg/README-FFmpeg.txt: the build is configured with {flag}")
        if SOURCE_COMMIT not in text:
            problems.append(f"ffmpeg/README-FFmpeg.txt: no source commit {SOURCE_COMMIT}")
    source = found.get("SOURCE.txt")
    if source and not re.search(
        r"^\s*Commit: [0-9a-f]{40}\s*$", source.read_text(encoding="utf-8"), re.MULTILINE
    ):
        problems.append("SOURCE.txt: no 'Commit: <40 hex digits>' line")
    return problems


def pe_imports(path: Path) -> list[str]:
    """DLL names in a PE file's import table; ValueError if it is not one."""
    data = path.read_bytes()
    try:
        if data[:2] != b"MZ":
            raise ValueError("no MZ header")
        header = struct.unpack_from("<I", data, 0x3C)[0]
        if data[header : header + 4] != b"PE\0\0":
            raise ValueError("no PE header")
        sections, optional_size = struct.unpack_from("<H12xH", data, header + 6)
        optional = header + 24
        pe32_plus = struct.unpack_from("<H", data, optional)[0] == 0x20B
        import_rva = struct.unpack_from("<I", data, optional + (120 if pe32_plus else 104))[0]
        table = []
        for index in range(sections):
            entry = optional + optional_size + index * 40
            size, address, _, raw = struct.unpack_from("<IIII", data, entry + 8)
            table.append((address, size, raw))

        def offset(rva: int) -> int:
            for address, size, raw in table:
                if address <= rva < address + size:
                    return rva - address + raw
            raise ValueError(f"RVA {rva:#x} is outside every section")

        names = []
        descriptor = offset(import_rva) if import_rva else None
        while descriptor is not None:
            name_rva = struct.unpack_from("<I", data, descriptor + 12)[0]
            if name_rva == 0:
                break
            start = offset(name_rva)
            names.append(data[start : data.index(b"\0", start)].decode("ascii"))
            descriptor += 20
        return names
    except struct.error as error:
        raise ValueError(f"truncated PE file: {error}") from error


def check_program(path: Path) -> list[str]:
    """sela.exe must run on a clean Windows: no Visual C++ runtime DLLs."""
    try:
        imports = pe_imports(path)
    except ValueError as error:
        return [f"{path.name}: not a readable PE file ({error})"]
    return [
        f"{path.name}: imports {name}, which a clean Windows may lack (build with +crt-static)"
        for name in imports
        if VC_RUNTIME.match(name)
    ]


def compare(folder: Path, reference: Path) -> list[str]:
    """Files of `folder` (uninstaller left out) that differ from `reference`."""
    ours = {n: p for n, p in files(folder).items() if not UNINSTALLER.match(n)}
    theirs = files(reference)
    problems = [f"not in {reference}: {n}" for n in sorted(ours.keys() - theirs.keys())]
    problems += [f"not in {folder}: {n}" for n in sorted(theirs.keys() - ours.keys())]
    for name in sorted(ours.keys() & theirs.keys()):
        if sha256(ours[name]) != sha256(theirs[name]):
            problems.append(f"{name}: differs from {reference}")
    return problems


def check_iss(path: Path = ISS) -> list[str]:
    """The installer script stays per-user and never deletes user data."""
    text = path.read_text(encoding="utf-8")
    lines = [line.strip() for line in text.splitlines() if not line.strip().startswith(";")]
    problems = []
    for section in ("[UninstallDelete]", "[InstallDelete]"):
        if any(line.lower() == section.lower() for line in lines):
            problems.append(f"{path.name}: has a {section} section")
    for required in ("PrivilegesRequired=lowest", r"DefaultDirName={userpf}\Sela"):
        if required not in lines:
            problems.append(f"{path.name}: missing {required}")
    if any(re.search(r"PrivilegesRequiredOverridesAllowed", line) for line in lines):
        problems.append(f"{path.name}: allows an administrative install override")
    return problems


def listing(folder: Path) -> str:
    return "".join(
        f"{sha256(path)}  {path.stat().st_size}  {name}\n" for name, path in files(folder).items()
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--installed", action="store_true", help="allow the uninstaller files")
    parser.add_argument("--compare", type=Path, metavar="STAGE_DIR")
    parser.add_argument("--list", action="store_true", help="print hashes and sizes only")
    args = parser.parse_args()
    if not args.folder.is_dir():
        parser.error(f"not a folder: {args.folder}")
    if args.list:
        sys.stdout.write(listing(args.folder))
        return 0
    problems = check(args.folder, installed=args.installed) + check_iss()
    if (args.folder / PROGRAM).is_file():
        problems += check_program(args.folder / PROGRAM)
    if args.compare:
        problems += compare(args.folder, args.compare)
    for problem in problems:
        print(f"FAIL: {problem}", file=sys.stderr)
    if problems:
        return 1
    count = len(files(args.folder))
    print(f"PASS: {args.folder} holds the installer layout ({count} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
