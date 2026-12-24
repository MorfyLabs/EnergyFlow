; Instala só para o usuário atual: não pede administrador.
[Setup]
AppId={{7B2F6C1E-9A54-4D3B-8E61-2C0A5E7F4A19}
AppName=EnergyFlow
AppVersion={#Versao}
AppPublisher=MorfyLabs
DefaultDirName={localappdata}\Programs\EnergyFlow
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\saida
OutputBaseFilename=EnergyFlow-Setup
SetupIconFile=..\recursos\energyflow.ico
UninstallDisplayIcon={app}\EnergyFlow.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; escuro, nas cores do app (precisa do Inno Setup 6.7 ou mais novo)
WizardStyle=modern dark includetitlebar
WizardBackColor=#0B0F22
WizardImageFile=wizard-large.png
WizardImageBackColor=#0B0F22
WizardSmallImageFile=wizard-small.png
WizardSmallImageBackColor=#0B0F22
DisableWelcomePage=no
VersionInfoVersion={#Versao}
CloseApplications=force

[Languages]
Name: "br"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[InstallDelete]
; o que sobrou da versão feita em Python
Type: filesandordirs; Name: "{app}\_internal"

[Files]
Source: "..\target\release\EnergyFlow.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "TERCEIROS.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\EnergyFlow"; Filename: "{app}\EnergyFlow.exe"
Name: "{autodesktop}\EnergyFlow"; Filename: "{app}\EnergyFlow.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "EnergyFlow"; Flags: dontcreatekey uninsdeletevalue

[Run]
; atualização feita pelo próprio app: reabre sozinho
Filename: "{app}\EnergyFlow.exe"; Flags: nowait; Check: WizardSilent
Filename: "{app}\EnergyFlow.exe"; Description: "{cm:LaunchProgram,EnergyFlow}"; Flags: nowait postinstall skipifsilent
