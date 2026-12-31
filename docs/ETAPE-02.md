# Étape 02 : fondations et interface principale

## Périmètre livré
| Élément | État |
|---|---|
| Navigation (9 entrées) | Fait |
| Paramètres : thème, style, accent, animations, langue (français, anglais) | Fait, enregistrés |
| Emplacements : dossiers Windows, dossiers ajoutés, activation, retrait | Fait |
| Exclusions : dossier, nom, extension | Enregistrées ; appliquées quand l’analyse existera |
| Base SQLite, schéma versionné, sauvegarde avant migration | Fait |
| États communs : chargement, erreur, vide, non disponible | Fait |
| Images, Vidéos, Musique, Favoris, Récents, Recherche | Annoncés « Non disponible » |
| Albums et dossiers | Liste des emplacements ; albums à l’analyse |

## Écarts par rapport à l’étape 01
- **Découpage** : l’étape 02 devient « fondations et interface ». Les prototypes, déjà écrits,
  ont été retirés à l’étape 09 (ils restent dans l’historique Git).
- **Favoris** : entrée demandée à l’étape 02. Un favori marque un fichier ; ce n’est pas un
  album (cela précise la question Q6).
- **Aperçu visuel** : le design system prévoit un aperçu validé avant application. La consigne
  demandait de construire ; l’application elle-même sert d’aperçu, à valider avant l’étape 03.

## Architecture
```
app/            fenêtre, commandes, journal (Tauri)
crates/core     règles pures : réglages, recouvrement des dossiers, exclusions
crates/store    SQLite : schéma, migrations, requêtes
crates/platform API Windows (utilisée par les prototypes, puis par les étapes suivantes)
ui/views        un module par espace ; images, vidéos et musique sont indépendants
ui/components   éléments communs et états
ui/i18n         textes français et anglais
```
Ajouter un espace : écrire un module `{ id, icon, render }` et l’inscrire dans `ui/app.js`.
Faire évoluer la base : ajouter un script SQL à la liste `SCHEMA`, sans modifier les précédents.

Les données sont dans `%LOCALAPPDATA%\io.github.nekotenshi01.omnivia` (`omnivia.sqlite`,
`omnivia.log`).

## Adaptations du design system à valider
Cartes d’état centrées, lignes d’emplacement, saisie et bouton sur une ligne, icônes image,
vidéo, musique et étoile, fenêtre de confirmation et bandeau d’erreur (`composites.css`).
Police Inter embarquée (licence OFL, `ui/fonts/OFL.txt`). La préférence Windows « réduire les
animations » n’est pas suivie automatiquement : à décider.

## Essai sur Windows 11
| # | Manipulation | Attendu | Votre résultat |
|---|---|---|---|
| 1 | Lancer `omnivia.exe`, parcourir les 9 entrées | Aucun écran vide ni erreur | |
| 2 | Paramètres : vérifier les trois dossiers Windows | Vos vrais dossiers Images, Vidéos, Musique | |
| 3 | « Ajouter un dossier », choisir un dossier | Il apparaît « Accessible » | |
| 4 | Ajouter un sous-dossier de celui-ci | Refus expliqué | |
| 5 | « Exclure un dossier », puis une extension | Les deux apparaissent | |
| 6 | Changer thème, style, accent, langue ; fermer et relancer | Tout est retrouvé | |
| 7 | Débrancher une clé USB ajoutée, relancer | « Introuvable », l’emplacement reste | |
| 8 | Retirer l’emplacement ajouté | Confirmation ; aucun fichier supprimé | |
| 9 | Lancer une seconde fois | Pas de seconde fenêtre | |
| 10 | Mise à l’échelle 150 % et 200 %, fenêtre étroite, clavier seul | Rien de coupé, tout atteignable | |
