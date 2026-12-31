# Omnivia : notes pour Claude

Application Windows 11 de gestion de photos, vidéos et musiques (Rust, Tauri 2, interface
HTML/CSS/JS sans cadriciel). Version 2.1.0 : étapes 01 à 15 faites. État détaillé, problèmes connus et
suite proposée : `docs/RAPPORT-FINAL.md`.

## Façon de travailler voulue par le propriétaire

- Répondre et documenter en **français** ; identifiants de code en anglais ; commentaires et noms
  de tests en français.
- Avancer **par étapes**, chacune validée avant la suivante. Aucune fonction non demandée.
- Skills obligatoires : `personal-system-rules` et `personal-ui-design-system` (compte du
  propriétaire ; s'ils ne sont pas chargés, le dire). Aperçu et validation avant un nouvel écran.
  Ne rien dire « vérifié » sans l'avoir exécuté. Tenir `RULES-CHECKLIST.md` à jour avant le code.
- Claude lance les essais automatiques sous Windows (MSVC) et sous Linux (WSL Ubuntu 24.04) ; les
  essais manuels de l'interface Windows restent au propriétaire.
  Aucune vérification automatique sur GitHub (retirée le 31/12/2026, à la demande du propriétaire).
- **Claude gère le dépôt GitHub** (accord du propriétaire, 31/12/2026) : commits, envois, pull
  requests et fusion dans `main` une fois les essais réussis, sans demander. Jamais sans accord :
  envoi forcé, réécriture de l'historique, suppression de `main` ou du dépôt, publication d'une
  version.

## Décisions fixées à l'étape 01

Albums = dossiers physiques, aucun album virtuel. Aucun original déplacé ou écrasé sans action
explicite. Suppression = Corbeille de Windows, sinon refus. La musique continue fenêtre fermée.
Doublons par empreinte du contenu, jamais supprimés automatiquement.

## Structure

| Dossier | Rôle |
|---|---|
| `crates/core` | Règles pures (noms, dates, exclusions, file de lecture, mise en page) |
| `crates/store` | SQLite et migrations |
| `crates/indexer` | Analyse, surveillance, opérations sur les fichiers |
| `crates/media` | Métadonnées, miniatures, retouche |
| `crates/player` | Lecteur musical et conversion par FFmpeg |
| `crates/platform` | **Seul** code qui appelle Windows (`unsafe`) |
| `app` | Commandes Tauri |
| `legal` | CLUF en français et en anglais, lu par l'installateur et l'application |
| `ui` | Interface ; textes dans `ui/i18n` (français et anglais, mêmes clés) |

## Commandes

```bash
cargo test --workspace
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo build --release -p omnivia
```

Pour lire tous les formats audio, copier `ffmpeg.exe` à côté de `target\release\omnivia.exe`
(recette : `packaging/ffmpeg/`).

Installateur (`Omnivia-setup.exe`, Inno Setup 7) : `packaging/windows/build.ps1`. Pour l'essayer,
`-TestSuffix ' Essai'` produit une variante au nom, au dossier et aux données séparés.

Sous Linux ou WSL, essai de bout en bout (paquets `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`,
`libayatana-appindicator3-dev`, `webkit2gtk-driver`, `xvfb`, Node 22 ou plus récent, et `cargo install tauri-driver`) :

```bash
cargo build -p omnivia && dbus-run-session -- xvfb-run -a node tests/e2e/smoke.mjs
```

Variables d'essai, en version de développement seulement (voir `tests/e2e/smoke.mjs`) :
`OMNIVIA_DATA_DIR` (aussi en version finale), `OMNIVIA_TEST_TRASH`, `OMNIVIA_TEST_PICK`,
`OMNIVIA_TEST_SHARE`, `OMNIVIA_TEST_PRINT`, `OMNIVIA_FFMPEG`, `OMNIVIA_E2E_SIZE`.

## Pièges

- Le dépôt Git est au format **SHA-256** (Git 2.42 ou plus récent ; `actions/checkout` ne le gère
  pas).
- Une base ne se modifie que par une nouvelle migration `crates/store/src/schema_vN.sql`.
- Données de l'application : `%LOCALAPPDATA%\io.github.nekotenshi01.omnivia`.
