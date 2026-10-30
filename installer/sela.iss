; Sela per-user Windows installer (M1-16). Built by scripts/build-installer.ps1,
; which stages the files, checks them and passes the defines below; see
; docs/install.md. Unsigned: signing is an open M5-07 item.
;
; Never add [UninstallDelete] or [InstallDelete] entries: the uninstaller
; removes only the files this script installed, so profiles, libraries,
; schedules and anything else the operator saved stay (checked by
; scripts/check_installer_files.py).

#ifndef AppVersion
  #error Define AppVersion (from Cargo.toml); run scripts\build-installer.ps1
#endif
#ifndef AppNumericVersion
  #error Define AppNumericVersion (four numbers); run scripts\build-installer.ps1
#endif
#ifndef StageDir
  #error Define StageDir; run scripts\build-installer.ps1
#endif
#ifndef OutputDir
  #error Define OutputDir; run scripts\build-installer.ps1
#endif

[Setup]
; The AppId identifies Sela for upgrades and uninstall; never change it.
AppId={{8041F498-AE53-44B6-848D-5E27E9DD365A}
AppName=Sela
AppVersion={#AppVersion}
AppVerName=Sela {#AppVersion} (technical preview)
AppPublisher=Sela contributors
AppPublisherURL=https://github.com/thomasbudiarjo/sela
AppCopyright=Copyright (C) 2026 Sela contributors
VersionInfoVersion={#AppNumericVersion}
VersionInfoProductVersion={#AppNumericVersion}
VersionInfoDescription=Sela setup
; Per-user install: no administrator rights, files under
; %LOCALAPPDATA%\Programs\Sela, uninstall entry under HKCU.
PrivilegesRequired=lowest
DefaultDirName={userpf}\Sela
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile={#StageDir}\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=Sela-{#AppVersion}-win64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=Sela {#AppVersion}
UninstallDisplayIcon={app}\sela.exe
SetupLogging=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Sela"; Filename: "{app}\sela.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Sela"; Filename: "{app}\sela.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\sela.exe"; Description: "{cm:LaunchProgram,Sela}"; Flags: nowait postinstall skipifsilent
