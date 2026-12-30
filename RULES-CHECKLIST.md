# Checklist : Omnivia
Date : 30/12/2026 · Portée : étape 05 (visualisation et diaporama)

## 1. Profil
Application de bureau Windows 11, niveau Complexe (L). Données personnelles locales. Aucun réseau. Utilisateur : le propriétaire, puis des proches. Interface en français. Skill `personal-ui-design-system` : disponible (chargé à l’étape 01).

## 2. Critères (DEV-10)
| Fonction | Critère | Résultat |
|---|---|---|
| Visionneuse | Navigation, plein écran, zoom, rotation d’affichage, informations, accès à l’album | VÉRIFIÉ sous Linux : smoke.mjs ; essais 1 à 5 de docs/ETAPE-05.md validés par le propriétaire |
| Vidéo | Lecture, pause, arrêt, barre, volume, plein écran, reprise ; format illisible proposé au lecteur par défaut | VÉRIFIÉ : essais 6 à 8 validés par le propriétaire sous Windows ; repli et mémorisation vérifiés (smoke.mjs, cargo test) |
| Diaporama | Récursif au choix, ordre alphabétique, chronologique ou aléatoire | VÉRIFIÉ sous Linux : cargo test (viewing.rs), smoke.mjs |
| Formats | Liste demandée, limites de codecs indiquées | Essais validés par le propriétaire sous Windows, sans relevé par format ; décodage de chaque format d’image contrôlé sous Linux |
| Miniatures | En cache, refaites si le fichier change | VÉRIFIÉ sous Linux : cache nommé par empreinte du contenu, mesure 107 ms puis moins de 1 ms |

Hors périmètre : lecteur de musique (étape suivante), favoris, recherche, conversion de formats.

## 3. Risques (SEC-16)
- Suppression définitive involontaire : REL-03, SEC-12.
- Fichier piégé décodé pour les métadonnées ou miniatures : mémoire bornée, arrêt du décodage sans arrêt de l’application.
- Écriture dans un fichier qui l’abîme : copie vérifiée, original sauvegardé (REL-02).
- Dépendance vulnérable : SEC-07.

## 4. Règles
| ID | Statut | Applicable | Justification | Implémentation | Test de validation | Résultat |
|---|---|---|---|---|---|---|
| LEG-01 | REQUIS | oui | Usage personnel, données locales, aucune collecte | Section Profil | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DOC-02 | REQUIS | oui | Dépendances tierces | Licences notées dans docs/ARCHITECTURE.md §7 | Relecture des licences de Cargo.lock | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-01 | REQUIS | oui | Dépôt public | Aucun secret utilisé | Recherche de secrets (scan_project.py) | VÉRIFIÉ : scan_project.py, 0 erreur |
| SEC-02 | REQUIS | oui | Chemins et fichiers choisis par l’utilisateur | La page ne désigne les fichiers que par identifiant ; texte affiché sans innerHTML | Tests de refus | VÉRIFIÉ : cargo test (noms refusés) et smoke.mjs (aucun balisage injecté) |
| SEC-03 | REQUIS | oui | Application de bureau | Aucune élévation | Lancement en compte standard | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-07 | REQUIS | oui | Dépendances | Cargo.lock versionné ; bibliothèque EXIF écartée (RUSTSEC-2026-0194 et 0195) | cargo audit | VÉRIFIÉ : cargo audit, 0 vulnérabilité, 4 avis « non maintenu » |
| SEC-09 | REQUIS | oui | Messages et journaux | Aucun journal persistant dans les prototypes | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-12 | DÉFAUT | oui | Suppression | Refus si la Corbeille n’est pas garantie | Test du partage réseau | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-16 | REQUIS | oui | Risques ci-dessous | Section Risques | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| REL-01 | REQUIS | oui | Appels Windows faillibles | Erreurs remontées à l’interface en français | cargo clippy, tests | VÉRIFIÉ : smoke.mjs (messages d’erreur), clippy |
| REL-02 | REQUIS | oui | Fichiers personnels | Écriture sur copie vérifiée, original sauvegardé, aucun écrasement au renommage | cargo test | VÉRIFIÉ : cargo test sous Linux ; tester.cmd sous Windows (remplacement et renommage sans écrasement) |
| REL-03 | REQUIS | oui | Corbeille | Contrôle préalable et contrôle par le shell ; une autre copie exigée | Tests crates/platform et indexer | VÉRIFIÉ : tester.cmd sous Windows (envoi à la Corbeille, partage réseau refusé) |
| REL-11 | REQUIS | oui | Prototypes | Demande de l’étape 05, rien d’autre | Relecture | NON VÉRIFIÉ : relecture par le propriétaire |
| REL-14 | DÉFAUT | oui | Résident en zone de notification | Menu Quitter | Essai manuel | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-03 | REQUIS | oui | Moteur d’analyse | Métadonnées, organisation et interface testées sur de vrais fichiers | cargo test, smoke.mjs, docs/ETAPE-05.md | VÉRIFIÉ : cargo test sous Linux (53 tests), smoke.mjs (71 contrôles), tester.cmd sous Windows (58 tests et volume) |
| DEV-05 | REQUIS | oui | Objets COM et WinRT | Libération par Drop | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-09 | REQUIS | oui | Niveau Complexe (L) | Section Profil | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-10 | REQUIS | oui | Critères de l’étape 02 | Section Critères | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| ARC-01 | REQUIS | oui | Fondations modulaires | core, store, platform, app, ui | Relecture | VÉRIFIÉ : structure de docs/ETAPE-02.md |
| TEC-01 | REQUIS | oui | Nouveau projet | docs/ARCHITECTURE.md §2.1 | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| TEC-06 | REQUIS | oui | Nouvelles dépendances | Versions vérifiées sur crates.io | cargo info, cargo audit | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| TEC-08 | REQUIS SI APPLICABLE | oui | Rust, appels unsafe vers Windows | unsafe limité à crates/platform | cargo clippy | VÉRIFIÉ : cargo clippy --target x86_64-pc-windows-gnu -D warnings, sans alerte |
| MNT-01 | REQUIS | oui | Dépôt public | README | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| MNT-05 | DÉFAUT | oui | Tests adaptés | Tests d’intégration sous Windows | cargo test dans la CI | VÉRIFIÉ : cargo test et smoke.mjs |
| WIN-09 | REQUIS | oui | Aucune élévation | Niveau asInvoker par défaut | Essai manuel | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| WIN-13 | REQUIS | oui | Protections Windows | Aucune modification de protection | scan_project.py | VÉRIFIÉ : scan_project.py, 0 erreur |
| INS-07 | REQUIS | oui | Protections Windows | Aucun contournement | scan_project.py | VÉRIFIÉ : scan_project.py, 0 erreur |
| VAL-01 | REQUIS | oui | Preuves | Résultats notés avec leur commande | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| VAL-04 | REQUIS | oui | Environnement Linux | CI Windows et essais manuels | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| VAL-08 | REQUIS | oui | Transparence | Section Hypothèses | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| LOC-09 | REQUIS | oui | Accents et Unicode | Chemins OsString, UTF-8 | Test avec nom accentué | VÉRIFIÉ : cargo test (nom accentué avec emoji) |
| UIX-01 | REQUIS SI APPLICABLE | oui | Interface d’essai | Assets du design system copiés sans modification | check_conformity.py | VÉRIFIÉ : check_conformity.py, 0 erreur |
| UIX-03 | REQUIS SI APPLICABLE | oui | Skill d’interface | Skill chargé à l’étape 01 | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-04 | REQUIS SI APPLICABLE | Non applicable | aucune communication réseau | - | - | Non applicable |
| SEC-05 | REQUIS SI APPLICABLE | Non applicable | aucun compte | - | - | Non applicable |
| SEC-10 | REQUIS SI APPLICABLE | Non applicable | pas d’application web | - | - | Non applicable |
| SEC-11 | REQUIS SI APPLICABLE | Non applicable | aucun service | - | - | Non applicable |
| WIN-01 | DÉFAUT | Non applicable | installateur prévu à l’étape 14 | - | - | Non applicable |
| LEG-02 | REQUIS SI APPLICABLE | Non applicable | aucune donnée enregistrée par les prototypes | - | - | Non applicable |

| LOC-01 | DÉFAUT | oui | Demandé par la règle | ui/i18n/fr.js et en.js | smoke.mjs (bascule en anglais) | VÉRIFIÉ : smoke.mjs |
| REL-08 | REQUIS SI APPLICABLE | oui | Base versionnée | rusqlite_migration | cargo test | VÉRIFIÉ : cargo test |
| DSK-01 | REQUIS | oui | Données hors installation | app_local_data_dir | Essai Windows | NON VÉRIFIÉ : essai Windows |
| DSK-06 | OPTIONNEL | oui | Base partagée | Plugin instance unique | docs/ETAPE-02.md ligne 9 | NON VÉRIFIÉ : essai Windows |

## 5. Hypothèses et points ouverts
- Q4 à Q7, Q9 et Q10 : hypothèses de docs/ARCHITECTURE.md §11.
- Préférence Windows « réduire les animations » non suivie automatiquement (A11Y-04) : à décider.
- Lecteur d’écran et mise à l’échelle 150 à 200 % : NON VÉRIFIÉ.
