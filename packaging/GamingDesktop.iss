; Setup of Gaming Desktop, for one user, without administrator rights. Built by build.ps1.
; For one user on purpose: which desktop starts is a setting of each user, and removing a program that others share would
; leave them with an empty screen. Nothing of Windows is replaced or deleted; the only Windows setting that can change is
; HKCU\...\Winlogon\Shell, and what was there is kept and put back.
;
; /MODE=launcher|startup|shell   how it starts (silent installs; without it an upgrade keeps what was chosen)
; /PIXELPERCH=yes|no            also installs Pixel Perch, for this user, and has it start at every sign-in (silent installs: no, unless
;                               said). Its official setup is inside this one: build.ps1 checks it. One that is installed keeps its version
; /DELETESETTINGS                for the uninstaller: also removes settings and artwork
#ifndef Version
  #error Run build.ps1
#endif
#ifdef Test
  ; Same script, but every key and folder outside {app} is a stand-in: tests can run beside a real installation.
  #define Name "Gaming Desktop Test"
  #define Id "{8C1B0C5E-6E0B-4C55-9B0B-6D1F0B7E57A0}"
  #define Winlogon "Software\GamingDesktopTest\Winlogon"
  #define RunKey "Software\GamingDesktopTest\Run"
  #define Kept "Software\GamingDesktopTest\Setup"
  #define Data "GamingDesktopTest"
  #define Prefix "gdtest-"
  #define Pins "{localappdata}\GamingDesktopTest\TaskBar"
  #define OutName "GamingDesktop-Setup-Test"
#else
  #define Name "Gaming Desktop"
  #define Id "{3F0B8E52-5B0D-4F7C-9A43-1D6E2C7A9B14}"
  #define Winlogon "Software\Microsoft\Windows NT\CurrentVersion\Winlogon"
  #define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
  #define Kept "Software\GamingDesktop\Setup"
  #define Data "GamingDesktop"
  #define Prefix ""
  #define Pins "{userappdata}\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
  #define OutName "GamingDesktop-Setup-x64"
#endif
#define Exe "gaming-desktop.exe"
#define PerchKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\PixelPerch"
#define Web "https://github.com/CJNG20u/GamingDesktop"

[Setup]
AppId={{#Id}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=Gaming Desktop project
AppPublisherURL={#Web}
AppSupportURL={#Web}/issues
VersionInfoVersion={#Version}
VersionInfoDescription={#Name} Setup
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#Name}
DefaultGroupName={#Name}
DisableProgramGroupPage=yes
DisableWelcomePage=no
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0.22000
LicenseFile={#Stage}\LICENSES.txt
OutputDir={#Out}
OutputBaseFilename={#OutName}
SetupIconFile=..\plugins\gaming-desktop\app.ico
WizardStyle=modern dark
WizardImageFile=wizard.png
WizardSmallImageFile=wizard-small.png
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#Name}
Compression=lzma2/ultra64
SolidCompression=yes
SetupLogging=yes
CloseApplications=no
SetupMutex={#Data}-Setup

[Tasks]
Name: desktopicon; Description: "Put a shortcut on the desktop"; Flags: unchecked

[InstallDelete]
Type: filesandordirs; Name: "{app}\previous"; Check: not KeepPrevious

[Files]
Source: "{#Stage}\*"; Excludes: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Stage}\{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
#ifndef Test
Source: "{#Perch}"; DestName: "PixelPerch-Setup.exe"; Flags: dontcopy
Source: "PixelPerch-LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
#endif

[Icons]
Name: "{group}\{#Name}"; Filename: "{app}\{#Exe}"
Name: "{group}\Restore the Windows desktop"; Filename: "{app}\restore-explorer.cmd"; IconFilename: "{win}\explorer.exe"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Registry]
; "restore-explorer" is all that has to be typed into Task Manager's "Run new task". Programs with administrator rights do not
; look here, only in PATH: WriteShortCommand
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#Prefix}restore-explorer.exe"; ValueType: string; ValueData: "{app}\restore-explorer.cmd"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#Prefix}{#Exe}"; ValueType: string; ValueData: "{app}\{#Exe}"; Flags: uninsdeletekey

[Run]
Filename: "{app}\{#Exe}"; Description: "Start {#Name} now"; Flags: nowait postinstall skipifsilent unchecked
Filename: "{app}\{#Exe}"; Flags: nowait; Check: StartAgain

[UninstallDelete]
Type: files; Name: "{localappdata}\Microsoft\WindowsApps\{#Prefix}restore-explorer.cmd"
Type: files; Name: "{app}\shell-backup.txt"
Type: filesandordirs; Name: "{app}\previous"

[Messages]
WelcomeLabel2=This installs [name/ver] for your user account. It needs no administrator rights and replaces nothing of Windows.%n%nPixel Perch, a separate program with a dock and a bar for the normal desktop, can be installed with it. That is asked on a page of its own.%n%nGaming Desktop is experimental software.

[Code]
const
  Launcher = 0; Startup = 1; Shell = 2;
var
  Modes, Perch: TInputOptionWizardPage;
  WasRunning, Saved, Done: Boolean;

function Program_: String; begin Result := ExpandConstant('{app}\{#Exe}'); end;

{ The line Windows gets, as the program itself writes and recognises it. }
function ShellLine: String;
begin
  Result := Program_;
  if Pos(' ', Result) > 0 then Result := '"' + Result + '"';
  Result := Result + ' --shell';
end;

function Points(Line: String): Boolean; begin Result := Pos(Lowercase(Program_), Lowercase(Line)) > 0; end;

function OurShell: Boolean; var S: String; begin Result := RegQueryStringValue(HKCU, '{#Winlogon}', 'Shell', S) and Points(S); end;
function OurStart: Boolean; var S: String; begin Result := RegQueryStringValue(HKCU, '{#RunKey}', 'Gaming Desktop', S) and Points(S); end;

{ ---------- what was there before ---------- }

{ Remembers a value that is not ours; one that is ours must never become "what was there before". }
procedure Keep(Key, Value, As_: String);
var S: String;
begin
  if RegQueryStringValue(HKCU, Key, Value, S) then begin
    if Points(S) then exit;
    RegWriteStringValue(HKCU, '{#Kept}', As_, S);
  end else RegDeleteValue(HKCU, '{#Kept}', As_);
end;

{ The program of a command line. }
function FirstWord(S: String): String;
var I: Integer;
begin
  S := Trim(S);
  if Copy(S, 1, 1) = '"' then begin Delete(S, 1, 1); I := Pos('"', S); end else begin
    I := Pos('.exe', Lowercase(S)); if I > 0 then I := I + 4;
  end;
  if I > 0 then S := Copy(S, 1, I - 1);
  Result := S;
end;

{ Puts the earlier value back if ours is still there. A program that is gone is not brought back: without a value Windows
  starts Explorer. }
function PutBack(Key, Value, As_: String): Boolean;
var S: String;
begin
  Result := True;
  if not RegQueryStringValue(HKCU, Key, Value, S) or not Points(S) then exit;
  if RegQueryStringValue(HKCU, '{#Kept}', As_, S) and (S <> '') and FileExists(FirstWord(S)) then
    RegWriteStringValue(HKCU, Key, Value, S)
  else
    RegDeleteValue(HKCU, Key, Value);
  Result := not (RegQueryStringValue(HKCU, Key, Value, S) and Points(S));
end;

procedure WriteBackupNote;
var S: String;
begin
  if not RegQueryStringValue(HKCU, '{#Kept}', 'Shell', S) then S := '(no value: Windows starts Explorer)';
  SaveStringToFile(ExpandConstant('{app}\shell-backup.txt'),
    'The desktop that was set for this user before Gaming Desktop (HKCU\{#Winlogon}, Shell):' + #13#10 + S + #13#10, False);
end;

{ This folder of the user is in PATH on every Windows 11. The path is written with a variable: cmd.exe reads letters beyond ASCII,
  as in many user names, in another code page. }
procedure WriteShortCommand;
var Folder, Local, Target: String;
begin
  Local := ExpandConstant('{localappdata}');
  Folder := Local + '\Microsoft\WindowsApps';
  if not DirExists(Folder) then exit;
  Target := ExpandConstant('{app}\restore-explorer.cmd');
  if Pos(Lowercase(Local + '\'), Lowercase(Target)) = 1 then Target := '%LOCALAPPDATA%' + Copy(Target, Length(Local) + 1, Length(Target));
  SaveStringToFile(Folder + '\{#Prefix}restore-explorer.cmd', '@"' + Target + '" %*' + #13#10, False);
end;

{ Windows remembers beside the entry when somebody switched it off in Task Manager: choosing it here switches it on again. }
procedure StartsAtSignIn(Value, Line: String);
begin
  RegWriteStringValue(HKCU, '{#RunKey}', Value, Line);
#ifndef Test
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run', Value);
#endif
end;

function SetMode(Mode: Integer): Boolean;
var S: String;
begin
  Result := True;
  if Mode = Shell then begin
    RegWriteStringValue(HKCU, '{#Winlogon}', 'Shell', ShellLine);
    Result := RegQueryStringValue(HKCU, '{#Winlogon}', 'Shell', S) and (S = ShellLine);
    if not Result then PutBack('{#Winlogon}', 'Shell', 'Shell');
  end else Result := PutBack('{#Winlogon}', 'Shell', 'Shell');
  if Mode = Startup then StartsAtSignIn('Gaming Desktop', '"' + Program_ + '"')
  else PutBack('{#RunKey}', 'Gaming Desktop', 'Run');
end;

{ ---------- running copies: only the ones in this folder ---------- }

function Text(V: Variant): String; begin if VarIsNull(V) then Result := '' else Result := V; end;

{ How many there are. EndThem: ends them, the one that would start the window again first. }
function Running(EndThem: Boolean): Integer;
var Wmi, All, P: Variant; I, Round: Integer;
begin
  Result := 0;
  try
    Wmi := CreateOleObject('WbemScripting.SWbemLocator');
    Wmi := Wmi.ConnectServer('.', 'root\cimv2');
    All := Wmi.ExecQuery('SELECT * FROM Win32_Process WHERE Name = "{#Exe}"');
    for Round := 1 to 2 do for I := 0 to All.Count - 1 do begin
      P := All.ItemIndex(I);
      if CompareText(Text(P.ExecutablePath), Program_) <> 0 then continue;
      if Round = 1 then Result := Result + 1;
      if EndThem and ((Round = 2) or (Pos('--shell', Text(P.CommandLine)) > 0)) then P.Terminate(0);
    end;
  except
    Log('Processes could not be listed: ' + GetExceptionMessage);
  end;
end;

{ Asks it to end, which also undoes Gaming Mode and brings the normal desktop back; ends it only when it does not listen. }
function StopIt: Boolean;
var Code, I: Integer;
begin
  Result := True;
  if Running(False) = 0 then exit;
  WasRunning := True;
  Exec(Program_, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  for I := 1 to 80 do begin if Running(False) = 0 then exit; Sleep(500); end;
  Running(True);
  Sleep(1000);
  Result := Running(False) = 0;
end;

function StartAgain: Boolean; begin Result := WasRunning and WizardSilent; end;

{ ---------- Pixel Perch ---------- }

{ The folder it is installed in, wherever that is; empty without it. }
function PerchFolder: String;
begin
  if not RegQueryStringValue(HKCU, '{#PerchKey}', 'InstallLocation', Result) or not FileExists(Result + '\pixelperch.exe') then Result := '';
end;

function WantPerch: Boolean;
var S: String;
begin
#ifdef Test
  Result := False;
#else
  S := Lowercase(ExpandConstant('{param:PIXELPERCH|}'));
  if S <> '' then Result := S = 'yes' else Result := not WizardSilent and (Perch.SelectedValueIndex = 0);
#endif
end;

{ What a new one begins with: its dock in place of the taskbar, with its own Start, Search and Alt+Tab. }
function FirstSettings: String;
begin
  Result := 'theme = "glass"' + #10 + '[general]' + #10 + 'start_with_windows = true' + #10 + 'alt_tab = "pixelperch"' + #10
    + '[taskbar]' + #10 + 'enabled = true' + #10 + 'start_opens = "pixelperch"' + #10 + 'search_opens = "pixelperch"' + #10
    + 'clock = true' + #10 + 'sound = true' + #10 + 'network = true' + #10;
end;

{ Gaming Desktop is installed already: what goes wrong here takes nothing back. }
procedure InstallPerch;
var Code: Integer; Folder, Why: String;
begin
  Folder := PerchFolder;
  if Folder = '' then begin
    WizardForm.StatusLabel.Caption := 'Installing Pixel Perch...';
    Folder := ExpandConstant('{localappdata}\Programs\PixelPerch');
    if not FileExists(Folder + '\data\config.toml') and ForceDirectories(Folder + '\data') then SaveStringToFile(Folder + '\data\config.toml', FirstSettings, False);
    ExtractTemporaryFile('PixelPerch-Setup.exe');
    if not Exec(ExpandConstant('{tmp}\PixelPerch-Setup.exe'), '--install-to "' + Folder + '"', '', SW_HIDE, ewWaitUntilTerminated, Code) then Why := SysErrorMessage(Code)
    else if Code <> 0 then Why := 'its setup ended with code ' + IntToStr(Code)
    else if PerchFolder = '' then Why := 'it is not where it should be';
    if Why = '' then RegWriteStringValue(HKCU, '{#Kept}', 'PixelPerch', '{#PerchVersion}');
  end;
  Log('Pixel Perch: ' + Folder + ' ' + Why);
  { its own setting "start with Windows" has the last word: with that off it takes this entry away again }
  if Why = '' then StartsAtSignIn('PixelPerch', '"' + Folder + '\pixelperch.exe" --startup')
  else SuppressibleMsgBox('Gaming Desktop is installed, but Pixel Perch is not: ' + Why + '.' + #13#10#13#10 + 'Run this setup again, or get it from github.com/Rover1218/PixelPerch.', mbError, MB_OK, IDOK);
end;

{ ---------- installing ---------- }

procedure InitializeWizard;
begin
  Modes := CreateInputOptionPage(wpSelectDir, 'How it starts', 'Choose how you want to use Gaming Desktop.',
    'You can change this at any time by running this setup again.', True, False);
  Modes.Add('Launcher only: I start it myself');
  Modes.Add('Start with Windows: it opens over the normal desktop after sign-in');
  Modes.Add('Desktop shell (experimental): it starts instead of the Windows desktop');
  Modes.SelectedValueIndex := Startup;
  with TNewStaticText.Create(Modes) do begin
    Parent := Modes.Surface;
    Top := ScaleY(170); Width := Modes.SurfaceWidth; Height := ScaleY(110); AutoSize := False; WordWrap := True;
    Caption := 'As the shell it is the first thing you see after signing in. "Switch to desktop" opens the normal desktop, '
      + 'which loads behind it and starts your other programs. The present setting is kept and comes back when you uninstall.' + #13#10#13#10
      + 'If the screen ever stays empty: Ctrl+Alt+Del, Task Manager, Run new task, type  {#Prefix}restore-explorer';
  end;
  Perch := CreateInputOptionPage(Modes.ID, 'The normal desktop', 'Do you want Pixel Perch as well?',
    'Pixel Perch {#PerchVersion} is a separate free program by Rover1218, for your user account.', True, False);
  Perch.Add('Gaming Desktop and Pixel Perch');
  Perch.Add('Gaming Desktop only');
  Perch.SelectedValueIndex := 0;
  with TNewStaticText.Create(Perch) do begin
    Parent := Perch.Surface;
    Top := ScaleY(110); Width := Perch.SurfaceWidth; Height := ScaleY(170); AutoSize := False; WordWrap := True;
    Caption := 'It brings a dock in place of the taskbar and a bar at the top, with its own Start, Search and Alt+Tab, and starts each time '
      + 'you sign in. In Gaming Desktop the Windows key opens Gaming Desktop''s own taskbar.' + #13#10#13#10
      + 'If it is installed already, it keeps its version and settings.' + #13#10#13#10
      + 'To remove it: Settings, Apps, Installed apps, PixelPerch, Uninstall. The normal taskbar comes back.';
  end;
end;

{ The folder is known from here on: what is chosen now is offered again. }
procedure CurPageChanged(Page: Integer);
begin
  if (Page = Modes.ID) and (Modes.Tag = 0) then begin
    Modes.Tag := 1;
    if OurShell then Modes.SelectedValueIndex := Shell else if OurStart then Modes.SelectedValueIndex := Startup;
  end;
end;

function Mode: Integer;
var S: String;
begin
  S := Lowercase(ExpandConstant('{param:MODE|}'));
  if S = 'shell' then Result := Shell
  else if S = 'startup' then Result := Startup
  else if S = 'launcher' then Result := Launcher
  else if WizardSilent then begin if OurShell then Result := Shell else if OurStart or (WantPerch and not Saved) then Result := Startup else Result := Launcher end
  else Result := Modes.SelectedValueIndex;
end;

function InitializeSetup: Boolean;
var S: String;
begin
  S := Lowercase(ExpandConstant('{param:MODE|launcher}'));
  Result := (S = 'launcher') or (S = 'startup') or (S = 'shell');
  if not Result then SuppressibleMsgBox('/MODE must be launcher, startup or shell.', mbError, MB_OK, IDOK);
  S := Lowercase(ExpandConstant('{param:PIXELPERCH|no}'));
  if (S <> 'yes') and (S <> 'no') then begin Result := False; SuppressibleMsgBox('/PIXELPERCH must be yes or no.', mbError, MB_OK, IDOK); end;
end;

function UpdateReadyMemo(Space, NewLine, User, Dir, Type_, Components, Group, Tasks: String): String;
begin
  Result := Dir + NewLine + NewLine + 'How it starts:' + NewLine + Space + Modes.CheckListBox.ItemCaption[Mode];
  if WantPerch then begin
    Result := Result + NewLine + NewLine + 'Pixel Perch:' + NewLine + Space;
    if PerchFolder <> '' then Result := Result + 'stays as it is and starts when you sign in' else Result := Result + 'version {#PerchVersion}, starts when you sign in';
  end;
  if Tasks <> '' then Result := Result + NewLine + NewLine + Tasks;
end;

function KeepPrevious: Boolean; begin Result := Saved; end;

{ Setup takes back new files when it fails, but not files it wrote over: those are kept here until all is well. }
function Same(A, B: String): Boolean;
begin
  Result := False;
  try Result := FileExists(B) and (GetSHA256OfFile(A) = GetSHA256OfFile(B)); except end;
end;

function CopyAll(From, To_: String): Boolean;
var F: TFindRec;
begin
  Result := ForceDirectories(To_);
  if Result and FindFirst(From + '\*', F) then try
    repeat
      if F.Attributes and FILE_ATTRIBUTE_DIRECTORY = 0 then Result := (Same(From + '\' + F.Name, To_ + '\' + F.Name) or CopyFile(From + '\' + F.Name, To_ + '\' + F.Name, False)) and Result;
    until not FindNext(F);
  finally FindClose(F); end;
end;

{ Lists the games and ends: a program that cannot do that here must not become anybody's desktop. Tried from a temporary folder,
  before anything is changed: Setup goes on when a check during the installation fails. }
function ItRuns: Boolean;
var Code: Integer;
begin
  ExtractTemporaryFile('{#Exe}');
  Result := Exec(ExpandConstant('{tmp}\{#Exe}'), '--scan', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
#ifdef Test
  if ExpandConstant('{param:FAIL|}') <> '' then Result := False;
#endif
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not ItRuns then begin Result := 'Gaming Desktop does not run on this PC. Nothing was changed.'; exit; end;
  if not StopIt then begin Result := 'Gaming Desktop is still running. Close it with Alt+F4 and try again.'; exit; end;
  if FileExists(Program_) then begin
    DelTree(ExpandConstant('{app}\previous'), True, True, True);
    Saved := CopyAll(ExpandConstant('{app}'), ExpandConstant('{app}\previous'));
    if not Saved then Result := 'The installed version could not be saved, so nothing was changed.';
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssPostInstall then exit;
  Keep('{#Winlogon}', 'Shell', 'Shell');
  Keep('{#RunKey}', 'Gaming Desktop', 'Run');
  WriteBackupNote;
  WriteShortCommand;
  if not SetMode(Mode) then
    SuppressibleMsgBox('Windows did not accept the change of the desktop. Gaming Desktop is installed as a launcher.', mbError, MB_OK, IDOK);
  Done := True;
  DelTree(ExpandConstant('{app}\previous'), True, True, True);
  if WantPerch then InstallPerch;
end;

procedure DeinitializeSetup;
var Old: String; Code: Integer;
begin
  if Done or not Saved then exit;
  Old := ExpandConstant('{app}\previous');
  if CopyAll(Old, ExpandConstant('{app}')) then DelTree(Old, True, True, True);
  if WasRunning then Exec(Program_, '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

{ ---------- uninstalling ---------- }

procedure CurUninstallStepChanged(Step: TUninstallStep);
var Code, I: Integer; Folder, S: String; Wipe: Boolean;
begin
  { it has a window of its own for that, which also asks about its settings }
  if (Step = usPostUninstall) and not UninstallSilent and RegQueryStringValue(HKCU, '{#Kept}', 'PixelPerch', S) and (PerchFolder <> '') then
    if MsgBox('Pixel Perch was installed together with Gaming Desktop. Remove it too?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      Exec(PerchFolder + '\pixelperch.exe', '--uninstall', '', SW_SHOWNORMAL, ewNoWait, Code);
  if Step = usUninstall then begin
    { first of all: from here on Windows starts a desktop that exists }
    if not PutBack('{#Winlogon}', 'Shell', 'Shell') then begin
      SuppressibleMsgBox('The Windows desktop could not be set back, so Gaming Desktop stays installed. Run "Restore the Windows desktop" from the Start menu and try again.', mbError, MB_OK, IDOK);
      Abort;
    end;
    PutBack('{#RunKey}', 'Gaming Desktop', 'Run');
    if not StopIt then begin
      SuppressibleMsgBox('Gaming Desktop is still running. Close it and try again.', mbError, MB_OK, IDOK);
      Abort;
    end;
    if WasRunning then begin
      for I := 1 to 20 do begin if FindWindowByClassName('Progman') <> 0 then break; Sleep(500); end;
      if FindWindowByClassName('Progman') = 0 then Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, Code);
    end;
  end;
  if Step = usPostUninstall then begin
    RegDeleteKeyIncludingSubkeys(HKCU, '{#Kept}');
    RegDeleteKeyIfEmpty(HKCU, 'Software\{#Data}');
    Folder := ExpandConstant('{localappdata}\{#Data}');
    Wipe := Pos('/DELETESETTINGS', Uppercase(GetCmdTail)) > 0;
    if not Wipe and not UninstallSilent and DirExists(Folder + '\gaming') then
      Wipe := MsgBox('Also delete your settings, favorites and downloaded artwork?' + #13#10#13#10 + 'Other copies of Gaming Desktop on this account use them too.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
    if Wipe then begin
      DelTree(Folder + '\gaming', True, True, True);
      DeleteFile(Folder + '\gaming-desktop-crash.log');
      RemoveDir(Folder);
    end;
  end;
end;
