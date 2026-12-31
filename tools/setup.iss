; LaneKit-Setup.exe, for one user and without admin rights. Built by tools/release.ps1:
;   ISCC /DVersion=0.8.1 /DStage=<folder with the program> /DOut=<folder> setup.iss
#define Run "Software\Microsoft\Windows\CurrentVersion\Run"
[Setup]
AppId={{6E0D1B5C-3B0A-4C57-9E43-1F4B7A2C8D90}
AppName=LaneKit
AppVersion={#Version}
AppVerName=LaneKit {#Version}
AppPublisher=LaneKit contributors
AppPublisherURL=https://github.com/drexjgobgt/lanekit
AppSupportURL=https://github.com/drexjgobgt/lanekit/issues
AppUpdatesURL=https://github.com/drexjgobgt/lanekit/releases/latest
VersionInfoVersion={#Version}
DefaultDirName={autopf}\LaneKit
DefaultGroupName=LaneKit
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputDir={#Out}
OutputBaseFilename=LaneKit-Setup
SetupIconFile=..\app\assets\lanekit.ico
UninstallDisplayIcon={app}\lanekit.exe
UninstallDisplayName=LaneKit
WizardStyle=modern dynamic
WizardSmallImageFile=..\docs\logo.png
WizardImageFile=setup-side.png
Compression=lzma2/ultra64
SolidCompression=yes
CloseApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "startup"; Description: "Start LaneKit when I sign in"
Name: "desktopicon"; Description: "Put a shortcut on the desktop"; Flags: unchecked

[InstallDelete]
Type: filesandordirs; Name: "{app}\wallpapers"

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\LaneKit"; Filename: "{app}\lanekit.exe"
Name: "{autodesktop}\LaneKit"; Filename: "{app}\lanekit.exe"; Tasks: desktopicon

[UninstallDelete]
Type: files; Name: "{app}\setup.sha256"

[Registry]
; the same value as "Start at sign-in" in LaneKit's own Settings
Root: HKCU; Subkey: "{#Run}"; ValueType: string; ValueName: "LaneKit"; ValueData: """{app}\lanekit.exe"""; Tasks: startup

[Run]
Filename: "{app}\lanekit.exe"; Description: "Start LaneKit now"; Flags: nowait postinstall skipifsilent

[Code]
// Ask a running LaneKit to quit, so that it puts the taskbar back itself.
function QuitLaneKit(Exe: String): Boolean;
var
  R, I: Integer;
begin
  for I := 1 to 60 do begin
    if not CheckForMutexes('LaneKitShell') then break;
    if I = 1 then Exec(Exe, '--cmd quit', '', SW_HIDE, ewWaitUntilTerminated, R);
    Sleep(100);
  end;
  Result := not CheckForMutexes('LaneKitShell');
  if not Result then exit;
  // a living wallpaper goes over into the still one first; it is the same file
  for I := 1 to 40 do begin
    if FindWindowByClassName('LaneKitLive') = 0 then break;
    Sleep(100);
  end;
  Sleep(400); // the guardian leaves a moment later
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if CheckForMutexes('LaneKitShell') then begin
    ExtractTemporaryFile('lanekit.exe');
    if not QuitLaneKit(ExpandConstant('{tmp}\lanekit.exe')) then
      Result := 'LaneKit is still running. Quit it with the power button in its Settings, then try again.';
  end;
end;

// LaneKit compares this with GitHub, so that it also finds a release rebuilt under the same number.
procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then
    SaveStringToFile(ExpandConstant('{app}\setup.sha256'), GetSHA256OfFile(ExpandConstant('{srcexe}')), False);
end;

function InitializeUninstall(): Boolean;
begin
  Result := QuitLaneKit(ExpandConstant('{app}\lanekit.exe'));
  if not Result then
    SuppressibleMsgBox('LaneKit is still running. Quit it in its Settings, then try again.', mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  V: String;
begin
  if Step <> usPostUninstall then exit;
  // only the entry of this copy
  if RegQueryStringValue(HKCU, '{#Run}', 'LaneKit', V) and (Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(V)) > 0) then
    RegDeleteValue(HKCU, '{#Run}', 'LaneKit');
  if DirExists(ExpandConstant('{userappdata}\LaneKit')) then
    if SuppressibleMsgBox('Delete your LaneKit settings as well?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
      DelTree(ExpandConstant('{userappdata}\LaneKit'), True, True, True);
end;
