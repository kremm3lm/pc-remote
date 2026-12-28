; Inno Setup script for the PC Remote Agent Windows installer.
;
; Build from the repository root with:
;   node scripts/build-setup.mjs
; (requires Inno Setup 6; the script passes AppVersion, SourceExe and OutputDir).
;
; The installer is per-user (no administrator rights) and lets the user pick
; the destination folder, choose whether to start with Windows, and optionally
; create a desktop shortcut. It keeps an existing agent_config.json when
; installing over an older copy.

#ifndef AppVersion
  #error AppVersion is required (run: node scripts/build-setup.mjs)
#endif
#ifndef SourceExe
  #define SourceExe "..\target\release\pc-remote-agent.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

#define AppName "PC Remote Agent"
#define AppShortName "PC Remote"
#define AppPublisher "PC Remote"
#define AppURL "https://github.com/kremm3lm/pc-remote"
#define AppExeName "pc-remote-agent.exe"

[Setup]
AppId={{EF8C1810-7614-4F53-9A54-D9B44B92921C}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}/issues
AppUpdatesURL={#AppURL}/releases
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} Setup
VersionInfoCompany={#AppPublisher}
DefaultDirName={localappdata}\Programs\PC Remote Agent
DefaultGroupName={#AppShortName}
DisableProgramGroupPage=yes
DisableDirPage=no
AllowNoIcons=yes
; Application icon: embedded in the agent exe, setup exe, uninstaller and shortcuts.
SetupIconFile=..\assets\icon.ico
PrivilegesRequired=lowest
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#OutputDir}
OutputBaseFilename=PC-Remote-Setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=yes
LanguageDetectionMethod=uilanguage
CloseApplications=force
RestartApplications=no
AppMutex=PC_Remote_Agent_Mutex
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "arabic"; MessagesFile: "compiler:Languages\Arabic.isl"

[Tasks]
Name: "autostart"; Description: "{cm:AutoStartProgram,{#AppShortName}}"; GroupDescription: "{cm:AutoStartProgramGroupDescription}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppShortName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#AppShortName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppShortName}}"; Flags: nowait postinstall skipifsilent

; Older `--install` builds registered a plain "PC Remote Agent" uninstall key
; and put a single shortcut directly in the Start Menu Programs folder.
; Remove those so there is only one Apps entry, then use the new layout.
[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\PC Remote Agent"; Flags: deletekey

[InstallDelete]
Type: files; Name: "{userprograms}\{#AppShortName}.lnk"
Type: files; Name: "{userdesktop}\{#AppShortName}.lnk"

[UninstallDelete]
Type: files; Name: "{app}\agent_config.json"
Type: files; Name: "{app}\pc-remote-agent.exe.old*"
Type: files; Name: "{app}\pc-remote-agent.exe.download"
Type: files; Name: "{app}\pc-remote-agent.new.exe"
Type: files; Name: "{app}\pc-remote-agent.old.exe"
Type: dirifempty; Name: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunValue = 'PC Remote Agent';

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if WizardIsTaskSelected('autostart') then
      RegWriteStringValue(
        HKCU, RunKey, RunValue,
        '"' + ExpandConstant('{app}') + '\pc-remote-agent.exe" --gui'
      )
    else
      RegDeleteValue(HKCU, RunKey, RunValue);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RegDeleteValue(HKCU, RunKey, RunValue);
end;
