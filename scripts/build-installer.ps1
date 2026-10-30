<#
.SYNOPSIS
Builds the unsigned per-user Sela installer for Windows (M1-16).

.DESCRIPTION
1. Reads the version from Cargo.toml and builds `cargo build --locked
   --release --target x86_64-pc-windows-msvc` with the static C runtime
   (`-C target-feature=+crt-static`, as Zed's Windows builds do), so
   sela.exe needs no Visual C++ Redistributable (skipped with -SkipBuild).
   The explicit --target keeps these artifacts apart from ordinary builds
   in the same target folder and the flag off build scripts.
2. Checks the FFmpeg folder: every file listed in
   installer\ffmpeg-win64-lgpl.sha256 present with that SHA-256, and
   `ffmpeg -buildconf` an LGPLv3 build (no --enable-gpl, no --enable-nonfree)
   of version n8.1.3-9-g29e619e767.
3. Stages <OutDir>\stage: sela.exe, LICENSE, LICENSE-GPUI-APACHE,
   THIRD-PARTY-NOTICES, SOURCE.txt (source pointer), and ffmpeg\ with
   bin\{ffmpeg,ffprobe}.exe and the DLLs, LICENSE.txt, GPL-3.0.txt and
   README-FFmpeg.txt (version, build configuration, source). ffplay.exe
   and the build's doc, include, lib and presets folders are left out.
4. Checks the stage with scripts\check_installer_files.py and runs the
   staged sela.exe --media-check, which must find FFmpeg in the stage.
5. Compiles installer\sela.iss with Inno Setup 6 into
   <OutDir>\Sela-<version>-win64-setup.exe and writes its SHA-256 and the
   staged file list (Sela-<version>-files.sha256) next to it.

Nothing is signed, uploaded or published. Default OutDir: <checkout>\dist\installer
(ignored by git). See docs/install.md.

Exit codes: 0 built, 1 a step failed.

.EXAMPLE
pwsh -NoProfile -File scripts\build-installer.ps1 -FFmpegDir D:\Projects\sela\.amp\in\ffmpeg\n8.1.3-lgpl -Jobs 5
#>
param(
    # Unpacked BtbN win64-lgpl-shared build (default: the development copy
    # scripts\fetch-ffmpeg.ps1 writes).
    [string]$FFmpegDir = '',
    [string]$OutDir = '',
    # Inno Setup 6 command-line compiler (default: the per-user install).
    [string]$Iscc = '',
    [string]$Python = '',
    # Passed to cargo as -j when above 0.
    [int]$Jobs = 0,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Root = Split-Path -Parent $PSScriptRoot
$FFmpegVersion = 'n8.1.3-9-g29e619e767'
$FFmpegTag = 'autobuild-2026-09-30-13-08'
$FFmpegAsset = "ffmpeg-$FFmpegVersion-win64-lgpl-shared-8.1.zip"
$FFmpegAssetSize = 80733362
$FFmpegAssetSha256 = '3e47bda1607740550141e37c0e49d1e5182b34699f15adfd137ee266d346811a'
$FFmpegCommit = '29e619e767'

function Fail([string]$Message) {
    [Console]::Error.WriteLine("build-installer: $Message")
    exit 1
}
function Step([string]$Message) { Write-Output "build-installer: $Message" }
function Write-Text([string]$Path, [string[]]$Lines) {
    $text = ($Lines -join "`r`n") + "`r`n"
    [System.IO.File]::WriteAllText($Path, $text, [System.Text.UTF8Encoding]::new($false))
}

if (-not $FFmpegDir) { $FFmpegDir = Join-Path $Root '.amp\in\ffmpeg\n8.1.3-lgpl' }
if (-not $OutDir) { $OutDir = Join-Path $Root 'dist\installer' }
if (-not $Iscc) { $Iscc = Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe' }
if (-not $Python) {
    $found = Get-ChildItem -Path (Join-Path $env:LOCALAPPDATA 'Programs\Python') -Filter python.exe `
        -Recurse -Depth 1 -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
    $Python = if ($found) { $found.FullName } else { 'python' }
}
$FFmpegDir = [System.IO.Path]::GetFullPath($FFmpegDir)
$OutDir = [System.IO.Path]::GetFullPath($OutDir)
if (-not (Test-Path -LiteralPath $Iscc -PathType Leaf)) { Fail "Inno Setup compiler not found: $Iscc (pass -Iscc)" }

# Version and source state.
$cargoToml = Get-Content -LiteralPath (Join-Path $Root 'Cargo.toml') -Raw
if ($cargoToml -notmatch '(?ms)^\[package\][^\[]*?^version\s*=\s*"([^"]+)"') { Fail 'no [package] version in Cargo.toml' }
$Version = $Matches[1]
if ($cargoToml -notmatch '(?m)^repository\s*=\s*"([^"]+)"') { Fail 'no repository in Cargo.toml' }
$Repository = $Matches[1]
$core = ($Version -split '[-+]')[0]
if ($core -notmatch '^\d+\.\d+\.\d+$') { Fail "version $Version is not MAJOR.MINOR.PATCH[-PRE]" }
$NumericVersion = "$core.0"
$Commit = (git -C $Root rev-parse HEAD).Trim()
if ($LASTEXITCODE -ne 0 -or $Commit -notmatch '^[0-9a-f]{40}$') { Fail 'git rev-parse HEAD failed' }
$dirty = git -C $Root status --porcelain --untracked-files=no
$TreeState = if ($dirty) { 'had uncommitted changes; the commit alone does not reproduce this build' } else { 'clean' }
Step "Sela $Version, commit $Commit ($TreeState)"

# Build.
$Target = 'x86_64-pc-windows-msvc'
if (-not $SkipBuild) {
    # Either variable would replace the target rustflags below.
    foreach ($name in 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS') {
        if ([Environment]::GetEnvironmentVariable($name)) { Fail "unset $name; it would drop +crt-static" }
    }
    $cargoArgs = @('build', '--locked', '--release', '--target', $Target)
    if ($Jobs -gt 0) { $cargoArgs += @('-j', "$Jobs") }
    Step "cargo $($cargoArgs -join ' ') with +crt-static"
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
    try {
        & cargo @cargoArgs
        $cargoExit = $LASTEXITCODE
    } finally {
        Remove-Item Env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS -ErrorAction SilentlyContinue
    }
    if ($cargoExit -ne 0) { Fail "cargo build failed (exit $cargoExit)" }
}
$metadata = cargo metadata --locked --offline --no-deps --format-version 1 --manifest-path (Join-Path $Root 'Cargo.toml') | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { Fail 'cargo metadata failed' }
$Exe = Join-Path $metadata.target_directory "$Target\release\sela.exe"
if (-not (Test-Path -LiteralPath $Exe -PathType Leaf)) { Fail "no release build at $Exe" }
$reported = (& $Exe --version | Out-String).Trim()
if ($reported -ne "Sela $Version (technical preview)") { Fail "$Exe --version printed '$reported', expected Sela $Version" }

# FFmpeg.
Step "checking FFmpeg in $FFmpegDir"
$manifestPath = Join-Path $Root 'installer\ffmpeg-win64-lgpl.sha256'
$ffmpegFiles = [ordered]@{}
foreach ($line in Get-Content -LiteralPath $manifestPath) {
    if ($line -match '^\s*(#|$)') { continue }
    if ($line -notmatch '^([0-9a-f]{64})  ([\w.\-/]+)$') { Fail "bad line in $manifestPath`: $line" }
    $ffmpegFiles[$Matches[2]] = $Matches[1]
}
foreach ($name in $ffmpegFiles.Keys) {
    $path = Join-Path $FFmpegDir ($name -replace '/', '\')
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { Fail "FFmpeg file missing: $path" }
    $actual = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $ffmpegFiles[$name]) { Fail "FFmpeg file $name has SHA-256 $actual, expected $($ffmpegFiles[$name])" }
}
$pin = Join-Path $FFmpegDir 'SELA-PIN.txt'
if (Test-Path -LiteralPath $pin) {
    if ((Get-Content -LiteralPath $pin -Raw) -notmatch "(?m)^sha256=$FFmpegAssetSha256$") { Fail "$pin names another archive" }
    Step 'SELA-PIN.txt names the pinned archive'
} else {
    Step 'no SELA-PIN.txt in the FFmpeg folder; relying on the per-file SHA-256 manifest'
}
$ffmpegExe = Join-Path $FFmpegDir 'bin\ffmpeg.exe'
$buildconf = (& $ffmpegExe -hide_banner -buildconf 2>$null | Out-String).TrimEnd()
if ($LASTEXITCODE -ne 0) { Fail "ffmpeg -buildconf failed (exit $LASTEXITCODE)" }
$flags = $buildconf -split '\s+'
if ($flags -notcontains 'configuration:' -or $flags -notcontains '--enable-version3') { Fail 'ffmpeg -buildconf shows no LGPLv3 configuration' }
foreach ($flag in '--enable-gpl', '--enable-nonfree') {
    if ($flags -contains $flag) { Fail "the FFmpeg build is configured with $flag" }
}
$versionLine = (& $ffmpegExe -hide_banner -version 2>$null | Select-Object -First 1)
if ($versionLine -notmatch "^ffmpeg version ($([regex]::Escape($FFmpegVersion))\S*)") { Fail "unexpected FFmpeg version: $versionLine" }
$FFmpegReported = $Matches[1]

# Stage.
$Stage = Join-Path $OutDir 'stage'
if (Test-Path -LiteralPath $Stage) { Remove-Item -LiteralPath $Stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $Stage 'ffmpeg\bin') | Out-Null
Copy-Item -LiteralPath $Exe -Destination (Join-Path $Stage 'sela.exe')
foreach ($name in 'LICENSE', 'LICENSE-GPUI-APACHE', 'THIRD-PARTY-NOTICES') {
    Copy-Item -LiteralPath (Join-Path $Root $name) -Destination (Join-Path $Stage $name)
}
Copy-Item -LiteralPath (Join-Path $Root 'installer\GPL-3.0.txt') -Destination (Join-Path $Stage 'ffmpeg\GPL-3.0.txt')
foreach ($name in $ffmpegFiles.Keys) {
    $relative = $name -replace '/', '\'
    Copy-Item -LiteralPath (Join-Path $FFmpegDir $relative) -Destination (Join-Path $Stage "ffmpeg\$relative")
}
$fileLines = foreach ($name in $ffmpegFiles.Keys) { "  $($ffmpegFiles[$name])  $($name -replace '/', '\')" }
Write-Text (Join-Path $Stage 'ffmpeg\README-FFmpeg.txt') (@(
        'FFmpeg in this folder',
        '=====================',
        '',
        'Sela runs bin\ffmpeg.exe and bin\ffprobe.exe as separate programs to read',
        'video and audio. It does not link FFmpeg, and FFmpeg is not part of Sela.',
        'These files are the unmodified Windows build named below. You may replace',
        'them with another LGPL build of FFmpeg 8.1; Sela refuses builds configured',
        'with --enable-gpl or --enable-nonfree. ffplay.exe and the doc, include, lib',
        'and presets folders of the build are not installed.',
        '',
        'License: GNU Lesser General Public License version 3 or later (LICENSE.txt),',
        'which incorporates the GNU General Public License version 3 (GPL-3.0.txt).',
        'The libraries built into the DLLs (dav1d, libvpx, libaom, opus, openh264,',
        'harfbuzz, freetype, fontconfig, libxml2, zlib and others) keep their own',
        'licenses.',
        '',
        "Version: $FFmpegReported",
        'Build: BtbN/FFmpeg-Builds, win64-lgpl-shared, release branch 8.1',
        "  Release: https://github.com/BtbN/FFmpeg-Builds/releases/tag/$FFmpegTag",
        "  Archive: $FFmpegAsset",
        "  Archive size: $FFmpegAssetSize bytes",
        "  Archive SHA-256: $FFmpegAssetSha256",
        '',
        'Corresponding source:',
        "  FFmpeg commit $FFmpegCommit on release/8.1:",
        "    https://github.com/FFmpeg/FFmpeg/commit/$FFmpegCommit",
        '  Build scripts:',
        "    https://github.com/BtbN/FFmpeg-Builds/tree/$FFmpegTag",
        '',
        'Files (SHA-256):'
    ) + $fileLines + @(
        '',
        'Build configuration (ffmpeg -hide_banner -buildconf):',
        $buildconf
    ))
Write-Text (Join-Path $Stage 'SOURCE.txt') @(
    "Sela $Version source code",
    '==========================',
    '',
    'Sela is free software under the GNU Affero General Public License version 3',
    'or later (LICENSE). This program was built from:',
    '',
    "  Repository: $Repository",
    "  Commit: $Commit",
    "  Working tree: $TreeState",
    '',
    'Build steps are in docs/install.md of that source. Third-party notices:',
    'THIRD-PARTY-NOTICES; FFmpeg: ffmpeg\README-FFmpeg.txt.'
)

# Check the stage.
Step 'checking the staged files'
& $Python (Join-Path $Root 'scripts\check_installer_files.py') $Stage
if ($LASTEXITCODE -ne 0) { Fail 'staged files failed the layout check' }
$saved = $env:SELA_FFMPEG_DIR
Remove-Item Env:SELA_FFMPEG_DIR -ErrorAction SilentlyContinue
try {
    $media = (& (Join-Path $Stage 'sela.exe') --media-check | Out-String).Trim()
    $mediaExit = $LASTEXITCODE
} finally {
    if ($null -ne $saved) { $env:SELA_FFMPEG_DIR = $saved }
}
$expected = "ffmpeg: found in the install folder $(Join-Path $Stage 'ffmpeg\bin') (version $FFmpegReported)"
if ($mediaExit -ne 0 -or ($media -split "`r?`n")[0] -ne $expected) { Fail "staged sela.exe --media-check printed: $media" }
Step $media

# Compile.
$Setup = Join-Path $OutDir "Sela-$Version-win64-setup.exe"
if (Test-Path -LiteralPath $Setup) { Remove-Item -LiteralPath $Setup -Force }
Step "compiling installer\sela.iss with $Iscc"
& $Iscc /Q "/DAppVersion=$Version" "/DAppNumericVersion=$NumericVersion" "/DStageDir=$Stage" "/DOutputDir=$OutDir" (Join-Path $Root 'installer\sela.iss')
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $Setup)) { Fail "ISCC failed (exit $LASTEXITCODE)" }

$hash = (Get-FileHash -LiteralPath $Setup -Algorithm SHA256).Hash.ToLowerInvariant()
$size = (Get-Item -LiteralPath $Setup).Length
Write-Text "$Setup.sha256" @("$hash  $(Split-Path -Leaf $Setup)")
$listing = & $Python (Join-Path $Root 'scripts\check_installer_files.py') $Stage --list
if ($LASTEXITCODE -ne 0) { Fail 'listing the staged files failed' }
Write-Text (Join-Path $OutDir "Sela-$Version-files.sha256") @($listing)
Step "built $Setup ($size bytes, SHA-256 $hash; unsigned)"
exit 0
