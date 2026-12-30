# Étape 04 : albums, métadonnées et doublons

## Ce qui est fait

| Demande | Réalisation |
|---|---|
| Albums | Un dossier est un album, ses sous-dossiers des sous-albums, affichés en vignettes avec navigation parent et enfants. Rien n'est déplacé |
| Bibliothèque générale | Un contenu n'apparaît qu'une fois ; sa fiche liste tous ses emplacements et signale les homonymes au contenu différent |
| Dates | Reconnaissance dans le nom, activable ; priorité réglable ; aucune métadonnée écrasée |
| Métadonnées | Nom, titre, auteur, description, commentaires, date : consultables et modifiables ; EXIF, IPTC, XMP et étiquettes audio affichés |
| Couvertures | Automatique, ou choisie à la main sans modifier l'image |
| Doublons | Copies exactes (empreinte BLAKE3) : Conserver, Ignorer, Corbeille Windows. Aucune décision automatique |

## Règles à connaître

- **Base ou fichier.** « Enregistrer dans Omnivia » ne touche pas au fichier. « Écrire dans le
  fichier » demande confirmation, montre l'ancienne et la nouvelle valeur, et garde une copie de
  l'original dans `%LOCALAPPDATA%\…\sauvegardes`. Ces copies ne sont pas purgées.
- **Formats écrits** : JPEG (EXIF, XMP, IPTC), PNG (XMP), MP3, FLAC, M4A, OGG, Opus (titre, auteur,
  commentaire, date). Les autres formats sont en lecture seule.
- **Saisies** : elles suivent le contenu, donc toutes ses copies, et restent après un renommage,
  un déplacement ou une modification par un autre logiciel pendant qu'Omnivia suit le fichier.
- **Date retenue** : saisie dans Omnivia, puis date du fichier ou du nom (au choix), puis date de
  modification. La date de création est seulement affichée.
- **Copies et noms.** La date lue dans un nom vaut pour toutes les copies du même contenu, et la
  bibliothèque montre le nom qui porte cette date.
- **Dates reconnues dans un nom** : `15.01.2010`, `2010-01-15`, `20100115`, avec l'heure en option.
- **Corbeille.** Supprimer un emplacement exige une autre copie identique, relue au moment même.
  « Supprimer partout » est une action distincte.
- **« Conserver »** repose la question si une nouvelle copie apparaît ; « Ignorer » non. Les deux
  sont réversibles.
- **Renommage** : jamais d'écrasement, extension conservée, noms interdits par Windows refusés.
- À la première ouverture après l'étape 03, la base est sauvegardée puis tous les fichiers sont
  relus une fois.

## Limites

- Seuls les champs listés sont modifiables ; les autres étiquettes EXIF, IPTC et XMP sont
  seulement affichées.
- Un PNG qui contient déjà un bloc EXIF le garde tel quel (un avertissement le signale).
- IPTC limite le titre à 64 octets et l'auteur à 32 : la valeur y est raccourcie, pas ailleurs.
- HEIC et vidéos : miniature fournie par Windows, si un codec est installé.
- Listes : 120 éléments à la fois dans les bibliothèques, 200 fichiers par album, 200 groupes de
  doublons.
- La fiche affiche une image réduite (1024 px) ; la visionneuse viendra ensuite.

## Résultat sous Windows, premier essai

Windows 10.0.26300 : 54 tests réussis, 1 échec (homonyme non signalé selon l'ordre de parcours des
dossiers). Essai manuel 6 en échec ; 7 non fait (dépend du 6) ; 11 non fait (pas de photo).
Cause reproduite pour l'échec automatique, et pour un défaut qui explique probablement l'essai 6 :
la copie renommée d'une image déjà connue ne donnait pas sa date. Les deux sont corrigés ;
**à revérifier sous Windows.**

## Résultat sous Windows, second essai

56 tests réussis, 0 échec. Essai manuel 11 réussi. Essai 6 : la fiche montrait « Dans le fichier :
rien » sous le champ Date, sans la date lue dans le nom (affichée plus bas). La date utilisée et sa
source figurent désormais sous le champ. Le bloc « Dates » montre bien « Lue dans le nom »,
« Utilisée » : essai 6 réussi.

Le propriétaire a ensuite déclaré tous les essais manuels réussis.

## Tests automatiques sous Windows

Dans le paquet, double-cliquez `tester.cmd`, puis renvoyez `rapport-tests.txt`. Les essais créent
leurs propres fichiers dans le dossier temporaire. Un petit fichier `été à supprimer.txt` va dans
votre Corbeille. Le rapport peut contenir des chemins avec votre nom de compte Windows.

## Essai manuel

Utilisez des copies de fichiers, pas vos originaux. Le dossier `essai` du paquet contient des
images fabriquées pour les essais 3, 6 et 11 : copiez-les dans un dossier analysé.

| # | Action | Résultat attendu |
|---|---|---|
| 1 | Ouvrir « Albums et dossiers » sur `2025\Août 2025` et `2025\Septembre 2025` | Sous-albums avec couverture, navigation parent et enfants |
| 2 | Ouvrir une photo depuis un album, « Couverture de … » | La couverture change, la photo n'est pas modifiée |
| 3 | Copier `image1.png` en `image1-copie.png` | Un seul élément dans Images avec « 2 emplacements » ; un groupe dans Doublons |
| 4 | Doublons : « Conserver », revenir par « Conservés », puis « Remettre à traiter » | Aucun fichier touché |
| 5 | Doublons : corbeille sur la copie | Elle est dans la Corbeille Windows, l'original reste |
| 6 | Copier `essai\image.15.01.2010.png`, ouvrir sa fiche | Sous le champ Date : « Date utilisée par Omnivia : 15/01/2010 (Lue dans le nom) » |
| 7 | Couper la reconnaissance des dates dans Paramètres | La date du nom n'est plus utilisée |
| 8 | Sur une photo JPEG : saisir un titre, « Enregistrer dans Omnivia » | « Dans le fichier : rien » reste affiché |
| 9 | « Écrire dans le fichier », puis Propriétés > Détails dans l'Explorateur | Titre visible ; la date de création du fichier n'a pas changé |
| 10 | Renommer un fichier depuis sa fiche | Nouveau nom dans l'Explorateur |
| 11 | Ouvrir la fiche de `essai\photo-appareil.jpg` | Flèche vers le haut ; EXIF « Appareil Essai » ; date du 14/07/2018 |
| 12 | Regarder les miniatures d'une vidéo et d'une photo HEIC | Miniature si Windows sait la produire |

## Adaptations d'interface à valider

Grille de vignettes, zones de texte, fiche média en cartes et nouvelle entrée « Doublons ».

## Tests sous Linux

```bash
cargo test -p omnivia-core -p omnivia-store -p omnivia-indexer -p omnivia-media
```
