# Omnivia

Application Windows de gestion de photos, vidéos et musiques. Les albums sont les
dossiers du disque, et rien n’est déplacé sans action de votre part.

**État : version 2.1.0 (étape 15).** Nouveautés : [historique des versions](CHANGELOG.md).

## Installer
Lancer `Omnivia-setup.exe` (Windows 11, 64 bits). Ni droits d’administrateur ni Internet ; FFmpeg
est compris. L’installateur n’est pas signé : Windows peut afficher « Windows a protégé votre
ordinateur ». Comparer d’abord l’empreinte SHA-256 du fichier avec celle fournie à côté.

Désinstaller : Paramètres de Windows, Applications, Applications installées. Vos photos, vidéos et
musiques ne sont jamais touchées. Les données d’Omnivia (favoris, notes, réglages, copies des
originaux avant retouche) sont gardées, sauf si vous demandez de les mettre à la Corbeille.

- [Rapport final de la bêta : état, problèmes connus, performances](docs/RAPPORT-FINAL.md)
- [Analyse et architecture](docs/ARCHITECTURE.md)
- [Étapes 07 et 08 : retouche, fichiers, partage, impression et essais](docs/ETAPE-07-08.md)
- [Étape 06 : lecteur musical, playlists, arrière-plan et essais](docs/ETAPE-06.md)
- [Étape 05 : visionneuse, vidéo, diaporama, formats et essais](docs/ETAPE-05.md)
- [Étape 04 : albums, métadonnées, doublons et essais](docs/ETAPE-04.md)
- [Étape 03 : analyse, limites et essais](docs/ETAPE-03.md)
- [Étape 02 : fondations](docs/ETAPE-02.md)
- [Règles suivies](RULES-CHECKLIST.md)

## Construire (Windows)
Prérequis : Rust 1.92 ou plus récent avec la chaîne MSVC, outils de génération C++, Windows SDK.

```bash
cargo test --workspace
```

```bash
cargo build --release -p omnivia
```

L’exécutable est produit dans `target/release/omnivia.exe`.

Installateur (il faut aussi [Inno Setup 7](https://jrsoftware.org/isinfo.php), Node 22 ou plus
récent, Edge ou Chrome, et `ffmpeg.exe` construit par `packaging/ffmpeg/build.sh`) :

```bash
powershell -ExecutionPolicy RemoteSigned -File packaging/windows/build.ps1 -Ffmpeg CHEMIN/ffmpeg.exe -FfmpegLicense CHEMIN/FFmpeg-LGPL-2.1.txt
```

Il est produit dans `target/installateur`, avec son empreinte. Ses couleurs et ses images sont lues
dans l’interface par `packaging/windows/visuals.mjs`.

Essai de bout en bout (sous Linux, avec WebKitWebDriver, `tauri-driver` et Xvfb) :

```bash
cargo build -p omnivia && dbus-run-session -- xvfb-run -a node tests/e2e/smoke.mjs
```

## Dépendances directes

| Nom | Branche | Rôle | Licence |
|---|---|---|---|
| tauri, tauri-build | 2 | Application | Apache-2.0 ou MIT |
| tauri-plugin-dialog | 2 | Choix de fichier | Apache-2.0 ou MIT |
| windows, windows-core, windows-collections | 0.61, 0.61, 0.2 | API Windows | MIT ou Apache-2.0 |
| serde, serde_json | 1 | Échanges avec l’interface | MIT ou Apache-2.0 |
| thiserror | 2 | Erreurs | MIT ou Apache-2.0 |
| tauri-plugin-single-instance | 2 | Instance unique | Apache-2.0 ou MIT |
| rusqlite (SQLite inclus), rusqlite_migration | 0.41, 2.7 | Base et migrations | MIT, Apache-2.0 ; SQLite : domaine public |
| blake3 | 1 | Empreintes | CC0 ou Apache-2.0 |
| notify | 9 | Surveillance | CC0-1.0 |
| lofty, kamadak-exif, imagesize | 0.26, 0.6, 0.15 | Métadonnées | MIT ou Apache-2.0, BSD-2-Clause, MIT |
| image | 0.25 | Miniatures et conversion d’affichage | MIT ou Apache-2.0 |
| roxmltree | 0.21 | Lecture XMP | MIT ou Apache-2.0 |
| FFmpeg (programme séparé, audio seul) | 8.0 | Formats que Windows n’ouvre pas | LGPL 2.1 ou plus récent |
| Police Hanken Grotesk (embarquée) | variable | Typographie | OFL-1.1 |

Versions exactes dans `Cargo.lock`.

## Licence
MIT, © 2026 Nekotenshi. L’installateur présente aussi un [contrat de licence](legal/CLUF.fr.txt), modèle non
validé par un professionnel du droit ; en cas de contradiction, la licence MIT l’emporte.
