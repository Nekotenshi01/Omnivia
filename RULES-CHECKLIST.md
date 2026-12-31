# Checklist : Omnivia
Date : 31/12/2026 · Portée : étapes 09 à 12 (audit, ménage, collections, installateur), à la demande du propriétaire

## 1. Profil
Application de bureau Windows 11, niveau Complexe (L). Données personnelles locales. Aucun réseau dans Omnivia : LocalSend, Gmail et le partage Windows envoient eux-mêmes. Utilisateur : le propriétaire, puis des proches. Interface en français. Skill `personal-ui-design-system` : disponible (chargé à l’étape 01).

## 2. Critères (DEV-10)
| Fonction | Critère | Résultat |
|---|---|---|
| Tests fonctionnels | Les 17 domaines demandés contrôlés | VÉRIFIÉ sous Linux : cargo test (71), smoke.mjs (103) ; Windows : cargo test (MSVC) et essais manuels de l’étape 09 déclarés réussis par le propriétaire |
| Robustesse | Fichiers abîmés, accès refusé, disque retiré, volume, interruption, base endommagée, simultanéité, reprise | VÉRIFIÉ sous Linux : tests robustesse.rs, arrêts brutaux, smoke.mjs ; accès refusé : tester.cmd sous Windows |
| Performances | Mesurées, sans sacrifier la sûreté des fichiers | VÉRIFIÉ sous Linux : tests/perf/mesure.mjs ; NON VÉRIFIÉ sous Windows |
| Qualité | Interface conforme, éléments inutiles retirés, erreurs journalisées | VÉRIFIÉ : check_conformity.py, clippy, captures à trois tailles |
| Rapport final | Terminé, incomplet, tests, problèmes, dépendances, performances, suite | docs/RAPPORT-FINAL.md |
| Étape 10 : ménage | Cache et sauvegardes bornés, copies de travail abandonnées retirées, rien d’autre | VÉRIFIÉ : cargo test (menage.rs) sous Windows et Linux |
| Étape 11 : Recherche, Favoris, Récents | Conformes à l’aperçu validé par le propriétaire le 31/12/2026 | VÉRIFIÉ : cargo test (collections.rs) sous Windows et Linux, smoke.mjs (114) à trois tailles, check_conformity.py |
| Étape 12 : installateur | Installe, met à jour et retire Omnivia sans administrateur, données gardées, PC rendu comme avant | VÉRIFIÉ sous Windows : essais décrits dans docs/RAPPORT-FINAL.md |

Hors périmètre : journal d’opérations (signalé comme incomplet) ; décision en attente du propriétaire.

## 3. Risques (SEC-16)
- Suppression définitive involontaire : REL-03, SEC-12.
- Fichier piégé décodé pour les métadonnées ou miniatures : mémoire bornée, arrêt du décodage sans arrêt de l’application.
- Écriture dans un fichier qui l’abîme : copie vérifiée, original sauvegardé (REL-02).
- Dépendance vulnérable : SEC-07.
- Déplacement interrompu : la source reste en place tant que la copie n’est pas vérifiée.
- Partage d’une photo contenant sa position : signalé avant l’envoi.
- Image démesurée à retoucher : mémoire bornée.

## 4. Règles
| ID | Statut | Applicable | Justification | Implémentation | Test de validation | Résultat |
|---|---|---|---|---|---|---|
| LEG-01 | REQUIS | oui | Usage personnel, données locales, aucune collecte | Section Profil | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DOC-02 | REQUIS | oui | Dépendances tierces, dont FFmpeg (LGPL, programme séparé ; brevets AAC, WMA : à vérifier avant diffusion) | Licences notées dans docs/ARCHITECTURE.md §7 | Relecture des licences de Cargo.lock | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-01 | REQUIS | oui | Dépôt public | Aucun secret utilisé | Recherche de secrets (scan_project.py) | VÉRIFIÉ : scan_project.py, 0 erreur |
| SEC-02 | REQUIS | oui | Chemins et fichiers choisis par l’utilisateur | La page ne désigne les fichiers que par identifiant ; texte affiché sans innerHTML | Tests de refus | VÉRIFIÉ : cargo test (noms refusés) et smoke.mjs (aucun balisage injecté) |
| SEC-03 | REQUIS | oui | Application de bureau | Aucune élévation | Lancement en compte standard | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-07 | REQUIS | oui | Dépendances | Cargo.lock versionné ; bibliothèque EXIF écartée (RUSTSEC-2026-0194 et 0195) | cargo audit | VÉRIFIÉ : cargo audit, 0 vulnérabilité, 4 avis « non maintenu » |
| SEC-09 | REQUIS | oui | Messages et journaux | Journal local borné, sans chemin ni contenu personnel | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-12 | DÉFAUT | oui | Suppression | Refus si la Corbeille n’est pas garantie | Test du partage réseau | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| SEC-16 | REQUIS | oui | Risques ci-dessous | Section Risques | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| REL-01 | REQUIS | oui | Appels Windows faillibles | Erreurs remontées à l’interface en français | cargo clippy, tests | VÉRIFIÉ : smoke.mjs (messages d’erreur), clippy |
| REL-02 | REQUIS | oui | Fichiers personnels | Écriture sur copie vérifiée, original sauvegardé, aucun écrasement au renommage | cargo test | VÉRIFIÉ : cargo test sous Linux ; tester.cmd sous Windows (remplacement et renommage sans écrasement) |
| REL-03 | REQUIS | oui | Corbeille | Contrôle préalable et contrôle par le shell ; une autre copie exigée | Tests crates/platform et indexer | VÉRIFIÉ à l’étape 06 : tester.cmd sous Windows (envoi à la Corbeille, partage réseau refusé) ; à rejouer pour les nouvelles actions |
| REL-11 | REQUIS | oui | Prototypes | Demandes des étapes 07 et 08, rien d’autre | Relecture | NON VÉRIFIÉ : relecture par le propriétaire |
| REL-14 | DÉFAUT | oui | Résident en zone de notification | Menu Quitter | Essai manuel | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-03 | REQUIS | oui | Moteur d’analyse | Métadonnées, organisation et interface testées sur de vrais fichiers | cargo test, smoke.mjs, docs/RAPPORT-FINAL.md | VÉRIFIÉ : cargo test sous Linux (71 tests), smoke.mjs (103 contrôles) |
| DEV-05 | REQUIS | oui | Objets COM et WinRT | Libération par Drop | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-09 | REQUIS | oui | Niveau Complexe (L) | Section Profil | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| DEV-10 | REQUIS | oui | Critères de l’étape 02 | Section Critères | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| ARC-01 | REQUIS | oui | Fondations modulaires | core, store, platform, app, ui | Relecture | VÉRIFIÉ : structure de docs/ETAPE-02.md |
| TEC-01 | REQUIS | oui | Nouveau projet | docs/ARCHITECTURE.md §2.1 | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| TEC-06 | REQUIS | oui | Nouvelles dépendances | Versions vérifiées sur crates.io | cargo info, cargo audit | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| TEC-08 | REQUIS SI APPLICABLE | oui | Rust, appels unsafe vers Windows | unsafe limité à crates/platform | cargo clippy | VÉRIFIÉ : cargo clippy --target x86_64-pc-windows-gnu -D warnings, sans alerte |
| MNT-01 | REQUIS | oui | Dépôt public | README | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| MNT-05 | DÉFAUT | oui | Tests adaptés | Tests d’intégration sous Windows | cargo test lancé à la main (vérification GitHub retirée à la demande du propriétaire) | VÉRIFIÉ : cargo test et smoke.mjs |
| WIN-09 | REQUIS | oui | Aucune élévation | Niveau asInvoker par défaut | Essai manuel | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| WIN-13 | REQUIS | oui | Protections Windows | Aucune modification de protection | scan_project.py | VÉRIFIÉ : scan_project.py, 0 erreur |
| INS-07 | REQUIS | oui | Protections Windows | Aucun contournement | scan_project.py | VÉRIFIÉ : scan_project.py, 0 erreur |
| VAL-01 | REQUIS | oui | Preuves | Résultats notés avec leur commande | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| VAL-04 | REQUIS | oui | Environnement Linux | Essais Windows et Linux lancés à la main | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| VAL-08 | REQUIS | oui | Transparence | Section Hypothèses | Relecture | NON VÉRIFIÉ : relecture ou exécution sous Windows à faire |
| LOC-09 | REQUIS | oui | Accents et Unicode | Chemins OsString, UTF-8 | Test avec nom accentué | VÉRIFIÉ : cargo test (nom accentué avec emoji) |
| UIX-01 | REQUIS SI APPLICABLE | oui | Toute l’interface (étape 13) | Assets du design system version 3 copiés sans modification | check_conformity.py | VÉRIFIÉ : check_conformity.py, 0 erreur |
| UIX-03 | REQUIS SI APPLICABLE | oui | Skill d’interface | Skill version 3 suivi à l’étape 13 | check_conformity.py, captures | VÉRIFIÉ : 0 erreur, 0 avertissement ; captures sombres et claires |
| SEC-04 | REQUIS SI APPLICABLE | Non applicable | aucune communication réseau propre à Omnivia | - | - | Non applicable |
| SEC-05 | REQUIS SI APPLICABLE | Non applicable | aucun compte | - | - | Non applicable |
| SEC-10 | REQUIS SI APPLICABLE | Non applicable | pas d’application web | - | - | Non applicable |
| SEC-11 | REQUIS SI APPLICABLE | Non applicable | aucun service | - | - | Non applicable |
| WIN-01 | DÉFAUT | oui | Application de bureau | Omnivia-setup.exe (Inno Setup 7) par build.ps1 ; nom sans version, choisi par le propriétaire | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : construction et parcours complet ; PC neuf NON VÉRIFIÉ |
| WIN-02 | DÉFAUT | oui | Aucun composant machine | PrivilegesRequired=lowest, %LOCALAPPDATA%\Programs\Omnivia | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : aucune élévation ; compte standard NON VÉRIFIÉ |
| WIN-04 | DÉFAUT | oui | Emplacement libre | FolderProblem | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : Windows, Program Files, racine, dossier de données refusés ; espaces et accents acceptés |
| WIN-05 | DÉFAUT | oui | Bureau | Case décochée au départ | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : raccourci absent, puis créé, puis retiré |
| WIN-06 | DÉFAUT | oui | Menu Démarrer | Case cochée au départ | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : raccourci créé, puis retiré |
| WIN-10 | REQUIS | oui | Désinstallation | Inventaire d’Inno Setup, verrou d’instance | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : inventaire identique avant et après, refus si Omnivia est ouvert |
| WIN-11 | REQUIS | oui | Données gardées | Question, réponse Non par défaut, Corbeille | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : données gardées en mode muet, envoyées à la Corbeille sur demande |
| WIN-12 | DÉFAUT | oui | Métadonnées | Version lue dans tauri.conf.json, icône 16 à 256 px | VersionInfo, clé Uninstall | VÉRIFIÉ : Get-Item VersionInfo et clé Uninstall, 1.0.0 et Nekotenshi |
| INS-02 | REQUIS SI APPLICABLE | oui | Prérequis | Windows 11 x64, WebView2, Omnivia fermé | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : WebView2 absent simulé, Omnivia ouvert ; autre Windows NON VÉRIFIÉ |
| INS-03 | REQUIS SI APPLICABLE | oui | Installation partielle | Annulation par Inno Setup | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ pour un fichier verrouillé ; disque plein NON VÉRIFIÉ |
| INS-04 | REQUIS SI APPLICABLE | oui | Options | Deux raccourcis, ouverture à la fin | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : chaque raccourci essayé coché puis décoché |
| INS-05 | REQUIS SI APPLICABLE | oui | Désinstallation | Fichiers installés seulement | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : fichier étranger gardé |
| INS-06 | REQUIS SI APPLICABLE | oui | Assistant visuel | visuals.mjs : couleurs, images et icône lues dans le rendu à chaque construction ; make_installer_assets.py absent du Skill | visuals.mjs --check, captures | VÉRIFIÉ : visuals.mjs --check et captures ; écart accepté par le propriétaire le 31/12/2026 : accent bleu de l’outil (bouton principal, cases, champ actif) |
| DST-04 | DÉFAUT | oui | Empreinte | Omnivia-setup.exe.sha256 | build.ps1 | VÉRIFIÉ : build.ps1 écrit et affiche l’empreinte |
| DST-13 | REQUIS SI APPLICABLE | oui | Données | Hors du dossier d’installation | Essais de docs/RAPPORT-FINAL.md, étape 12 | VÉRIFIÉ : données présentes après réinstallation et désinstallation |
| LEG-02 | REQUIS SI APPLICABLE | Non applicable | données locales de l’utilisateur seul, aucune collecte | - | - | Non applicable |

| SEC-02 | REQUIS | oui | Étape 14 : chemins reçus de Windows | Identifiant négatif en mémoire, seulement pour un chemin réellement reçu ; extension vérifiée | cargo test (opened.rs), smoke.mjs | VÉRIFIÉ : cargo test, smoke.mjs ; parcours Windows réel NON VÉRIFIÉ |
| WIN-10 | REQUIS | oui | Étape 14 : associations de fichiers | Clés par utilisateur, retirées à la désinstallation, aucune valeur par défaut imposée | cargo test (extensions du .iss), essai manuel | NON VÉRIFIÉ : installation et désinstallation réelles |
| WIN-07 | DÉFAUT | oui | Étape 15 : associations demandées par le propriétaire | Une case par famille et par format ; Omnivia se propose, Windows garde le choix par défaut | Installations d’essai, docs/RAPPORT-FINAL.md étape 15 | VÉRIFIÉ : formats cochés, décochés, réinstallés, mis à jour depuis la 2.0.0, désinstallés |
| WIN-08 | OPTIONNEL | oui | Étape 15 : ouverture à la connexion demandée | crates/platform/src/startup.rs, éteinte au départ, retirée à la désinstallation | Programme réel sous Windows, installations d’essai | VÉRIFIÉ : clé écrite, retirée, celle d’un autre programme gardée ; vraie reconnexion NON VÉRIFIÉ |
| FNC-08 | OPTIONNEL | oui | Étape 15 : arrière-plan demandé | Réglage keep_running, éteint au départ ; menu Quitter | Programme réel sous Windows, smoke.mjs | VÉRIFIÉ : fenêtre fermée, programme gardé, fenêtre rouverte |
| INS-04 | REQUIS SI APPLICABLE | oui | Étape 15 : nouvelles options | Formats et ouverture de la page de Windows | Installations d’essai, captures de l’assistant | VÉRIFIÉ : formats cochés et décochés ; case de fin « par défaut » NON VÉRIFIÉ |
| INS-04 | REQUIS SI APPLICABLE | oui | Étape 15 : réparer ou mettre à jour, demandé par le propriétaire | Page « déjà installé » ; choix sans objet grisé ; version plus récente jamais remplacée | Installations d’essai (2.0.0, 2.1.0, 9.0.0), captures | VÉRIFIÉ : fichiers abîmés réparés, formats gardés, mise à jour depuis la 2.0.0, refus face à une version plus récente |
| DOC-03 | REQUIS SI APPLICABLE | oui | Étape 15 : CLUF demandé | legal/CLUF.*.txt, acceptation explicite, copie installée et relisible dans Paramètres | Captures de l’assistant, smoke.mjs | VÉRIFIÉ : affichage et acceptation ; validation professionnelle : à faire |
| DOC-06 | REQUIS | oui | Étape 15 : texte juridique | En-tête « Modèle généré, non validé par un professionnel du droit » et points à valider | Relecture | NON VÉRIFIÉ : validation professionnelle à faire |
| LOC-01 | DÉFAUT | oui | Demandé par la règle | ui/i18n/fr.js et en.js | smoke.mjs (bascule en anglais) | VÉRIFIÉ : smoke.mjs |
| REL-08 | REQUIS SI APPLICABLE | oui | Base versionnée | rusqlite_migration | cargo test | VÉRIFIÉ : cargo test |
| DSK-01 | REQUIS | oui | Données hors installation | app_local_data_dir | Essai Windows | NON VÉRIFIÉ : essai Windows |
| DSK-06 | OPTIONNEL | oui | Base partagée | Plugin instance unique | docs/ETAPE-02.md ligne 9 | NON VÉRIFIÉ : essai Windows |

## 5. Hypothèses et points ouverts
- Q4 à Q7, Q9 et Q10 : hypothèses de docs/ARCHITECTURE.md §11.
- Préférence Windows « réduire les animations » non suivie (A11Y-04) : décision du propriétaire ; un
  réglage de l’application coupe les animations.
- Lecteur d’écran et mise à l’échelle 150 à 200 % : NON VÉRIFIÉ.
