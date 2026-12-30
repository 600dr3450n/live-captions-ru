; Inno Setup script for Live Captions RU 2.x (Rust + TinyASR).
; Сначала собирается приложение (cargo build --release) и раскладывается в ..\dist\LiveCaptionsRU,
; затем компилируется этот файл (iscc installer\LiveCaptionsRU.iss).

#define AppName "Live Captions RU"
#define AppVersion "2.0.0-alpha.1"
; VersionInfoVersion требует только цифры, поэтому отдельно
#define AppVersionNumber "2.0.0.0"
#define AppExe "LiveCaptionsRU.exe"

[Setup]
; Тот же AppId, что у 1.0.x: обновление ложится поверх и сохраняет настройки.
AppId={{8E24B0F5-3C41-4F0E-9A57-6C2D5B7E91A4}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=600D R3450N
AppPublisherURL=https://github.com/600dr3450n
DefaultDirName={autopf}\LiveCaptionsRU
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableWelcomePage=no
MinVersion=10.0.17763
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\dist-installer
OutputBaseFilename=LiveCaptionsRU-{#AppVersion}-setup
VersionInfoVersion={#AppVersionNumber}
Compression=lzma2/max
SolidCompression=yes
SetupIconFile=..\assets\icon.ico
WizardImageFile=assets\wizard.png
WizardSmallImageFile=assets\wizard-small.png
WizardStyle=classic
UninstallDisplayIcon={app}\{#AppExe}
LicenseFile=LICENSE

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Дополнительно:"
Name: "autostart"; Description: "Запускать при входе в систему"; GroupDescription: "Дополнительно:"

[InstallDelete]
; Хвосты Python-версии 1.0.x: старый _internal, *.py, *.pyc и кэши.
Type: filesandordirs; Name: "{app}\_internal"
Type: filesandordirs; Name: "{app}\__pycache__"
Type: files; Name: "{app}\*.py"
Type: files; Name: "{app}\*.pyc"
Type: filesandordirs; Name: "{app}\models"

[Files]
Source: "..\dist\LiveCaptionsRU\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#AppName}"; ValueData: """{app}\{#AppExe}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#AppExe}"; Description: "Запустить {#AppName}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
; Настройки переживают удаление, журнал — нет.
Type: files; Name: "{localappdata}\LiveCaptionsRU\app.log"
Type: files; Name: "{localappdata}\LiveCaptionsRU\app.log.*"
