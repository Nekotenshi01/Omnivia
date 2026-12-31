# Omnivia — Étape 01 : analyse et architecture

Date : 30/12/2026 · Statut : **Q1, Q2 et Q3 validées ; Q4 à Q10 sur hypothèses par défaut ; Q8 : PC Windows 11 disponible** · État du projet décrit à la date de l’étape 01.

## 0. Constat sur le projet existant

Le dépôt `Nekotenshi01/Omnivia` contient un seul commit et deux fichiers : `README.md` (« App multiemedia ») et `LICENSE` (MIT, 2026, Nekotenshi). Il n'y a ni code, ni dépendances, ni données à migrer : c'est un **nouveau projet**.

### Profil

| Champ | Valeur |
|---|---|
| Type | Application de bureau Windows |
| Niveau (DEV-09) | **Complexe (L)** : indexation, base synchronisée avec le disque, opérations destructives sur des fichiers personnels, résident en zone de notification |
| Sensibilité | Données personnelles locales (photos, dates, position GPS), aucun compte, aucun paiement |
| Utilisateurs | À confirmer (question Q10) |
| Réseau | Aucun : ni télémétrie, ni mise à jour automatique, ni service en ligne (hypothèse) |
| Distribution | Installateur par utilisateur, sans droits administrateur |
| Langue | Français par défaut, architecture prête pour l'anglais (LOC-01, LOC-02) |
| Skills | `personal-system-rules` et `personal-ui-design-system` chargés et lus (sections utiles) |

---

## 1. Analyse des besoins

### 1.1 Besoins fonctionnels

| ID | Besoin | Précision proposée |
|---|---|---|
| F01 | Analyser Images, Vidéos, Musique | Chemins obtenus par l'API Windows des dossiers connus (ils suivent une redirection, par exemple vers OneDrive) |
| F02 | Chemins personnalisés | Refus ou fusion des racines imbriquées, pour ne pas indexer deux fois |
| F03 | Exclusions | Par dossier, par motif de nom, par extension. Exclure ne supprime rien sur le disque |
| F04 | Albums = dossiers | Sous-dossiers = sous-albums. Un dossier sans média, à tous les niveaux, est masqué |
| F05 | Bibliothèque sans doublons d'affichage | Une entrée par contenu identique |
| F06 | Plusieurs emplacements par contenu | Liste des chemins, action sur un emplacement ou sur tous |
| F07 | Dates dans les noms | Réglage activable et désactivable |
| F08 | Métadonnées | Lecture large, écriture limitée aux formats pris en charge de façon sûre |
| F09 | Couvertures d'albums | Choix d'une image, sinon couverture automatique |
| F10 | Doublons par empreinte | Signalement seul, jamais de suppression automatique |
| F11 | Prévisualisation | Images et vidéos |
| F12 | Diaporama récursif | Dossier courant et sous-dossiers |
| F13 | Retouche | Rotation, miroir, recadrage, luminosité, contraste, saturation (liste à confirmer) |
| F14 | Lecteur musical persistant | Survit à la fermeture de la fenêtre, contrôlable depuis la zone de notification |
| F15 | Déplacer, renommer, supprimer | Corbeille, aucun écrasement |
| F16 | Partager et imprimer | Fonctions de Windows |

### 1.2 Besoins non fonctionnels (valeurs à valider)

| ID | Exigence | Cible proposée |
|---|---|---|
| N01 | Volume | 200 000 fichiers, 2 To |
| N02 | Interface | Aucun gel : traitements hors du fil d'interface ; grille virtualisée |
| N03 | Premier affichage | Les fichiers apparaissent pendant l'analyse, sans attendre les empreintes |
| N04 | Démarrage (base existante) | Fenêtre utilisable en moins de 2 s |
| N05 | Changement externe visible | En moins de 5 s sur un disque local |
| N06 | Compatibilité | Windows 11 x64 ; Windows 10 à confirmer |
| N07 | Vie privée | Tout reste local |

### 1.3 Hors périmètre proposé

Albums virtuels, favoris-collections, listes de lecture enregistrées (demandées ensuite, à l’étape 06), synchronisation cloud, comptes, reconnaissance de visages ou d'objets, montage vidéo ou audio, conversion de formats, doublons « visuellement proches », lancement au démarrage de Windows, mise à jour automatique.

---

## 2. Architecture générale

### 2.1 Choix technologique (TEC-01)

| Critère | **Rust + Tauri 2 (recommandé)** | C# + WinUI 3 | Python + PySide6 |
|---|---|---|---|
| API Windows | Crate `windows` ; liaisons parfois verbeuses | La meilleure intégration | Ponts à ajouter |
| Sécurité mémoire | Garantie hors `unsafe` (nécessaire pour COM/WinRT) | Gérée par .NET | Gérée, mais bibliothèques natives |
| Design system | `tokens.css`, `components.css`, `components.js` réutilisables tels quels | À retranscrire | À retranscrire |
| Performance | Très bonne pour l'indexation | Très bonne | Limitée sans code natif |
| Déploiement | Installateur léger, runtime WebView2 requis | Runtime .NET et Windows App SDK | Lourd |
| Point faible | Codecs vidéo limités à ceux de WebView2 | Interface à reconstruire | Performance et empaquetage |

**Recommandation : Rust avec Tauri 2** (version stable 2.13.1 vérifiée sur crates.io ; la 3.x est en alpha, donc écartée). Raisons : Rust est votre langage prioritaire (TEC-02) et le design system s'applique sans retranscription.

L'interface web reste en **HTML, CSS et JavaScript sans framework** (écart à TEC-04, justifié : la WebView impose ce langage, et le design system est fourni ainsi).

### 2.2 Composants

```
┌──────────────────── omnivia.exe (un seul processus Rust) ─────────────────┐
│                                                                           │
│  Zone de notification ──┐        ┌── Fenêtre principale (WebView2)        │
│  Touches multimédias  ──┤        │   créée et détruite à la demande       │
│                         ▼        ▼                                        │
│                  Couche application (commandes et événements)             │
│        ┌────────┬───────────┬──────────┬──────────┬─────────────┐         │
│     lecteur  indexeur   opérations  métadonnées  retouche   miniatures    │
│     audio    + veille    fichiers                                         │
│        └────────┴───────────┴────┬─────┴──────────┴─────────────┘         │
│                            cœur métier (sans E/S)                         │
│                     ┌────────────┴─────────────┐                          │
│              stockage SQLite          adaptateur Windows                  │
└───────────────────────────────────────────────────────────────────────────┘
```

| Module | Responsabilité |
|---|---|
| `core` | Règles pures : dates, exclusions, regroupement par empreinte, résolution des conflits de noms |
| `store` | Base SQLite, migrations, requêtes paramétrées |
| `indexer` | Parcours, extraction, empreintes, surveillance, réconciliation |
| `fileops` | Déplacer, renommer, supprimer, avec journal d'opérations |
| `metadata` | Lecture et écriture par famille de formats |
| `media` | Miniatures, retouche |
| `player` | Audio, file de lecture, intégration système |
| `platform` | Seul module qui appelle les API Windows (dossiers connus, Corbeille, partage, impression) |
| `app` | Tauri : commandes, zone de notification, cycle de vie, instance unique |

Dépendances dans un seul sens : les modules techniques dépendent de `core`, jamais l'inverse.

### 2.3 Décisions structurantes

1. **Le lecteur audio vit dans le processus Rust, pas dans la WebView.** Fermer la fenêtre détruit la vue sans interrompre la musique.
2. **Fermer la fenêtre** : si une musique est chargée, l'application reste dans la zone de notification ; sinon elle quitte. « Quitter » reste toujours disponible dans le menu (à confirmer, Q9).
3. **Instance unique** : un second lancement réaffiche la fenêtre.
4. **Audio** : `MediaPlayer` de Windows recommandé (formats du système, touches multimédias intégrées). Alternative : `rodio`/`symphonia`. Le choix se tranche par le prototype de l'étape 02.
5. **Vidéo** : lecture dans la WebView si le format est pris en charge, sinon miniature et « Ouvrir avec le lecteur par défaut ». Aucun FFmpeg embarqué en première version. *Étape 06, à la demande du propriétaire : un FFmpeg réduit au décodage audio (LGPL, programme séparé) convertit les pistes que Windows n’ouvre pas. La vidéo est inchangée.*
6. **Miniatures** : fournies par Windows (shell) pour les vidéos, le HEIC et les autres formats du système.

---

## 3. Modèle de données

Principe : **le disque fait foi**. La base est un index reconstructible, sauf vos choix (racines, exclusions, couvertures, réglages), qui sont sauvegardés.

On sépare le **contenu** (des octets, identifiés par leur empreinte) de l'**emplacement** (un fichier à un chemin).

| Table | Champs principaux | Rôle |
|---|---|---|
| `roots` | id, chemin, type (Images, Vidéos, Musique, personnalisé), actif, id du volume, état (disponible, absent) | Points d'entrée |
| `exclusions` | id, type (chemin, motif, extension), valeur, racine facultative | Règles d'exclusion |
| `folders` | id, root_id, parent_id, nom, chemin relatif, état | **Les albums** |
| `contents` | id, empreinte BLAKE3 (unique), taille, type de média, largeur, hauteur, durée, date interne, métadonnées extraites | Une ligne par contenu |
| `files` | id, folder_id, content_id (vide tant que non calculé), nom, taille, date de modification, identifiant de fichier NTFS, date lue dans le nom, état (présent, absent, erreur, en ligne seulement), erreur | **Les emplacements** |
| `folder_covers` | folder_id, file_id choisi | Couvertures personnalisées |
| `operations` | id, type, source, destination, état (prévue, en cours, terminée, échec), horodatage | Journal de reprise |
| `settings` | clé, valeur | Réglages |
| `meta` | version du schéma | Migrations (REL-08) |

```
roots 1─n folders 1─n files n─1 contents
           └─ parent_id (arborescence)
```

- **Bibliothèque** : regroupée par `contents` (une vignette, avec un badge « 3 emplacements »).
- **Album** : liste les `files` du dossier. Un doublon présent dans deux dossiers apparaît donc dans les deux.
- **Doublons** : contenus ayant au moins deux fichiers présents.
- **Date affichée** (proposition) : date interne (EXIF, tag) > date du nom, si l'option est active > date de modification. La source de la date est indiquée. Les fuseaux absents restent « heure locale non précisée », sans conversion inventée.
- Les chemins Windows sont conservés sans perte (UTF-16), avec une version texte pour l'affichage et la recherche.

---

## 4. Gestion des fichiers et des emplacements

### 4.1 Règles générales
- Aucun déplacement, renommage ou écriture sans action de votre part.
- Aucun écrasement : en cas de nom existant, proposer un autre nom ou annuler.
- Chaque opération est inscrite au journal **avant** exécution, puis confirmée. Au redémarrage, une opération interrompue est réconciliée avec le disque.
- Avant d'agir, le fichier est revérifié (présent, taille et date inchangées).

### 4.2 Opérations

| Opération | Comportement |
|---|---|
| Renommer | Validation des noms Windows (caractères interdits, noms réservés, casse seule) |
| Déplacer, même volume | Déplacement atomique |
| Déplacer, autre volume | Copier, vérifier l'empreinte, puis envoyer la source à la Corbeille. En cas d'échec, la source reste intacte |
| Supprimer un emplacement | Ce fichier seul va à la Corbeille |
| Suppression complète d'un contenu | Tous les emplacements listés, confirmation nominative, tous à la Corbeille |
| Supprimer un album | Dossier entier à la Corbeille, avec le nombre total de fichiers, **y compris les non-médias** |
| Pas de Corbeille disponible (réseau, certains supports amovibles) | **Opération refusée**, jamais de suppression définitive silencieuse |

### 4.3 Métadonnées

| Famille | Écriture proposée |
|---|---|
| Audio (MP3, FLAC, M4A, OGG) | Titre, artiste, album, piste, année, pochette (`lofty`) |
| JPEG, TIFF, PNG | Date de prise de vue, description, orientation |
| Vidéo | Lecture seule d'abord ; écriture MP4 à évaluer |
| Autres (RAW, HEIC, AVI…) | Lecture seule, indiquée clairement |

Écriture sûre : copie temporaire dans le même dossier, modification, relecture de contrôle, puis remplacement atomique. Modifier les métadonnées **change l'empreinte** : si un contenu a plusieurs emplacements, l'application demande « ce fichier » ou « tous les emplacements ».

Le tag « album » d'un morceau reste une simple métadonnée affichée : il ne crée **aucun album**.

### 4.4 Retouche, couvertures, partage, impression
- Retouche : aperçu non destructif, « Enregistrer une copie » par défaut, métadonnées conservées.
- Couvertures : référence en base vers une image du dossier ou d'un sous-dossier. Rien n'est écrit dans vos dossiers.
- Partage : feuille de partage de Windows (accessible aux applications de bureau par `IDataTransferManagerInterop`).
- Impression : assistant d'impression de Windows pour les images ; à valider par prototype.

---

## 5. Stratégie d'indexation et de surveillance

### 5.1 Analyse en passes
1. **Inventaire** : noms, tailles, dates, identifiants. L'interface se remplit.
2. **Métadonnées et miniatures**, en priorité pour ce qui est à l'écran.
3. **Empreintes BLAKE3** en tâche de fond, lecture en flux, priorité basse, reprise après arrêt.

Tant que son empreinte n'est pas calculée, un fichier apparaît seul dans la bibliothèque ; les doublons se regroupent ensuite. L'état « analyse en cours » est affiché.

### 5.2 Cas particuliers
- **Fichiers OneDrive « en ligne uniquement »** : détectés et non lus, pour ne pas déclencher de téléchargement. Ils sont marqués comme tels.
- Liens symboliques et jonctions : non suivis (évite les boucles et les sorties de périmètre).
- Fichiers cachés et système : ignorés par défaut.
- Fichier en cours de copie : attendre que taille et date soient stables.
- Extensions reconnues confirmées par l'en-tête du fichier lors de la lecture.

### 5.3 Synchronisation
| Mécanisme | Rôle |
|---|---|
| `notify` (ReadDirectoryChangesW) avec regroupement des événements | Temps réel pendant que l'application tourne |
| Réconciliation au démarrage | Rattrape ce qui a changé application fermée |
| Nouvelle analyse du sous-arbre | En cas de saturation des événements ou d'erreur de surveillance |
| Analyse périodique et bouton « Actualiser » | Partages réseau, où la surveillance est peu fiable |

- **Renommage ou déplacement externe** : reconnu par l'identifiant NTFS, sinon par l'empreinte. La couverture et les liens suivent.
- **Disque absent** : la racine passe « indisponible ». **Aucune donnée n'est purgée.**
- **Fichier disparu** d'un disque présent : marqué absent, puis retiré après confirmation par une seconde analyse.
- Le journal USN de NTFS est écarté : il demande des droits élevés.

---

## 6. Erreurs et sécurité

### 6.1 Risques (SEC-16)

| Risque | Mesure |
|---|---|
| Perte de fichiers personnels | Corbeille, journal d'opérations, aucun écrasement, tests sur dossiers jetables |
| Corruption lors d'une écriture | Fichier temporaire, contrôle, remplacement atomique |
| Fichier piégé ou corrompu | Limites de taille et de dimensions, erreurs isolées par fichier, dépendances auditées (`cargo audit`) |
| Injection dans l'interface (nom de fichier, tag) | Aucun `innerHTML` avec ces données, CSP stricte, aucun contenu distant |
| Abus des commandes internes | L'interface envoie des **identifiants**, pas des chemins libres ; permissions Tauri minimales ; SQL paramétré |
| Sortie du périmètre | Chemin résolu et vérifié sous une racine avant toute opération |
| Base corrompue | Mode WAL, contrôle d'intégrité, sauvegarde avant migration, reconstruction possible |
| Données personnelles dans les journaux | Chemins masqués, pas de métadonnées GPS |
| Partage d'une photo géolocalisée | Signalé dans les propriétés ; suppression de la position avant partage en option à décider |
| Élévation | Aucune (WIN-09) ; aucun contournement des protections Windows (INS-07) |

### 6.2 Stratégie d'erreurs (ARC-03)
- Un fichier en échec ne stoppe jamais une analyse : il est marqué et visible dans une liste « Problèmes ».
- Messages en français : ce qui s'est passé, pourquoi, quoi faire.
- Fichier verrouillé : réessayer ou annuler. Disque plein : arrêt propre, source intacte.
- Journal local avec rotation, mode diagnostic à activation explicite.
- Arrêt : suspendre l'indexation, terminer l'écriture en cours, enregistrer l'état du lecteur.

---

## 7. Dépendances techniques

Versions et licences lues sur crates.io le 30/12/2026 avec `cargo info`. Elles seront épinglées à l'étape 02 ; les vulnérabilités seront alors vérifiées (**non fait à ce stade**).

| Composant | Version vue | Rôle | Licence |
|---|---|---|---|
| `tauri` (branche 2) | 2.13.1 | Application, zone de notification | Apache-2.0 ou MIT |
| `tauri-plugin-single-instance` (branche 2) | 2.5.5 | Instance unique | Apache-2.0 ou MIT |
| `windows` | 0.101.0 | Corbeille, partage, miniatures, audio, dossiers connus | MIT ou Apache-2.0 |
| `rusqlite` + `rusqlite_migration` | 0.44.0 / 2.9.0 | Base et migrations | MIT / Apache-2.0 |
| `notify` + `notify-debouncer-full` | 9.0.1 / 0.8.0 | Surveillance | CC0 / MIT ou Apache-2.0 |
| `blake3` | 1.8.9 | Empreintes | CC0 ou Apache-2.0 |
| `lofty` | 0.26.0 | Tags audio | MIT ou Apache-2.0 |
| `kamadak-exif`, `little_exif` | 0.6.2 / 0.6.23 | Lecture et écriture EXIF | BSD-2 / MIT ou Apache-2.0 |
| `image`, `fast_image_resize` | 0.25.10 / 6.2.0 | Retouche, redimensionnement | MIT ou Apache-2.0 |
| `walkdir` | 3.1.1 | Parcours | Unlicense ou MIT |
| `serde`, `thiserror`, `tracing`, `chrono` | récentes | Socle | MIT ou Apache-2.0 |

- Corbeille : `IFileOperation` via `windows` de préférence à la crate `trash` (5.4.2), pour contrôler le refus quand la Corbeille est indisponible.
- **Prérequis** : runtime WebView2 ; extensions Windows pour certains formats (HEIC, HEVC, à vérifier sur machine cible).
- **Construction** : Rust 1.92 ou plus récent, outils MSVC, Windows SDK ; installateur Inno Setup 7 (étape 12 ; NSIS, prévu au départ, ne suivait pas le design system).
- Police Hanken Grotesk (Inter jusqu’à la version 1.0.0) embarquée (aucun chargement distant) avec son avis de licence.
- **Limite de cet environnement** : il est sous Linux. Tout ce qui touche à Windows sera NON VÉRIFIÉ sans machine Windows ou intégration continue Windows (Q8).

---

## 8. Plan de développement et 9. critères de validation

Chaque étape produit une version qui s'exécute et se termine par votre validation. « Test » = automatisé quand c'est possible, sinon procédure manuelle sur Windows.

| Étape | Contenu | Critères de validation |
|---|---|---|
| **01** | Analyse (ce document) | Réponses aux questions, architecture approuvée |
| **02** Prototypes des risques | Audio après fermeture, Corbeille, partage, impression, formats vidéo et image | La musique continue fenêtre fermée ; un fichier supprimé est restaurable ; la suppression sur un partage réseau est refusée ; partage et impression s'ouvrent ; tableau des formats lisibles rempli |
| **03** Socle et maquettes | Projet, `RULES-CHECKLIST.md`, modèle de menaces, journaux, intégration continue, **aperçu visuel** des écrans | Compilation depuis un clone neuf ; `fmt`, `clippy`, `test`, `audit` sans alerte non justifiée ; maquettes approuvées ; contrôle de conformité de l'interface à zéro erreur |
| **04** Base et analyse | Schéma, racines, exclusions, inventaire | Arbre de test restitué à l'identique ; racines imbriquées sans double entrée ; fichiers exclus absents ; accents, chemins longs ; relance sans doublon de ligne |
| **05** Albums et bibliothèque | Navigation, grille virtualisée, miniatures, états vides | Un dossier = un album ; budgets N02 à N04 mesurés ; parcours au clavier ; thèmes sombre et clair |
| **06** Surveillance | Temps réel et réconciliation | Création, modification, renommage, suppression externes visibles en moins de 5 s et après redémarrage ; disque débranché puis rebranché sans perte |
| **07** Empreintes et doublons | BLAKE3, regroupement, vue Doublons | Copies identiques sous noms différents regroupées ; une seule vignette en bibliothèque ; aucune suppression automatique ; fichiers en ligne non téléchargés |
| **08** Dates et métadonnées | Lecture, édition, option des noms | Jeu de noms de fichiers correct, faux positifs compris ; option désactivée respectée ; écriture relue ; interruption simulée sans fichier abîmé |
| **09** Visionneuse et diaporama | Images, vidéos, diaporama récursif | Ordre et récursivité conformes ; format non lisible proposé au lecteur par défaut |
| **10** Lecteur musical | File, zone de notification, touches multimédias | Survit à la fermeture ; contrôles du menu fonctionnels ; « Quitter » arrête tout processus ; une seule instance |
| **11** Opérations sur fichiers | Déplacer, renommer, supprimer | Chaque cas du tableau 4.2 testé ; aucun écrasement ; reprise après arrêt forcé ; base conforme au disque |
| **12** Couvertures et retouche | Choix de couverture, outils d'image | Couverture conservée après renommage du dossier ; original inchangé après « Enregistrer une copie » |
| **13** Partage et impression | Intégration aux écrans | Sélection multiple partagée et imprimée ; annulation sans erreur |
| **14** Finition et livraison | Installateur, README, licences tierces, performances | Installation et désinstallation sur Windows propre sans droits administrateur ; données conservées ; empreinte publiée ; charge N01 mesurée ; rapport final VÉRIFIÉ / NON VÉRIFIÉ |

**Numérotation suivie ensuite** : votre étape 03 « analyse et indexation » réunit les étapes 04, 06, l'empreinte de la 07 et une partie de la 08 de ce tableau.

### Interface : composants à valider (design system)

Grille de vignettes virtualisée, arbre de dossiers, barre de lecture, visionneuse plein écran, menu contextuel et barre de progression ne sont pas couverts par le design system. Ce sont des adaptations (`ds-adapt`) à base de tokens existants, soumises en aperçu à l'étape 03. Le menu de la zone de notification reste le menu natif de Windows.

---

## 10. Checklist des règles (résumé)

Le Skill demande de créer `RULES-CHECKLIST.md` en premier fichier. Votre consigne « ne modifie aucun fichier » prime : il sera créé à l'étape 03 (ou dès l'étape 02).

- **Retenues** : socle minimal ; ARC-01 à 07 ; SEC-01, 02, 03, 07, 09, 12, 13, 15, 16 ; REL-02, 03, 08, 09, 13, 14, 16 ; TEC-01, 06, 08 ; DSK-01, 02, 04 à 08 ; WIN-01, 02, 04 à 06, 09 à 13 ; LOC-01, 02 ; UIX et A11Y ; DOC-01, 02 ; VAL-01, 04, 08.
- **Non applicables** : SEC-04, 05, 10, 11 (aucun réseau ni compte) ; WIN-03 (pas d'installation machine) ; WIN-07, 08 (non demandés) ; FNC-04 à 06 (ni synchronisation, ni comptes, ni télémétrie).

---

## 11. Ambiguïtés à trancher

### Décisions validées (30/12/2026)

- **Q1** : Rust + Tauri 2.
- **Q2** : empreinte calculée sur les octets du fichier.
- **Q3** : deux actions distinctes, « supprimer cet emplacement » et « suppression complète ».

### Questions initialement bloquantes (résolues ci-dessus)

| # | Question | Recommandation | Impact |
|---|---|---|---|
| **Q1** | Technologie : Rust + Tauri 2 ? | **Oui** | Détermine tout le code |
| **Q2** | « Empreinte de contenu » : octets du fichier, ou image et son décodés (sans les métadonnées) ? | **Octets du fichier** : simple et certain | Avec les octets, deux photos identiques aux métadonnées différentes restent distinctes |
| **Q3** | « Suppression complète » = tous les emplacements d'un contenu, à côté de « supprimer cet emplacement » ? | **Oui, les deux actions distinctes** | Sens de l'action la plus risquée |

### Importantes (hypothèse appliquée sauf avis contraire)

| # | Question | Hypothèse |
|---|---|---|
| Q4 | Retouche : copie ou écrasement de l'original ? | Copie seulement |
| Q5 | Couvertures : en base, ou fichier `folder.jpg` dans le dossier ? | En base |
| Q6 | Listes de lecture et favoris sont-ils des albums virtuels ? | Exclus ; file de lecture temporaire seulement |
| Q7 | Musique : filtrer ou trier par artiste et genre est-il permis ? | Tri et recherche oui, aucune page « album » ou « artiste » |
| Q8 | Disposez-vous d'un PC Windows pour tester, et acceptez-vous une intégration continue GitHub sous Windows (minutes possiblement facturées si le dépôt est privé) ? | Les deux |
| Q9 | Fermeture de la fenêtre sans musique : quitter ou rester dans la zone de notification ? | Quitter |
| Q10 | Usage : vous seul, proches ou public ? Windows 10 aussi ? Volume réel de la bibliothèque ? | Usage personnel puis proches, Windows 11, 200 000 fichiers |

---

## Sources externes

- [Intégrer le partage Windows](https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/integrate-sharesheet-send)
- [IDataTransferManagerInterop](https://learn.microsoft.com/en-us/windows/desktop/api/shobjidl_core/nn-shobjidl_core-idatatransfermanagerinterop)
- [Prise en charge MKV dans Media Foundation](https://learn.microsoft.com/en-us/windows/win32/medfound/mkv-support)
- [Problèmes de lecture vidéo dans Edge](https://learn.microsoft.com/en-us/troubleshoot/microsoft-edge/development/video-playback-issues)

Les comportements Windows décrits sans source (miniatures du shell, `MediaPlayer`, Corbeille sur le réseau, fichiers OneDrive) viennent de mes connaissances : les prototypes de l'étape 02 doivent les confirmer. WebView2 et les codecs : aucune documentation propre à WebView2 trouvée, à tester.
