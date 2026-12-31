# Mode d'emploi

Cette page décrit la version actuelle de BackupMe, élément par élément. Elle grandira avec l'application.

> **Rappel :** cette version ne sauvegarde pas encore vos fichiers. Gardez votre méthode de sauvegarde actuelle.

## Le menu de gauche

- **État** montre si le service fonctionne et permet de faire un essai.
- **Aide** contient les pages que vous lisez maintenant. Elles sont incluses dans l'application et se lisent sans connexion Internet.

La fenêtre s'affiche en français si votre système est en français, et en anglais dans les autres cas.

## Est-ce que le service fonctionne ?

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

Vous pouvez fermer la fenêtre. Le service continue de fonctionner.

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
