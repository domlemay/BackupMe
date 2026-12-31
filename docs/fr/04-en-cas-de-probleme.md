# En cas de problème

Cherchez le message que vous voyez, puis suivez les étapes dans l'ordre.

## Coffre introuvable

Le disque de sauvegarde est probablement débranché. Branchez-le, puis réessayez. Sous Windows, vérifiez aussi que sa lettre n'a pas changé. Si elle a changé, ouvrez la sauvegarde avec **Ouvrir une autre sauvegarde…** dans **Restaurer**.

## Il manque de la place

BackupMe s'arrête avant de remplir le disque et n'efface rien. Libérez de l'espace, ou créez une nouvelle sauvegarde sur un disque plus grand.

## Des fichiers n'ont pas pu être lus

Cliquez sur **Voir la liste**. Les causes les plus courantes :

- un fichier ouvert dans un autre programme, surtout sous Windows : fermez-le, puis relancez la sauvegarde;
- un disque débranché;
- sur un Mac, un dossier dont vous avez refusé l'accès : ouvrez **Réglages Système**, **Confidentialité et sécurité**, puis **Accès complet au disque**, et ajoutez BackupMe.

## Le mot de passe est refusé

Vérifiez la touche de verrouillage des majuscules et cochez **Afficher**. Vous pouvez aussi entrer la clé de récupération au même endroit, avec ou sans tirets. Sans l'un ni l'autre, le coffre ne peut pas être ouvert.

## Cet ordinateur n'a pas la clé de ce coffre

BackupMe garde une clé dans le trousseau du système pour ne pas redemander le mot de passe à chaque sauvegarde. Si elle manque, entrez le mot de passe. Sous Linux, il faut un trousseau comme GNOME Keyring ou KWallet, sinon le mot de passe sera demandé chaque fois.

## Le service ne répond pas

1. Cliquez sur **Vérifier de nouveau**. Juste après l'allumage, le service peut prendre un moment à démarrer.
2. Redémarrez l'ordinateur, puis rouvrez BackupMe.
3. Si le message revient, redémarrez le service à la main :

| Système | Comment faire |
| --- | --- |
| Windows | Ouvrez l'application **Services**, trouvez **BackupMe**, faites un clic droit, puis **Démarrer** |
| macOS | Dans Terminal : `sudo launchctl kickstart -k system/app.backupme.service` |
| Linux | Dans un terminal : `sudo systemctl restart backupme` |

4. Si la commande dit que le service n'existe pas, il n'est pas installé. Suivez la page [Installation](02-installation.md).

## Moteur restic : Introuvable

Le programme restic manque à côté du service. Refaites les étapes « Fabriquer l'application » et « Installer le service » de la page [Installation](02-installation.md). La cause la plus fréquente est la ligne qui copie `restic` dans `target/release`, oubliée.

Un antivirus peut aussi avoir mis restic en quarantaine. Regardez dans son historique.

## Accès refusé

- **Sur un Mac**, accordez l'accès complet au disque à `backupme-service`, puis redémarrez le service. Les étapes sont dans [Installation](02-installation.md). Si l'accès était déjà accordé et qu'il ne marche plus après une mise à jour, retirez `backupme-service` de la liste avec le bouton **−**, puis ajoutez-le de nouveau.
- **Sous Windows ou Linux**, ce résultat est inhabituel. Le dossier est peut-être sur un disque réseau ou protégé par un autre logiciel. Signalez-le avec les renseignements demandés plus bas.

## Essai échoué

1. Regardez quelle étape porte un ✕. Le détail est écrit à côté.
2. Vérifiez qu'il reste au moins 100 Mo libres sur le disque du système.
3. Relancez l'essai.
4. S'il échoue encore à la même étape, signalez le problème.

Si vous lisez « une vérification est déjà en cours », attendez quelques secondes et recommencez. Le service fait une seule vérification à la fois pour ne pas ralentir l'ordinateur.

## La fenêtre est vide ou ne s'ouvre pas

- **Windows** : la fenêtre a besoin de Microsoft Edge WebView2, normalement déjà présent. Faites les mises à jour de Windows, puis réessayez.
- **Linux** : le paquet WebKitGTK 4.1 est requis. Refaites la première étape de la page [Installation](02-installation.md).

## Trouver le journal

Le journal contient les messages techniques du service.

| Système | Où regarder |
| --- | --- |
| Windows | Pas encore de journal dans cette version |
| macOS | `/Library/Logs/BackupMe.log` |
| Linux | Dans un terminal : `sudo journalctl -u backupme` |

## Demander de l'aide

Ouvrez un billet sur GitHub : https://github.com/domlemay/BackupMe/issues

Indiquez :

- votre système et sa version, par exemple Windows 11 ou macOS 27;
- la version du service, affichée dans **État**;
- le message exact, ou une capture d'écran;
- ce que vous faisiez juste avant.

Les billets sont publics. N'y mettez jamais de mot de passe, et cachez les noms de fichiers ou de personnes que vous ne voulez pas montrer.
