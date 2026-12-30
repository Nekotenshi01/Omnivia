# Omnivia

Application Windows de gestion de photos, vidéos et musiques. Les albums sont les
dossiers du disque, et rien n’est déplacé sans action de votre part.

**État : fondations (étape 02).** Navigation, paramètres et emplacements fonctionnent ; aucune
analyse de fichiers pour l’instant.

- [Analyse et architecture](docs/ARCHITECTURE.md)
- [Étape 02 : contenu et essai](docs/ETAPE-02.md)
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
| rusqlite (SQLite inclus), rusqlite_migration | 0.40, 2.6 | Base et migrations | MIT, Apache-2.0 ; SQLite : domaine public |
| Police Inter (embarquée) | 6.0.2 | Typographie | OFL-1.1 |

Versions exactes dans `Cargo.lock`.

## Licence
MIT, © 2026 Nekotenshi.
