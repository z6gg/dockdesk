; the setup, made by .github/workflows/build.yml: ISCC /DAppVer=1.0.0 installer.iss
#ifndef AppVer
  #define AppVer "0.0.0"
#endif

[Setup]
; update.rs knows this one too
AppId={{7C0E5B0A-3E0B-4B57-9C55-D0C4DE5C0001}
AppName=DockDesk
AppVersion={#AppVer}
AppVerName=DockDesk {#AppVer}
AppPublisher=z6
AppPublisherURL=https://github.com/z6gg/dockdesk
AppSupportURL=https://github.com/z6gg/dockdesk/issues
AppUpdatesURL=https://github.com/z6gg/dockdesk/releases
VersionInfoVersion={#AppVer}
DefaultDirName={localappdata}\Programs\DockDesk
DisableProgramGroupPage=yes
DisableDirPage=auto
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
OutputDir=out
OutputBaseFilename=DockDesk-Setup
SetupIconFile=res\dockdesk.ico
UninstallDisplayIcon={app}\DockDesk.exe
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no
#if Ver >= 0x06060000
WizardStyle=modern dynamic
#else
WizardStyle=modern
#endif

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "out\DockDesk.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\DockDesk"; Filename: "{app}\DockDesk.exe"
Name: "{autodesktop}\DockDesk"; Filename: "{app}\DockDesk.exe"; Tasks: desktopicon

[Registry]
; DockDesk writes it itself, from its settings
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "DockDesk"; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\DockDesk.exe"; Description: "{cm:LaunchProgram,DockDesk}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\DockDesk.exe"; Flags: nowait; Check: WizardSilent

[UninstallDelete]
Type: files; Name: "{app}\DockDesk.old"
Type: files; Name: "{app}\DockDesk.new"

[Code]
// quitting takes a moment: it puts the icons back on the desktop first
function Leave(Exe: String): Boolean;
var
  Code, I: Integer;
begin
  Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  for I := 1 to 100 do
  begin
    if not CheckForMutexes('Local\DockDeskOne') then
      Break;
    Sleep(100);
  end;
  Result := not CheckForMutexes('Local\DockDeskOne');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if CheckForMutexes('Local\DockDeskOne') then
  begin
    ExtractTemporaryFile('DockDesk.exe');
    if not Leave(ExpandConstant('{tmp}\DockDesk.exe')) then
      Result := 'DockDesk is still running. Quit it from its icon beside the clock, then try again.';
  end;
end;

function InitializeUninstall(): Boolean;
begin
  Leave(ExpandConstant('{app}\DockDesk.exe'));
  Result := True;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if (Step = usPostUninstall) and not UninstallSilent then
    if MsgBox('Delete your settings too?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(ExpandConstant('{userappdata}\DockDesk'), True, True, True);
end;
