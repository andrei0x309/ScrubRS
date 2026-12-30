[Setup]
AppId={{8E4A7D21-9C3B-4F12-B8A1-5D6E2C9F0A11}
AppName=ScrubRS
AppVersion=0.5.1
AppPublisher=andrei0x309
AppPublisherURL=https://github.com/andrei0x309/ScrubRS
AppSupportURL=https://github.com/andrei0x309/ScrubRS/issues
AppUpdatesURL=https://github.com/andrei0x309/ScrubRS/releases
DefaultDirName={autopf}\ScrubRS
DefaultGroupName=ScrubRS
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\ScrubRS.exe
OutputDir=target\installer
OutputBaseFilename=ScrubRS-Setup
Compression=zip
SolidCompression=no
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=force

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional options:"
Name: "contextmenu"; Description: "Add 'Scrub with ScrubRS' to Windows Explorer right-click menu"; GroupDescription: "Additional options:"
Name: "addtopath"; Description: "Add ScrubRS to user &PATH (run from any terminal)"; GroupDescription: "Additional options:"

[Files]
Source: "target\release\ScrubRS.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\ScrubRS"; Filename: "{app}\ScrubRS.exe"
Name: "{autodesktop}\ScrubRS"; Filename: "{app}\ScrubRS.exe"; Tasks: desktopicon

[Registry]
; Optional install-time context menu registration matching src/registry.rs
Root: HKCU; Subkey: "Software\Classes\*\shell\ScrubRS"; ValueType: string; ValueName: ""; ValueData: "Scrub with ScrubRS"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\*\shell\ScrubRS"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\ScrubRS.exe"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\*\shell\ScrubRS\command"; ValueType: string; ValueName: ""; ValueData: """{app}\ScrubRS.exe"" ""%1"""; Tasks: contextmenu

Root: HKCU; Subkey: "Software\Classes\Directory\shell\ScrubRS"; ValueType: string; ValueName: ""; ValueData: "Scrub with ScrubRS"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\ScrubRS"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\ScrubRS.exe"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\ScrubRS\command"; ValueType: string; ValueName: ""; ValueData: """{app}\ScrubRS.exe"" ""%1"""; Tasks: contextmenu

Root: HKCU; Subkey: "Software\Classes\*\shell\ScrubRS"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Player"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\ScrubRS"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Player"; Tasks: contextmenu

; Refresh MultiSelectModel on upgrade if the user previously enabled the context menu inside the app
Root: HKCU; Subkey: "Software\Classes\*\shell\ScrubRS"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Player"; Check: ContextMenuExists
Root: HKCU; Subkey: "Software\Classes\Directory\shell\ScrubRS"; ValueType: string; ValueName: "MultiSelectModel"; ValueData: "Player"; Check: DirContextMenuExists

; Always remove these keys on uninstall even if enabled later in the app
Root: HKCU; Subkey: "Software\Classes\*\shell\ScrubRS"; Flags: uninsdeletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\Directory\shell\ScrubRS"; Flags: uninsdeletekey dontcreatekey

; Recycle Bin context menu registration
Root: HKCU; Subkey: "Software\Classes\CLSID\{{645FF040-5081-101B-9F08-00AA002F954E}}\shell\ScrubRS"; ValueType: string; ValueName: ""; ValueData: "Scrub Recycle Bin with ScrubRS"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{{645FF040-5081-101B-9F08-00AA002F954E}}\shell\ScrubRS"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\ScrubRS.exe"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\CLSID\{{645FF040-5081-101B-9F08-00AA002F954E}}\shell\ScrubRS\command"; ValueType: string; ValueName: ""; ValueData: """{app}\ScrubRS.exe"" --recycle-bin"; Tasks: contextmenu

; Remove on uninstall
Root: HKCU; Subkey: "Software\Classes\CLSID\{{645FF040-5081-101B-9F08-00AA002F954E}}\shell\ScrubRS"; Flags: uninsdeletekey dontcreatekey
  
[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\ScrubRS"

[Run]
Filename: "{app}\ScrubRS.exe"; Description: "Launch ScrubRS"; Flags: nowait postinstall skipifsilent

[Code]
const
  EnvironmentKey = 'Environment';
  WM_SETTINGCHANGE = $001A;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM ScrubRS.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(150);
  Result := '';
end;

function ContextMenuExists: Boolean;
begin
  Result := RegKeyExists(HKEY_CURRENT_USER, 'Software\Classes\*\shell\ScrubRS');
end;

function DirContextMenuExists: Boolean;
begin
  Result := RegKeyExists(HKEY_CURRENT_USER, 'Software\Classes\Directory\shell\ScrubRS');
end;

function SendNotifyMessageW(hWnd: HWND; Msg: Cardinal; wParam: LongInt; lParam: string): BOOL;
  external 'SendNotifyMessageW@user32.dll stdcall';

procedure NotifyEnvironmentChange;
begin
  SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, 'Environment');
end;

procedure EnvAddPath(PathToAdd: string);
var
  Paths: string;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    Paths := '';

  if Pos(';' + Uppercase(PathToAdd) + ';', ';' + Uppercase(Paths) + ';') > 0 then
    Exit;

  if (Length(Paths) > 0) and (Paths[Length(Paths)] <> ';') then
    Paths := Paths + ';';

  Paths := Paths + PathToAdd;
  if RegWriteExpandStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    NotifyEnvironmentChange;
end;

procedure EnvRemovePath(PathToRemove: string);
var
  Paths: string;
  P: Integer;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    Exit;

  P := Pos(';' + Uppercase(PathToRemove) + ';', ';' + Uppercase(Paths) + ';');
  if P = 0 then
    Exit;

  Delete(Paths, P, Length(PathToRemove) + 1);
  if (Length(Paths) > 0) and (Paths[Length(Paths)] = ';') then
    Delete(Paths, Length(Paths), 1);

  if RegWriteExpandStringValue(HKEY_CURRENT_USER, EnvironmentKey, 'Path', Paths) then
    NotifyEnvironmentChange;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    EnvAddPath(ExpandConstant('{app}'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    EnvRemovePath(ExpandConstant('{app}'));
end;

