# Checklist : Omnivia
Date : 30/12/2026 · Portée : étape 02 (prototypes)

## 1. Profil
Application de bureau Windows 11, niveau Complexe (L). Données personnelles locales. Aucun réseau. Utilisateur : le propriétaire, puis des proches. Interface en français. Skill `personal-ui-design-system` : disponible (chargé à l’étape 01).

## 2. Critères de l’étape 02 (DEV-10)
| Fonction | Critère | Résultat |
|---|---|---|
| Audio | La musique continue quand la fenêtre est fermée | À FAIRE |
| Corbeille | Fichier restaurable ; refus sur un partage réseau | À FAIRE |
| Partage et impression | Les fenêtres de Windows s’ouvrent | À FAIRE |
| Formats | Tableau des formats lisibles rempli | À FAIRE |

Hors périmètre : base de données, indexation, interface finale, installateur.

## 3. Risques (SEC-16)
- Suppression définitive involontaire : REL-03, SEC-12.
- Fichier piégé ouvert par les prototypes : fichiers choisis par l’utilisateur seulement, décodage par Windows et WebView2.
- Dépendance vulnérable : SEC-07.

## 4. Règles
| ID | Statut | Applicable | Justification | Implémentation | Test de validation | Résultat |
|---|---|---|---|---|---|---|
| LEG-01 | REQUIS | oui | Usage personnel, données locales, aucune collecte | Section Profil | Relecture | À FAIRE |
| DOC-02 | REQUIS | oui | Dépendances tierces | Licences notées dans docs/ARCHITECTURE.md §7 | Relecture des licences de Cargo.lock | À FAIRE |
| SEC-01 | REQUIS | oui | Dépôt public | Aucun secret utilisé | Recherche de secrets (scan_project.py) | À FAIRE |
| SEC-02 | REQUIS | oui | Chemins et fichiers choisis par l’utilisateur | Chemins conservés côté Rust, jamais fournis par la page | Tests de refus | À FAIRE |
| SEC-03 | REQUIS | oui | Application de bureau | Aucune élévation | Lancement en compte standard | À FAIRE |
| SEC-07 | REQUIS | oui | Dépendances | Cargo.lock versionné | cargo audit dans la CI | À FAIRE |
| SEC-09 | REQUIS | oui | Messages et journaux | Aucun journal persistant dans les prototypes | Relecture | À FAIRE |
| SEC-12 | DÉFAUT | oui | Suppression | Refus si la Corbeille n’est pas garantie | Test du partage réseau | À FAIRE |
| SEC-16 | REQUIS | oui | Risques ci-dessous | Section Risques | Relecture | À FAIRE |
| REL-01 | REQUIS | oui | Appels Windows faillibles | Erreurs remontées à l’interface en français | cargo clippy, tests | À FAIRE |
| REL-02 | REQUIS | oui | Fichiers personnels | Aucune écriture dans les fichiers de l’utilisateur | Relecture | À FAIRE |
| REL-03 | REQUIS | oui | Corbeille | Contrôle préalable et contrôle par le shell | Tests crates/platform | À FAIRE |
| REL-11 | REQUIS | oui | Prototypes | Cinq risques, rien d’autre | Relecture | À FAIRE |
| REL-14 | DÉFAUT | oui | Résident en zone de notification | Menu Quitter | Essai manuel | À FAIRE |
| DEV-03 | REQUIS | oui | Prototypes | Tests automatisés quand possible, procédure sinon | cargo test, docs/PROTOTYPES.md | À FAIRE |
| DEV-05 | REQUIS | oui | Objets COM et WinRT | Libération par Drop | Relecture | À FAIRE |
| DEV-09 | REQUIS | oui | Niveau Complexe (L) | Section Profil | Relecture | À FAIRE |
| DEV-10 | REQUIS | oui | Critères de l’étape 02 | Section Critères | Relecture | À FAIRE |
| ARC-01 | REQUIS | oui | Étape de prototypes | Une crate plateforme et une application d’essai | Relecture | À FAIRE |
| TEC-01 | REQUIS | oui | Nouveau projet | docs/ARCHITECTURE.md §2.1 | Relecture | À FAIRE |
| TEC-06 | REQUIS | oui | Nouvelles dépendances | Versions vérifiées sur crates.io | cargo info, cargo audit | À FAIRE |
| TEC-08 | REQUIS SI APPLICABLE | oui | Rust, appels unsafe vers Windows | unsafe limité à crates/platform | cargo clippy | À FAIRE |
| MNT-01 | REQUIS | oui | Dépôt public | README | Relecture | À FAIRE |
| MNT-05 | DÉFAUT | oui | Tests adaptés | Tests d’intégration sous Windows | cargo test dans la CI | À FAIRE |
| WIN-09 | REQUIS | oui | Aucune élévation | Niveau asInvoker par défaut | Essai manuel | À FAIRE |
| WIN-13 | REQUIS | oui | Protections Windows | Aucune modification de protection | scan_project.py | À FAIRE |
| INS-07 | REQUIS | oui | Protections Windows | Aucun contournement | scan_project.py | À FAIRE |
| VAL-01 | REQUIS | oui | Preuves | Résultats notés avec leur commande | Relecture | À FAIRE |
| VAL-04 | REQUIS | oui | Environnement Linux | CI Windows et essais manuels | Relecture | À FAIRE |
| VAL-08 | REQUIS | oui | Transparence | Section Hypothèses | Relecture | À FAIRE |
| LOC-09 | REQUIS | oui | Accents et Unicode | Chemins OsString, UTF-8 | Test avec nom accentué | À FAIRE |
| UIX-01 | REQUIS SI APPLICABLE | oui | Interface d’essai | Assets du design system copiés sans modification | check_conformity.py | À FAIRE |
| UIX-03 | REQUIS SI APPLICABLE | oui | Skill d’interface | Skill chargé à l’étape 01 | Relecture | À FAIRE |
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
