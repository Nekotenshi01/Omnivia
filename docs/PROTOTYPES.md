# Étape 02 : essai des prototypes sur Windows 11

## Obtenir l’application
1. Sur GitHub, ouvrir l’onglet **Actions**, puis la dernière exécution « Windows » réussie de la branche.
2. En bas de la page, télécharger **omnivia-prototype-windows** et l’extraire.
3. Lancer `omnivia-proto.exe`. Il n’est pas signé : SmartScreen peut avertir
   (« Informations complémentaires », puis « Exécuter quand même »). Aucune installation,
   aucun droit administrateur. WebView2 est déjà présent sur Windows 11.

N’utilisez que des **copies** de vos fichiers.

## À vérifier

| # | Manipulation | Résultat attendu | Votre résultat |
|---|---|---|---|
| 1 | Choisir un MP3, « Lire » | Le son démarre | |
| 2 | Fermer la fenêtre | La musique continue ; une icône reste près de l’horloge (peut-être sous « ^ ») | |
| 3 | Clic droit sur l’icône : Lecture / Pause, Afficher, Quitter | Chaque entrée agit ; « Quitter » arrête la musique et le programme | |
| 4 | Touche multimédia Pause du clavier ; panneau de volume de Windows | La lecture réagit ; le morceau y apparaît | |
| 5 | Sans musique lancée, fermer la fenêtre | Le programme quitte | |
| 6 | Choisir une copie, « Envoyer à la Corbeille », confirmer | Fichier restaurable depuis la Corbeille | |
| 7 | Même essai depuis une clé USB ou un dossier réseau | Refus avec message, fichier intact | |
| 8 | Choisir une photo, « Partager » | La feuille de partage de Windows s’ouvre avec le fichier | |
| 9 | « Imprimer l’image » | L’assistant d’impression s’ouvre (annuler suffit) | |

Si la touche multimédia ne réagit pas (ligne 4), l’application devra piloter elle-même
les commandes du système : c’est prévu à l’étape 10.

## Formats
Choisir un fichier de chaque type que vous possédez et noter la phrase affichée en « 5. Formats ».

| Format | Aperçu dans la fenêtre | Miniature Windows |
|---|---|---|
| JPEG, PNG, HEIC, RAW, TIFF | | |
| MP4 (téléphone), MOV, MKV, AVI, WMV | | |

Essayer aussi « Lire » avec : MP3, FLAC, M4A, WAV, OGG, WMA.
