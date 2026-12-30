# Étape 05 : visualisation et diaporama

## Ce qui est fait

| Demande | Réalisation |
|---|---|
| Galerie | Grilles d'Images, Vidéos et des albums ; un clic ouvre la visionneuse : précédent, suivant, zoom, déplacement, rotation d'affichage, plein écran, informations, lien vers l'album du dossier |
| Lecteur vidéo | Lecture, pause, arrêt, barre de progression, volume, plein écran, sauts de 10 s, reprise, informations |
| Diaporama | Depuis un album : sous-dossiers au choix ; ordre alphabétique, chronologique ou aléatoire ; 3, 5, 10 ou 20 s ; pause, précédent, suivant, plein écran |
| Miniatures | En cache par contenu : un fichier modifié donne une nouvelle miniature ; les miniatures inutiles sont effacées au démarrage |

La rotation ne modifie jamais le fichier.

## Règles à connaître

- La visionneuse parcourt ce que la grille d'origine montre (120 éléments dans une bibliothèque,
  200 fichiers dans un album, davantage après « Afficher plus »).
- Ordre alphabétique : les images de l'album, puis celles de chaque sous-album dans l'ordre
  alphabétique ; « photo2 » avant « photo10 ».
- Ordre chronologique : la date retenue par Omnivia (étape 04).
- La reprise suit le contenu : elle reste après un renommage ou un déplacement. Elle est oubliée
  près du début, près de la fin, ou par « Arrêt ».
- La musique d'un album s'ouvre toujours sur sa fiche (lecteur à une étape suivante).

## Formats

| Format | Affichage dans Omnivia | Condition |
|---|---|---|
| JPG, JPEG, PNG, WebP, GIF (animé), BMP, SVG | Direct | Aucune |
| AVIF | Direct | La miniature vient de la WebView si Windows n'en produit pas |
| TIFF | Converti en JPEG | Aucune |
| HEIC, HEIF | Converti par Windows | « Extensions d'image HEIF » et, pour la plupart des photos, « Extensions vidéo HEVC » (Microsoft Store) |
| RAW (CR2, CR3, NEF, ARW, DNG, ORF, RW2, RAF) | Converti par Windows | « Extension d'image RAW » ; selon l'appareil |
| MP4, M4V, WebM | Lecture directe attendue | Codec pris en charge par WebView2 (H.264, VP9, AV1) |
| MOV, MKV | Selon le contenu | Souvent lisibles en H.264 |
| AVI, WMV, MPEG, 3GP, MTS, M2TS | En général non lus | « Ouvrir avec le lecteur par défaut » |

Une vidéo en HEVC (H.265), fréquente sur les téléphones, peut demander l'extension HEVC. Aucun
convertisseur (FFmpeg) n'est embarqué : décision de l'étape 01. La lecture vidéo ne peut pas être
essayée sous Linux : elle relève des essais sous Windows ci-dessous.

## Performances mesurées (Linux, compilation optimisée)

- Diaporama de 20 000 images réparties en sous-dossiers : liste prête en 165 ms.
- Miniature d'une image de 24 Mpx : 107 ms (256 px) puis moins de 1 ms depuis le cache.

## Essai manuel

Le dossier `essai\formats` du paquet contient un fichier par format (sauf HEIC et RAW : utilisez
vos photos, en copie). Copiez-le dans un dossier analysé, par exemple `Images\essai`, puis
copiez-y aussi un sous-dossier contenant d'autres images.

| # | Action | Résultat attendu |
|---|---|---|
| 1 | Ouvrir l'album `essai` | Miniatures des images |
| 2 | Ouvrir une image, flèches du clavier | Toutes les images s'affichent, TIFF compris ; `anime.gif` bouge |
| 3 | Molette, glisser, bouton de rotation | Zoom, déplacement, rotation ; fichier inchangé |
| 4 | F, puis flèches, puis Échap | Plein écran sur tout l'écran, conservé d'une image à l'autre, puis retour |
| 5 | « Voir l'album … » | L'album du dossier s'ouvre |
| 6 | `video-h264.mp4` : lecture, pause, ±10 s, barre, volume, plein écran | Tout répond, son audible |
| 7 | Avancer à 0:15, Retour, rouvrir la vidéo | La lecture repart vers 0:15 |
| 8 | Ouvrir les autres vidéos ; noter lesquelles sont lues | Sinon, message et « Ouvrir avec le lecteur par défaut », qui lance votre lecteur |
| 9 | Album parent, « Diaporama », avec puis sans sous-dossiers | Le nombre d'images change |
| 10 | Lancer en chronologique, puis en aléatoire | Défilement, pause (Espace), précédent, suivant |
| 11 | Plein écran pendant le diaporama, ne plus bouger la souris | La barre disparaît, puis revient au mouvement |
| 12 | Une photo HEIC et un RAW à vous, si vous en avez | Affichés, ou message citant l'extension Windows |
| 13 | Modifier une image dans un autre logiciel | Sa miniature change sans redémarrer |

## Tests automatiques

Sous Windows, double-cliquez `tester.cmd` et renvoyez `rapport-tests.txt`.

## Résultat sous Windows

Windows 10.0.26300.10251 : 58 tests réussis, 0 échec, et l'essai de volume réussi (20 000 fichiers :
inventaire 1,1 s, lecture 9,9 s, diaporama prêt en 72 ms). Le propriétaire a déclaré tous les essais
validés. Le détail des formats lus sur sa machine n'a pas été relevé : le tableau des formats reste
indicatif.

## Adaptations d'interface

Aperçu validé par le propriétaire avant réalisation. Ajouts marqués `ds-adapt` : icônes de lecture,
scène et barre de la visionneuse, plein écran.
