; ============================================================
; xchi-floating-bar — Inno Setup installer script
; ============================================================
;
; Prerequisites:
;   1. Inno Setup 6+ (https://jrsoftware.org/isinfo.php)
;   2. `cargo build --release` has been run
;
; Build:
;   ISCC.exe installer\setup.iss
;   → target\installer\xchi-floating-bar-install-v0.1.0.exe
;
; ============================================================

#define AppName       "xchi-floating-bar"
#define AppVersion    "0.1.0"
#define AppPublisher  "gongsunyuan"
#define AppURL        "https://github.com/gongsunyuan/xchi-floating-bar"
#define AppExeName    "xchi-floating-bar.exe"

[Setup]
AppId={{5F8B3C2A-9D1E-4A7F-B6E3-8C0D2F4A6B1E}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
AppUpdatesURL={#AppURL}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
AllowNoIcons=yes
; Use "user" to install per-user (no admin required), "admin" for machine-wide
PrivilegesRequiredOverridesAllowed=commandline
OutputDir=..\target\installer
OutputBaseFilename=xchi-floating-bar-install-v{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; Window 10+ requirement
MinVersion=10.0
; x64 only
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
; Uninstall display in Control Panel
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExeName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; Main executable
Source: "..\target\release\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion
; Config template — only install if user doesn't have their own config.toml
Source: "..\config.toml.example"; DestDir: "{app}"; DestName: "config.toml"; Flags: ignoreversion onlyifdoesntexist
; Also keep the example for reference
Source: "..\config.toml.example"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{autoprograms}\{#AppName}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
; Offer to launch after install
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
// ============================================================
// Check for WebView2 runtime on install
// ============================================================
function InitializeSetup: Boolean;
var
  WebView2Key: string;
begin
  Result := True;

  // WebView2 Evergreen: check registry for the runtime
  WebView2Key := 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  if not RegKeyExists(HKLM, WebView2Key) then
    WebView2Key := 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

  if not RegKeyExists(HKLM, WebView2Key) then
  begin
    if MsgBox(
      'WebView2 Runtime is required but was not detected on this system.' + #13#10 +
      'Most Windows 10/11 systems already include it.' + #13#10 + #13#10 +
      'Continue installation anyway? (The app may fail to launch without WebView2.)',
      mbConfirmation, MB_YESNO) = IDNO then
    begin
      Result := False;
    end;
  end;
end;
