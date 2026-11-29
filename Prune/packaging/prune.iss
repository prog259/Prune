; Prune installer. Per-user, no elevation, no network access.

#define AppName "Prune"
#define AppVersion "1.0.0"
#define AppPublisher "Prune contributors"
#define AppExe "app.exe"

[Setup]
AppId={{8E3B1F24-6C4A-4B7E-9D2A-5F0C7A1B9E31}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppCopyright=Copyright (c) 2026 Buggo404 and Prune contributors
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DefaultDirName={localappdata}\Programs\{#AppName}
DisableDirPage=no
DisableProgramGroupPage=yes
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\release\windows-x64
OutputBaseFilename=setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=prune.ico
LicenseFile=..\LICENSE
MinVersion=10.0.17763
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "..\release\windows-x64\app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; Comment: "Uninstall cleanly. Leave nothing behind."
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon; Comment: "Uninstall cleanly. Leave nothing behind."

[Run]
Filename: "{app}\{#AppExe}"; Description: "Open {#AppName}"; Flags: nowait postinstall skipifsilent
