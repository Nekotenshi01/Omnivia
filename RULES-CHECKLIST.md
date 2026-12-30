# Checklist : Omnivia
Date : 30/12/2026 · Portée : étape 02 (prototypes)

## 1. Profil
Application de bureau Windows 11, niveau Complexe (L). Données personnelles locales. Aucun réseau. Utilisateur : le propriétaire, puis des proches. Interface en français. Skill `personal-ui-design-system` : disponible (chargé à l’étape 01).

## 2. Critères de l’étape 02 (DEV-10)
| Fonction | Critère | Résultat |
|---|---|---|
| Audio | La musique continue quand la fenêtre est fermée | NON VÉRIFIÉ : essai Windows ou CI à lancer (docs/PROTOTYPES.md) |
| Corbeille | Fichier restaurable ; refus sur un partage réseau | NON VÉRIFIÉ : essai Windows ou CI à lancer (docs/PROTOTYPES.md) |
| Partage et impression | Les fenêtres de Windows s’ouvrent | NON VÉRIFIÉ : essai Windows ou CI à lancer (docs/PROTOTYPES.md) |
| Formats | Tableau des formats lisibles rempli | NON VÉRIFIÉ : essai Windows ou CI à lancer (docs/PROTOTYPES.md) |

Hors périmètre : base de données, indexation, interface finale, installateur.

## 3. Risques (SEC-16)
- Suppression définitive involontaire : REL-03, SEC-12.
- Fichier piégé ouvert par les prototypes : fichiers choisis par l’utilisateur seulement, décodage par Windows et WebView2.
- Dépendance vulnérable : SEC-07.

## 4. Règles
| ID | Statut | Applicable | Justification | Implémentation | Test de validation | Résultat |
|---|---|---|---|---|---|---|
| LEG-01 | REQUIS | oui | Usage personnel, données locales, aucune collecte | Section Profil | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DOC-02 | REQUIS | oui | Dépendances tierces | Licences notées dans docs/ARCHITECTURE.md §7 | Relecture des licences de Cargo.lock | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-01 | REQUIS | oui | Dépôt public | Aucun secret utilisé | Recherche de secrets (scan_project.py) | VÉRIFIÉ : scan_project.py, 0 erreur |
| SEC-02 | REQUIS | oui | Chemins et fichiers choisis par l’utilisateur | Chemins conservés côté Rust, jamais fournis par la page | Tests de refus | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-03 | REQUIS | oui | Application de bureau | Aucune élévation | Lancement en compte standard | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-07 | REQUIS | oui | Dépendances | Cargo.lock versionné | cargo audit dans la CI | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-09 | REQUIS | oui | Messages et journaux | Aucun journal persistant dans les prototypes | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-12 | DÉFAUT | oui | Suppression | Refus si la Corbeille n’est pas garantie | Test du partage réseau | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-16 | REQUIS | oui | Risques ci-dessous | Section Risques | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| REL-01 | REQUIS | oui | Appels Windows faillibles | Erreurs remontées à l’interface en français | cargo clippy, tests | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| REL-02 | REQUIS | oui | Fichiers personnels | Aucune écriture dans les fichiers de l’utilisateur | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| REL-03 | REQUIS | oui | Corbeille | Contrôle préalable et contrôle par le shell | Tests crates/platform | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| REL-11 | REQUIS | oui | Prototypes | Cinq risques, rien d’autre | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| REL-14 | DÉFAUT | oui | Résident en zone de notification | Menu Quitter | Essai manuel | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-03 | REQUIS | oui | Prototypes | Tests automatisés quand possible, procédure sinon | cargo test, docs/PROTOTYPES.md | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-05 | REQUIS | oui | Objets COM et WinRT | Libération par Drop | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-09 | REQUIS | oui | Niveau Complexe (L) | Section Profil | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-10 | REQUIS | oui | Critères de l’étape 02 | Section Critères | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| ARC-01 | REQUIS | oui | Étape de prototypes | Une crate plateforme et une application d’essai | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| TEC-01 | REQUIS | oui | Nouveau projet | docs/ARCHITECTURE.md §2.1 | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| TEC-06 | REQUIS | oui | Nouvelles dépendances | Versions vérifiées sur crates.io | cargo info, cargo audit | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| TEC-08 | REQUIS SI APPLICABLE | oui | Rust, appels unsafe vers Windows | unsafe limité à crates/platform | cargo clippy | VÉRIFIÉ : cargo clippy --target x86_64-pc-windows-gnu -D warnings, sans alerte |
| MNT-01 | REQUIS | oui | Dépôt public | README | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| MNT-05 | DÉFAUT | oui | Tests adaptés | Tests d’intégration sous Windows | cargo test dans la CI | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| WIN-09 | REQUIS | oui | Aucune élévation | Niveau asInvoker par défaut | Essai manuel | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| WIN-13 | REQUIS | oui | Protections Windows | Aucune modification de protection | scan_project.py | VÉRIFIÉ : scan_project.py, 0 erreur |
| INS-07 | REQUIS | oui | Protections Windows | Aucun contournement | scan_project.py | VÉRIFIÉ : scan_project.py, 0 erreur |
| VAL-01 | REQUIS | oui | Preuves | Résultats notés avec leur commande | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| VAL-04 | REQUIS | oui | Environnement Linux | CI Windows et essais manuels | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| VAL-08 | REQUIS | oui | Transparence | Section Hypothèses | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| LOC-09 | REQUIS | oui | Accents et Unicode | Chemins OsString, UTF-8 | Test avec nom accentué | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| UIX-01 | REQUIS SI APPLICABLE | oui | Interface d’essai | Assets du design system copiés sans modification | check_conformity.py | VÉRIFIÉ : check_conformity.py, 0 erreur |
| UIX-03 | REQUIS SI APPLICABLE | oui | Skill d’interface | Skill chargé à l’étape 01 | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-04 | REQUIS SI APPLICABLE | Non applicable | aucune communication réseau | - | - | Non applicable |
| SEC-05 | REQUIS SI APPLICABLE | Non applicable | aucun compte | - | - | Non applicable |
| SEC-10 | REQUIS SI APPLICABLE | Non applicable | pas d’application web | - | - | Non applicable |
| SEC-11 | REQUIS SI APPLICABLE | Non applicable | aucun service | - | - | Non applicable |
| WIN-01 | DÉFAUT | Non applicable | installateur prévu à l’étape 14 | - | - | Non applicable |
| LOC-01 | DÉFAUT | Non applicable | prototypes en français seulement, architecture prévue à l’étape 03 | - | - | Non applicable |
| LEG-02 | REQUIS SI APPLICABLE | Non applicable | aucune donnée enregistrée par les prototypes | - | - | Non applicable |

## 5. Hypothèses et points ouverts
- Q4 à Q7, Q9 et Q10 : hypothèses de docs/ARCHITECTURE.md §11.
- Police Inter non embarquée dans les prototypes : à faire à l’étape 03.
