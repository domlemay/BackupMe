# Mode d'emploi

Cette page décrit la version actuelle de BackupMe, écran par écran. Elle grandira avec l'application. Les noms et les fichiers des images sont des exemples.

## Le menu de gauche

- **Mes sauvegardes** montre vos sauvegardes et leur dernier résultat.
- **Restaurer** permet de récupérer des fichiers.
- **Historique** montre tout ce qui a été fait, et si cela a réussi.
- **Réglages** règle la vitesse et les alertes, et montre si le service fonctionne.
- **Aide** contient les pages que vous lisez maintenant. Elles sont incluses dans l'application et se lisent sans connexion Internet.
- **Mise à jour** apparaît sous **Aide** seulement quand une nouvelle version est prête.
- **Soutenir BackupMe**, en bas, explique comment aider le projet. Rien ne vous oblige à le faire.

Le numéro de version est écrit tout en bas du menu.

La fenêtre s'affiche en français si votre système est en français, et en anglais dans les autres cas.

## Créer une sauvegarde

Cliquez sur **Nouvelle sauvegarde**. La création se fait en cinq écrans, et vous pouvez revenir en arrière en tout temps.

### 1. Fichiers

Donnez un nom à la sauvegarde, puis cochez les dossiers et les fichiers à protéger. La flèche à gauche d'un dossier montre son contenu.

- Une case cochée protège le dossier au complet, y compris ce qui s'y ajoutera plus tard.
- Un tiret veut dire qu'une partie seulement du dossier est cochée.
- **Afficher les éléments cachés** montre les dossiers que votre système cache d'habitude.
- **Ignorer les fichiers temporaires** laisse de côté la corbeille, les caches et les fichiers `*.tmp` et `~$*`, même s'ils sont cochés.
- **Exclure d'autres fichiers** accepte un nom par ligne. L'étoile remplace n'importe quoi : `*.iso` exclut toutes les images de disque.

L'encadré vert calcule l'espace requis à mesure que vous cochez.

![Étape 1 : trois dossiers cochés dans Documents et l'espace requis à droite](../images/fr/creer-1-fichiers.webp)

### 2. Destination

Choisissez un endroit et un dossier. BackupMe y crée un sous-dossier au nom de la sauvegarde. Un avertissement s'affiche si le disque contient aussi vos fichiers ou s'il n'y a pas assez de place.

![Étape 2 : le choix du disque et du dossier, avec l'espace libre](../images/fr/creer-2-destination.webp)

| Endroit | À savoir |
| --- | --- |
| Disque ou clé USB | Le plus simple. BackupMe peut y écrire même si personne n'a ouvert de session |
| Cloud : OneDrive, Dropbox, iCloud ou Google Drive | BackupMe écrit dans le dossier du cloud sur votre ordinateur, puis le cloud l'envoie. La sauvegarde occupe donc aussi de la place sur l'ordinateur |
| Bibliothèque SharePoint | Synchronisez-la d'abord avec OneDrive, puis choisissez son dossier avec **Parcourir…** |
| NAS ou dossier partagé | Connectez-le d'abord dans l'explorateur de fichiers ou le Finder, puis choisissez-le avec **Parcourir…**. Sous Windows, une adresse comme `\\NAS\Sauvegardes` convient aussi |
| Serveur ou VPS | Choisissez **Un serveur ou un VPS (SFTP)…**. BackupMe s'y connecte lui-même, même si personne n'a ouvert de session |

> **Cloud et NAS : gardez votre session ouverte.** Un NAS est relié à votre session, et l'envoi vers un cloud aussi. Si personne n'a ouvert de session à l'heure prévue, la sauvegarde vers un NAS échoue et sera reprise plus tard. BackupMe ne peut pas confirmer que le cloud a fini l'envoi : vérifiez-le dans l'icône du cloud.

#### Sur un serveur ou un VPS

Il faut un serveur qui accepte les connexions SFTP par SSH, et un compte sur ce serveur. L'hébergeur ou la personne qui gère le serveur vous donne ces renseignements.

1. Choisissez **Un serveur ou un VPS (SFTP)…**.
2. Remplissez **Adresse du serveur**, **Port**, **Nom d'utilisateur**, **Mot de passe du serveur** et **Dossier sur le serveur**, puis cliquez sur **Se connecter**.
3. À la question **Est-ce bien votre serveur ?**, comparez l'empreinte affichée avec celle que donne votre hébergeur, puis cliquez sur **Oui, c'est mon serveur**.

![Le formulaire de connexion à un serveur, avec l'empreinte à vérifier](../images/fr/serveur.webp)

Le mot de passe du serveur sert une seule fois et n'est jamais enregistré. BackupMe ajoute sa propre clé à votre compte sur le serveur, puis utilise cette clé. Si l'empreinte du serveur change un jour, BackupMe refuse de s'y connecter et vous avertit.

Dans un coffre chiffré, vos fichiers sont chiffrés avant de partir. L'espace libre s'affiche seulement si le serveur le donne, et il n'est pas possible d'y réserver de l'espace.

### 3. Protection

Choisissez d'abord sous quelle forme garder vos fichiers. Ce choix ne change plus ensuite.

| | Coffre chiffré | Copies lisibles |
| --- | --- | --- |
| S'ouvre sans BackupMe | Non | Oui, dans l'explorateur de fichiers |
| Protégé si le disque est volé | Oui | Non |
| Mot de passe | Oui, avec une clé de récupération | Aucun |
| Convient pour | Documents personnels, clients, cloud | Photos ou fichiers à consulter partout |

#### Avec un coffre chiffré

Choisissez un mot de passe d'au moins 10 caractères. Une phrase facile à retenir convient bien.

BackupMe vous donne aussi une **clé de récupération**, qui ouvre le coffre si vous oubliez le mot de passe. Imprimez-la ou enregistrez-la sur un autre appareil, puis cochez **J'ai rangé la clé ailleurs que sur cet ordinateur**. Elle n'est montrée qu'ici.

> **Sans le mot de passe ni la clé, vos fichiers sont perdus.** BackupMe ne garde aucune copie de l'un ou de l'autre et ne peut pas vous dépanner.

![Étape 3 : le mot de passe à gauche et la clé de récupération à droite](../images/fr/creer-3-protection.webp)

#### Avec des copies lisibles

![Étape 3 : les copies lisibles choisies, avec l'avertissement sur l'absence de chiffrement](../images/fr/copies-lisibles.webp)

Il n'y a rien d'autre à choisir. Le dossier de la sauvegarde contient ensuite :

| Dossier | Contenu |
| --- | --- |
| `Fichiers` | Votre dernière sauvegarde, avec les mêmes dossiers que sur l'ordinateur |
| `Anciennes versions` | Un dossier par date, avec les fichiers changés ou effacés depuis cette date |
| `backupme` | La liste des fichiers de chaque version. N'y touchez pas |

Ouvrez et copiez ce que vous voulez, mais ne modifiez rien à cet endroit : votre changement serait perdu. Pour revoir une date au complet, utilisez plutôt **Restaurer**.

> **Toute personne qui a accès à cet endroit peut lire vos fichiers.** Pensez-y surtout pour un cloud, un serveur ou une clé USB.

- Certains noms ne sont pas acceptés partout, par exemple avec un `?` ou un `:` sous Windows et dans OneDrive. BackupMe vous donne la liste des fichiers à renommer.
- Un raccourci de type « lien symbolique » n'apparaît pas dans `Fichiers`, mais **Restaurer** le remet en place.
- L'option **Fichiers ouverts** ne s'applique pas à ce format. Pour les fichiers d'Outlook, choisissez un coffre chiffré.

### 4. Horaire

**Fréquence** : chaque heure, chaque jour, chaque semaine, chaque mois ou **À la main**. Si l'ordinateur était éteint à l'heure prévue, la sauvegarde se fait à son retour.

**À chaque sauvegarde**, choisissez ce que deviennent les anciennes versions :

| Choix | Ce qui est gardé |
| --- | --- |
| Garder les anciennes versions | Toutes celles du dernier jour, puis une par jour pendant 7 jours, une par semaine pendant 4 semaines et une par mois pendant 12 mois |
| Remplacer l'ancienne version | La plus récente seulement. Un fichier effacé par erreur disparaît donc de la sauvegarde à la sauvegarde suivante |

**Si l'espace manque**, choisissez ce que fait BackupMe :

- **M'avertir et arrêter** : rien n'est effacé sans vous.
- **Effacer les plus vieilles versions** : BackupMe fait de la place, en gardant toujours au moins les 5 plus récentes.

**Réserver de l'espace sur ce disque** met de la place de côté pour que rien d'autre ne la remplisse. BackupMe l'utilise quand il en a besoin.

![Étape 4 : une sauvegarde chaque jour à 20 h, qui garde les anciennes versions](../images/fr/creer-4-horaire.webp)

### 5. Résumé

Vérifiez, puis cliquez sur **Créer et sauvegarder maintenant**.

![Étape 5 : le résumé des choix, avec un lien Modifier à chaque ligne](../images/fr/creer-5-resume.webp)

## Suivre vos sauvegardes

**Mes sauvegardes** montre le dernier résultat et la prochaine date. Les petites barres à droite résument les dernières sauvegardes. Pour ne pas attendre l'heure prévue, cliquez sur **Sauvegarder maintenant**. Seuls les changements sont copiés.

![L'écran Mes sauvegardes : le résultat, la prochaine date et les barres de chaque sauvegarde](../images/fr/accueil.webp)

| Résultat | Signification |
| --- | --- |
| Réussie | Tous les fichiers choisis sont dans la sauvegarde |
| Réussie, avec des fichiers manquants | Une version existe, mais certains fichiers n'ont pas pu être lus, ou leur nom n'est pas accepté. Cliquez sur **Voir la liste** |
| Échouée | Aucune nouvelle version. Le message explique pourquoi, et les versions précédentes sont intactes |
| Arrêtée | Vous avez arrêté la sauvegarde. La prochaine reprendra ce qui est déjà copié |

Les sauvegardes prévues se font même si la fenêtre est fermée et si personne n'a ouvert de session. Une sauvegarde prévue qui échoue est reprise après 15 minutes, 1 heure, puis 4 heures.

### L'écran Détails

Cliquez sur **Détails** pour voir l'historique, l'horaire et l'espace libre.

![L'écran Détails : les dernières sauvegardes à gauche, l'horaire et l'espace libre à droite](../images/fr/details.webp)

- **Modifier l'horaire** change la fréquence, les versions gardées et ce qui arrive si l'espace manque. Une sauvegarde créée avec une ancienne version de BackupMe garde toutes ses versions tant que vous ne changez pas ce choix.
- **Modifier les fichiers** change les fichiers choisis. Les versions déjà enregistrées ne changent pas.
- **Suspendre** arrête l'horaire de cette sauvegarde jusqu'à **Reprendre**.
- **Gérer les versions** permet d'en supprimer une.
- **Retirer** enlève la sauvegarde de la liste. Ses fichiers restent à leur place et peuvent encore être ouverts depuis **Restaurer**.

Pour supprimer une version ou retirer une sauvegarde, un coffre chiffré demande le mot de passe. Des copies lisibles demandent seulement une confirmation.

Une fois par semaine, BackupMe relit une partie de la sauvegarde pour vérifier que vos fichiers sont encore intacts. Tout est relu en 12 semaines.

Une fois par mois, BackupMe fait aussi un **essai de restauration** : il récupère jusqu'à dix fichiers pris au hasard dans la dernière version et vérifie qu'ils sont intacts. Rien n'est écrit sur vos disques, et vos fichiers ne sont pas touchés. Les fichiers de plus de 50 Mo ne font pas partie de l'essai. Si un fichier est abîmé, une alerte apparaît. Les deux dates sont dans **Détails**, et chaque contrôle est noté dans **Historique**.

### Si beaucoup de fichiers changent d'un coup

BackupMe compare chaque version à la précédente. Si au moins la moitié de vos fichiers ont changé de contenu ou disparu, il vous avertit. C'est peut-être un virus qui chiffre vos fichiers, ou un dossier effacé par erreur.

![L'alerte dans Détails, avec les gestes à faire et le bouton C'est normal](../images/fr/suspect.webp)

Tant que vous n'avez pas répondu, BackupMe continue de sauvegarder, mais n'efface plus aucune ancienne version, ni sur la destination ni dans les copies. Si le changement vient de vous, cliquez sur **C'est normal**.

Renommer un dossier ne déclenche pas l'alerte. Une sauvegarde de moins de 50 fichiers n'est pas surveillée, et un changement lent, étalé sur plusieurs sauvegardes, peut passer inaperçu. Gardez donc aussi un antivirus, et une copie sur un disque que vous débranchez.

### Garder des copies ailleurs

Une sauvegarde sur un seul disque disparaît avec ce disque. Dans **Détails**, la section **Copies ailleurs** permet d'en garder d'autres exemplaires.

1. Cliquez sur **Ajouter une copie**.
2. Choisissez l'endroit : un autre disque que la sauvegarde principale, un cloud, un NAS ou un serveur.
3. Choisissez le moment, puis cliquez sur **Ajouter**.

| Moment | Ce qui est gardé |
| --- | --- |
| Après chaque sauvegarde | Le même contenu que la sauvegarde principale. Une version effacée de l'une l'est aussi de l'autre |
| Une copie complète par mois | Un dossier par mois, que rien ne modifie ensuite. Les plus vieux sont effacés au-delà du nombre de mois choisi |

La première copie se fait à la prochaine sauvegarde. Une copie qui échoue, par exemple parce que son disque est débranché, n'empêche pas la sauvegarde principale de réussir. BackupMe vous avertit et réessaie à la sauvegarde suivante.

![La section Copies ailleurs, avec une copie à jour et une copie du mois](../images/fr/copies.webp)

### Copier tout de suite sur une clé USB

1. Branchez la clé ou le disque.
2. Dans **Détails**, cliquez sur **Copier sur un disque** et choisissez l'endroit.
3. Laissez **Vérifier la copie** coché pour que tout soit relu, puis cliquez sur **Copier maintenant**.
4. Attendez le message de fin, puis éjectez la clé avant de la débrancher.

La clé contient alors toute la sauvegarde, avec ses versions. Refaire la copie sur la même clé n'ajoute que les changements. BackupMe ne copie jamais sur une clé sans que vous le demandiez.

Chaque copie s'ouvre comme la sauvegarde principale : dans **Restaurer**, choisissez **Ouvrir une autre sauvegarde…**, puis entrez le même mot de passe ou la même clé de récupération. Une copie prend la forme de la sauvegarde principale : des copies lisibles donnent des copies lisibles, qui s'ouvrent sans mot de passe.

### Bases de données et machines virtuelles

Une base de données ou une machine virtuelle en marche change sans arrêt. Copier ses fichiers tels quels donne souvent une copie inutilisable. Dans **Détails**, la section **Bases de données et machines virtuelles** règle ce problème.

1. Cliquez sur **Ajouter** et choisissez le type.
2. Écrivez le nom de la base ou de la machine, comme il apparaît dans son programme. Pour SQLite et VMware, choisissez plutôt son fichier. Redis n'a besoin d'aucun nom.
3. Cliquez sur **Vérifier et ajouter**. BackupMe s'assure qu'il la trouve, sans rien changer.

![La section Bases de données et machines virtuelles, avec une base MySQL, une machine VirtualBox et la liste des types](../images/fr/preparations.webp)

| Type | Ce que BackupMe fait à chaque sauvegarde |
| --- | --- |
| MySQL ou MariaDB | Exporte la base dans un fichier `.sql`, sans l'arrêter |
| PostgreSQL | Exporte la base dans un fichier `.dump`, sans l'arrêter |
| SQL Server, sous Windows | Exporte la base dans un fichier `.bak`, sans l'arrêter. Le serveur doit être sur cet ordinateur |
| MongoDB | Exporte la base dans un fichier `.archive`, sans l'arrêter |
| SQLite | Fait une copie complète du fichier, même pendant qu'un programme l'utilise |
| Redis ou Valkey | Exporte toutes les données du serveur dans un fichier `.rdb`, sans l'arrêter |
| Firebird | Exporte la base dans un fichier `.fbk`, sans l'arrêter |
| VirtualBox | Met la machine en pause si elle est en marche, copie son dossier et ses disques, puis la redémarre sans fenêtre. Pour la revoir, cliquez sur **Afficher** dans VirtualBox |
| VMware Workstation ou Fusion | Comme VirtualBox. Ouvrez la machine dans VMware pour la revoir |
| Parallels, sur un Mac | Met la machine en pause si elle est en marche, copie son dossier et ses disques, puis la redémarre |
| KVM ou QEMU, sous Linux | Comme Parallels, avec en plus la description de la machine dans un fichier `.xml`. Pour virt-manager et GNOME Machines |
| Hyper-V, sous Windows | Exporte la machine au complet, sans l'arrêter |
| Vos commandes | Lance vos commandes avant la copie, puis celles d'après, même si la copie échoue |

Si une de ces étapes échoue avant la copie, la sauvegarde s'arrête et BackupMe vous avertit. Il ne garde jamais un vieil export en vous laissant croire qu'il est récent.

Les exports passent par le dossier `BackupMe exports` de votre dossier personnel, et en sont effacés une fois copiés. Prévoyez assez de place sur l'ordinateur pour le plus gros.

> **À savoir :** ces programmes tournent avec vos droits ordinaires. Une sauvegarde qui en utilise ne copie donc pas les fichiers ouverts, même si ce réglage est activé. Gardez les fichiers d'Outlook dans une autre sauvegarde.

#### Ce que certains types demandent

- **SQL Server :** votre compte Windows doit avoir le droit de sauvegarder la base. Dans **Autre utilisateur ou autre serveur**, écrivez le nom de l'instance, comme `.\SQLEXPRESS`. Sans nom, BackupMe utilise l'instance par défaut.
- **MongoDB :** installez les outils gratuits « MongoDB Database Tools », séparés du serveur.
- **Firebird :** écrivez le chemin ou l'alias de la base, puis l'adresse `localhost` si un serveur la tient ouverte.
- **Hyper-V :** ajoutez votre compte au groupe « Administrateurs Hyper-V » de Windows, puis rouvrez votre session. L'ordinateur doit avoir la place pour une copie complète de la machine.
- **Parallels :** ses commandes peuvent demander l'édition Pro ou Business.
- **KVM :** votre compte doit pouvoir gérer les machines, comme les membres du groupe `libvirt`. Seuls les disques gardés dans des fichiers sont pris en charge.

#### Oracle, UTM et les autres

- **Oracle :** ses exports s'écrivent dans un dossier du serveur, que seul un administrateur d'Oracle peut choisir. Demandez-lui un export régulier avec `expdp`, puis cochez ce dossier dans votre sauvegarde.
- **UTM, sur un Mac :** ses commandes ne marchent pas quand votre session est fermée. Arrêtez la machine, puis cochez son fichier `.utm` dans la sauvegarde.
- **Tout autre produit** qui a une commande d'export passe par **Vos commandes**.

#### Si la base demande un mot de passe

BackupMe ne demande et ne garde aucun mot de passe de base de données. Il se range une seule fois, dans le fichier prévu par l'outil.

- **MySQL :** ouvrez un terminal et lancez `mysql_config_editor set --login-path=client --user=NOM --password`, où `NOM` est l'utilisateur de la base.
- **MariaDB, sous macOS et Linux :** créez le fichier `.my.cnf` dans votre dossier personnel, avec les lignes `[client]`, `user=NOM` et `password=MOT_DE_PASSE`. Lancez ensuite `chmod 600 ~/.my.cnf`.
- **PostgreSQL :** ajoutez la ligne `localhost:5432:BASE:NOM:MOT_DE_PASSE` au fichier `~/.pgpass`, puis lancez `chmod 600 ~/.pgpass`. Sous Windows, le fichier est `%APPDATA%\postgresql\pgpass.conf`. Dans **Autre utilisateur ou autre serveur**, écrivez aussi le nom d'utilisateur et l'adresse `localhost`.

- **MongoDB, Redis et Firebird :** dans votre dossier personnel, créez un dossier `.backupme`, puis un fichier nommé `mongodb`, `redis` ou `firebird`, sans extension. Écrivez-y le mot de passe seul, sur une ligne. Sous macOS et Linux, lancez ensuite `chmod 600 ~/.backupme/*`. Écrivez le nom d'utilisateur dans **Autre utilisateur ou autre serveur**.
- **SQL Server et SQLite :** il n'y a rien à faire. SQL Server reconnaît votre compte Windows.

#### Remettre une base ou une machine en place

Récupérez d'abord son fichier ou son dossier dans **Restaurer**, comme n'importe quel autre. Ensuite :

- **MySQL ou MariaDB :** `mysql < boutique.sql`. Les tables du même nom sont remplacées.
- **PostgreSQL :** `pg_restore --create -d postgres boutique.dump`. Si la base existe encore, renommez-la d'abord.
- **SQL Server :** dans SQL Server Management Studio, choisissez **Restaurer la base de données**, puis le fichier `.bak`. Mettez-le d'abord dans un dossier que SQL Server peut lire.
- **MongoDB :** `mongorestore --archive=boutique.archive`.
- **SQLite :** fermez le programme, puis remettez le fichier à sa place. Effacez les fichiers du même nom qui finissent par `-wal` et `-shm`.
- **Redis :** arrêtez le serveur, remplacez son fichier `dump.rdb`, puis redémarrez-le. Si le mode « append only » est activé, suivez plutôt la documentation de Redis.
- **Firebird :** `gbak -c boutique.fbk localhost:/chemin/boutique.fdb`, vers un fichier qui n'existe pas encore.
- **VirtualBox :** dans le menu **Machine**, choisissez **Ajouter**, puis le fichier `.vbox` du dossier restauré.
- **VMware et Parallels :** ouvrez le fichier `.vmx` ou `.pvm` restauré.
- **KVM :** remettez les disques à l'endroit écrit dans le fichier `.xml`, puis lancez `virsh define machine.xml`.
- **Hyper-V :** dans le Gestionnaire Hyper-V, choisissez **Importer un ordinateur virtuel**, puis le dossier restauré.

Faites cet essai une fois, sur un autre ordinateur si possible, avant de compter sur la sauvegarde.

#### Vos commandes

Chaque ligne se lance si la précédente a réussi. Ce que vous écrivez dans le dossier `BACKUPME_EXPORT` est sauvegardé, puis effacé. Par exemple, sous macOS ou Linux :

```
influx backup "$BACKUPME_EXPORT/influx"
```

Sous Windows, ce dossier s'écrit `%BACKUPME_EXPORT%`. Les commandes d'avant ont 4 heures pour finir, et celles d'après, 30 minutes.

## Voir l'historique

**Historique** montre chaque action faite par vous ou par BackupMe, de la plus récente à la plus ancienne : sauvegardes, copies, restaurations, ménage des anciennes versions, contrôles des données et changements de réglages.

Les boutons du haut limitent la liste. **Problèmes** montre seulement ce qui a échoué, ce qui a été interrompu et ce qui a des fichiers manquants. Si vous avez plusieurs sauvegardes, le menu **Sauvegarde** permet d'en choisir une.

![L'écran Historique : une sauvegarde en cours, une restauration réussie et une sauvegarde échouée](../images/fr/historique.webp)

| Résultat | Signification |
| --- | --- |
| En cours | L'action n'est pas terminée |
| Réussie | L'action est terminée, sans problème |
| Réussie, avec des fichiers manquants | Certains fichiers n'ont pas pu être lus ou restaurés |
| Échouée | L'action n'a pas abouti. La raison est écrite dessous |
| Arrêtée | Vous avez arrêté l'action |
| Interrompue | BackupMe ou l'ordinateur s'est arrêté pendant l'action |
| Fait | Un changement de réglage est enregistré |

Quand une sauvegarde prévue échoue plusieurs fois le même jour pour la même raison, une seule ligne donne le nombre d'essais. L'historique montre les 1 000 dernières actions. Il reste sur votre ordinateur et ne contient aucun mot de passe.

## L'icône près de l'horloge

BackupMe reste actif quand vous fermez la fenêtre, sauf si vous décochez **Garder BackupMe actif en arrière-plan** dans les **Réglages**. Son icône montre l'état de vos sauvegardes, et son menu permet de :

- rouvrir la fenêtre, avec **Ouvrir BackupMe**;
- récupérer des fichiers, avec **Restaurer des fichiers**;
- faire une pause d'une heure, par exemple pendant une présentation;
- fermer BackupMe, avec **Quitter**. Les sauvegardes prévues continuent, mais vous ne recevez plus d'alertes.

## Les alertes

BackupMe vous avertit quand une sauvegarde échoue, quand rien n'a réussi depuis plusieurs jours, quand l'espace diminue, quand des données de la sauvegarde sont abîmées ou quand beaucoup de fichiers changent d'un coup. L'avertissement revient une fois par jour tant que le problème dure.

Dans la fenêtre, cliquez sur **Voir le problème** pour lire la cause et les gestes à faire.

![Une sauvegarde échouée parce que le disque est débranché, avec les gestes à faire](../images/fr/probleme.webp)

## Régler BackupMe

L'écran **Réglages** vaut pour toutes vos sauvegardes.

![L'écran Réglages au complet, du démarrage jusqu'à l'accès aux dossiers](../images/fr/reglages.webp)

| Réglage | Effet |
| --- | --- |
| Garder BackupMe actif en arrière-plan | Cochée, l'option garde l'icône et les alertes après la fermeture de la fenêtre. Décochée, fermer la fenêtre quitte BackupMe. Les sauvegardes prévues se font quand même, par le service |
| Afficher l'icône de BackupMe à l'ouverture de session | Montre l'icône et les alertes dès votre arrivée |
| Vitesse | **Discrète** laisse passer vos autres programmes. **Maximale** termine le plus vite possible |
| Limite d'écriture | Ralentit la copie vers le disque. 0 pour aucune limite |
| Attendre quand l'ordinateur est sur batterie | La sauvegarde se fait une fois l'ordinateur branché |
| Alertes | Le nombre de jours sans réussite et l'espace libre qui déclenchent un avertissement |

### Fichiers ouverts, comme ceux d'Outlook

Sous Windows, un programme peut bloquer les fichiers qu'il utilise. Cochez **Sauvegarder les fichiers ouverts, comme ceux d'Outlook** pour les copier quand même. Il faut un compte d'administrateur, et le service doit être installé.

> **À savoir :** vos sauvegardes tournent alors avec tous les droits de votre compte d'administrateur. Laissez cette case vide si vous n'en avez pas besoin.

## Récupérer des fichiers

1. Ouvrez **Restaurer** et choisissez la sauvegarde.
2. Choisissez une version selon sa date.
3. Cochez les fichiers ou les dossiers. La flèche à droite ouvre un dossier. BackupMe indique ce qui a été modifié ou supprimé depuis.
4. Choisissez où les remettre.
5. Cliquez sur **Restaurer**, ou sur **Tout restaurer** pour la version au complet, puis entrez le mot de passe ou la clé de récupération.

![L'écran Restaurer : les versions à gauche, les fichiers cochés à droite et l'endroit où les remettre](../images/fr/restaurer.webp)

| Choix | Ce qui se passe |
| --- | --- |
| À côté de l'original | Rien n'est remplacé. Si l'original existe encore, la copie porte la mention « restauré » et la date |
| Dans un autre dossier | Vous choisissez le dossier |
| Remplacer l'original | Le fichier actuel est remplacé, après une confirmation. Les fichiers ajoutés depuis dans un dossier restent là. Si la sauvegarde est abîmée et que le disque a assez de place, l'original est gardé |

Chaque fichier restauré est relu et vérifié.

### Chercher un fichier

Vous ne savez plus quand un fichier a disparu, ni dans quel dossier il était ? Cherchez-le dans toutes les versions à la fois.

1. Dans **Restaurer**, entrez une partie du nom, puis cliquez sur **Chercher**. Les majuscules ne comptent pas, mais les accents comptent. Pour un type de fichier, entrez par exemple `*.xlsx`.
2. Chaque ligne est un contenu différent, avec sa date de modification. Un fichier changé trois fois a donc trois lignes.
3. Cliquez sur la bonne ligne. La version s'ouvre avec l'élément déjà coché, et il ne reste qu'à choisir où le remettre.

![Les résultats d'une recherche : trois contenus du même fichier, et un fichier supprimé depuis](../images/fr/chercher.webp)

La recherche regarde les noms, pas le contenu des fichiers. Elle montre 200 résultats au plus.

### Sur un autre ordinateur

Si l'ordinateur est perdu ou brisé, installez BackupMe sur un autre, puis branchez le disque de sauvegarde. Dans **Restaurer**, choisissez **Ouvrir une autre sauvegarde…**, sélectionnez le dossier qui porte le nom de la sauvegarde, puis entrez le mot de passe ou la clé de récupération.

Si la sauvegarde est sur un serveur, choisissez plutôt **Ouvrir une sauvegarde sur un serveur…** et connectez-vous avec le mot de passe du serveur.

### Retrouver ses réglages sur un nouvel ordinateur

Pour continuer les mêmes sauvegardes après un changement d'ordinateur ou une réinstallation, emportez aussi vos réglages.

1. Sur l'ancien ordinateur, ouvrez **Réglages**. Sous **Changer d'ordinateur**, cliquez sur **Exporter les réglages** et rangez le fichier sur une clé USB.
2. Sur le nouveau, installez BackupMe, puis cliquez sur **Importer des réglages** et choisissez ce fichier.
3. Pour chaque sauvegarde, ouvrez **Détails** et vérifiez les fichiers et l'endroit. Ils ne sont plus bons si votre nom d'utilisateur ou la lettre du disque a changé : créez alors une nouvelle sauvegarde.
4. Cliquez sur **Reprendre**, puis lancez la sauvegarde une fois. BackupMe demande le mot de passe du coffre. Pour un serveur, cliquez d'abord sur **Rétablir la connexion**.

Le fichier ne contient aucun mot de passe ni aucun de vos fichiers. Il montre par contre les noms de vos dossiers et de vos serveurs. Les sauvegardes arrivent suspendues, et vos commandes ne sont pas reprises : ajoutez-les de nouveau. N'importez jamais le fichier d'une autre personne : vos sauvegardes pourraient aller chez elle.

Retirez ensuite BackupMe de l'ancien ordinateur. Deux ordinateurs ne doivent pas utiliser la même sauvegarde en même temps.

## Mettre BackupMe à jour

Une fois par jour, BackupMe demande à GitHub le numéro de la dernière version. Quand il y en a une nouvelle, le bouton **Mise à jour** apparaît dans le menu de gauche. Cliquez dessus, puis sur **Installer** : BackupMe vérifie la signature du fichier, l'installe, puis se rouvre. Il refuse pendant une sauvegarde.

![Le bouton Mise à jour dans le menu de gauche, et la fenêtre qui propose d'installer la nouvelle version](../images/fr/mise-a-jour.webp)

Dans **Réglages**, sous **Mises à jour**, vous pouvez chercher tout de suite ou arrêter la recherche automatique.

## Est-ce que le service fonctionne ?

Le service fait les sauvegardes, avec les droits de la personne qui les a créées. Sans lui, vous pouvez encore sauvegarder à la main, mais rien ne se fait tout seul.

S'il manque ou s'il est trop vieux, **Mes sauvegardes** et **Réglages** affichent un bouton pour l'installer ou le mettre à jour. Un administrateur doit donner son accord.

![L'avertissement affiché quand le service manque, avec le bouton Installer le service](../images/fr/installer-service.webp)

L'encadré **État du service**, dans **Réglages**, donne la réponse.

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

1. Ouvrez **Réglages**, puis descendez jusqu'à **Essai de sauvegarde**.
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

![Un essai réussi, avec les sept vérifications cochées](../images/fr/essai.webp)

## Vérifier l'accès à vos dossiers

La section **Accès à vos dossiers** montre si le service peut lire les dossiers courants. Il essaie seulement de les ouvrir. Il ne copie rien.

| Résultat | Signification |
| --- | --- |
| Accès permis | Le service peut lire ce dossier |
| Accès refusé | Le système bloque la lecture |
| Accès partiel | Certains comptes ou certains disques sont lisibles, d'autres non |
| Aucun dossier | Ce dossier n'existe pas sur l'ordinateur |

La vérification couvre tous les comptes de l'ordinateur. Sur un Mac, un refus est normal tant que l'autorisation n'est pas accordée. Cliquez sur **Donner l'accès**, suivez les étapes, puis cliquez sur **Vérifier de nouveau**. Le détail est dans [Installation](02-installation.md).

## Bien protéger vos fichiers dès maintenant

Ces conseils valent pour n'importe quel outil de sauvegarde.

- **Suivez la règle 3-2-1.** Gardez 3 exemplaires de vos fichiers importants, sur 2 supports différents, dont 1 hors de la maison ou du bureau.
- **Gardez une copie débranchée.** Un disque externe rangé ailleurs résiste à un virus, à une surtension et à un incendie.
- **Ne confondez pas synchronisation et sauvegarde.** Avec OneDrive, Google Drive ou iCloud, un fichier effacé sur l'ordinateur l'est aussi dans le cloud.
- **Essayez de récupérer un fichier de temps en temps.** Une sauvegarde qu'on n'a jamais restaurée n'est pas une certitude.
- **Notez vos mots de passe ailleurs que sur l'ordinateur sauvegardé.**
