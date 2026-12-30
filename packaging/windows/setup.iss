; The setup for Windows. scripts/package-windows.sh calls the compiler of Inno Setup with this file and these values:
;   Version   such as 0.1.0
;   Programs  the folder with everything that gets installed
;   Out       the folder for the finished setup
; It installs for one person and never asks for the rights of an administrator.

[Setup]
AppId=openctrl
AppName=openctrl
AppVersion={#Version}
AppVerName=openctrl
AppPublisher=openctrl
AppPublisherURL=https://github.com/marketcalls/openctrl
VersionInfoVersion={#Version}
VersionInfoDescription=openctrl Setup
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
; Updates from inside the app work only in this folder, and removing openctrl empties it. So nobody can choose another one.
DefaultDirName={localappdata}\Programs\openctrl
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
; Shows that openctrl is running, and closes it when the person agrees.
CloseApplications=force
RestartApplications=no
SetupIconFile=..\..\assets\logo\openctrl.ico
UninstallDisplayIcon={app}\openctrl.exe
UninstallDisplayName=openctrl
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Out}
OutputBaseFilename=openctrl-{#Version}-windows-x64-setup

[Files]
; An older version may be put over a newer one: that is how a person leaves a bad one.
Source: "{#Programs}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{userprograms}\openctrl"; Filename: "{app}\openctrl.exe"

[InstallDelete]
; What an update from inside the app left behind.
Type: filesandordirs; Name: "{app}\.update*"
; What another version brought along to understand speech. The files may have other names now, and they are large.
Type: filesandordirs; Name: "{app}\speech"

[Registry]
; openctrl writes this itself when it should start with Windows.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "openctrl"; \
  Flags: dontcreatekey uninsdeletevalue
; Windows writes this when the person switches that off or on in the settings of Windows. If it stayed, openctrl would still not
; start with Windows after it was removed and installed again.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueType: none; \
  ValueName: "openctrl"; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\openctrl.exe"; Description: "Open openctrl"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Updates from inside the app may have added files that this setup does not know.
Type: filesandordirs; Name: "{app}"
; Speech models. They are large, can be loaded again, and hold nothing of the person. What a person made is in another folder.
Type: filesandordirs; Name: "{localappdata}\openctrl"

[Messages]
FinishedLabel=openctrl is installed. Its icon is next to the clock, and it is in the Start menu.
ConfirmUninstall=Remove openctrl from this computer?

[Code]
var
  RemoveSettings: Boolean;

{ Says whether there was one to end. }
function EndProgram(Name: String): Boolean;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM ' + Name, '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := Code = 0;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Attempt: Integer;
begin
  { The folder is emptied when openctrl is removed, so it must never be another one. }
  if CompareText(ExpandConstant('{app}'), ExpandConstant('{localappdata}\Programs\openctrl')) <> 0 then begin
    Result := 'openctrl can only be installed in its usual folder.';
    Exit;
  end;
  { CloseApplications asks a program in a terminal to end by pressing Ctrl + C there, and that could reach the coding
    agent, too. So the helper ends here, before Setup looks for programs that run. }
  for Attempt := 1 to 100 do begin
    if not EndProgram('openctrl-agent.exe') then
      Break;
    Sleep(50);
  end;
end;

function InitializeUninstall(): Boolean;
begin
  RemoveSettings := Pos('/REMOVESETTINGS', Uppercase(GetCmdTail())) > 0;
  Result := True;
end;

{ Asked after the person said yes to removing openctrl. }
procedure AskAboutSettings();
var
  Form: TSetupForm;
  Words: TNewStaticText;
  Tick: TNewCheckBox;
  Go: TNewButton;
begin
  Form := CreateCustomForm(ScaleX(400), ScaleY(166), False, True);
  try
    Form.Caption := 'Remove openctrl';
    Words := TNewStaticText.Create(Form);
    Words.Parent := Form;
    Words.SetBounds(ScaleX(16), ScaleY(16), ScaleX(368), ScaleY(56));
    Words.AutoSize := False;
    Words.WordWrap := True;
    Words.Caption := 'Your settings, saved tasks and API keys stay on this computer, in case you install openctrl again. ' +
      'Speech models are deleted.';
    Tick := TNewCheckBox.Create(Form);
    Tick.Parent := Form;
    Tick.SetBounds(ScaleX(16), ScaleY(80), ScaleX(368), ScaleY(20));
    Tick.Caption := 'Delete them, too';
    Go := TNewButton.Create(Form);
    Go.Parent := Form;
    Go.SetBounds(ScaleX(288), ScaleY(124), ScaleX(96), ScaleY(26));
    Go.Caption := 'Continue';
    Go.ModalResult := mrOk;
    Go.Default := True;
    Form.ActiveControl := Go;
    RemoveSettings := (Form.ShowModal() = mrOk) and Tick.Checked;
  finally
    Form.Free();
  end;
end;

{ A program that runs cannot be deleted. It is gone as soon as its file can be. }
procedure RemoveProgram(Name: String);
var
  Attempt: Integer;
begin
  EndProgram(Name);
  for Attempt := 1 to 100 do begin
    if DeleteFile(ExpandConstant('{app}\') + Name) or not FileExists(ExpandConstant('{app}\') + Name) then
      Break;
    Sleep(50);
  end;
end;

{ The key store of Windows gives the address of a list with the addresses of its entries. An address has 4 bytes, because the
  program that removes openctrl is one with 32 bits. So these are the libraries for such programs, out of the folder of Windows
  and no other. }
function CredEnumerate(Names: String; Flags: Cardinal; var Count, List: Cardinal): BOOL;
  external 'CredEnumerateW@{syswow64}\advapi32.dll stdcall uninstallonly';
function CredDelete(Name, Kind, Flags: Cardinal): BOOL;
  external 'CredDeleteW@{syswow64}\advapi32.dll stdcall uninstallonly';
procedure CredFree(List: Cardinal);
  external 'CredFree@{syswow64}\advapi32.dll stdcall uninstallonly';
procedure ReadAddress(var Value: Cardinal; Address, Size: Cardinal);
  external 'RtlMoveMemory@{syswow64}\kernel32.dll stdcall uninstallonly';

{ Ours are called "openctrl", a space, and whose key it is. }
procedure ForgetKeys();
var
  Count, List, Entry, Name: Cardinal;
  Index: Integer;
begin
  if not CredEnumerate('openctrl *', 0, Count, List) then
    Exit;
  for Index := 0 to Count - 1 do begin
    ReadAddress(Entry, List + 4 * Index, 4);
    { Before its name are two numbers. The second one is its kind, and 1 stands for a key of an app. }
    ReadAddress(Name, Entry + 8, 4);
    CredDelete(Name, 1, 0);
  end;
  CredFree(List);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then begin
    if not UninstallSilent() then
      AskAboutSettings();
    RemoveProgram('openctrl.exe');
    RemoveProgram('openctrl-agent.exe');
  end;
  if (Step = usPostUninstall) and RemoveSettings then begin
    DelTree(ExpandConstant('{userappdata}\openctrl'), True, True, True);
    ForgetKeys();
  end;
end;
