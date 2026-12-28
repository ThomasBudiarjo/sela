# Windows installer (M1-16)

Sela's release artifact is an **unsigned, per-user Inno Setup installer built
locally** (plan.md). Nothing is signed, uploaded or published. This page covers
how to build and check it, what it installs, where user data lives and what
the uninstaller does. The open items are listed at the end.

## Prerequisites

- Windows 10 or 11, x64, with the Rust toolchain in `rust-toolchain.toml` and
  the MSVC build tools (the same setup as a Windows development build,
  [gpui-bootstrap.md](gpui-bootstrap.md)).
- Inno Setup 6 (checked with 6.7.3). The script looks for the per-user install
  at `%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe`; pass `-Iscc` for another.
- Python 3 for `scripts/check_installer_files.py` (the script picks the newest
  `%LOCALAPPDATA%\Programs\Python\Python3*\python.exe`, else `python`; pass
  `-Python` for another).
- The pinned LGPL FFmpeg build, unpacked: `scripts\fetch-ffmpeg.ps1` (default
  destination `.amp\in\ffmpeg\n8.1.3-lgpl`, [media.md](media.md)). The build
  checks every shipped FFmpeg file against
  `installer/ffmpeg-win64-lgpl.sha256`, so another build is refused.

No signing certificate, account or network access is needed once the crates
and FFmpeg are on disk.

## Build

```powershell
pwsh -NoProfile -File scripts\build-installer.ps1 -Jobs 5
# FFmpeg somewhere else, for example the main checkout's copy:
pwsh -NoProfile -File scripts\build-installer.ps1 -FFmpegDir D:\Projects\sela\.amp\in\ffmpeg\n8.1.3-lgpl
```

`scripts/build-installer.ps1`:

1. Reads the version from `Cargo.toml` (`[package] version`; the installer's
   numeric file version is `MAJOR.MINOR.PATCH.0`) and the source commit.
2. Builds `cargo build --locked --release --target x86_64-pc-windows-msvc`
   with `-C target-feature=+crt-static`, so `sela.exe` does not need the Visual
   C++ Redistributable (`VCRUNTIME140.dll` is not part of a clean Windows; the
   Universal CRT is, from Windows 10 on). Zed builds its Windows binaries with
   the same flag (`.cargo/config.toml` at `a846890`). The explicit `--target`
   keeps the static build in `<target dir>\x86_64-pc-windows-msvc\release`,
   apart from ordinary builds, and keeps the flag off build scripts.
   `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` in the environment would replace
   the flag, so the script refuses to run with either set. `-SkipBuild` reuses
   the last static build.
3. Checks the FFmpeg folder: every file of the manifest with its SHA-256, and
   `ffmpeg -buildconf` an LGPLv3 build (`--enable-version3`, no
   `--enable-gpl`, no `--enable-nonfree`) of `n8.1.3-9-g29e619e767`. A
   `SELA-PIN.txt`, when present, must name the pinned archive.
4. Stages `dist\installer\stage` (the layout below), generating `SOURCE.txt`
   and `ffmpeg\README-FFmpeg.txt`.
5. Runs `scripts/check_installer_files.py` on the stage and the staged
   `sela.exe --media-check`, which must find FFmpeg in the stage's
   `ffmpeg\bin`.
6. Compiles `installer/sela.iss` into
   `dist\installer\Sela-<version>-win64-setup.exe` and writes its SHA-256
   (`.sha256` next to it) and the staged file list with hashes
   (`Sela-<version>-files.sha256`).

`dist/` is ignored by git; never commit the stage or the installer.

Repeatable, not bit-identical: the same commit, toolchain and FFmpeg folder
give the same staged file set and FFmpeg hashes, and `sela.exe` is built with
`--locked`. The installer itself embeds file times, so its own SHA-256 changes
from build to build; compare `Sela-<version>-files.sha256` instead.

## Check

```powershell
python scripts\test_check_installer_files.py      # unit checks of the layout check
python scripts\check_installer_files.py dist\installer\stage
pwsh -NoProfile -File scripts\installer-smoke.ps1  # silent install/uninstall
```

`scripts/check_installer_files.py` passes only when the folder holds exactly
the layout below: every notice present and byte-for-byte the repository's
copy, every FFmpeg file with the manifest's SHA-256, no `ffplay`, `postproc`,
x264, x265, xvid or fdk file, an LGPLv3 build configuration in
`README-FFmpeg.txt`, a commit in `SOURCE.txt`, no Visual C++ runtime DLL in
`sela.exe`'s import table, and `installer/sela.iss` per-user
(`PrivilegesRequired=lowest`, `{userpf}\Sela`, no administrative override)
without `[UninstallDelete]` or `[InstallDelete]` sections. With `--installed`
it also requires the uninstaller files; `--compare STAGE` compares hashes.

`scripts/installer-smoke.ps1` installs silently (`/VERYSILENT
/SUPPRESSMSGBOXES /NORESTART /CURRENTUSER /TASKS=desktopicon /DIR=...`) into a
temporary folder whose path has a space, runs the layout check with
`--installed --compare`, checks the Start menu and desktop shortcuts and the
HKCU uninstall entry, runs the installed `sela.exe --version` and
`--media-check` (no window opens), uninstalls silently and checks that the
install folder, shortcuts and uninstall entry are gone while a sample profile
and the real `%LOCALAPPDATA%\sela` (only read) are unchanged. It refuses to run
when Sela is already installed for the user or a `Sela.lnk` already exists, so
it never replaces a real install. It never launches the operator window.

`sela --media-check` prints which FFmpeg the executable would use and why each
other candidate was passed over, and exits 1 when none is usable. It is also a
support aid on an operator machine.

## What is installed

Per user, without administrator rights. Default folder
`%LOCALAPPDATA%\Programs\Sela` (Inno Setup's `{userpf}`); the wizard lets the
user pick another. The uninstall entry is under `HKCU` (Settings > Apps).

```text
Sela\
  sela.exe                 operator, audience and stage processes (one program)
  LICENSE                  GNU AGPL 3.0 (Sela)
  LICENSE-GPUI-APACHE      Apache-2.0 notice of GPUI and Zed crates
  THIRD-PARTY-NOTICES      every crate compiled in, embedded fonts, FFmpeg
  SOURCE.txt               repository, commit and tree state of this build
  unins000.exe, .dat       uninstaller (Inno Setup)
  ffmpeg\
    LICENSE.txt            the build's own LGPLv3 text, unmodified
    GPL-3.0.txt            GNU GPL 3, which LGPLv3 incorporates
    README-FFmpeg.txt      version, build, archive SHA-256, source, file hashes,
                           -buildconf output
    bin\ffmpeg.exe, ffprobe.exe, avcodec-62.dll, avdevice-62.dll,
        avfilter-11.dll, avformat-62.dll, avutil-60.dll, swresample-6.dll,
        swscale-9.dll
```

Shortcuts: `Sela` in the Start menu (always) and on the desktop (optional,
unchecked by default). The last wizard page offers to start Sela; a silent
install never starts it.

`installer/GPL-3.0.txt` is the FSF's GPLv3 text (the `http://` revision that
FFmpeg's `LICENSE.txt` also uses), copied verbatim from Git for Windows'
`usr\share\licenses\libassuan\COPYING` (SHA-256 `fc82ca8b…f8e7` as checked
out with LF line endings) and compared word for word with the SPDX list
text.

### How the installed program finds its runtime

- **FFmpeg:** the locator (`src/media/ffmpeg.rs`, [media.md](media.md)) tries
  `SELA_FFMPEG_DIR`, then `<folder of sela.exe>\ffmpeg\bin`, which is the
  installed layout; release builds have no development copy, and `PATH` is
  never read. No locator change was needed. Checked with the installed
  `sela.exe --media-check` (it reports `found in the install folder`).
- **Scripture, fonts, translations:** the bundled KJV and WEB texts
  (`assets/scripture/*.selabible.z`), the DejaVu Sans fonts (slides),
  the Inter fonts (interface) and the English and Indonesian UI strings are compiled into `sela.exe` (`include_bytes!` and
  `src/i18n.rs`), so nothing else is installed for them. The Scripture folder
  in the profile is built from them on first use.
- **Audience and stage outputs** are `sela.exe --audience` and `--stage`
  child processes of the same executable.
- **System libraries:** Direct3D 11/12, DirectWrite, DirectComposition, ICU
  and the Universal CRT come with Windows 10 and 11.

## User data (never touched by the installer or uninstaller)

- Default profile: `%LOCALAPPDATA%\sela` (note: not under `Programs`). It holds
  `library.sqlite` and its `library.sqlite.schemaN-backup` migration backups,
  `settings.txt` (and `settings.txt.bad` after a damaged file), `Resources\`
  (imported images and videos), `Schedules\` (default save folder),
  `Recovery\` (autosave revisions), `Scripture\` (installed translations) and
  `sela.lock` ([storage.md](storage.md), `src/profile.rs`).
- `sela --operator-library PATH` uses PATH's folder as the profile instead.
- Schedules (`.selaschedule`), portable bundles and backups the operator saved
  elsewhere stay where they were saved.

## Uninstall

Settings > Apps > Sela > Uninstall, or `unins000.exe` in the install folder
(`/VERYSILENT /SUPPRESSMSGBOXES` for a silent run). The uninstaller removes
only the files and shortcuts the installer created and then the install folder
if it is empty. It never deletes the profile, libraries, schedules, imported
media or backups, and `installer/sela.iss` has no rule that could (checked by
`scripts/check_installer_files.py`). A file the user put into the install
folder stays, and so does the folder. To remove all data as well, delete
`%LOCALAPPDATA%\sela` by hand after a backup. Observed once in four silent
uninstall runs on the developer machine: the desktop shortcut survived the
uninstall (Explorer held the .lnk; the leftover is inert because its target
is gone) — delete it by hand if that happens. The smoke check treats a
leftover shortcut as a failure.

Reinstalling or installing a newer version over an old one uses the same
`AppId`, so the uninstall entry is replaced and the profile is reused. Upgrade
and failure recovery are not qualified yet (S08, M5-07).

## Open items

- **Signing:** the installer and `sela.exe` are unsigned, so SmartScreen warns
  on first run. Code signing and its credentials are M5-07.
- **Console window:** `sela.exe` is a console-subsystem program, so starting it
  from the Start menu also opens a console window that shows the log. A
  release-only `windows_subsystem = "windows"` would hide it but also changes
  `--version`/`--media-check` output in an interactive console and where the
  stderr log goes; not decided here.
- **FFmpeg provenance:** resolved 2026-10-30 — the build folder was
  re-fetched with `scripts\fetch-ffmpeg.ps1` (archive size and SHA-256
  verified against the pins) and now carries `SELA-PIN.txt`; its per-file
  hashes still match `installer/ffmpeg-win64-lgpl.sha256`, so the manifest
  describes the pinned archive.
- **FFmpeg source offer:** the installed `README-FFmpeg.txt` and
  `THIRD-PARTY-NOTICES` give the exact source pointer (FFmpeg commit
  `29e619e767`, BtbN build scripts at the release tag). Shipping the source or
  a written offer valid for three years, and mirroring the zip and source in a
  Sela-controlled place, need the owner's decision (docs/security.md,
  docs/media.md item 3, M5-07).
- **Notices of libraries inside the FFmpeg DLLs** (dav1d, libvpx, libaom, opus,
  openh264, harfbuzz, freetype, fontconfig, libxml2, zlib and others) are not
  reproduced yet (media.md item 4, M5-07).
- **Sela source for AGPL recipients:** `SOURCE.txt` points at the repository
  and commit; whether the repository is public, or the installer should carry
  a source archive, is an M5-07 decision.
- **MSI:** revisit with M5-07 if a managed deployment needs one; Inno Setup is
  the decided format.
- **Languages:** the wizard is English only (the Inno Setup install here has no
  Indonesian messages file); Sela itself switches to Indonesian in Options.
- **Not run:** a clean machine or VM without development tools, a
  standard-user account other than the developer's, upgrade from an earlier
  installer, interrupted install, SmartScreen behavior, older or
  integrated-GPU hardware, and the installed operator window itself (native
  runs belong to the Windows scripts; PP-WIN-04, PP-FUZZ-02, S08).
