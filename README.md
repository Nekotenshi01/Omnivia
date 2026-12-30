# Omnivia

Application Windows de gestion de photos, vidéos et musiques. Les albums sont les
dossiers du disque, et rien n’est déplacé sans action de votre part.

**État : prototypes (étape 02).** L’application n’est pas encore utilisable au quotidien.

- [Analyse et architecture](docs/ARCHITECTURE.md)
- [Essayer les prototypes](docs/PROTOTYPES.md)
- [Règles suivies](RULES-CHECKLIST.md)

## Construire (Windows)
Prérequis : Rust 1.92 ou plus récent avec la chaîne MSVC, outils de génération C++, Windows SDK.

```bash
cargo test --workspace
```

```bash
cargo build --release -p omnivia-proto
```

L’exécutable est produit dans `target/release/omnivia-proto.exe`.

## Dépendances directes

| Nom | Branche | Rôle | Licence |
|---|---|---|---|
| tauri, tauri-build | 2 | Application et zone de notification | Apache-2.0 ou MIT |
| tauri-plugin-dialog | 2 | Choix de fichier | Apache-2.0 ou MIT |
| windows, windows-core, windows-collections | 0.61, 0.61, 0.2 | API Windows | MIT ou Apache-2.0 |
| serde, serde_json | 1 | Échanges avec l’interface | MIT ou Apache-2.0 |
| thiserror | 2 | Erreurs | MIT ou Apache-2.0 |

Versions exactes dans `Cargo.lock`.

## Licence
MIT, © 2026 Nekotenshi.
