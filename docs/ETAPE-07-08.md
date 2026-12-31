# Étapes 07 et 08 : retouche, gestion des fichiers, partage et impression

## Retouche

Depuis la fiche d'une image, « Retoucher » : rotation, retournements, recadrage (libre, 1:1, 4:3,
3:2, 16:9), luminosité, contraste, saturation, température, exposition, netteté, taille ; export
JPEG, PNG, WebP (sans perte), TIFF ou BMP.

- **L'original n'est jamais modifié.** Le résultat est une nouvelle copie dans le même dossier ; un
  nom déjà pris est refusé.
- Les métadonnées sont reprises de JPEG vers JPEG (avec l'orientation remise à « normale »). Dans
  les autres cas, Omnivia le signale.
- Limites : les HEIC et RAW ne se retouchent pas ; un GIF animé donne une image fixe ; les images en
  16 bits sont enregistrées en 8 bits.

## Fichiers

| Action | Effet |
|---|---|
| Déplacer | Vers un autre album ; en cas de nom pris, un autre nom est demandé |
| Ajouter des fichiers… (dans un album) | Déplace dans le dossier des fichiers choisis ailleurs |
| Retirer de l'album | Déplace à la racine de l'emplacement |
| Supprimer le fichier | Corbeille de Windows ; sans Corbeille, refus |
| Renommer, métadonnées | Comme à l'étape 04 |
| Retirer un emplacement | Dans Paramètres ; aucun fichier supprimé |
| Sélectionner | Déplacer, partager ou supprimer plusieurs fichiers ; chaque échec est nommé |

- **Autre disque** : copie, vérification du contenu, puis la source va à la Corbeille. Si la source
  est sur un volume sans Corbeille (réseau, certaines clés USB), le déplacement est **refusé** et
  rien ne change.
- **Interruption** : la source reste en place tant que la copie n'est pas vérifiée. Un fichier
  `.omnivia-tmp-…` peut rester dans le dossier d'arrivée ; il peut être supprimé. Il n'y a pas de
  journal d'opérations : au démarrage, l'analyse relit le disque.
- Une photo en plusieurs exemplaires apparaît une fois dans « Images » : l'action porte sur
  l'exemplaire affiché, les autres restent.

## Partage

| Destination | Ce que fait Omnivia | Ce qui reste à faire |
|---|---|---|
| LocalSend | Lance LocalSend avec les fichiers sélectionnés | Choisir l'appareil |
| Gmail | Ouvre un nouveau message et montre les fichiers dans l'Explorateur | Glisser les fichiers, envoyer |
| Partage Windows | Ouvre le menu de partage | Choisir la cible, dont le partage à proximité |

Omnivia **n'annonce jamais un envoi réussi** : il ne peut pas le savoir. Il signale une photo qui
contient le lieu de prise de vue. La version Microsoft Store de LocalSend n'est pas détectée : elle
passe par le partage Windows. Aucun accès à votre compte Google ; au-delà de la taille permise par
Gmail, c'est Gmail qui gère. Au plus 100 fichiers par partage.

## Impression

Fiche d'une image, « Imprimer » : imprimante, 1 à 99 copies, format de papier du pilote,
orientation, ajuster / remplir / taille réelle, marges, aperçu, « Paramètres de l'imprimante… ».

- Une image par page ; les vidéos et l'audio ne s'impriment pas.
- Les marges à 0 ne garantissent pas une impression sans bord : la zone imprimable dépend de
  l'imprimante. Aucune gestion de profil de couleur.
- « Envoyé à la file d'impression » ne veut pas dire « imprimé ». L'annulation après envoi se fait
  dans la file d'impression de Windows.
- L'état « hors ligne » ou « sans papier » n'est signalé que si le pilote le dit à Windows.

## Vérifié sous Linux

- Tests automatiques : réglages et export de la retouche, original intact, aucun écrasement,
  déplacements, conflits, retrait à la racine, copie entre disques avec échec de la Corbeille,
  mise en page d'impression.
- Essai de bout en bout de la vraie application. **Sous Linux, la Corbeille, le partage et
  l'imprimante sont remplacés par des dossiers d'essai** : rien n'a été envoyé ni imprimé.

## À vérifier sous Windows

`tester.cmd` imprime deux pages dans un PDF temporaire avec « Microsoft Print to PDF » si elle est
installée, liste les imprimantes et cherche LocalSend. Puis, à la main, sur des copies de photos :

| # | Action | Résultat attendu |
|---|---|---|
| 1 | Retoucher une photo (rotation, recadrage, luminosité), enregistrer | Copie conforme à l'aperçu, original inchangé |
| 2 | « Maintenir pour voir l'original », puis « Revenir à l'original » | L'image de départ revient |
| 3 | Déplacer vers un album contenant le même nom | Conflit signalé, rien d'écrasé |
| 4 | Ajouter des fichiers à un album, puis « Retirer de l'album » | Fichiers déplacés, puis à la racine |
| 5 | Déplacer vers un album d'un autre disque (si vous en avez un) | Fichier arrivé, source dans la Corbeille |
| 6 | Supprimer un fichier, puis le restaurer depuis la Corbeille | Il réapparaît dans Omnivia |
| 7 | Sélectionner trois fichiers et les déplacer | Les trois sont déplacés |
| 8 | Partager par LocalSend (fermé, puis déjà ouvert) | Les fichiers sont sélectionnés dans LocalSend |
| 9 | Partager par Gmail | Nouveau message dans le navigateur, fichiers montrés dans l'Explorateur |
| 10 | Partage Windows, puis annuler | Le menu s'ouvre ; aucune erreur |
| 11 | Imprimer : paramètres de l'imprimante, puis « Annuler » | La fenêtre du pilote s'ouvre, rien ne change |
| 12 | Imprimer une page (ou en PDF) en portrait puis en paysage | Cadrage conforme à l'aperçu |
| 13 | Imprimante éteinte | Signalée, ou la page reste dans la file de Windows |

## Adaptations d'interface

Aperçu validé avant réalisation (Gmail en mode simple). Marquées `ds-adapt` : icônes de retouche et
d'impression, écran de retouche, feuille d'aperçu, liste d'albums, choix en cartes, vignettes
sélectionnées.
