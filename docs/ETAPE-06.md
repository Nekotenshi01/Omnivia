# Étape 06 : lecteur musical

## Ce qui est fait

| Demande | Réalisation |
|---|---|
| Contrôles | Lecture, pause, arrêt, suivant, précédent, volume, progression, déplacement dans la piste, répétition (aucune, liste, piste), aléatoire |
| Interface | Barre de lecture sur tous les écrans ; onglets Pistes, Playlists, Lecture en cours : pochette, titre, artiste, album, durée, liste de lecture |
| Playlists | Créer, renommer, supprimer, ajouter, retirer, monter, descendre |
| Arrière-plan | Fermer la fenêtre pendant une lecture garde la musique et l'icône ; menu : lecture/pause, précédent, suivant, arrêter, ouvrir, quitter |
| Multimédia Windows | Touches du clavier et panneau multimédia : lecture, pause, arrêt, précédent, suivant, titre et artiste |
| Formats | Lecture par Windows ; si Windows refuse un fichier, il est converti par le FFmpeg fourni |

## Règles à connaître

- **Fermeture.** Lecture ou pause : la fenêtre se ferme, l'application reste près de l'horloge.
  Arrêt ou rien à lire : elle quitte. « Quitter Omnivia » arrête tout.
- **Playlists.** Ce ne sont pas des albums : elles ne touchent à aucun fichier. Une piste renommée
  ou déplacée est retrouvée par son contenu ; une piste supprimée reste listée « Fichier introuvable ».
- **Préférences.** Volume, répétition et aléatoire sont retenus ; chaque playlist garde les siens.
- **Pochette.** Celle enregistrée dans la piste, sinon l'image de couverture de son dossier.
- **Titre et artiste.** La saisie faite dans Omnivia passe avant l'étiquette du fichier.
- **Ordre des pistes.** Artiste, album, numéro, titre.
- **Conversion.** La copie temporaire est dans les données de l'application (`lecture`), une seule à
  la fois, effacée au démarrage. L'original n'est jamais modifié. Une longue piste convertie
  démarre avec un délai et occupe environ 10 Mo par minute.
- Modifier ou supprimer la piste en cours arrête d'abord sa lecture.
- Une vidéo lancée dans Omnivia ne met pas la musique en pause.

## FFmpeg

Programme séparé (`ffmpeg.exe`, 2,2 Mo), FFmpeg 8.0 non modifié, décodage audio seul, sous LGPL 2.1
ou plus récent. Construction reproductible : `packaging/ffmpeg/build.sh`. Il ne sert pas à la vidéo.
Les brevets de certains codecs (AAC, WMA) sont **à vérifier** avant toute diffusion à des tiers.

## Vérifié sous Linux

- 62 tests automatiques, dont la file de lecture, les playlists, la conversion par FFmpeg.
- 83 contrôles dans la vraie application, dont : lecture continue fenêtre fermée avec changement de
  piste, fermeture qui quitte sans musique, playlists retrouvées après relance. **Sous Linux le son
  est simulé** : rien n'a été entendu.
- Les dix formats demandés décodés par le FFmpeg réduit.

## À vérifier sous Windows

Double-cliquez d'abord `tester.cmd` : la série `9-lecteur` lit réellement chaque fichier de
`essai\audio` (volume faible) et indique « direct » ou « par FFmpeg ». Puis, à la main, avec
`essai\audio` copié dans votre dossier Musique :

| # | Action | Résultat attendu |
|---|---|---|
| 1 | Musique, « Tout lire » | Son audible, barre en bas, titre, artiste, album |
| 2 | Pause, reprise, déplacement dans la piste, volume | Tout répond |
| 3 | Suivant, précédent, laisser une piste finir | La suivante démarre seule |
| 4 | Répétition « piste » puis « liste », aléatoire | Comportement conforme |
| 5 | Créer une playlist, ajouter 3 pistes, monter, retirer, renommer | Liste à jour |
| 6 | Fermer la fenêtre pendant la lecture | La musique continue, icône près de l'horloge (peut-être sous « ^ ») |
| 7 | Menu de l'icône : pause, suivant, précédent, ouvrir | Chaque entrée agit ; la fenêtre revient avec la barre |
| 8 | Touches multimédias du clavier, panneau de volume de Windows | Pause et pistes pilotées, titre affiché |
| 9 | « Arrêter », puis fermer la fenêtre | Le programme quitte |
| 10 | Relancer, ouvrir la playlist | Ordre et préférences retrouvés |
| 11 | « Quitter Omnivia » pendant une lecture | La musique s'arrête, aucun `omnivia.exe` dans le Gestionnaire des tâches |

## Résultat sous Windows

Windows 10.0.26300.10251 : 68 tests réussis, 0 échec, et l'essai de volume réussi. Lecture réelle des
échantillons : MP3, OGG, WAV, FLAC, AAC, M4A, WMA, Opus et ALAC lus directement par Windows sur
cette machine ; AIFF par FFmpeg. Le propriétaire a déclaré tous les essais manuels réussis.

## Adaptations d'interface

Aperçu validé avant réalisation. Marquées `ds-adapt` : icônes de lecture, liste de pistes, pochette,
barre de lecture.
