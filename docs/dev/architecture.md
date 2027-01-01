# Architecture

BackupMe est formé de trois programmes : une fenêtre sans privilèges, un service privilégié et restic.

```mermaid
flowchart LR
  F["Fenêtre et icône<br/>Tauri + Svelte"] -->|"canal local, JSON"| S["Service<br/>Rust, droits du système"]
  C["Ligne de commande<br/>backupme-service status"] -->|"canal local, JSON"| S
  S -->|"un processus par sauvegarde"| W["Exécutant<br/>droits de la personne"]
  W --> R["restic"]
  F -->|"restauration, ou sans service"| R
  R --> D[("Dépôt chiffré")]
  W -->|"copies lisibles, sans restic"| P[("Fichiers et versions datées")]
```

## Organisation du code

| Chemin | Rôle |
| --- | --- |
| `crates/core/src/protocol.rs` | Messages entre la fenêtre et le service |
| `crates/core/src/endpoint.rs`, `client.rs` | Adresse du canal local et client |
| `crates/account` | Appels au système : identité de l'appelant, lancement avec les droits d'un compte, protection des clés. Seule crate où `unsafe` est permis |
| `crates/core/src/schedule.rs` | Prochaine date selon l'horaire, changements d'heure compris |
| `crates/core/src/settings.rs`, `alerts.rs` | Choix de l'utilisateur et problèmes à signaler |
| `crates/core/src/restic.rs` | Seul endroit qui lance restic |
| `crates/core/src/selection.rs` | Éléments cochés, leur taille et leur traduction en motifs restic |
| `crates/core/src/backups.rs` | Sauvegardes de l'utilisateur : réglages, création, lancement, historique |
| `crates/core/src/journal.rs` | Historique des actions, écrit par la fenêtre et par l'exécutant |
| `crates/core/src/copies.rs` | Copies après chaque sauvegarde, copie du mois et copie rapide |
| `crates/core/src/mirror.rs` | Copie d'un coffre fichier par fichier, chacun vérifié par son empreinte |
| `crates/core/src/plain.rs` | Copies lisibles : fichiers actuels, versions datées, restauration, contrôle et copies |
| `crates/core/src/preparation.rs` | Bases de données, machines virtuelles et commandes, avant et après une sauvegarde |
| `crates/core/src/spot.rs` | Un endroit où ranger un coffre : dossier du disque ou dossier d'un serveur |
| `crates/core/src/server.rs` | Connexion SFTP, clé SSH, empreinte du serveur et pont pour restic |
| `crates/core/src/search.rs` | Recherche d'un nom dans toutes les versions |
| `crates/core/src/trial.rs` | Essai de restauration du mois, sans rien écrire |
| `crates/core/src/vault.rs` | Coffre ouvert : versions, contenu, restauration, clé de récupération |
| `crates/core/src/disks.rs`, `explorer.rs` | Disques, dossiers cloud, espace libre et contenu des dossiers |
| `crates/core/tests/sauvegarde.rs` | Parcours complets avec le vrai restic, et avec des copies lisibles dans `sauvegarde/lisible.rs` |
| `crates/core/src/selftest.rs` | Essai complet sur un dossier témoin |
| `crates/core/src/access.rs` | Lecture des dossiers personnels permise ou non |
| `crates/service/src/server.rs` | Écoute, limites et exécution des commandes |
| `crates/service/src/tasks.rs` | Tâches confiées par chaque compte, file d'attente et reprises |
| `crates/service/src/worker.rs` | Exécutant : fait une seule sauvegarde, avec les droits de la personne |
| `crates/service/tests/serveur.rs`, `compte.rs` | Pont avec le vrai restic, puis parcours complet sur un vrai compte SSH |
| `crates/service/examples/parcours.rs` | Essai complet avec le service installé et deux comptes |
| `crates/service/src/platform.rs` | Ce qui change d'un système à l'autre : dossiers, droits du canal, service Windows |
| `crates/service/src/install.rs` | Installation et retrait sur chaque système |
| `app/src-tauri` | Coquille Tauri : commandes de la fenêtre, icône et alertes (`background.rs`), lien avec le service (`service.rs`), trousseau du système |
| `app/src` | Interface Svelte : écrans dans `views`, textes dans `i18n.ts`, règles de cochage dans `rules.ts`, aide dans `help.ts` |
| `docs` | Documentation, dont les pages affichées dans l'aide |

## Trajet d'une sauvegarde

1. À la création, la fenêtre confie la tâche au service : identifiant, dossier des réglages, clé de l'ordinateur et horaire. Le service la range sous le compte qui parle, jamais sous un compte nommé dans la requête.
2. Toutes les 20 secondes, `tasks.rs` cherche une tâche due. Une date manquée est rattrapée une fois, une minute après le démarrage du service.
3. Le service lance l'exécutant avec les droits du compte : `setuid` sous macOS et Linux; sous Windows, le jeton de la session ouverte, sinon une session « S4U » sans mot de passe. La clé passe par l'entrée standard.
4. L'exécutant relit les réglages, vérifie l'espace, lance restic ou `plain.rs`, fait le ménage des versions, puis relit un douzième du coffre une fois par semaine.
5. Il met à jour les copies ailleurs. L'échec d'une copie donne une alerte, sans changer le résultat de la sauvegarde.
6. Il écrit l'historique et transmet la progression au service, une ligne JSON à la fois. Fermer son entrée standard l'arrête.

Un échec est repris après 15 minutes, 1 heure et 4 heures. Sur batterie ou en pause, la tâche attend 10 minutes. Sans service, la fenêtre fait la même sauvegarde elle-même.

`selection.rs` et `rules.ts` appliquent la même règle : la case la plus proche décide. Changez les deux ensemble.

### Fichiers ouverts sous Windows

restic lit un fichier verrouillé grâce à un cliché instantané (VSS), réservé aux administrateurs. L'option donne donc à l'exécutant le jeton complet du compte. Elle est éteinte au départ, et seul un administrateur peut l'allumer. Sans elle, l'exécutant perd le groupe des administrateurs et tous les privilèges.

## Bases de données, machines virtuelles et commandes

`Backup.preparations` liste ce qu'il faut faire autour d'une sauvegarde. `Prepared` s'en charge, une fois la destination jointe et le coffre ouvert : rien n'est arrêté pour une sauvegarde impossible.

1. `before` exporte les bases, suspend les machines et lance les commandes, dans l'ordre. Un échec arrête la sauvegarde.
2. `add_to` ajoute les exports et les dossiers des machines aux fichiers cochés. Un export que les noms à ignorer excluent est une erreur.
3. `finish` remet tout en marche, du dernier au premier, même après un échec ou un arrêt demandé. Son échec va dans `Run.after` et donne une alerte.

- **Exports.** Ils passent par `~/BackupMe exports/<sauvegarde>`, effacé ensuite. Le marqueur `travail/<id>.exports` prouve que ce dossier est à BackupMe. Sans lui, le dossier vient d'une restauration : il est renommé, jamais effacé.
- **Droits.** Avec des préparations, `Backups::run` refuse de tourner avec les droits d'administrateur des fichiers ouverts. Le service relance alors l'exécutant sans eux.
- **Arrêt.** `Progress.closing` dit au service que la remise en marche a commencé. Il ne tue pas l'exécutant pendant ce temps.
- **Versions différentes.** La fenêtre et le service écrivent le même `sauvegardes.json`. Un champ inconnu de `Backup` est gardé dans `later`. La version 0.6 ne le faisait pas : la fenêtre refuse donc d'ajouter une préparation tant que le service n'est pas à jour.
- **Modules.** `databases.rs` exporte, `machines.rs` arrête et copie, `tools.rs` trouve les outils, les écoute et les arrête.
- **SQL Server.** Le serveur écrit l'export avec son propre compte. Il reçoit, par `icacls`, un seul sous-dossier des exports. D'où l'exigence d'un serveur local.
- **KVM.** Un compte ordinaire ne lit pas les disques de `qemu:///system`. `virsh vol-download` les copie alors dans les exports, avec la description de la machine.
- **Hyper-V.** `Export-VM` copie la machine en marche. Le nom passe par l'environnement, jamais dans le texte du script.
- **Mots de passe.** MongoDB, Redis et Firebird n'ont pas de fichier à eux. La personne range le mot de passe dans `~/.backupme/`, et il passe par l'environnement ou un fichier temporaire, jamais en argument.
- **VirtualBox et VMware sous Linux.** Le service interdit de gagner des droits (`NoNewPrivileges`), ce que ces programmes font pour démarrer une machine. `systemd-run --user` la démarre donc depuis la session de la personne.

`preparation.rs`, dans les tests, utilise de vrais produits si leur variable est définie. Voyez [Environnement](environnement.md). VirtualBox, VMware et Parallels y sont remplacés par de faux programmes.

Pour un nouveau type, ajoutez une variante à `Preparation`, puis son nom et son aide dans `preparations` de `i18n.ts`.

## Copies lisibles

`Backup.format` vaut `vault` ou `plain`, et ne change pas après la création. `Vault` cache la différence au reste du code. `plain.rs` passe par `Spot` : un disque et un serveur suivent le même chemin, sans restic.

| Emplacement | Contenu |
| --- | --- |
| `Fichiers/` | La dernière version. Le dossier personnel y devient `Dossier personnel` |
| `Anciennes versions/<date>/` | Fichiers changés ou effacés depuis, sous la date de la dernière version qui les avait |
| `backupme/copie.json` | Prouve que ce dossier est une copie lisible, et laquelle |
| `backupme/versions.json` | Liste des versions. Son remplacement termine une sauvegarde |
| `backupme/<liste>.jsonl.gz` | Fichiers d'une version : taille, date, droits et empreinte SHA-256 |

Le contenu d'un fichier à la version V est donc dans le premier dossier daté, à partir de V, qui a ce fichier. Sinon, il est dans `Fichiers`.

- **Sauvegarde coupée.** Chaque fichier est écrit sous un nom de passage, puis renommé. Ce qui est déjà copié est noté dans `travail/<id>.en-cours`, sur l'ordinateur, et n'est pas refait.
- **Suppression d'une version.** Elle est d'abord notée dans `versions.json`, puis finie, même après une coupure. Un fichier partagé avec la version d'avant lui est rendu.
- **Contrôle.** L'empreinte de chaque fichier est relue par douzièmes. Un fichier abîmé est recopié si l'original n'a pas changé.
- **Listes venues d'ailleurs.** Chaque chemin est validé : aucun ne peut sortir du dossier.
- **Limites.** Pas de cliché VSS. Les liens symboliques sont gardés dans la liste seulement.

rclone était prévu pour ce format. Le code de `Spot` suffisait déjà, et un programme de moins est installé.

## Changement suspect

Après chaque version, `too_many_changes` (`backups.rs`) compare le nombre de fichiers, les fichiers inchangés et les contenus nouveaux à la version d'avant. Pour un coffre, restic donne ces nombres (`files_unmodified`, `data_blobs`). Pour des copies lisibles, ils viennent des empreintes. Rien de plus n'est lu.

Tant que `suspect` est rempli, ni le ménage, ni `MakeRoom`, ni la limite des copies du mois n'effacent quoi que ce soit. `known_files` est vidé quand le choix des fichiers change, pour ne pas confondre ce choix avec un effacement.

## Copies ailleurs

Un coffre restic est fait de fichiers jamais modifiés, nommés par leur empreinte SHA-256. `mirror.rs` copie donc ceux qui manquent, vérifie l'empreinte de chacun pendant la copie et retire ceux que la source n'a plus. Aucun mot de passe n'est nécessaire, et les mêmes clés ouvrent la copie. Un fichier abîmé dans la source arrête la copie avant de remplacer quoi que ce soit.

Pour des copies lisibles, `Plain::mirror` compare les listes de versions et copie ce qui manque.

Une copie n'est mise à jour que si son `config`, ou son `copie.json`, est celui de la source, et une copie du mois que si `copies-du-mois.backupme` est présent. Sans cette preuve, BackupMe écrirait dans le dossier vide d'un disque débranché.

Les clouds sont de simples dossiers, trouvés par `disks::clouds`. L'exécutant sans session ouverte n'atteint pas un NAS relié à la session : le jeton « S4U » de Windows n'a pas d'identifiants réseau, et les volumes réseau de macOS appartiennent à la session.

## Serveurs et VPS

restic sait parler SFTP à travers un programme de son choix (`sftp.command`). BackupMe lui donne son propre exécutable avec l'argument `pont-sftp` : `server::bridge` ouvre la connexion SSH et relie les deux flux. Rien n'est donc à installer, et tout passe par la même vérification de l'empreinte. Les copies, l'ouverture d'un coffre et le calcul d'espace utilisent `Spot`, qui cache la différence entre un dossier et un serveur.

1. La personne accepte l'empreinte du serveur, puis tape son mot de passe.
2. BackupMe se connecte une fois avec ce mot de passe et ajoute sa clé publique à `authorized_keys`.
3. Ensuite, la fenêtre et l'exécutant se connectent avec la clé SSH, tirée de la clé de l'ordinateur. Aucune session n'a besoin d'être ouverte.

Retirer une sauvegarde ou une copie retire aussi la clé du serveur, sauf si une autre s'en sert encore. L'espace libre vient d'une extension d'OpenSSH que certains serveurs n'offrent pas. Il est alors inconnu, et la vérification d'espace est sautée. La réserve d'espace n'existe que sur un disque.

`compte.rs` s'exécute seulement si `BACKUPME_COMPTE` vaut `nom:motdepasse@127.0.0.1:port`. Utilisez un compte d'essai : le test écrit dans son dossier et dans son `authorized_keys`. Les tests automatiques le font sous Linux.

## Historique

`historique.jsonl`, dans les réglages de la personne, reçoit une ligne au début d'une action et une autre à la fin. La dernière ligne d'un identifiant compte. Pendant l'action, un fichier verrouillé dans `en-cours` prouve qu'elle est vivante : si le programme disparaît, le système lève le verrou et l'action devient « interrompue ». Au-delà de 2 Mo, les plus vieilles lignes partent.

Pour noter une nouvelle action, ajoutez-la à `Action`, passez par `Backups::noted`, puis donnez son nom dans `history.actions` de `i18n.ts`. N'y mettez jamais de secret.

## Trajet d'une commande au service

1. La fenêtre appelle `call_service` avec une commande.
2. Le client de `crates/core` ouvre le canal local et envoie une ligne JSON.
3. Le service vérifie la version, puis la commande. Les travaux lourds passent un à la fois.
4. La réponse revient en une ligne JSON, puis la connexion se ferme.

## Emplacements sur chaque système

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Service et restic | `C:\Program Files\BackupMe\service` | `/Library/Application Support/BackupMe/bin` | `/usr/local/lib/backupme` |
| Application | `C:\Program Files\BackupMe` | `/Applications/BackupMe.app` | `/usr/bin` |
| Données | `C:\ProgramData\BackupMe` | `/Library/Application Support/BackupMe/data` | `/var/lib/backupme` |
| Déclaration | Service `BackupMe` | `/Library/LaunchDaemons/app.backupme.service.plist` | `/etc/systemd/system/backupme.service` |
| Compte | LocalSystem | root | root |
| Réglages de la fenêtre | `%LOCALAPPDATA%\app.backupme.desktop` | `~/Library/Application Support/app.backupme.desktop` | `~/.local/share/app.backupme.desktop` |
| Journal | Aucun pour l'instant | `/Library/Logs/BackupMe.log` | `journalctl -u backupme` |

## Choix faits

| Choix | Raison |
| --- | --- |
| Moteur existant, restic | Le chiffrement et l'intégrité sont les parties les plus risquées à écrire soi-même |
| Service séparé de la fenêtre | Les sauvegardes se feront même fenêtre fermée et sans session ouverte |
| restic lancé comme programme externe | Sa version est fixée et son empreinte vérifiée par `scripts/fetch-restic.mjs` |
| Rust, Tauri et TypeScript | Un service léger et une interface commune aux trois systèmes |
| Un seul travail lourd à la fois | Ne pas ralentir l'ordinateur |
| `unsafe` permis seulement dans `crates/account` | Peu de code à relire de près |
| Un exécutant par sauvegarde | Un processus qui a perdu ses droits ne peut pas les reprendre |
| La fenêtre est détruite à la fermeture, pas cachée | La vue web utilise beaucoup de mémoire. Seule l'icône reste |

Pour changer de version de restic, modifiez `VERSION` et les empreintes `SHA256` dans `scripts/fetch-restic.mjs`, à partir du fichier `SHA256SUMS` publié par restic.
