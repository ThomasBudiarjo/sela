<#
.SYNOPSIS
Silent install/uninstall check of the Sela installer (M1-16).

.DESCRIPTION
Installs the installer silently into a temporary folder whose path has a
space, with the optional desktop shortcut, and checks:
  - the installed files against the stage (scripts\check_installer_files.py
    --installed --compare), so every notice is present and every file has
    the staged SHA-256;
  - the Start menu and desktop shortcuts and the per-user (HKCU) uninstall
    entry;
  - the installed sela.exe --version and --media-check (FFmpeg found in the
    install folder; SELA_FFMPEG_DIR is cleared for the check). No window is
    opened.
Then it runs the uninstaller silently and checks that the install folder,
the shortcuts and the uninstall entry are gone, while a sample profile
(library, settings, schedule, recovery files) and the real profile folder
%LOCALAPPDATA%\sela, if any, are byte-for-byte unchanged (the real one is
only read). The temporary folder is deleted afterwards unless -Keep.

Refuses to run when Sela is already installed for this user or a Sela
shortcut already exists, so it never replaces or removes a real install.

Exit codes: 0 pass, 1 a check failed.

.EXAMPLE
pwsh -NoProfile -File scripts\installer-smoke.ps1
#>
param(
    [string]$Installer = '',
    [string]$Stage = '',
    [string]$Python = '',
    [switch]$Keep
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$Root = Split-Path -Parent $PSScriptRoot
$AppKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8041F498-AE53-44B6-848D-5E27E9DD365A}_is1'
$StartLink = Join-Path ([Environment]::GetFolderPath('Programs')) 'Sela.lnk'
$DesktopLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Sela.lnk'
$RealProfile = Join-Path $env:LOCALAPPDATA 'sela'
$script:Failures = 0

function Fail([string]$Message) {
    [Console]::Error.WriteLine("installer-smoke: $Message")
    exit 1
}
function Expect([bool]$Condition, [string]$Message) {
    if ($Condition) {
        Write-Output "PASS: $Message"
    } else {
        Write-Output "FAIL: $Message"
        $script:Failures += 1
    }
}
# Relative path, size and SHA-256 of every file below a folder.
function Get-TreeDigest([string]$Folder) {
    if (-not (Test-Path -LiteralPath $Folder)) { return '<absent>' }
    $lines = Get-ChildItem -LiteralPath $Folder -Recurse -File -Force | Sort-Object FullName | ForEach-Object {
        $relative = $_.FullName.Substring($Folder.Length)
        "$relative $($_.Length) $((Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash)"
    }
    return ($lines -join "`n")
}
function Get-LinkTarget([string]$Link) {
    $shell = New-Object -ComObject WScript.Shell
    return $shell.CreateShortcut($Link).TargetPath
}
function Wait-Gone([string]$Path, [int]$Seconds) {
    # The Inno uninstaller re-launches itself from %TEMP% and returns early.
    $deadline = (Get-Date).AddSeconds($Seconds)
    while ((Test-Path -LiteralPath $Path) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }
    return -not (Test-Path -LiteralPath $Path)
}

if (-not $Stage) { $Stage = Join-Path $Root 'dist\installer\stage' }
if (-not $Installer) {
    $newest = Get-ChildItem -Path (Join-Path $Root 'dist\installer') -Filter 'Sela-*-win64-setup.exe' -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $newest) { Fail 'no dist\installer\Sela-*-win64-setup.exe; run scripts\build-installer.ps1' }
    $Installer = $newest.FullName
}
if (-not $Python) {
    $found = Get-ChildItem -Path (Join-Path $env:LOCALAPPDATA 'Programs\Python') -Filter python.exe `
        -Recurse -Depth 1 -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
    $Python = if ($found) { $found.FullName } else { 'python' }
}
$cargoToml = Get-Content -LiteralPath (Join-Path $Root 'Cargo.toml') -Raw
if ($cargoToml -notmatch '(?ms)^\[package\][^\[]*?^version\s*=\s*"([^"]+)"') { Fail 'no version in Cargo.toml' }
$Version = $Matches[1]

if (Test-Path -LiteralPath $AppKey) { Fail "Sela is already installed for this user ($AppKey); uninstall it first" }
foreach ($link in $StartLink, $DesktopLink) {
    if (Test-Path -LiteralPath $link) { Fail "$link already exists; refusing to replace it" }
}

$Work = Join-Path ([System.IO.Path]::GetTempPath()) ("sela-installer-smoke-" + [guid]::NewGuid().ToString('N'))
$Dir = Join-Path $Work 'Program Files Test\Sela'
$SampleProfile = Join-Path $Work 'profile\sela'
New-Item -ItemType Directory -Force -Path (Join-Path $SampleProfile 'Schedules'), (Join-Path $SampleProfile 'Recovery') | Out-Null
[System.IO.File]::WriteAllBytes((Join-Path $SampleProfile 'library.sqlite'), [byte[]](1..255))
Set-Content -LiteralPath (Join-Path $SampleProfile 'settings.txt') -Value "sela-settings 1`nlanguage=en"
Set-Content -LiteralPath (Join-Path $SampleProfile 'Schedules\Sunday.selaschedule') -Value '{"sample": true}'
Set-Content -LiteralPath (Join-Path $SampleProfile 'Recovery\session.txt') -Value 'sample'
$sampleBefore = Get-TreeDigest $SampleProfile
$realBefore = Get-TreeDigest $RealProfile
$installed = $false

try {
    Write-Output "installer-smoke: $Installer -> $Dir"
    $install = Start-Process -FilePath $Installer -Wait -PassThru -ArgumentList @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/TASKS=desktopicon',
        "/DIR=`"$Dir`"", "/LOG=`"$(Join-Path $Work 'install.log')`"")
    $installed = $true
    Expect ($install.ExitCode -eq 0) "silent install exits 0 (got $($install.ExitCode))"

    & $Python (Join-Path $Root 'scripts\check_installer_files.py') $Dir --installed --compare $Stage
    Expect ($LASTEXITCODE -eq 0) 'installed files match the stage and the installer layout'
    $files = @(Get-ChildItem -LiteralPath $Dir -Recurse -File)
    Write-Output "installer-smoke: $($files.Count) files, $((($files | Measure-Object Length -Sum).Sum)) bytes installed"

    Expect ((Test-Path -LiteralPath $StartLink) -and (Get-LinkTarget $StartLink) -eq (Join-Path $Dir 'sela.exe')) "Start menu shortcut $StartLink opens the installed sela.exe"
    Expect ((Test-Path -LiteralPath $DesktopLink) -and (Get-LinkTarget $DesktopLink) -eq (Join-Path $Dir 'sela.exe')) 'desktop shortcut (optional task) opens the installed sela.exe'
    $entry = Get-ItemProperty -LiteralPath $AppKey -ErrorAction SilentlyContinue
    Expect ($null -ne $entry -and $entry.DisplayVersion -eq $Version -and $entry.InstallLocation.TrimEnd('\') -eq $Dir) "per-user uninstall entry (HKCU) for Sela $Version at $Dir"

    $exe = Join-Path $Dir 'sela.exe'
    $reported = (& $exe --version | Out-String).Trim()
    Expect ($LASTEXITCODE -eq 0 -and $reported -eq "Sela $Version (technical preview)") "installed sela.exe --version: $reported"
    $saved = $env:SELA_FFMPEG_DIR
    Remove-Item Env:SELA_FFMPEG_DIR -ErrorAction SilentlyContinue
    try {
        $media = (& $exe --media-check | Out-String).Trim()
        $mediaExit = $LASTEXITCODE
    } finally {
        if ($null -ne $saved) { $env:SELA_FFMPEG_DIR = $saved }
    }
    $first = ($media -split "`r?`n")[0]
    Expect ($mediaExit -eq 0 -and $first.StartsWith("ffmpeg: found in the install folder $(Join-Path $Dir 'ffmpeg\bin') (version n8.1.3-9-g29e619e767")) "installed sela.exe --media-check: $first"

    $uninstaller = Join-Path $Dir 'unins000.exe'
    $uninstall = Start-Process -FilePath $uninstaller -Wait -PassThru -ArgumentList @(
        '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$(Join-Path $Work 'uninstall.log')`"")
    Expect ($uninstall.ExitCode -eq 0) "silent uninstall exits 0 (got $($uninstall.ExitCode))"
    Expect (Wait-Gone $Dir 60) "install folder removed: $Dir"
    $installed = Test-Path -LiteralPath $Dir
    Expect (Wait-Gone $AppKey 10) 'uninstall entry removed'
    Expect (-not (Test-Path -LiteralPath $StartLink) -and -not (Test-Path -LiteralPath $DesktopLink)) 'Start menu and desktop shortcuts removed'
    Expect ((Get-TreeDigest $SampleProfile) -eq $sampleBefore) "sample profile unchanged: $SampleProfile"
    Expect ((Get-TreeDigest $RealProfile) -eq $realBefore) "real profile $RealProfile unchanged (read only; $(if ($realBefore -eq '<absent>') { 'absent' } else { 'present' }))"
} finally {
    if ($installed -and (Test-Path -LiteralPath (Join-Path $Dir 'unins000.exe'))) {
        Write-Output 'installer-smoke: removing the test install after a failure'
        Start-Process -FilePath (Join-Path $Dir 'unins000.exe') -Wait -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' | Out-Null
        Wait-Gone $Dir 60 | Out-Null
    }
    if ($Keep) {
        Write-Output "installer-smoke: kept $Work"
    } elseif (Test-Path -LiteralPath $Work) {
        Remove-Item -LiteralPath $Work -Recurse -Force
    }
}
if ($script:Failures -gt 0) {
    Write-Output "installer-smoke: $($script:Failures) check(s) FAILED"
    exit 1
}
Write-Output 'installer-smoke: PASS'
exit 0
