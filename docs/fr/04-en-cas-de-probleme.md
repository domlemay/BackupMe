# En cas de problème

Cherchez le message que vous voyez, puis suivez les étapes dans l'ordre.

## Sauvegarde introuvable

Le disque de sauvegarde est probablement débranché. Branchez-le, puis réessayez. Sous Windows, vérifiez aussi que sa lettre n'a pas changé. Si elle a changé, redonnez-lui la même dans la **Gestion des disques** de Windows. Pour seulement récupérer des fichiers, utilisez **Ouvrir une autre sauvegarde…** dans **Restaurer**.

![L'écran Détails quand la sauvegarde est introuvable, avec les gestes à faire](../images/fr/probleme.webp)

## Le serveur ne répond pas ou refuse la connexion

Les versions déjà enregistrées ne sont pas touchées.

- **Le serveur ne répond pas** : vérifiez votre connexion Internet, puis que le serveur est allumé et que son adresse et son port n'ont pas changé. Une sauvegarde prévue est reprise plus tard.
- **Le serveur refuse le nom d'utilisateur, le mot de passe ou cet ordinateur** : la clé de BackupMe a peut-être été retirée du serveur. Dans **Détails**, cliquez sur **Rétablir la connexion** et entrez le mot de passe du serveur.
- **Ce serveur n'a plus la même empreinte** : le serveur a été réinstallé, ou un autre ordinateur se fait passer pour lui. Demandez la nouvelle empreinte à votre hébergeur. Utilisez **Rétablir la connexion** seulement si elle est identique à celle affichée.
- **Ce serveur n'accepte pas les clés SSH** : demandez à votre hébergeur de les activer. BackupMe en a besoin, car il n'enregistre pas votre mot de passe.
- **Le trousseau de cet ordinateur n'est pas disponible** : sous Linux, installez GNOME Keyring ou KWallet, puis rouvrez votre session.

## Une copie n'est pas à jour

La sauvegarde principale n'est pas touchée. Dans **Détails**, la section **Copies ailleurs** donne la raison.

1. Rebranchez le disque de la copie. Pour un NAS, ouvrez son dossier dans l'explorateur de fichiers ou le Finder pour le reconnecter.
2. Cliquez sur **Sauvegarder maintenant**. La copie se fait à la fin.
3. Si cet endroit n'existe plus, cliquez sur **Retirer** à côté de la copie, puis ajoutez-en une autre.

## Une base de données ou une machine virtuelle pose problème

Le message donne le nom de l'élément et ce que son programme a répondu.

- **Le programme est introuvable.** Installez les outils de la base sur cet ordinateur, comme `mysqldump`, `pg_dump`, `mongodump` ou `sqlcmd`. Pour une machine virtuelle, installez les commandes de son programme, comme `vmrun`, `prlctl` ou `virsh`.
- **L'accès est refusé.** Rangez le mot de passe comme l'explique la partie « Si la base demande un mot de passe » du [mode d'emploi](03-mode-emploi.md).
- **BackupMe ne peut pas préparer cet élément.** SQL Server doit être sur cet ordinateur, et les disques d'une machine KVM doivent être des fichiers. Sinon, passez par **Vos commandes**.
- **La remise en marche a échoué.** Vos fichiers sont sauvegardés, mais la machine est peut-être restée arrêtée. Démarrez-la depuis son programme. Sous Linux, cela arrive si votre session n'est pas ouverte pendant la sauvegarde.

## Il manque de la place

BackupMe s'arrête avant de remplir le disque et n'efface rien sans votre accord. Vous avez trois choix :

- libérer de l'espace sur le disque, puis cliquer sur **J'ai libéré de l'espace, reprendre**;
- supprimer de vieilles versions avec **Gérer les versions**, dans **Détails**;
- choisir **Effacer les plus vieilles versions** dans **Modifier l'horaire**.

Si rien de cela ne suffit, créez une nouvelle sauvegarde sur un disque plus grand.

## Des fichiers n'ont pas pu être lus

Cliquez sur **Voir la liste**. Les causes les plus courantes :

- un fichier ouvert dans un autre programme, surtout sous Windows : fermez-le, puis relancez la sauvegarde. Avec un compte d'administrateur, l'option **Fichiers ouverts** des **Réglages** permet aussi de le copier;
- un disque débranché;
- sur un Mac, un dossier que macOS protège : dans **Réglages**, sous **Accès à vos dossiers**, cliquez sur **Donner l'accès**.

## La destination n'accepte pas certains noms

Cela arrive avec des copies lisibles. Windows et plusieurs clouds refusent certains signes, comme `?`, `:` ou `"`. Un disque peut aussi confondre deux noms qui ne diffèrent que par les majuscules.

1. Cliquez sur **Voir la liste**.
2. Renommez ces fichiers sur votre ordinateur, puis cliquez sur **Sauvegarder maintenant**.

Un coffre chiffré accepte tous les noms.

## Une sauvegarde prévue ne s'est pas faite

1. Dans **Mes sauvegardes**, regardez si un message demande d'installer ou de mettre à jour le service.
2. Vérifiez que la sauvegarde n'est pas **Suspendue** et que BackupMe n'est pas en pause.
3. Vérifiez que le disque était branché et l'ordinateur allumé. Sur batterie, BackupMe attend que l'ordinateur soit branché, sauf si vous décochez ce réglage.
4. Cliquez sur **Sauvegarder maintenant**. Si elle échoue, le message explique pourquoi.

## Beaucoup de fichiers ont changé d'un coup

Au moins la moitié de vos fichiers ont changé ou disparu depuis la version d'avant. Aucune ancienne version n'est effacée en attendant votre réponse.

- **Le changement vient de vous**, par exemple un grand ménage ou un logiciel qui a converti vos fichiers : dans **Détails**, cliquez sur **C'est normal**.
- **Vous ne savez pas d'où il vient** :

1. Ouvrez quelques fichiers. S'ils ne s'ouvrent plus ou si leur nom a une fin inconnue, un virus les a peut-être chiffrés.
2. Débranchez le disque de sauvegarde, puis coupez la connexion Internet.
3. Faites nettoyer l'ordinateur avant de rebrancher le disque.
4. Dans **Restaurer**, choisissez une version d'avant la date indiquée par l'alerte.
5. Quand tout est revenu, cliquez sur **C'est normal**.

Si l'espace manque pendant ce temps, BackupMe s'arrête au lieu d'effacer de vieilles versions.

## Des données de la sauvegarde sont abîmées

BackupMe a relu une partie de la sauvegarde et des données ne correspondent plus. Le disque est peut-être en fin de vie.

1. Ne supprimez rien. Les fichiers intacts restent récupérables.
2. Créez une nouvelle sauvegarde, de préférence sur un autre disque.
3. Gardez l'ancienne sauvegarde tant que vous pourriez avoir besoin d'une ancienne version.

## Le mot de passe est refusé

Vérifiez la touche de verrouillage des majuscules et cochez **Afficher**. Vous pouvez aussi entrer la clé de récupération au même endroit, avec ou sans tirets. Sans l'un ni l'autre, le coffre ne peut pas être ouvert.

## Cet ordinateur n'a pas la clé de ce coffre

BackupMe garde une clé dans le trousseau du système pour ne pas redemander le mot de passe à chaque sauvegarde. Si elle manque, entrez le mot de passe. Sous Linux, il faut un trousseau comme GNOME Keyring ou KWallet, sinon le mot de passe sera demandé chaque fois.

## Le service ne répond pas

1. Si un bouton propose d'installer ou de mettre à jour le service, cliquez dessus. Sinon, cliquez sur **Vérifier de nouveau**. Juste après l'allumage, le service peut prendre un moment à démarrer.
2. Redémarrez l'ordinateur, puis rouvrez BackupMe.
3. Si le message revient, redémarrez le service à la main :

| Système | Comment faire |
| --- | --- |
| Windows | Ouvrez l'application **Services**, trouvez **BackupMe**, faites un clic droit, puis **Démarrer** |
| macOS | Dans Terminal : `sudo launchctl kickstart -k system/app.backupme.service` |
| Linux | Dans un terminal : `sudo systemctl restart backupme` |

4. Si la commande dit que le service n'existe pas, cliquez sur **Installer le service** dans **Réglages**.

## Moteur restic : Introuvable

Le programme restic manque à côté du service. Dans **Réglages**, cliquez sur **Retirer le service**, puis sur **Installer le service**. Si le message revient, téléchargez BackupMe de nouveau et installez-le par-dessus. Voyez [Installation](02-installation.md).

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
- **Linux** : installez BackupMe avec `apt`, comme dans la page [Installation](02-installation.md). Il ajoute ce qui manque, dont WebKitGTK 4.1.

## La mise à jour ne s'installe pas

1. Vérifiez votre connexion Internet et attendez la fin des sauvegardes en cours, puis réessayez.
2. Si l'erreur revient, téléchargez la nouvelle version et installez-la par-dessus. Voyez [Installation](02-installation.md).

BackupMe refuse un fichier dont la signature n'est pas la bonne. La version en place continue de fonctionner.

## Trouver le journal

Le journal contient les messages techniques du service.

| Système | Où regarder |
| --- | --- |
| Windows | Pas encore de journal dans cette version |
| macOS | `/Library/Logs/BackupMe.log` |
| Linux | Dans un terminal : `sudo journalctl -u backupme` |

## Demander de l'aide

Ouvrez un billet sur GitHub : https://github.com/domlemay/BackupMe/issues/new/choose

Indiquez :

- votre système et sa version, par exemple Windows 11 ou macOS 27;
- la version du service, affichée au bas des **Réglages**;
- le message exact, ou une capture d'écran;
- ce que vous faisiez juste avant.

Les billets sont publics. N'y mettez jamais de mot de passe, et cachez les noms de fichiers ou de personnes que vous ne voulez pas montrer.
