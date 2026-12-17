; Inno Setup 6 script. Build with:  iscc /DArch=x64 /DAppVer=2.0.0 packaging\windows\installer.iss
; (run build.ps1 first). Arch is x64 or x86; the x86 installer also runs on 64-bit Windows.
#ifndef AppVer
  #define AppVer "2.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
[Setup]
AppId={{6F3C6A53-6B7E-4E7A-9A55-1B3C0D4A2C11}
AppName=Arch Client
AppVersion={#AppVer}
AppPublisher=Arch Client
AppPublisherURL=https://github.com/archclientdev/Arch-client-launcher
DefaultDirName={autopf}\Arch Client
DefaultGroupName=Arch Client
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=ArchClient-{#AppVer}-windows-{#Arch}-setup
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
MinVersion=6.1sp1
SetupIconFile=..\..\assets\img\icon.ico
UninstallDisplayIcon={app}\arch-client.exe
LicenseFile=..\..\LICENSE
#if Arch == "x64"
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
#endif
[Files]
Source: "..\..\dist\windows-{#Arch}\arch-client.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\dist\windows-{#Arch}\arch-browser.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{group}\Arch Client"; Filename: "{app}\arch-client.exe"
Name: "{autodesktop}\Arch Client"; Filename: "{app}\arch-client.exe"; Tasks: desktopicon
[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
[Run]
Filename: "{app}\arch-client.exe"; Description: "Launch Arch Client"; Flags: nowait postinstall skipifsilent
