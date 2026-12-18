; Inno Setup - Schermo, installazione per utente (niente diritti di amministratore).
; Compilare con: ISCC.exe installer\schermo.iss   (richiede eseguibile\schermo.exe)

#define MyAppName "Schermo"
#define MyAppVersion "1.0.0"
#define MyAppExe "schermo.exe"

[Setup]
AppId={{B3E1D2A4-6C7F-4F18-9A55-5C4E3D2B1A07}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=Felipe Herrera
DefaultDirName={localappdata}\Programs\Schermo
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=schermo-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Chiude Schermo (residente) prima di aggiornare o disinstallare.
CloseApplications=force
UninstallDisplayName=Schermo

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"

[Tasks]
; Avvio automatico: SOLO se l'utente lo sceglie (casella non spuntata).
Name: "avvioauto"; Description: "Avvia Schermo quando accedo a Windows"; GroupDescription: "Opzioni:"; Flags: unchecked

[Files]
Source: "..\eseguibile\{#MyAppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"

[Registry]
; Stesso valore che scrive la voce "Avvia Schermo..." nelle Impostazioni; rimosso alla disinstallazione.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Schermo"; ValueData: """{app}\{#MyAppExe}"""; Flags: uninsdeletevalue; Tasks: avvioauto

[Run]
Filename: "{app}\{#MyAppExe}"; Description: "Avvia Schermo"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Il valore Run si toglie anche se era stato attivato dalle Impostazioni.
Filename: "{sys}\reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v Schermo /f"; Flags: runhidden; RunOnceId: "RimuoviAvvioSchermo"
