#ifndef AppVersion
  #define AppVersion "0.1.1"
#endif

[Setup]
AppName=ZenTol
AppVersion={#AppVersion}
AppPublisher=ZenTol Open Source
AppPublisherURL=https://github.com/alaonx/ZenTol
AppSupportURL=https://github.com/alaonx/ZenTol/issues
AppUpdatesURL=https://github.com/alaonx/ZenTol/releases
DefaultDirName={autopf}\ZenTol
DefaultGroupName=ZenTol
OutputDir=..\..\dist
OutputBaseFilename=zentol-{#AppVersion}-windows-x64-setup
SetupIconFile=..\..\assets\app_icon.ico
UninstallDisplayIcon={app}\zentol.exe
Compression=lzma2/max
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
ChangesAssociations=yes
LicenseFile=..\..\LICENSE

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"
Name: "assoc_zentol"; Description: "Associate .zentol tolerance stack-up project files with ZenTol"; GroupDescription: "File associations:"

[Files]
Source: "..\..\target\x86_64-pc-windows-msvc\release\zentol.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\ZenTol"; Filename: "{app}\zentol.exe"
Name: "{autodesktop}\ZenTol"; Filename: "{app}\zentol.exe"; Tasks: desktopicon

[Registry]
; ProgID (.zentol -> ZenTol.project)
Root: HKA; Subkey: "Software\Classes\ZenTol.project"; ValueType: string; ValueName: ""; ValueData: "ZenTol Tolerance Stack-up Project"; Flags: uninsdeletekey; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\ZenTol.project"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "ZenTol Tolerance Stack-up Project"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\ZenTol.project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\zentol.exe"",0"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\ZenTol.project\shell\open"; ValueType: string; ValueName: ""; ValueData: "用 ZenTol 打开"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\ZenTol.project\shell\open"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\zentol.exe"",0"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\ZenTol.project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\zentol.exe"" ""%1"""; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\.zentol"; ValueType: string; ValueName: ""; ValueData: "ZenTol.project"; Flags: uninsdeletevalue; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\.zentol\OpenWithProgids"; ValueType: string; ValueName: "ZenTol.project"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\.zentol\OpenWithList\zentol.exe"; ValueType: string; ValueName: ""; ValueData: ""; Flags: uninsdeletekey; Tasks: assoc_zentol

; Windows Explorer context menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.zentol\shell\ZenTol"; ValueType: string; ValueName: ""; ValueData: "用 ZenTol 打开"; Flags: uninsdeletekey; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.zentol\shell\ZenTol"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\zentol.exe"",0"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.zentol\shell\ZenTol\command"; ValueType: string; ValueName: ""; ValueData: """{app}\zentol.exe"" ""%1"""; Tasks: assoc_zentol

; Applications registration (Open With list & SupportedTypes)
Root: HKA; Subkey: "Software\Classes\Applications\zentol.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "ZenTol"; Flags: uninsdeletekey; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\Applications\zentol.exe\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\zentol.exe"",0"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\Applications\zentol.exe\shell\open"; ValueType: string; ValueName: ""; ValueData: "用 ZenTol 打开"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\Applications\zentol.exe\shell\open"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\zentol.exe"",0"; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\Applications\zentol.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\zentol.exe"" ""%1"""; Tasks: assoc_zentol
Root: HKA; Subkey: "Software\Classes\Applications\zentol.exe\SupportedTypes"; ValueType: string; ValueName: ".zentol"; ValueData: ""; Tasks: assoc_zentol

[Run]
Filename: "{app}\zentol.exe"; Description: "Launch ZenTol"; Flags: nowait postinstall skipifsilent
