# Omnivia

Application Windows de gestion de photos, vidéos et musiques. Les albums sont les
dossiers du disque, et rien n’est déplacé sans action de votre part.

**État : retouche, gestion des fichiers, partage et impression (étapes 07 et 08).** Les favoris et la
recherche restent à développer.

- [Analyse et architecture](docs/ARCHITECTURE.md)
- [Étapes 07 et 08 : retouche, fichiers, partage, impression et essais](docs/ETAPE-07-08.md)
- [Étape 06 : lecteur musical, playlists, arrière-plan et essais](docs/ETAPE-06.md)
- [Étape 05 : visionneuse, vidéo, diaporama, formats et essais](docs/ETAPE-05.md)
- [Étape 04 : albums, métadonnées, doublons et essais](docs/ETAPE-04.md)
- [Étape 03 : analyse, limites et essais](docs/ETAPE-03.md)
- [Étape 02 : fondations](docs/ETAPE-02.md)
- [Essayer les prototypes](docs/PROTOTYPES.md)
- [Règles suivies](RULES-CHECKLIST.md)

## Construire (Windows)
Prérequis : Rust 1.92 ou plus récent avec la chaîne MSVC, outils de génération C++, Windows SDK.

```bash
cargo test --workspace
```

```bash
cargo build --release -p omnivia
```

L’exécutable est produit dans `target/release/omnivia.exe`. Les prototypes : `-p omnivia-proto`.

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
| Police Inter (embarquée) | 6.0.2 | Typographie | OFL-1.1 |

Versions exactes dans `Cargo.lock`.

## Licence
MIT, © 2026 Nekotenshi.
