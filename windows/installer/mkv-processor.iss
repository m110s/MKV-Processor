; Inno Setup 6 — MKV Processor za Windows.
; Pravi ga CI (.github/workflows/windows.yml); ručno:
;   iscc /DAppVersion=0.1.0 /DStageDir=<folder sa mkv-processor.exe i bin\> /DOutputDir=<izlaz> mkv-processor.iss
; StageDir: mkv-processor.exe, bin\ (ffmpeg, ffprobe, mkvmerge, mkvpropedit,
; mkvextract — app ih prvo traži tu) i licenses\.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef BuildTag
  #define BuildTag AppVersion
#endif
#ifndef StageDir
  #define StageDir "..\stage"
#endif
#ifndef OutputDir
  #define OutputDir "..\dist"
#endif

[Setup]
AppId={{E6CA1BB9-4399-4B02-BE71-43E6EDE9A2D4}
AppName=MKV Processor
AppVersion={#AppVersion}
AppVerName=MKV Processor {#AppVersion}
VersionInfoVersion={#AppVersion}
AppPublisherURL=https://github.com/m110s/MKV-Processor
AppSupportURL=https://github.com/m110s/MKV-Processor/issues
DefaultDirName={autopf}\MKV Processor
DisableProgramGroupPage=yes
; Bez administratora (LocalAppData\Programs); dijalog nudi i instalaciju za sve korisnike
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\assets\mkv-processor.ico
UninstallDisplayIcon={app}\mkv-processor.exe
UninstallDisplayName=MKV Processor
OutputDir={#OutputDir}
OutputBaseFilename=MKV-Processor-{#BuildTag}-setup
Compression=lzma2/ultra64
SolidCompression=yes
; ISCC je 32-bitni: ultra64 u njegovom procesu javi "Out of memory" — kompresija u
; zasebnom (na 64-bitnom Windows-u 64-bitnom) procesu
LZMAUseSeparateProcess=yes

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\MKV Processor"; Filename: "{app}\mkv-processor.exe"
Name: "{autodesktop}\MKV Processor"; Filename: "{app}\mkv-processor.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\mkv-processor.exe"; Description: "{cm:LaunchProgram,MKV Processor}"; Flags: nowait postinstall skipifsilent
