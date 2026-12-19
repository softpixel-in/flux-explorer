; Flux installer (Inno Setup 6). Built by CI:
;   iscc /DAppVersion=0.1.0 /DSourceExe=path\to\flux.exe /DOutputDir=dist packaging\windows\flux.iss
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\flux.exe"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

[Setup]
AppId={{7BA6E658-527F-4B20-A433-BB083535D493}
AppName=Flux
AppVersion={#AppVersion}
AppVerName=Flux {#AppVersion}
AppPublisher=softpixel
AppPublisherURL=https://github.com/softpixel-in/flux-explorer
AppSupportURL=https://github.com/softpixel-in/flux-explorer/issues
DefaultDirName={autopf}\Flux
DefaultGroupName=Flux
DisableProgramGroupPage=yes
; Per-user install by default, no admin prompt; the user can still choose all users.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\..\LICENSE
SetupIconFile=..\..\assets\icon\windows\flux.ico
UninstallDisplayIcon={app}\flux.exe
UninstallDisplayName=Flux
OutputDir={#OutputDir}
OutputBaseFilename=Flux-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Shortcuts:"; Flags: unchecked
Name: "contextmenu"; Description: "Add ""Open in Flux"" to the folder right-click menu"; GroupDescription: "Explorer:"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "flux.exe"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Flux"; Filename: "{app}\flux.exe"; Comment: "Keyboard-first file explorer"
Name: "{autodesktop}\Flux"; Filename: "{app}\flux.exe"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\Directory\shell\Flux"; ValueType: string; ValueData: "Open in Flux"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Directory\shell\Flux"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\flux.exe"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\shell\Flux\command"; ValueType: string; ValueData: """{app}\flux.exe"" ""%1"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Flux"; ValueType: string; ValueData: "Open in Flux"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Flux"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\flux.exe"""; Tasks: contextmenu
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Flux\command"; ValueType: string; ValueData: """{app}\flux.exe"" ""%V"""; Tasks: contextmenu

[Run]
Filename: "{app}\flux.exe"; Description: "Launch Flux"; Flags: nowait postinstall skipifsilent
