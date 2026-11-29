; Inno Setup 6.3+ script. Build first:
;   cargo build --release -p quake-thumb-dll -p quake-palette
; then compile this script with the Inno Setup compiler.
; quake-palette.exe is optional: it only creates a custom-palette override.

[Setup]
AppName=Quake Thumbnails
AppVersion=0.1.0
AppPublisher=Yves Allaire
DefaultDirName={localappdata}\QuakeThumbnails
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=QuakeThumbnails-Setup
Compression=lzma2
SolidCompression=yes
UninstallDisplayName=Quake Thumbnails (WAL, PCX, LMP)

[Files]
; "regserver" calls DllRegisterServer on install and DllUnregisterServer on uninstall.
Source: "..\target\release\quake_thumb.dll"; DestDir: "{app}"; Flags: ignoreversion regserver restartreplace uninsrestartdelete
Source: "..\target\release\quake-palette.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.txt"; DestDir: "{app}"; Flags: ignoreversion isreadme

[UninstallDelete]
Type: files; Name: "{app}\q2_palette.bin"

[Messages]
FinishedLabel=Setup has registered the thumbnail provider. If existing folders still show generic icons, restart Explorer (or sign out and back in) so the thumbnail cache refreshes.
