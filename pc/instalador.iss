; Instala só para o usuário atual: não pede administrador.
[Setup]
AppId={{7B2F6C1E-9A54-4D3B-8E61-2C0A5E7F4A19}
AppName=EnergyFlow
AppVersion={#Versao}
AppPublisher=MorfyLabs
DefaultDirName={localappdata}\Programs\EnergyFlow
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=saida
OutputBaseFilename=EnergyFlow-Setup-{#Versao}
SetupIconFile=energyflow.ico
UninstallDisplayIcon={app}\EnergyFlow.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
CloseApplications=force

[Languages]
Name: "br"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "dist\EnergyFlow\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\EnergyFlow"; Filename: "{app}\EnergyFlow.exe"
Name: "{autodesktop}\EnergyFlow"; Filename: "{app}\EnergyFlow.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "EnergyFlow"; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\EnergyFlow.exe"; Description: "{cm:LaunchProgram,EnergyFlow}"; Flags: nowait postinstall skipifsilent
