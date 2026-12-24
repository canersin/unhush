; Inno Setup 6/7.  ISCC /DVersion=0.1.0 /DBin=DERLEME_KLASORU /DEngine=MOTOR_KLASORU installer.iss
[Setup]
AppId={{8D2C5B14-7E60-4F0B-9B3A-5C1E2A7F4D36}
AppName=Unhush
AppVersion={#Version}
AppPublisher=Unhush
DefaultDirName={autopf}\Unhush
DisableProgramGroupPage=yes
PrivilegesRequired=admin
; WinDivert surucusu ve motor yalniz x64
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
OutputDir=.
OutputBaseFilename=unhush-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\..\desktop\assets\icon.ico
UninstallDisplayIcon={app}\unhush-app.exe
CloseApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "tr"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "{#Bin}\unhush-app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\unhush.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Bin}\unhush-service.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Engine}\*"; DestDir: "{app}\engine"; Excludes: "WinDivert64.sys"; Flags: ignoreversion recursesubdirs
; Surucu yuklu kalmis olabilir (dosya kilitli): ayni surum zaten kuruluysa dokunulmaz
Source: "{#Engine}\WinDivert64.sys"; DestDir: "{app}\engine"
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Unhush"; Filename: "{app}\unhush-app.exe"
Name: "{autodesktop}\Unhush"; Filename: "{app}\unhush-app.exe"; Tasks: desktopicon

[Registry]
Root: HKLM; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Unhush"; ValueData: """{app}\unhush-app.exe"" --login"; Flags: uninsdeletevalue
; Topluluk sitesindeki "Unhush'a ekle": baglantiyi uygulama acar, eklemeden once sorar
Root: HKLM; Subkey: "Software\Classes\unhush"; ValueType: string; ValueName: ""; ValueData: "URL:Unhush"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\Classes\unhush"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKLM; Subkey: "Software\Classes\unhush\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\unhush-app.exe"" ""%1"""

[Run]
Filename: "{app}\unhush-app.exe"; Description: "{cm:LaunchProgram,Unhush}"; Flags: nowait postinstall skipifsilent runasoriginaluser

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM unhush-app.exe"; Flags: runhidden waituntilterminated; RunOnceId: "app"
Filename: "{app}\unhush-service.exe"; Parameters: "uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "service"

[UninstallDelete]
Type: filesandordirs; Name: "{commonappdata}\unhush"

[CustomMessages]
en.ServiceFailed=The background service could not be started. A security program may be blocking it.
tr.ServiceFailed=Arka plan servisi başlatılamadı. Bir güvenlik programı engelliyor olabilir.

[Code]
// Guncellemede calisan dosyalar kilitlidir: once uygulama ve servis durdurulur.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  R: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM unhush-app.exe', '', SW_HIDE, ewWaitUntilTerminated, R);
  if Exec(ExpandConstant('{sys}\sc.exe'), 'stop unhush', '', SW_HIDE, ewWaitUntilTerminated, R) and (R = 0) then
    Sleep(4000);
  Result := '';
end;

procedure CurStepChanged(Step: TSetupStep);
var
  R: Integer;
begin
  if Step = ssPostInstall then
    if not Exec(ExpandConstant('{app}\unhush-service.exe'), 'install', '', SW_HIDE, ewWaitUntilTerminated, R) or (R <> 0) then
      SuppressibleMsgBox(CustomMessage('ServiceFailed'), mbError, MB_OK, IDOK);
end;
