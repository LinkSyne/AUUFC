#define Binary "..\target\release\auufc.exe"
#if FileSize(Binary) < 1000000
#error Invalid AUUFC executable
#endif

[Setup]
AppId=AUUFC
AppName=AUUFC
AppVersion=1.0.0
AppVerName=AUUFC BETA v1.0.0
UninstallDisplayName=AUUFC BETA v1.0.0
VersionInfoVersion=1.0.0.0
VersionInfoProductName=AUUFC BETA v1.0.0
VersionInfoDescription=AUUFC BETA v1.0.0 Setup
AppPublisher=linksyne
AppPublisherURL=https://github.com/linksyne/auufc
DefaultDirName={localappdata}\Programs\AUUFC
DefaultGroupName=AUUFC
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=AUUFC-Setup-x64
SetupIconFile=..\assets\auufc.ico
UninstallDisplayIcon={app}\AUUFC.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=no
RestartApplications=no

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "watch"; Description: "Открывать AUUFC при запуске Codex"; GroupDescription: "Автозапуск"
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Ярлыки"; Flags: unchecked

[Files]
Source: "{#Binary}"; DestDir: "{app}"; DestName: "AUUFC.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\AUUFC"; Filename: "{app}\AUUFC.exe"
Name: "{autodesktop}\AUUFC"; Filename: "{app}\AUUFC.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AUUFC"; ValueData: """{app}\AUUFC.exe"" --watch"; Flags: uninsdeletevalue; Tasks: watch
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "AUUFC"; Flags: deletevalue; Tasks: not watch

[Run]
Filename: "{app}\AUUFC.exe"; Parameters: "--watch"; Flags: nowait runhidden; Tasks: watch
Filename: "{app}\AUUFC.exe"; Description: "Открыть AUUFC"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "{app}\AUUFC.exe"; Parameters: "--stop"; Flags: runhidden waituntilterminated skipifdoesntexist; RunOnceId: "StopAUUFC"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Status: Integer;
  ExePath: String;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\AUUFC.exe')) then
  begin
    ExtractTemporaryFile('AUUFC.exe');
    ExePath := ExpandConstant('{tmp}\AUUFC.exe');
    Exec(ExePath, '--stop', '', SW_HIDE, ewWaitUntilTerminated, Status);
  end;
end;
