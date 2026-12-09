; Inno Setup script of the per-user installer. Built by tools/package/windows.ps1, which passes
; Version, BundleDir (the executable and its icon), OutputDir and IconFile.
;
; The installer needs no administrator rights: it installs into the user's programs folder
; (%LOCALAPPDATA%\Programs), adds a Start menu entry and an uninstaller. The application updates
; itself by running it with /VERYSILENT /CLOSEAPPLICATIONS /RELAUNCH=1.

#ifndef Version
  #error Version is not defined
#endif

[Setup]
AppId={{6F2C1A64-3D59-4B8E-9C5A-2E7B8D41F0A3}
AppName=Resume Generator
AppVersion={#Version}
AppPublisher=Resume Generator
DefaultDirName={autopf}\Resume Generator
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
RestartApplications=no
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\app_icon.ico
OutputDir={#OutputDir}
OutputBaseFilename=Resume-Generator-{#Version}-windows-setup

[Files]
Source: "{#BundleDir}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Resume Generator"; Filename: "{app}\resume-generator.exe"; IconFilename: "{app}\app_icon.ico"

[Run]
; After an interactive install the person chooses to start the application.
Filename: "{app}\resume-generator.exe"; Description: "Start Resume Generator"; Flags: nowait postinstall skipifsilent
; After an update the application started it with /RELAUNCH=1 and expects to come back.
Filename: "{app}\resume-generator.exe"; Flags: nowait; Check: ShouldRelaunch

[Code]
function ShouldRelaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;
