# Étape 03 : analyse et indexation

## Ce qui est fait

| Demande | Réalisation |
|---|---|
| Emplacements par défaut et ajoutés | Images, Vidéos, Musique de Windows, plus les dossiers choisis dans Paramètres |
| Exclusions | Dossier, nom (`*`, `?`), extension. Ce qui est exclu n'est ni lu, ni indexé, ni compté. Conflits signalés |
| Arborescence | Chaque dossier est un album, ses sous-dossiers des sous-albums. Rien n'est déplacé |
| Indexation | Chemin, nom, extension, taille, type, dates (création, modification, prise de vue), métadonnées, empreinte BLAKE3, état, dimensions et orientation pour les miniatures |
| Synchronisation | Nouveaux, modifiés, déplacés, renommés, supprimés, emplacements indisponibles, accès refusés |
| Performances | Un seul fil en priorité de fond, lots courts, annulation, reprise, fichiers inchangés jamais relus |

## Règles à connaître

- **Extensions reconnues.** Images : jpg jpeg png gif bmp webp tif tiff heic heif avif cr2 cr3 nef arw dng orf rw2 raf. Vidéos : mp4 m4v mov avi mkv wmv webm mpg mpeg 3gp mts m2ts. Audio : mp3 flac m4a aac ogg opus wav wma aif aiff. `.ts` est écarté, car c'est aussi une extension de code.
- **Ignorés** : fichiers et dossiers cachés ou système, raccourcis symboliques et jonctions.
- **OneDrive « en ligne uniquement »** : listé, jamais lu ni téléchargé.
- **Fichier disparu** : masqué tout de suite, oublié à l'analyse complète suivante.
- **Disque absent ou accès refusé** : ce qui était connu est conservé.
- **Annulation** : la surveillance s'arrête aussi, jusqu'à « Analyser maintenant » ou au redémarrage.
- **Exclusion ajoutée** : les entrées concernées sont retirées de l'index. Aucun fichier n'est touché.
- Une analyse complète est refaite toutes les 30 minutes, et au retour d'un disque.

## Limites

- Vidéos : durée lue pour MP4 et MOV ; pas de dimensions pour l'instant (à traiter avec les miniatures).
- Métadonnées : la position géographique n'est pas copiée dans la base.
- Les dates écrites dans les noms de fichiers ne sont pas encore interprétées.
- Pas de vignettes ni de visionneuse : « Albums et dossiers » est une liste de contrôle.
- Un disque amovible surveillé peut demander de quitter Omnivia avant d'être éjecté (à vérifier).

## Résultat sous Windows

Essai du propriétaire sur Windows 10.0.26300 : 37 tests automatiques réussis, 0 échec
(dont volume : 20 000 petits fichiers, inventaire 1,4 s, lecture 8,4 s), changement visible
après 1,1 s, essai manuel déclaré réussi.

## Tests automatiques sous Windows

Dans le paquet de tests, double-cliquez `tester.cmd`, puis renvoyez `rapport-tests.txt`.
Les essais créent leurs propres fichiers dans le dossier temporaire et les suppriment.
Un essai envoie un petit fichier `été à supprimer.txt` dans votre Corbeille.
Le rapport peut contenir des chemins avec votre nom de compte Windows.

## Essai manuel

Utilisez des copies de fichiers, pas vos originaux.

| # | Action | Résultat attendu |
|---|---|---|
| 1 | Lancer `omnivia.exe` | L'Accueil montre l'analyse puis les compteurs |
| 2 | Paramètres, ajouter un dossier (par exemple `C:\Image`) | Il apparaît, l'analyse repart |
| 3 | Exclure `C:\Image\Preuve` | Son contenu disparaît des dossiers et des compteurs |
| 4 | Créer `2025\Septembre 2025` et `2025\Août 2025` avec une image chacun | Albums et dossiers montre la même arborescence |
| 5 | Dans l'Explorateur : ajouter, renommer, déplacer puis supprimer un fichier | La liste suit en quelques secondes |
| 6 | Copier un fichier sous un autre nom | « Contenus en double » augmente |
| 7 | Ajouter un gros dossier, puis « Annuler l'analyse », puis « Analyser maintenant » | L'analyse s'arrête puis reprend |
| 8 | Débrancher un disque ajouté, puis le rebrancher | « Introuvable », puis les fichiers reviennent |
| 9 | Ajouter un dossier OneDrive avec un fichier « en ligne uniquement » | Compté comme non lu, sans téléchargement |

## Adaptations d'interface à valider

Carte « Analyse » avec barre d'avancement, fil de navigation en boutons et lignes de dossiers et de fichiers.

## Tests sous Linux

```bash
cargo test -p omnivia-core -p omnivia-store -p omnivia-indexer
```

```bash
OMNIVIA_VOLUME=100000 cargo test --release -p omnivia-indexer --test indexer volume -- --ignored --nocapture
```
