; Установщик Rux для Windows. Сборка:
;   ISCC.exe /DSource=C:\путь\rux-browser.exe /O"папка" installer\rux.iss
; Ставится для одного пользователя, без прав администратора: профиль RuxData лежит рядом
; с программой, и обновление из браузера заменяет файл в той же папке.
#ifndef Source
  #define Source "..\target\release\rux-browser.exe"
#endif
#define Version GetStringFileInfo(Source, "ProductVersion")

[Setup]
AppId={{6B0B8C0E-6C5E-4B57-9D1D-5B5B0B6E52A7}
AppName=Rux Browser
AppVersion={#Version}
AppVerName=Rux Browser {#Version}
AppPublisher=Rux
AppPublisherURL=https://github.com/Daniil-Simonov/rux-browser
VersionInfoVersion={#GetVersionNumbersString(Source)}
DefaultDirName={localappdata}\Programs\Rux
DisableDirPage=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0.17763
OutputBaseFilename=Rux-Setup
SetupIconFile=rux.ico
WizardImageFile=side.png
WizardSmallImageFile=sign.png
UninstallDisplayIcon={app}\rux-browser.exe
UninstallDisplayName=Rux Browser
ShowLanguageDialog=no
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
; Папка с прежним Rux подходит: вкладки и закладки в ней сохранятся.
DirExistsWarning=no

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
ru.Shortcuts=Ярлыки:
en.Shortcuts=Shortcuts:
ru.Desktop=Добавить ярлык на рабочий стол
en.Desktop=Add a shortcut to the desktop
ru.Start=Добавить в меню «Пуск»
en.Start=Add to the Start menu
ru.Launch=Запустить Rux сейчас
en.Launch=Start Rux now
ru.Closed=В эту папку нельзя записывать без прав администратора:%n%1%n%nВыберите другую, например предложенную установщиком.
en.Closed=This folder cannot be written without administrator rights:%n%1%n%nChoose another one, for example the suggested folder.
ru.Running=Rux сейчас открыт. Закройте его и нажмите «Повтор».
en.Running=Rux is running. Close it and press Retry.
ru.Profile=Удалить также ваши данные Rux: вкладки, закладки, историю, пароли и загруженные файлы?%n%n%1%n%nВернуть их будет нельзя. «Нет» оставит эту папку на месте.
en.Profile=Also delete your Rux data: tabs, bookmarks, history, passwords and downloaded files?%n%n%1%n%nThis cannot be undone. "No" leaves the folder in place.
ru.Engine=Для работы Rux нужен компонент Microsoft WebView2, а на этом компьютере он не найден.%n%nОткрыть страницу Microsoft, чтобы его установить?
en.Engine=Rux needs Microsoft WebView2, and it was not found on this computer.%n%nOpen the Microsoft page to install it?

[Tasks]
Name: "desktop"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Shortcuts}"
Name: "start"; Description: "{cm:Start}"; GroupDescription: "{cm:Shortcuts}"

[Files]
Source: "{#Source}"; DestDir: "{app}"; DestName: "rux-browser.exe"; Flags: ignoreversion

[Icons]
Name: "{userdesktop}\Rux Browser"; Filename: "{app}\rux-browser.exe"; WorkingDir: "{app}"; Tasks: desktop
Name: "{userprograms}\Rux Browser"; Filename: "{app}\rux-browser.exe"; WorkingDir: "{app}"; Tasks: start

[Run]
Filename: "{app}\rux-browser.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Остатки обновления из браузера, см. src/update.rs.
Type: files; Name: "{app}\rux-browser.old.exe"
Type: files; Name: "{app}\rux-browser.new.exe"

[Code]
const
  Runtime = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function Writable(const Folder: String): Boolean;
var
  Existing, Probe: String;
begin
  Existing := Folder;
  while (not DirExists(Existing)) and (Length(ExtractFileDir(Existing)) < Length(Existing)) do
    Existing := ExtractFileDir(Existing);
  Probe := AddBackslash(Existing) + 'rux-setup-check.tmp';
  Result := SaveStringToFile(Probe, 'x', False);
  if Result then
    DeleteFile(Probe);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := (CurPageID <> wpSelectDir) or Writable(WizardDirValue);
  if not Result then
    SuppressibleMsgBox(FmtMessage(CustomMessage('Closed'), [WizardDirValue]), mbError, MB_OK, IDOK);
end;

function HasVersion(Root: Integer; const Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

function HasEngine: Boolean;
begin
  Result := HasVersion(HKLM, 'SOFTWARE\WOW6432Node\' + Runtime) or
    HasVersion(HKLM, 'SOFTWARE\' + Runtime) or HasVersion(HKCU, 'Software\' + Runtime);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if (CurStep = ssPostInstall) and not HasEngine then
    if SuppressibleMsgBox(CustomMessage('Engine'), mbConfirmation, MB_YESNO, IDNO) = IDYES then
      ShellExec('open', 'https://developer.microsoft.com/microsoft-edge/webview2/', '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

{ Windows не даёт открыть на запись файл работающей программы. }
function IsRunning: Boolean;
var
  Stream: TFileStream;
begin
  Result := False;
  if FileExists(ExpandConstant('{app}\rux-browser.exe')) then
    try
      Stream := TFileStream.Create(ExpandConstant('{app}\rux-browser.exe'), fmOpenReadWrite);
      Stream.Free;
    except
      Result := True;
    end;
end;

function InitializeUninstall: Boolean;
begin
  Result := True;
  while Result and IsRunning do
    Result := SuppressibleMsgBox(CustomMessage('Running'), mbError, MB_RETRYCANCEL, IDCANCEL) = IDRETRY;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Profile: String;
begin
  Profile := ExpandConstant('{app}\RuxData');
  if (CurUninstallStep = usPostUninstall) and DirExists(Profile) then
    if SuppressibleMsgBox(FmtMessage(CustomMessage('Profile'), [Profile]), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    begin
      DelTree(Profile, True, True, True);
      RemoveDir(ExpandConstant('{app}'));
    end;
end;
