; Installateur d’Omnivia (Inno Setup 7). Lancé par build.ps1, qui fournit :
;   Version   version du programme        Stage    fichiers à installer
;   Visuals   images et couleurs lues dans l’interface (visuals.mjs)
; TestSuffix (essais) sépare une installation d’essai de la vraie : nom, dossier, données.
#ifndef TestSuffix
  #define TestSuffix ""
#endif
; Composant exigé ; un essai le remplace pour simuler son absence.
#ifndef WebViewClient
  #define WebViewClient "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
#endif
; Verrou d’Omnivia ouvert ; un essai le remplace pour ne pas dépendre du vrai programme.
#ifndef Mutex
  #define Mutex "io.github.nekotenshi01.omnivia-sim"
#endif
#include Visuals + "\colors.iss"
#define Id "io.github.nekotenshi01.omnivia"
#define Name "Omnivia" + TestSuffix
; Formats proposés à Windows : la liste de crates/core/src/media.rs, comparée par un test.
#define Images "jpg jpeg png gif bmp webp tif tiff heic heif avif cr2 cr3 nef arw dng orf rw2 raf svg"
#define Videos "mp4 m4v mov avi mkv wmv webm mpg mpeg 3gp mts m2ts"
#define Audios "mp3 flac m4a aac ogg opus wav wma aif aiff"
; Noms sans espace dans le registre ; ceux d’un essai ne heurtent pas les vrais.
#define Prefix "Omnivia" + StringChange(TestSuffix, " ", "")
#define AppKey "Software\Classes\Applications\" + Lowercase(Prefix) + ".exe"
#define Capabilities "Software\" + Name + "\Capabilities"

[Setup]
AppId={#Id}{#TestSuffix}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=Nekotenshi
AppPublisherURL=https://github.com/Nekotenshi01/Omnivia
AppCopyright=Copyright (c) 2026 Nekotenshi
VersionInfoVersion={#Version}
VersionInfoProductTextVersion={#Version}
VersionInfoDescription=Installation d'Omnivia
UninstallDisplayName={#Name}
UninstallDisplayIcon={app}\omnivia.exe
; Utilisateur actuel, sans droits d’administrateur (WIN-02, WIN-09).
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#Name}
DisableDirPage=no
DisableWelcomePage=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
AppendDefaultDirName=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
; Nom du verrou de tauri-plugin-single-instance : Omnivia doit être quitté d’abord.
AppMutex={#Mutex}
ChangesAssociations=yes
CloseApplications=no
SetupLogging=yes
UninstallLogging=yes
Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename=Omnivia-setup
; Design system : assistant sombre, couleurs et images de l’interface (INS-06).
WizardStyle=modern dark includetitlebar hidebevels
WizardBackColor={#ColorPane}
WizardImageFile={#Visuals}\panel-*.png
WizardImageBackColor={#ColorWindow}
WizardSmallImageFile={#Visuals}\small-*.png
WizardSmallImageBackColor=none
SetupIconFile=..\..\app\icons\icon.ico
ShowLanguageDialog=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"; LicenseFile: "{#Stage}\licences\CLUF.en.txt"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"; LicenseFile: "{#Stage}\licences\CLUF.fr.txt"

[Messages]
fr.WelcomeLabel1=Installer Omnivia
en.WelcomeLabel1=Install Omnivia
fr.WelcomeLabel2=Omnivia {#Version} range vos photos, vidéos et musiques sur cet ordinateur.%n%nAucun droit d'administrateur ni connexion Internet n'est nécessaire. Vos fichiers ne sont ni déplacés ni modifiés.
en.WelcomeLabel2=Omnivia {#Version} organises the photos, videos and music on this computer.%n%nNo administrator rights or Internet connection are needed. Your files are neither moved nor changed.
fr.ClickNext=
en.ClickNext=
fr.SelectDirDesc=Où installer Omnivia ?
en.SelectDirDesc=Where should Omnivia be installed?
fr.SelectDirLabel3=Omnivia sera installé dans ce dossier.
en.SelectDirLabel3=Omnivia will be installed in this folder.
fr.SelectDirBrowseLabel=Le dossier proposé convient dans la plupart des cas.
en.SelectDirBrowseLabel=The suggested folder suits most cases.
fr.DiskSpaceGBLabel=Espace nécessaire : [gb] Go.
en.DiskSpaceGBLabel=Space needed: [gb] GB.
fr.DiskSpaceMBLabel=Espace nécessaire : [mb] Mo.
en.DiskSpaceMBLabel=Space needed: [mb] MB.
fr.WizardLicense=Contrat de licence
en.WizardLicense=Licence agreement
fr.LicenseLabel=Lisez ce contrat avant de continuer.
en.LicenseLabel=Read this agreement before continuing.
fr.LicenseLabel3=Ce que vous pouvez faire d'Omnivia, et ce que l'éditeur garantit ou non.
en.LicenseLabel3=What you may do with Omnivia, and what the publisher does and does not guarantee.
fr.LicenseAccepted=Je comprends et j'&accepte
en.LicenseAccepted=I &accept the agreement
fr.LicenseNotAccepted=Je &refuse
en.LicenseNotAccepted=I &do not accept
fr.WizardSelectTasks=Raccourcis et formats
en.WizardSelectTasks=Shortcuts and formats
fr.SelectTasksDesc=Comment voulez-vous ouvrir Omnivia, et avec quels fichiers ?
en.SelectTasksDesc=How do you want to open Omnivia, and with which files?
fr.SelectTasksLabel2=Omnivia ne sera proposé par Windows que pour les formats cochés.
en.SelectTasksLabel2=Windows will only suggest Omnivia for the ticked formats.
fr.FinishedHeadingLabel=Omnivia est installé
en.FinishedHeadingLabel=Omnivia is installed
fr.FinishedLabel=Pour le retirer un jour : Paramètres de Windows, Applications, Applications installées.
en.FinishedLabel=To remove it one day: Windows Settings, Apps, Installed apps.
fr.FinishedLabelNoIcons=Pour le retirer un jour : Paramètres de Windows, Applications, Applications installées.
en.FinishedLabelNoIcons=To remove it one day: Windows Settings, Apps, Installed apps.
fr.SetupAppRunningError=Omnivia est ouvert.%n%nQuittez-le par son icône près de l'horloge (clic droit, « Quitter Omnivia »), puis cliquez sur OK. Fermer la fenêtre ne suffit pas si la musique continue ou si Omnivia reste en arrière-plan.
en.SetupAppRunningError=Omnivia is open.%n%nQuit it from its icon near the clock (right-click, "Quit Omnivia"), then click OK. Closing the window is not enough while music plays or if Omnivia stays in the background.
fr.UninstallAppRunningError=Omnivia est ouvert.%n%nQuittez-le par son icône près de l'horloge (clic droit, « Quitter Omnivia »), puis cliquez sur OK. Fermer la fenêtre ne suffit pas si la musique continue ou si Omnivia reste en arrière-plan.
en.UninstallAppRunningError=Omnivia is open.%n%nQuit it from its icon near the clock (right-click, "Quit Omnivia"), then click OK. Closing the window is not enough while music plays or if Omnivia stays in the background.
fr.ConfirmUninstall=Désinstaller %1 ?%n%nVos photos, vidéos et musiques ne sont pas touchées.
en.ConfirmUninstall=Uninstall %1?%n%nYour photos, videos and music are not touched.

[CustomMessages]
fr.StartMenu=Ajouter Omnivia au menu Démarrer
en.StartMenu=Add Omnivia to the Start menu
fr.Desktop=Ajouter un raccourci sur le Bureau
en.Desktop=Add a shortcut to the desktop
fr.Shortcuts=Raccourcis
en.Shortcuts=Shortcuts
fr.Formats=Formats qu'Omnivia peut ouvrir
en.Formats=Formats Omnivia can open
fr.TaskImage=Photos
en.TaskImage=Photos
fr.TaskVideo=Vidéos
en.TaskVideo=Videos
fr.TaskAudio=Musiques
en.TaskAudio=Music
fr.SetDefault=Choisir Omnivia par défaut (ouvre les paramètres de Windows)
en.SetDefault=Make Omnivia the default (opens Windows settings)
fr.InstalledTitle=Omnivia est déjà installé
en.InstalledTitle=Omnivia is already installed
fr.InstalledDesc=Que voulez-vous faire ?
en.InstalledDesc=What do you want to do?
fr.InstalledVersions=Version installée : %1. Version de cet installateur : {#Version}.
en.InstalledVersions=Installed version: %1. Version in this setup: {#Version}.
fr.Repair=Réparer
en.Repair=Repair
fr.Update=Mettre à jour
en.Update=Update
fr.RepairNote=Réparer remet les fichiers du programme, les raccourcis et les formats. Vos favoris, notes et réglages ne changent pas.%n%nIl n'y a rien à mettre à jour : vous avez déjà cette version.
en.RepairNote=Repair restores the program files, shortcuts and formats. Your favourites, notes and settings do not change.%n%nThere is nothing to update: you already have this version.
fr.UpdateNote=Mettre à jour installe la version {#Version}. Vos favoris, notes et réglages ne changent pas.%n%nLa réparation n'est pas proposée : la mise à jour remplace déjà tous les fichiers du programme.
en.UpdateNote=Update installs version {#Version}. Your favourites, notes and settings do not change.%n%nRepair is not offered: the update already replaces every program file.
fr.RepairDone=Omnivia est réparé
en.RepairDone=Omnivia is repaired
fr.UpdateDone=Omnivia est à jour
en.UpdateDone=Omnivia is up to date
fr.NewerInstalled=Une version plus récente d'Omnivia est déjà installée (%1).%n%nCet installateur contient la version {#Version}. Rien n'a été modifié.
en.NewerInstalled=A newer version of Omnivia is already installed (%1).%n%nThis setup contains version {#Version}. Nothing was changed.
fr.Launch=Ouvrir Omnivia
en.Launch=Open Omnivia
fr.Comment=Photos, vidéos et musiques
en.Comment=Photos, videos and music
fr.TypeImage=Image (Omnivia)
en.TypeImage=Image (Omnivia)
fr.TypeVideo=Vidéo (Omnivia)
en.TypeVideo=Video (Omnivia)
fr.TypeAudio=Musique (Omnivia)
en.TypeAudio=Music (Omnivia)
fr.NeedsWebView=Il manque un composant de Windows : Microsoft Edge WebView2 Runtime.%n%nInstallez-le depuis le site de Microsoft (developer.microsoft.com/microsoft-edge/webview2), puis relancez cette installation. Rien n'a été modifié.
en.NeedsWebView=A Windows component is missing: Microsoft Edge WebView2 Runtime.%n%nInstall it from Microsoft's website (developer.microsoft.com/microsoft-edge/webview2), then run this setup again. Nothing was changed.
fr.BadFolder=Ce dossier appartient à Windows, à un autre programme ou aux données d'Omnivia. Choisissez-en un autre.
en.BadFolder=This folder belongs to Windows, to another program or to Omnivia's data. Choose another one.
fr.ReadOnlyFolder=Impossible d'écrire dans ce dossier sans droits d'administrateur. Choisissez-en un autre.
en.ReadOnlyFolder=This folder cannot be written to without administrator rights. Choose another one.
fr.RemoveData=Supprimer aussi les données d'Omnivia ?%n%nCela retire vos favoris, notes, réglages et l'index, ainsi que les copies des originaux gardées avant retouche :%n%1%n%nElles iront dans la Corbeille. Répondez Non pour les garder (conseillé).
en.RemoveData=Also delete Omnivia's data?%n%nThis removes your favourites, notes, settings and the index, as well as the copies of originals kept before editing:%n%1%n%nThey will go to the Recycle Bin. Answer No to keep them (recommended).
fr.DataKept=Les données n'ont pas pu être mises à la Corbeille. Elles sont toujours ici :%n%1
en.DataKept=The data could not be moved to the Recycle Bin. It is still here:%n%1

[Tasks]
Name: "startmenu"; Description: "{cm:StartMenu}"; GroupDescription: "{cm:Shortcuts}"
Name: "desktop"; Description: "{cm:Desktop}"; GroupDescription: "{cm:Shortcuts}"; Flags: unchecked
; Une case par famille, puis une par format ; le « f » évite un nom qui commence par un chiffre.
#define Family
#define Extension
#define Rest
#define Next() Extension = Copy(Rest, 1, Pos(" ", Rest) - 1), Rest = Copy(Rest, Pos(" ", Rest) + 1)
#sub ExtensionTask
  #expr Next()
Name: "{#Family}\f{#Extension}"; Description: "{#Uppercase(Extension)}"; GroupDescription: "{cm:Formats}"
#endsub
#sub FamilyTasks
Name: "{#Family}"; Description: "{cm:Task{#Family}}"; GroupDescription: "{cm:Formats}"
  #for {0; Len(Rest) > 0; 0} ExtensionTask
#endsub
#expr Family = "Image", Rest = Images + " "
#expr FamilyTasks
#expr Family = "Video", Rest = Videos + " "
#expr FamilyTasks
#expr Family = "Audio", Rest = Audios + " "
#expr FamilyTasks

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{userprograms}\{#Name}"; Filename: "{app}\omnivia.exe"; Comment: "{cm:Comment}"; Tasks: startmenu
Name: "{userdesktop}\{#Name}"; Filename: "{app}\omnivia.exe"; Comment: "{cm:Comment}"; Tasks: desktop

; Omnivia se propose à Windows (« Ouvrir avec », applications par défaut) sans prendre
; la place de personne : ni valeur par défaut d’une extension, ni UserChoice.
[Registry]
Root: HKA; Subkey: "{#AppKey}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#Name}"; Flags: uninsdeletekey
Root: HKA; Subkey: "{#AppKey}\DefaultIcon"; ValueType: string; ValueData: "{app}\omnivia.exe,0"
Root: HKA; Subkey: "{#AppKey}\shell\open\command"; ValueType: string; ValueData: """{app}\omnivia.exe"" ""%1"""
Root: HKA; Subkey: "Software\{#Name}"; Flags: uninsdeletekeyifempty
Root: HKA; Subkey: "{#Capabilities}"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#Name}"; Flags: uninsdeletekey
Root: HKA; Subkey: "{#Capabilities}"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:Comment}"
Root: HKA; Subkey: "{#Capabilities}"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\omnivia.exe,0"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#Name}"; ValueData: "{#Capabilities}"; Flags: uninsdeletevalue
#sub AssociateExtension
  #expr Next()
  #define Task Family + "\f" + Extension
Root: HKA; Subkey: "Software\Classes\.{#Extension}"; Flags: uninsdeletekeyifempty; Tasks: {#Task}
Root: HKA; Subkey: "Software\Classes\.{#Extension}\OpenWithProgids"; ValueType: string; ValueName: "{#Prefix}.{#Family}"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: {#Task}
Root: HKA; Subkey: "{#AppKey}\SupportedTypes"; ValueType: string; ValueName: ".{#Extension}"; ValueData: ""; Tasks: {#Task}
Root: HKA; Subkey: "{#Capabilities}\FileAssociations"; ValueType: string; ValueName: ".{#Extension}"; ValueData: "{#Prefix}.{#Family}"; Tasks: {#Task}
; Décoché lors d’une réinstallation : ce que la précédente avait inscrit est retiré.
Root: HKA; Subkey: "Software\Classes\.{#Extension}\OpenWithProgids"; ValueType: none; ValueName: "{#Prefix}.{#Family}"; Flags: dontcreatekey deletevalue; Tasks: not {#Task}
Root: HKA; Subkey: "{#AppKey}\SupportedTypes"; ValueType: none; ValueName: ".{#Extension}"; Flags: dontcreatekey deletevalue; Tasks: not {#Task}
Root: HKA; Subkey: "{#Capabilities}\FileAssociations"; ValueType: none; ValueName: ".{#Extension}"; Flags: dontcreatekey deletevalue; Tasks: not {#Task}
#endsub
#sub AssociateFamily
Root: HKA; Subkey: "Software\Classes\{#Prefix}.{#Family}"; ValueType: string; ValueData: "{cm:Type{#Family}}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\{#Prefix}.{#Family}\DefaultIcon"; ValueType: string; ValueData: "{app}\omnivia.exe,0"
Root: HKA; Subkey: "Software\Classes\{#Prefix}.{#Family}\shell\open\command"; ValueType: string; ValueData: """{app}\omnivia.exe"" ""%1"""
  #for {0; Len(Rest) > 0; 0} AssociateExtension
#endsub
#expr Family = "Image", Rest = Images + " "
#expr AssociateFamily
#expr Family = "Video", Rest = Videos + " "
#expr AssociateFamily
#expr Family = "Audio", Rest = Audios + " "
#expr AssociateFamily

[InstallDelete]
; La police de la version 1 n’est plus fournie.
Type: files; Name: "{app}\licences\Inter-OFL.txt"
; Une case décochée lors d’une réinstallation retire le raccourci que
; l’installation précédente avait créé, jamais celui de l’utilisateur.
Type: files; Name: "{userprograms}\{#Name}.lnk"; Tasks: not startmenu; Check: HadTask('startmenu')
Type: files; Name: "{userdesktop}\{#Name}.lnk"; Tasks: not desktop; Check: HadTask('desktop')

[Run]
; Windows réserve ce choix à l’utilisateur : l’installateur ouvre la bonne page, rien de plus.
Filename: "ms-settings:defaultapps?registeredAppUser={#StringChange(Name, " ", "%20")}"; Description: "{cm:SetDefault}"; Flags: shellexec nowait postinstall skipifsilent unchecked; Check: AnyFormat
Filename: "{app}\omnivia.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WebViewKey = 'Microsoft\EdgeUpdate\Clients\{#WebViewClient}';
  RecycleBin = 10;
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Id}{#TestSuffix}_is1';

var
  { Version déjà installée, vide s’il n’y en a pas. }
  Installed: String;
  { Même version : réparer. Plus ancienne : mettre à jour. }
  Repairing: Boolean;

function DataDir: String;
begin
  Result := ExpandConstant('{localappdata}\{#Id}{#TestSuffix}');
end;

function HadTask(const Task: String): Boolean;
var
  Tasks: String;
begin
  Result := RegQueryStringValue(HKCU, UninstallKey,
    'Inno Setup: Selected Tasks', Tasks) and (Pos(',' + Task + ',', ',' + Tasks + ',') > 0);
end;

function AnyFormat: Boolean;
begin
  Result := WizardIsTaskSelected('Image') or WizardIsTaskSelected('Video') or WizardIsTaskSelected('Audio');
end;

function HasVersion(Root: Integer; const Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

{ Compare la version installée à celle-ci ; illisible, elle est réinstallée. }
function CompareInstalled: Integer;
var
  Old, New: Int64;
begin
  Result := 0;
  if StrToVersion(Installed, Old) and StrToVersion('{#Version}', New) then
    Result := ComparePackedVersion(Old, New);
end;

{ Prérequis vérifiés avant toute modification (INS-02). }
function InitializeSetup: Boolean;
begin
  if not RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', Installed) then
    Installed := '';
  Repairing := (Installed <> '') and (CompareInstalled = 0);
  { Une base plus récente ne s’ouvrirait plus avec un programme plus ancien. }
  if (Installed <> '') and (CompareInstalled > 0) then begin
    SuppressibleMsgBox(FmtMessage(CustomMessage('NewerInstalled'), [Installed]), mbError, MB_OK, IDOK);
    Result := False;
    Exit;
  end;
  Result := HasVersion(HKLM32, 'SOFTWARE\' + WebViewKey) or HasVersion(HKCU, 'Software\' + WebViewKey);
  if not Result then
    SuppressibleMsgBox(CustomMessage('NeedsWebView'), mbCriticalError, MB_OK, IDOK);
end;

function Inside(const Dir, Parent: String): Boolean;
begin
  Result := Pos(Lowercase(AddBackslash(Parent)), Lowercase(AddBackslash(Dir))) = 1;
end;

{ Écrit puis retire un fichier d’essai dans le premier dossier existant du chemin. }
function Writable(Dir: String): Boolean;
var
  Probe: String;
begin
  while (not DirExists(Dir)) and (ExtractFileDir(Dir) <> Dir) do
    Dir := ExtractFileDir(Dir);
  Probe := AddBackslash(Dir) + '.omnivia-setup-' + IntToStr(Random(2147483647));
  Result := (not FileExists(Probe)) and SaveStringToFile(Probe, '', False);
  if Result then
    DeleteFile(Probe);
end;

{ Message d’erreur du dossier choisi, vide s’il convient (WIN-04). }
function FolderProblem(const Dir: String): String;
begin
  Result := '';
  if Inside(Dir, ExpandConstant('{win}')) or Inside(Dir, DataDir)
    or Inside(Dir, ExpandConstant('{localappdata}\{#Id}'))
    or (CompareText(RemoveBackslash(Dir), ExpandConstant('{localappdata}\Programs')) = 0)
    or (CompareText(RemoveBackslash(Dir), ExpandConstant('{localappdata}')) = 0)
    or (FileExists(AddBackslash(Dir) + 'unins000.exe') and not FileExists(AddBackslash(Dir) + 'omnivia.exe')) then
    Result := CustomMessage('BadFolder')
  else if not Writable(Dir) then
    Result := CustomMessage('ReadOnlyFolder');
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Problem: String;
begin
  Result := True;
  if CurPageID = wpSelectDir then begin
    Problem := FolderProblem(WizardDirValue);
    Result := Problem = '';
    if not Result then
      SuppressibleMsgBox(Problem, mbError, MB_OK, IDOK);
  end;
end;

{ La page des raccourcis est la dernière avant l’installation. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then begin
    if Repairing then
      WizardForm.NextButton.Caption := CustomMessage('Repair')
    else if Installed <> '' then
      WizardForm.NextButton.Caption := CustomMessage('Update')
    else
      WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
  end;
  if (CurPageID = wpFinished) and (Installed <> '') then
    if Repairing then
      WizardForm.FinishedHeadingLabel.Caption := CustomMessage('RepairDone')
    else
      WizardForm.FinishedHeadingLabel.Caption := CustomMessage('UpdateDone');
end;

{ Déjà installé : même dossier ; déjà accepté dans cette version : pas de contrat. }
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := ((PageID = wpSelectDir) and (Installed <> '')) or ((PageID = wpLicense) and Repairing);
end;

{ Seconde barrière, avant la première écriture, aussi en mode silencieux. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := FolderProblem(WizardDirValue);
end;

{ Une couleur de texte n’est suivie que si le style ne l’impose plus. }
procedure Ink(Text: TNewStaticText; const Color: String);
begin
  Text.StyleElements := Text.StyleElements - [seFont];
  Text.Font.Color := StrToColor(Color);
end;

{ Les deux choix restent visibles ; celui qui n’a pas d’objet est grisé et expliqué. }
procedure CreateInstalledPage;
var
  Page: TInputOptionWizardPage;
  Note: TNewStaticText;
begin
  Page := CreateInputOptionPage(wpWelcome, CustomMessage('InstalledTitle'), CustomMessage('InstalledDesc'),
    FmtMessage(CustomMessage('InstalledVersions'), [Installed]), True, False);
  Page.Add(CustomMessage('Repair'));
  Page.Add(CustomMessage('Update'));
  Page.CheckListBox.ItemEnabled[0] := Repairing;
  Page.CheckListBox.ItemEnabled[1] := not Repairing;
  if Repairing then
    Page.SelectedValueIndex := 0
  else
    Page.SelectedValueIndex := 1;
  Page.CheckListBox.Height := ScaleY(64);
  Note := TNewStaticText.Create(Page);
  Note.Parent := Page.Surface;
  Note.AutoSize := False;
  Note.WordWrap := True;
  Note.SetBounds(0, Page.CheckListBox.Top + Page.CheckListBox.Height + ScaleY(12), Page.SurfaceWidth, ScaleY(96));
  if Repairing then
    Note.Caption := CustomMessage('RepairNote')
  else
    Note.Caption := CustomMessage('UpdateNote');
  Ink(Page.SubCaptionLabel, '{#ColorTextPrimary}');
  Ink(Note, '{#ColorTextSecondary}');
end;

procedure InitializeWizard;
begin
  if Installed <> '' then
    CreateInstalledPage;
  { Icône de dossier de l’outil : en couleurs, hors du design system. }
  WizardForm.SelectDirBitmapImage.Visible := False;
  WizardForm.SelectDirLabel.Left := WizardForm.SelectDirBrowseLabel.Left;
  Ink(WizardForm.WelcomeLabel1, '{#ColorTextPrimary}');
  Ink(WizardForm.WelcomeLabel2, '{#ColorTextSecondary}');
  Ink(WizardForm.FinishedHeadingLabel, '{#ColorTextPrimary}');
  Ink(WizardForm.FinishedLabel, '{#ColorTextSecondary}');
  Ink(WizardForm.PageNameLabel, '{#ColorTextPrimary}');
  Ink(WizardForm.PageDescriptionLabel, '{#ColorTextSecondary}');
  Ink(WizardForm.SelectDirLabel, '{#ColorTextPrimary}');
  Ink(WizardForm.SelectDirBrowseLabel, '{#ColorTextSecondary}');
  Ink(WizardForm.DiskSpaceLabel, '{#ColorTextSecondary}');
  Ink(WizardForm.LicenseLabel1, '{#ColorTextPrimary}');
  Ink(WizardForm.SelectTasksLabel, '{#ColorTextPrimary}');
  Ink(WizardForm.StatusLabel, '{#ColorTextPrimary}');
  Ink(WizardForm.FilenameLabel, '{#ColorTextSecondary}');
end;

{ Corbeille de Windows, jamais de suppression directe. }
procedure RecycleData;
var
  Shell, Bin: Variant;
  Waited: Integer;
begin
  try
    Shell := CreateOleObject('Shell.Application');
    Bin := Shell.NameSpace(RecycleBin);
    Bin.MoveHere(DataDir);
    Waited := 0;
    { Le déplacement se termine en arrière-plan. }
    while DirExists(DataDir) and (Waited < 600) do begin
      Sleep(100);
      Waited := Waited + 1;
    end;
  except
    Log('Corbeille : ' + GetExceptionMessage);
  end;
  if DirExists(DataDir) then
    MsgBox(FmtMessage(CustomMessage('DataKept'), [DataDir]), mbError, MB_OK);
end;

{ L’ouverture à la connexion se choisit dans Omnivia : elle part avec lui,
  jamais avec une autre installation. }
procedure RemoveStartup;
var
  Line: String;
begin
  if RegQueryStringValue(HKCU, RunKey, 'Omnivia', Line)
    and (Pos(Lowercase(ExpandConstant('{app}\omnivia.exe')), Lowercase(Line)) > 0) then begin
    RegDeleteValue(HKCU, RunKey, 'Omnivia');
    RegDeleteValue(HKCU, ApprovedKey, 'Omnivia');
  end;
end;

{ Données gardées par défaut et toujours en mode silencieux (DST-13, WIN-11). }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RemoveStartup;
  if (CurUninstallStep = usPostUninstall) and (not UninstallSilent) and DirExists(DataDir) then
    if MsgBox(FmtMessage(CustomMessage('RemoveData'), [DataDir]), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      RecycleData;
end;
