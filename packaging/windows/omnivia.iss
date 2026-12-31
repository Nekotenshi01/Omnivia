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
#include Visuals + "\colors.iss"
#define Id "io.github.nekotenshi01.omnivia"
#define Name "Omnivia" + TestSuffix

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
AppMutex={#Id}-sim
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
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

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
fr.WizardSelectTasks=Raccourcis
en.WizardSelectTasks=Shortcuts
fr.SelectTasksDesc=Comment voulez-vous ouvrir Omnivia ?
en.SelectTasksDesc=How do you want to open Omnivia?
fr.SelectTasksLabel2=Cochez les raccourcis à créer, puis cliquez sur Installer.
en.SelectTasksLabel2=Tick the shortcuts to create, then click Install.
fr.FinishedHeadingLabel=Omnivia est installé
en.FinishedHeadingLabel=Omnivia is installed
fr.FinishedLabel=Pour le retirer un jour : Paramètres de Windows, Applications, Applications installées.
en.FinishedLabel=To remove it one day: Windows Settings, Apps, Installed apps.
fr.FinishedLabelNoIcons=Pour le retirer un jour : Paramètres de Windows, Applications, Applications installées.
en.FinishedLabelNoIcons=To remove it one day: Windows Settings, Apps, Installed apps.
fr.SetupAppRunningError=Omnivia est ouvert.%n%nQuittez-le par son icône près de l'horloge (clic droit, « Quitter Omnivia »), puis cliquez sur OK. Fermer la fenêtre ne suffit pas si la musique continue.
en.SetupAppRunningError=Omnivia is open.%n%nQuit it from its icon near the clock (right-click, "Quit Omnivia"), then click OK. Closing the window is not enough while music plays.
fr.UninstallAppRunningError=Omnivia est ouvert.%n%nQuittez-le par son icône près de l'horloge (clic droit, « Quitter Omnivia »), puis cliquez sur OK. Fermer la fenêtre ne suffit pas si la musique continue.
en.UninstallAppRunningError=Omnivia is open.%n%nQuit it from its icon near the clock (right-click, "Quit Omnivia"), then click OK. Closing the window is not enough while music plays.
fr.ConfirmUninstall=Désinstaller %1 ?%n%nVos photos, vidéos et musiques ne sont pas touchées.
en.ConfirmUninstall=Uninstall %1?%n%nYour photos, videos and music are not touched.

[CustomMessages]
fr.StartMenu=Ajouter Omnivia au menu Démarrer
en.StartMenu=Add Omnivia to the Start menu
fr.Desktop=Ajouter un raccourci sur le Bureau
en.Desktop=Add a shortcut to the desktop
fr.Launch=Ouvrir Omnivia
en.Launch=Open Omnivia
fr.Comment=Photos, vidéos et musiques
en.Comment=Photos, videos and music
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
Name: "startmenu"; Description: "{cm:StartMenu}"
Name: "desktop"; Description: "{cm:Desktop}"; Flags: unchecked

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{userprograms}\{#Name}"; Filename: "{app}\omnivia.exe"; Comment: "{cm:Comment}"; Tasks: startmenu
Name: "{userdesktop}\{#Name}"; Filename: "{app}\omnivia.exe"; Comment: "{cm:Comment}"; Tasks: desktop

[InstallDelete]
; La police de la version 1 n’est plus fournie.
Type: files; Name: "{app}\licences\Inter-OFL.txt"
; Une case décochée lors d’une réinstallation retire le raccourci que
; l’installation précédente avait créé, jamais celui de l’utilisateur.
Type: files; Name: "{userprograms}\{#Name}.lnk"; Tasks: not startmenu; Check: HadTask('startmenu')
Type: files; Name: "{userdesktop}\{#Name}.lnk"; Tasks: not desktop; Check: HadTask('desktop')

[Run]
Filename: "{app}\omnivia.exe"; Description: "{cm:Launch}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WebViewKey = 'Microsoft\EdgeUpdate\Clients\{#WebViewClient}';
  RecycleBin = 10;

function DataDir: String;
begin
  Result := ExpandConstant('{localappdata}\{#Id}{#TestSuffix}');
end;

function HadTask(const Task: String): Boolean;
var
  Tasks: String;
begin
  Result := RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Id}{#TestSuffix}_is1',
    'Inno Setup: Selected Tasks', Tasks) and (Pos(',' + Task + ',', ',' + Tasks + ',') > 0);
end;

function HasVersion(Root: Integer; const Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

{ Prérequis vérifiés avant toute modification (INS-02). }
function InitializeSetup: Boolean;
begin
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
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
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

procedure InitializeWizard;
begin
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

{ Données gardées par défaut et toujours en mode silencieux (DST-13, WIN-11). }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usPostUninstall) and (not UninstallSilent) and DirExists(DataDir) then
    if MsgBox(FmtMessage(CustomMessage('RemoveData'), [DataDir]), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      RecycleData;
end;
