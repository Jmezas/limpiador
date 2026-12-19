#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{6B0F2C1E-3A57-4D8E-9C41-5E7A1B2D9F30}
AppName=Limpiador
AppVersion={#AppVersion}
AppPublisher=Limpiador
DefaultDirName={autopf}\Limpiador
DefaultGroupName=Limpiador
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2
SolidCompression=yes
OutputDir=..\..\dist
OutputBaseFilename=Limpiador-Setup
UninstallDisplayIcon={app}\limpiador.exe
WizardStyle=modern

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "Crear un acceso directo en el escritorio"; Flags: unchecked

[Files]
Source: "..\..\target\release\limpiador.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Limpiador"; Filename: "{app}\limpiador.exe"
Name: "{autodesktop}\Limpiador"; Filename: "{app}\limpiador.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\limpiador.exe"; Description: "Abrir Limpiador"; Flags: nowait postinstall skipifsilent
