#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\target\release"
#endif

#define AppName "nexora-spotlight"
#define AppExe "nexora-spotlight.exe"

[Setup]
AppId={{6F1B5D0E-3C47-4C0B-9B5E-5A0F2D8E7A11}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=nexora contributors
AppPublisherURL=https://github.com/abyalax/nexora-spotlight
AppSupportURL=https://github.com/abyalax/nexora-spotlight/issues
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
LicenseFile=..\LICENSE.md
OutputDir=..\dist
OutputBaseFilename=nexora-spotlight-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
SetupIconFile=..\assets\Nexora.ico
CloseApplications=no

[Tasks]
Name: "autostart"; Description: "Launch nexora-spotlight when I sign in to Windows"; Flags: unchecked
Name: "startmenu"; Description: "Create a Start menu shortcut"

[Files]
Source: "{#SourceDir}\nexora-spotlight.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\fonts\*"; DestDir: "{app}\fonts"; Flags: ignoreversion
; The icon pack is not compiled into the exe: it goes to %APPDATA%\nexora\icons, where the app reads it.
Source: "..\assets\icons\*"; DestDir: "{userappdata}\nexora\icons"; Excludes: "*.md,*.webp"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: startmenu

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "nexora-spotlight"; ValueData: """{app}\{#AppExe}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch nexora-spotlight now"; Flags: nowait postinstall skipifsilent

[Code]
procedure StopSpotlight();
var
  rc: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM nexora-spotlight.exe', '', SW_HIDE, ewWaitUntilTerminated, rc);
  Sleep(500);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopSpotlight();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  StopSpotlight();
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    if MsgBox('Also delete your nexora-spotlight settings (%APPDATA%\nexora)?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\nexora'), True, True, True);
  end;
end;
