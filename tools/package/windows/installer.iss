; Inno Setup script of the per-user installer. Built by tools/package/windows.ps1, which passes
; Version, BundleDir (the executable), OutputDir and IconFile (the installer's own icon; the
; executable carries the application's icon as a resource).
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
UninstallDisplayIcon={app}\resume-generator.exe
OutputDir={#OutputDir}
OutputBaseFilename=Resume-Generator-{#Version}-windows-setup

[InstallDelete]
; Versions up to 0.4 installed resume_generator.exe with libraries next to it and a data folder of
; its resources; an update over such an install removes them. The person's resumes and settings
; live in %APPDATA%\Resume Generator and are not touched.
Type: files; Name: "{app}\resume_generator.exe"
Type: files; Name: "{app}\*.dll"
Type: filesandordirs; Name: "{app}\data"

[Files]
Source: "{#BundleDir}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Resume Generator"; Filename: "{app}\resume-generator.exe"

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

procedure CurStepChanged(CurStep: TSetupStep);
begin
  // An older version that started this update may still be quitting and holding its files:
  // waiting up to ten seconds for its executable to go lets [InstallDelete] remove the rest.
  if (CurStep = ssInstall) and FileExists(ExpandConstant('{app}\resume_generator.exe')) then
    DelayDeleteFile(ExpandConstant('{app}\resume_generator.exe'), 40);
end;
