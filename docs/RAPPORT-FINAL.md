# Étape 09 : audit et rapport final de la bêta

## Comment lire ce rapport

- **Linux** : tests automatiques et essai de bout en bout de la vraie application. La Corbeille,
  le partage et l'imprimante y sont remplacés par des dossiers d'essai.
- **Windows** : `tester.cmd` et essais manuels, lancés par le propriétaire. Les résultats connus
  du tableau datent des **étapes 02 à 08**. Pour l'étape 09, voir « Essais du 31/12/2026 ».

## Fonctionnalités terminées

| Fonction | Linux | Windows (jusqu'à l'étape 08) |
|---|---|---|
| Analyse des dossiers, synchronisation | tests, bout en bout | tests, surveillance en 1,1 s |
| Exclusions | tests, bout en bout | tests |
| Albums imbriqués, couvertures | tests, bout en bout | tests |
| Dates, métadonnées (lecture, écriture) | tests, bout en bout | tests, essais manuels |
| Doublons | tests, bout en bout | tests |
| Miniatures | tests, bout en bout | tests, essais manuels |
| Visionneuse, vidéo, diaporama | bout en bout (affichage) | essais manuels |
| Lecture musicale, arrière-plan | bout en bout (son simulé) | 10 formats lus, essais manuels |
| Retouche | tests, bout en bout | essais déclarés réussis |
| Déplacements, renommages | tests, bout en bout | tests, essais déclarés réussis |
| Suppressions (Corbeille) | bout en bout (simulée) | envoi réel testé, essais déclarés réussis |
| Partage (LocalSend, Gmail, Windows) | bout en bout (simulé) | LocalSend détecté, essais déclarés réussis |
| Impression | mise en page, bout en bout (simulée) | PDF réel écrit, essais déclarés réussis |

« Essais déclarés réussis » : réponse « tout pass » du propriétaire après les étapes 07 et 08.
L'essai « autre disque » dépend du matériel : son exécution n'est pas confirmée.

## Fonctionnalités incomplètes

- **Signature** : l'installateur (étape 12) n'est pas signé ; SmartScreen peut avertir.
- **Journal d'opérations** : prévu à l'étape 01, non réalisé. La sûreté repose sur « la source reste
  tant que la copie n'est pas vérifiée » et sur la relecture du disque au démarrage.
- **Restauration depuis Omnivia** : la Corbeille de Windows s'en charge.

## Ce que l'étape 09 a corrigé

| Problème | Correction |
|---|---|
| La vérification GitHub échouait à chaque envoi, sans jamais avoir lancé un test | Clonage direct (dépôt SHA-256), bibliothèque manquante, nettoyage de l'essai |
| Base endommagée : aucune issue depuis l'application | « Repartir d'une base neuve », l'ancienne est conservée |
| Un double clic pouvait lancer deux fois une action | Bouton bloqué pendant l'action |
| « À jour » pouvait s'afficher avant la première analyse | État « analyse » dès le démarrage |
| Toutes les vignettes d'une page calculées d'un coup | Seules celles proches de l'écran ; 3 à 6 fils |
| Une panne dans un décodeur pouvait arrêter un fil de vignettes | Panne contenue, notée au journal |
| Fiche : actions et informations loin sous l'image | Actions au-dessus ; deux colonnes en grand écran |
| Albums : chemin et actions mêlés | Chemin à gauche, actions à droite |
| Dossier affiché avec une barre finale | Retirée |
| Accueil : liste « Modules » de développement | Retirée |
| Prototypes de l'étape 02, textes inutilisés | Retirés (dans l'historique Git) |

## Tests réussis et échoués

| Contrôle | Résultat |
|---|---|
| Vérification GitHub (Linux) : format, analyse, tests, audit, construction, bout en bout | réussie |
| `cargo test --workspace` (Linux) | 71 réussis, 0 échec |
| `smoke.mjs` à 1100 × 720, 1920 × 1080 et 560 × 560 | 103 contrôles réussis |
| `cargo clippy -D warnings` (Linux et cible Windows) | aucune alerte |
| Conformité au design system, `scan_project.py` | 0 erreur |
| `cargo audit` | 0 vulnérabilité, 4 bibliothèques « non maintenues » |
| Arrêt brutal pendant l'analyse (3 instants) | base saine, analyse reprise, 20 200 fichiers |

Robustesse vérifiée : fichiers vides, tronqués, aléatoires et image annonçant 100 000 × 100 000
pixels (refusés, jamais modifiés) ; disque retiré puis remis ; actions simultanées pendant
l'analyse (aucun fichier perdu) ; chemins et noms invalides refusés ; base endommagée.
Accès refusé : testé sous Windows ; non testable sous Linux avec le compte utilisé.

## Essais du 31/12/2026

| Contrôle | Résultat |
|---|---|
| `tester.cmd` sur le PC du propriétaire (programmes de l'archive, avant la correction ci-dessous) | 0 série en échec, essai de volume compris |
| Vérification GitHub, Windows (MSVC) : format, analyse, tests, construction, démarrage, audit | réussie |
| Vérification GitHub, Linux : format, analyse, tests, audit, construction, bout en bout | réussie |
| Code corrigé, PC du propriétaire (MSVC) : `cargo test --workspace`, construction finale, démarrage | réussis |
| Code corrigé, WSL Ubuntu 24.04 : `cargo test --workspace` (72), clippy, format | réussis |
| Code corrigé, WSL : `smoke.mjs` à 1100 × 720, 1920 × 1080 et 560 × 560 | 103 contrôles réussis à chaque taille |
| Code corrigé, essai de volume (20 000 fichiers), Windows et WSL | réussi |
| Essais manuels 1 à 5 sous Windows (fin de document), version corrigée | déclarés réussis par le propriétaire |
| Test des actions simultanées, répété 20 fois sous WSL | 20 réussites |

La vérification GitHub a d'abord échoué sous Windows : un fichier déplacé ou supprimé pendant sa
lecture interrompait l'analyse. Corrigé, avec un test. La vérification a ensuite été retirée à la
demande du propriétaire : les essais sont désormais lancés à la main.

## Performances observées

Mesurées **sous Linux** (4 cœurs, sans carte graphique), programme optimisé, 20 200 fichiers dont
200 photos 4000 × 3000 (`tests/perf/mesure.mjs`). Elles ne prédisent pas celles de votre PC.

| Mesure | Valeur |
|---|---|
| Démarrage | 1,0 à 1,2 s |
| Première analyse complète | 4,2 s |
| Vue Images, vue Albums, ouverture d'un album | 70 à 190 ms |
| Vignettes à l'écran, grandes photos, à froid | 0,6 s (12 visibles) |
| Mémoire : application + moteur web | 190 + 320 Mo ; 260 + 400 Mo après les vignettes |
| Processeur au repos | environ 1 s sur 20 s, surtout le rendu logiciel de la machine d'essai |

Sous Windows (essai de volume, étape 08, 20 000 petits fichiers) : inventaire 1,1 s, lecture des
contenus 10,2 s, nouvel inventaire 59 ms.

## Étape 10 : ménage automatique

Au démarrage, en arrière-plan :

- cache des vignettes : au-delà de 1 Gio, les moins utilisées sont effacées (elles se recalculent) ;
- sauvegardes des métadonnées : au-delà de 1 Gio, les plus anciennes vont à la Corbeille ; celles de
  moins de 30 jours sont toujours gardées.

Pendant l'analyse, une copie de travail `.omnivia-tmp-…` d'un autre lancement et de plus d'un jour est
effacée ; l'original reste toujours en place. Essais : `crates/indexer/tests/menage.rs`.

## Étape 11 : Recherche, Favoris et Récents

- **Recherche** : noms, albums, titres, artistes, descriptions, commentaires et dates ; sans tenir
  compte des accents ni de la casse ; tous les mots doivent être trouvés.
- **Favoris** : étoile dans la visionneuse (touche S) et sur la fiche. La marque vaut pour toutes les
  copies d'un contenu et suit le fichier renommé ou déplacé.
- **Récents** : fichiers ouverts et musiques écoutées, 200 au plus. Effacer la liste ne touche à
  aucun fichier.

Essais : `crates/indexer/tests/collections.rs` et `tests/e2e/smoke.mjs` (114 contrôles).

## Étape 12 : installateur

`Omnivia-setup.exe`, pour l'utilisateur actuel, sans droits d'administrateur ni Internet. FFmpeg et
les licences sont compris. Choix du dossier, raccourcis du menu Démarrer (coché) et du Bureau
(décoché). Omnivia ouvert, WebView2 absent ou dossier inadapté : refus avant toute écriture. La
désinstallation garde les données ; sur demande, elle les met à la Corbeille.

Essais sous Windows le 31/12/2026, avec une variante séparée : installation à l'écran et muette,
réinstallation, dossier accentué, fichier verrouillé, Omnivia ouvert, désinstallation à l'écran et
muette, inventaire identique avant et après (dossiers, raccourcis, registre).

Limites : le style de l'outil garde l'accent bleu de Windows (bouton principal, cases, champ
actif), accepté par le propriétaire ; non essayé sur un PC neuf, avec un compte standard ni à une échelle d'affichage élevée.

## Étape 13 : nouvelle interface (version 2.0.0)

Tous les écrans suivent la signature visuelle version 3 : accent `#0037ff`, fond craie, densité aérée,
menu en rail, Capsule flottante. Les fichiers du design system (`tokens.css`, `components.*`,
`composites.*`, `fonts.css`) sont copiés sans modification ; ce qui est propre à Omnivia est dans
`ui/app.css`. Le moteur ne change pas, sauf la couleur d’accentuation (libre, enregistrée `#rrggbb`) et
une taille de vignette de plus (512).

La Capsule a quatre rôles : lecture en cours, visionneuse, diaporama, sélection. Écarts avec la
maquette : grille régulière groupée par mois (la liste ne donne pas les dimensions des images) et une
seule couverture par album.

| Contrôle (31/12/2026) | Résultat |
|---|---|
| `cargo test --workspace`, Windows (MSVC) | 93 réussis, 0 échec, 1 ignoré (essai de volume) |
| `cargo clippy -D warnings`, `cargo fmt --check`, Windows | aucune alerte |
| `smoke.mjs` sous WSL à 1240 × 820, 1920 × 1080 et 560 × 560 | 118 contrôles réussis à chaque taille |
| `check_conformity.py` | 0 erreur, 0 avertissement |
| Écrans avec des données inventées (Chrome), sombre et clair | 87 captures, aucun débordement |
| Trois relectures (design, clavier et contrastes, code), puis contre-vérification | défauts bloquants et importants corrigés |
| Installateur : variante séparée installée puis retirée en mode muet | réussi, aucun fichier restant |

Acceptées par le propriétaire le 31/12/2026 : la couleur `--accent-strong` (encore marquée `ds-pending` dans
`ui/app.css`), et la Capsule de Retoucher et d'Imprimer, qui garde la musique au lieu du geste de l'écran.

Non vérifié : la vraie interface sous Windows (WebView2), la mise à jour depuis une 1.0.0 installée,
un vrai lecteur d'écran.

## Étape 14 : demandes du propriétaire avant la 2.0.0

Liste reçue le 31/12/2026 après un premier essai sur le PC du propriétaire. Résumé pour l'usage :
`CHANGELOG.md`. Points techniques :

- **Base** : migration `schema_v6.sql` (écoutes, pochettes, exclusion d'un fichier précis).
- **File d'attente** : dans `crates/player`, en mémoire seulement ; les prioritaires en tête. La liste
  reprend ensuite à la piste qui suit celle qui jouait.
- **Écoute comptée** après trente secondes, ou la moitié d'une piste courte.
- **Spectre** : niveaux réels calculés par FFmpeg, par morceaux de trente secondes, jamais simulés. Il
  est absent si le format n'est pas dans le FFmpeg livré (WebM, MKV, AVI) ou si les animations sont
  coupées.
- **Ordre et boucle des vidéos** (`ui/components/route.js`) : sur la liste ouverte, gardés jusqu'à la
  fermeture. Une vue compte comme une écoute. Essayé avec de vraies vidéos dans Edge, neuf parcours.
- **Pochettes** : gardées dans la base, attachées au contenu ; aucun fichier n'est modifié.
- **« Ouvrir avec »** : inscription par utilisateur, sans jamais prendre la place par défaut. Un fichier
  hors bibliothèque reçoit un identifiant négatif, en mémoire. Un test compare les extensions de
  l'installateur à celles de `crates/core`.

Exécuté le 31/12/2026 : 111 essais Rust sous Windows, 142 contrôles de bout en bout sous Linux dans
trois tailles de fenêtre, conformité de l'interface (0 erreur), captures sombres et claires. Deux
relectures critiques (code, interface) ; leurs défauts importants sont corrigés.

Limites : l'extrait ne lit pas WMA ni AIFF (la lecture complète, oui). « Retirer d'Omnivia » retire
aussi les copies identiques, les favoris et les récents du fichier.

Non vérifié : sous Windows, « Ouvrir avec » et la page des applications par défaut après une vraie
installation, le son de la notification, l'extrait et le spectre d'une vidéo dans WebView2.

## Étape 15 : version 2.1.0

Demandes du propriétaire, reçues le 31/12/2026. Résumé pour l'usage : `CHANGELOG.md`. Points techniques :

- **Application par défaut** : Windows interdit à un programme de se l'attribuer. L'installateur inscrit
  les formats cochés ; l'installateur et Paramètres ouvrent la page de Windows.
- **Déjà installé** : l'installateur compare les versions et propose de réparer (même version) ou de mettre
  à jour (plus ancienne). Il refuse de remplacer une version plus récente, même en mode silencieux.
- **Ouverture à la connexion** : clé `Run` de l'utilisateur, argument `--connexion`. Un blocage dans le
  Gestionnaire des tâches est respecté et affiché. « Lancer en réduit » ne joue qu'à la connexion.
- **Erreurs** : `ui/components/faults.js` relie chaque code à un type, une page et des conseils ; un
  contrôle de bout en bout signale tout code sans texte.
- **Vidéos sans image** : l'image est tirée par la page (`ui/components/frames.js`), puis gardée avec les
  miniatures. Une vidéo que Windows ne sait pas lire garde une carte de couleur.
- **CLUF** : modèle à faire relire par un professionnel du droit. Le code reste sous licence MIT.

Exécuté le 31/12/2026 : 112 essais Rust sous Windows, 146 contrôles de bout en bout sous Linux dans trois
tailles de fenêtre, conformité de l’interface (0 erreur), captures sombres et claires. Sous Windows, programme réel avec une base d'essai (mosaïques, images
tirées de WebM, MKV et MP4, clé de connexion, réduit, arrière-plan), et installations d'essai (formats
par défaut, partiels, aucun ; mise à jour depuis la 2.0.0 ; désinstallation sans trace dans les classes
du registre).

Non vérifié : une vraie reconnexion à Windows, le choix par défaut confirmé dans Windows, le blocage par
le Gestionnaire des tâches.

## Problèmes connus

- Après une coupure pendant une copie, un fichier `.omnivia-tmp-…` peut rester un jour ; l'analyse
  suivante l'efface (étape 10).
- Une très petite image reste très petite dans l'écran de retouche.
- HEIC, RAW et vignettes vidéo dépendent des codecs installés dans Windows.
- LocalSend du Microsoft Store n'est pas détecté.
- Non essayé : disque réellement débranché en cours d'action, partage réseau volumineux, fichiers
  OneDrive « en ligne », chemins de plus de 260 caractères, plusieurs écrans, lecteur d'écran.
- L'archive d'origine de l'étape 09 (chaîne GNU) ne contient pas la correction du 31/12/2026 ; le
  programme du propriétaire a été remplacé par une version corrigée (MSVC).

## Dépendances nécessaires

- **Pour utiliser** : Windows 11 64 bits, WebView2 (fourni avec Windows 11). `ffmpeg.exe` à côté
  d'`omnivia.exe` pour les formats audio que Windows n'ouvre pas. LocalSend et une imprimante :
  facultatifs.
- **Pour construire** : Rust 1.92 ou plus récent (MSVC), outils de génération C++, Windows SDK,
  Git 2.42 ou plus récent (dépôt SHA-256).
- **Pour l'essai de bout en bout** : Linux ou WSL avec WebKitWebDriver, Xvfb, Node,
  `tauri-driver`.
- Avant de diffuser à d'autres : vérifier les brevets AAC et WMA liés à FFmpeg.

## Recommandations

1. Signer le programme et l'installateur (certificat payant).
2. Refaire les mesures de mémoire et de démarrage sous Windows.

## Essais de l'étape 09 sous Windows

`tester.cmd`, puis à la main :

| # | Action | Résultat attendu |
|---|---|---|
| 1 | Ouvrir la fiche d'une photo, fenêtre normale puis maximisée | Boutons visibles sans défiler ; deux colonnes si large |
| 2 | Ouvrir un grand album et faire défiler | Vignettes qui apparaissent au fil du défilement |
| 3 | Double-cliquer sur « Déplacer » dans la boîte de déplacement | Un seul déplacement |
| 4 | Albums : chemin et boutons | Chemin à gauche, « Diaporama » et « Ajouter » à droite |
| 5 | Fermer Omnivia, renommer `omnivia.sqlite` de côté, mettre à sa place un fichier texte renommé, relancer | Message « endommagée » et « Repartir d'une base neuve » ; puis remettre votre base |

La base se trouve dans `%LOCALAPPDATA%\io.github.nekotenshi01.omnivia`. Pour l'essai 5,
**gardez une copie de votre base avant**.
