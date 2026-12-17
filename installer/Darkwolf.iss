#ifndef StageDir
  #error StageDir must point to a staged Darkwolf runtime
#endif
#ifndef AppVersion
  #error AppVersion must be supplied by the build script
#endif

[Setup]
AppId={{A95B8472-39BF-4AA6-A7EC-99CE1328D9AB}
AppName=Darkwolf
AppVersion={#AppVersion}
AppVerName=Darkwolf {#AppVersion} Preview
AppPublisher=Darkwolf
AppPublisherURL=https://github.com/outlawexotix/Darkwolf
DefaultDirName={localappdata}\Programs\Darkwolf
DefaultGroupName=Darkwolf
DisableDirPage=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\darkwolf.ico
UninstallDisplayIcon={app}\Darkwolf.exe
OutputDir=..\release
OutputBaseFilename=Darkwolf-{#AppVersion}-windows-x64-setup
Compression=lzma2/fast
SolidCompression=yes
LZMADictionarySize=32768
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Darkwolf"; Filename: "{app}\Darkwolf.exe"; WorkingDir: "{app}"; IconFilename: "{app}\Darkwolf.exe"; AppUserModelID: "Darkwolf"
Name: "{userprograms}\Darkwolf Updates"; Filename: "{app}\darkwolf-updater.exe"; WorkingDir: "{app}"; IconFilename: "{app}\darkwolf-updater.exe"
Name: "{userdesktop}\Darkwolf"; Filename: "{app}\Darkwolf.exe"; WorkingDir: "{app}"; IconFilename: "{app}\Darkwolf.exe"; AppUserModelID: "Darkwolf"

[Run]
Filename: "{app}\Darkwolf.exe"; Description: "Launch Darkwolf"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\plugins\native-probe\host\host-manifest.json"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  AppDir, ParentDir: String;
  Entry: TFindRec;
  HasFiles: Boolean;
  ExitCode: Integer;
begin
  Result := '';
  AppDir := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  ParentDir := ExtractFileDir(AppDir);
  if (ParentDir = '') or (CompareText(ParentDir, AppDir) = 0) or
     (CompareText(AppDir, AddBackslash(ExtractFileDrive(AppDir))) = 0) then begin
    Result := 'Choose a dedicated Darkwolf folder on a Windows drive.';
    Exit;
  end;

  { Never change permissions on an unrelated, populated directory. }
  HasFiles := False;
  if FindFirst(AddBackslash(AppDir) + '*', Entry) then begin
    try
      repeat
        if (Entry.Name <> '.') and (Entry.Name <> '..') then begin
          HasFiles := True;
          Break;
        end;
      until not FindNext(Entry);
    finally
      FindClose(Entry);
    end;
  end;
  if HasFiles and not (FileExists(AddBackslash(AppDir) + 'Darkwolf.exe') and
                       FileExists(AddBackslash(AppDir) + 'unins000.exe')) then begin
    Result := 'Choose an empty folder or an existing Darkwolf installation.';
    Exit;
  end;
  if not ForceDirectories(AppDir) then begin
    Result := 'The selected Darkwolf folder could not be created.';
    Exit;
  end;

  { Chromium's Windows sandbox requires inherited read and execute access
    for restricted application packages. Keep the permission inside AppDir. }
  if not Exec(ExpandConstant('{sys}\icacls.exe'),
      '"' + AppDir + '" /grant "*S-1-15-2-2:(OI)(CI)(RX)"',
      '', SW_HIDE, ewWaitUntilTerminated, ExitCode) or (ExitCode <> 0) then begin
    Result := 'Darkwolf could not configure the browser sandbox permissions. Select a writable NTFS folder.';
    Exit;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  HostKey, RegisteredPath, ExpectedPath: String;
begin
  if CurUninstallStep <> usUninstall then Exit;
  HostKey := 'Software\Chromium\NativeMessagingHosts\com.darkwolf.native_probe';
  ExpectedPath := ExpandConstant('{app}\plugins\native-probe\host\host-manifest.json');
  if RegQueryStringValue(HKCU32, HostKey, '', RegisteredPath) and
     (CompareText(RegisteredPath, ExpectedPath) = 0) then begin
    RegDeleteValue(HKCU32, HostKey, '');
    RegDeleteKeyIfEmpty(HKCU32, HostKey);
  end;
end;
