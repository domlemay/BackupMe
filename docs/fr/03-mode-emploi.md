# Mode d'emploi

Cette page décrit la version actuelle de BackupMe, écran par écran. Elle grandira avec l'application.

> **Rappel :** les sauvegardes se lancent à la main dans cette version. BackupMe ne le fait pas à votre place.

## Le menu de gauche

- **Mes sauvegardes** montre vos sauvegardes et leur dernier résultat.
- **Restaurer** permet de récupérer des fichiers.
- **État** montre si le service fonctionne et permet de faire un essai.
- **Aide** contient les pages que vous lisez maintenant. Elles sont incluses dans l'application et se lisent sans connexion Internet.

La fenêtre s'affiche en français si votre système est en français, et en anglais dans les autres cas.

## Créer une sauvegarde

Cliquez sur **Nouvelle sauvegarde**. La création se fait en quatre écrans, et vous pouvez revenir en arrière en tout temps.

### 1. Fichiers

Donnez un nom à la sauvegarde, puis cochez les dossiers et les fichiers à protéger. La flèche à gauche d'un dossier montre son contenu.

- Une case cochée protège le dossier au complet, y compris ce qui s'y ajoutera plus tard.
- Un tiret veut dire qu'une partie seulement du dossier est cochée.
- **Afficher les éléments cachés** montre les dossiers que votre système cache d'habitude.
- **Ignorer les fichiers temporaires** laisse de côté la corbeille, les caches et les fichiers `*.tmp` et `~$*`, même s'ils sont cochés.
- **Exclure d'autres fichiers** accepte un nom par ligne. L'étoile remplace n'importe quoi : `*.iso` exclut toutes les images de disque.

L'encadré vert calcule l'espace requis à mesure que vous cochez.

### 2. Destination

Choisissez un disque et un dossier. BackupMe y crée un sous-dossier au nom de la sauvegarde. Un avertissement s'affiche si le disque contient aussi vos fichiers ou s'il n'y a pas assez de place.

### 3. Protection

Choisissez un mot de passe d'au moins 10 caractères. Une phrase facile à retenir convient bien.

BackupMe vous donne aussi une **clé de récupération**, qui ouvre le coffre si vous oubliez le mot de passe. Imprimez-la ou enregistrez-la sur un autre appareil, puis cochez **J'ai rangé la clé ailleurs que sur cet ordinateur**. Elle n'est montrée qu'ici.

> **Sans le mot de passe ni la clé, vos fichiers sont perdus.** BackupMe ne garde aucune copie de l'un ou de l'autre et ne peut pas vous dépanner.

### 4. Résumé

Vérifiez, puis cliquez sur **Créer et sauvegarder maintenant**.

## Lancer une sauvegarde

Dans **Mes sauvegardes**, cliquez sur **Sauvegarder maintenant**. Seuls les changements sont copiés, et les anciennes versions restent disponibles.

| Résultat | Signification |
| --- | --- |
| Réussie | Tous les fichiers choisis sont dans le coffre |
| Réussie, avec des fichiers manquants | Une version existe, mais certains fichiers n'ont pas pu être lus. Cliquez sur **Voir la liste** |
| Échouée | Aucune nouvelle version. Le message explique pourquoi, et les versions précédentes sont intactes |
| Arrêtée | Vous avez arrêté la sauvegarde. La prochaine reprendra ce qui est déjà copié |

Gardez la fenêtre ouverte pendant une sauvegarde. Si vous la fermez, BackupMe vous demande d'abord si vous voulez tout arrêter.

- **Modifier** change les fichiers choisis. Les versions déjà enregistrées ne changent pas.
- **Retirer** enlève la sauvegarde de la liste, après le mot de passe. Le coffre reste sur son disque et peut encore être ouvert depuis **Restaurer**.

Les anciennes versions ne sont pas encore effacées automatiquement. Le coffre grossit donc avec vos changements.

## Récupérer des fichiers

1. Ouvrez **Restaurer** et choisissez la sauvegarde.
2. Choisissez une version selon sa date.
3. Cochez les fichiers ou les dossiers. La flèche à droite ouvre un dossier. BackupMe indique ce qui a été modifié ou supprimé depuis.
4. Choisissez où les remettre.
5. Cliquez sur **Restaurer**, ou sur **Tout restaurer** pour la version au complet, puis entrez le mot de passe ou la clé de récupération.

| Choix | Ce qui se passe |
| --- | --- |
| À côté de l'original | Rien n'est remplacé. Si l'original existe encore, la copie porte la mention « restauré » et la date |
| Dans un autre dossier | Vous choisissez le dossier |
| Remplacer l'original | Le fichier actuel est remplacé, après une confirmation. Les fichiers ajoutés depuis dans un dossier restent là |

Chaque fichier restauré est relu et vérifié.

### Sur un autre ordinateur

Si l'ordinateur est perdu ou brisé, installez BackupMe sur un autre, puis branchez le disque de sauvegarde. Dans **Restaurer**, choisissez **Ouvrir une autre sauvegarde…**, sélectionnez le dossier qui porte le nom de la sauvegarde, puis entrez le mot de passe ou la clé de récupération.

## Est-ce que le service fonctionne ?

Le service préparera les sauvegardes automatiques de la prochaine étape. Dans cette version, il ne touche pas à vos fichiers, et vos sauvegardes fonctionnent même s'il est arrêté.

Le premier encadré donne la réponse.

| Message | Signification | Quoi faire |
| --- | --- | --- |
| Vérification… | La fenêtre attend la réponse du service | Patientez un instant |
| Le service fonctionne | Tout va bien | Rien |
| Le service ne répond pas | Il est arrêté ou pas installé | Voyez [En cas de problème](04-en-cas-de-probleme.md) |

Quand le service fonctionne, trois renseignements s'affichent :

- **Version du service** : utile si vous demandez de l'aide.
- **Moteur restic** : la version du programme qui copie et chiffre les fichiers. S'il est écrit « Introuvable », l'installation est à refaire.
- **Actif depuis** : le temps écoulé depuis le démarrage du service.

Le service continue de fonctionner quand la fenêtre est fermée.

## Faire un essai de sauvegarde

L'essai prouve que votre ordinateur peut sauvegarder et récupérer des fichiers sans les abîmer.

1. Ouvrez **État**.
2. Cliquez sur **Lancer l'essai**.
3. Attendez le résultat. L'essai dure en général quelques secondes, parfois plus sur un ordinateur lent.

BackupMe utilise un petit dossier témoin d'environ 7 Mo, qu'il crée puis efface. Il ne touche pas à vos fichiers. Chaque ligne du résultat correspond à une vérification :

| Étape | Ce qui est vérifié |
| --- | --- |
| Préparer le dossier témoin | Le service peut écrire dans son propre dossier |
| Créer le dépôt chiffré | Le « coffre » qui reçoit les fichiers peut être créé |
| Sauvegarder | Les fichiers sont copiés dans le coffre |
| Relire le dépôt | Tout ce qui est dans le coffre est lisible et intact |
| Refuser un mauvais mot de passe | Le coffre ne s'ouvre pas sans le bon mot de passe |
| Restaurer | Les fichiers ressortent du coffre |
| Comparer les fichiers | Chaque fichier restauré est identique à l'original |

Un ✓ veut dire que l'étape a réussi, un ✕ qu'elle a échoué. Le temps est en millisecondes : 1 000 ms font une seconde.

## Vérifier l'accès à vos dossiers

La section **Accès à vos dossiers** montre si le service pourra lire les dossiers courants. Il essaie seulement de les ouvrir. Il ne copie rien.

| Résultat | Signification |
| --- | --- |
| Accès permis | Le service peut lire ce dossier |
| Accès refusé | Le système bloque la lecture |
| Accès partiel | Certains comptes ou certains disques sont lisibles, d'autres non |
| Aucun dossier | Ce dossier n'existe pas sur l'ordinateur |

La vérification couvre tous les comptes de l'ordinateur. Sur un Mac, un refus est normal tant que l'autorisation n'est pas accordée. Les étapes sont dans [Installation](02-installation.md).

Pour refaire la vérification après un changement, fermez puis rouvrez la fenêtre.

## Bien protéger vos fichiers dès maintenant

Ces conseils valent pour n'importe quel outil de sauvegarde.

- **Suivez la règle 3-2-1.** Gardez 3 exemplaires de vos fichiers importants, sur 2 supports différents, dont 1 hors de la maison ou du bureau.
- **Gardez une copie débranchée.** Un disque externe rangé ailleurs résiste à un virus, à une surtension et à un incendie.
- **Ne confondez pas synchronisation et sauvegarde.** Avec OneDrive, Google Drive ou iCloud, un fichier effacé sur l'ordinateur l'est aussi dans le cloud.
- **Essayez de récupérer un fichier de temps en temps.** Une sauvegarde qu'on n'a jamais restaurée n'est pas une certitude.
- **Notez vos mots de passe ailleurs que sur l'ordinateur sauvegardé.**
