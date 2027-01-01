# Sécurité

Le service tourne avec les droits du système. Une erreur dans son code peut exposer tous les fichiers de l'ordinateur. Ces règles s'appliquent à tout changement.

## Règles

1. **Aucune confiance dans une requête.** Le canal local est ouvert à tous les comptes. Le système d'exploitation dit qui parle. Une commande n'agit que pour ce compte, et ne nomme jamais un programme à lancer.
2. **Aucun fichier d'une personne touché avec les droits du service.** L'exécutant prend d'abord les droits de cette personne, y compris pour lire ses réglages.
3. **Aucun secret en argument.** Le mot de passe d'un dépôt passe à restic par `RESTIC_PASSWORD`. Les arguments d'un programme sont visibles par les autres comptes.
4. **Aucun programme privilégié dans un dossier modifiable par un simple utilisateur.** L'installation copie le service et restic dans un dossier réservé aux administrateurs.
5. **Aucune erreur cachée.** Un fichier qui n'a pas pu être lu doit être signalé, même si le reste a réussi. restic l'indique par le code de sortie 3.
6. **Aucun nom de compte ni contenu personnel dans une réponse ouverte à tous les comptes.**
7. **Aucun contenu externe dans la fenêtre principale.** Sa politique de contenu (CSP) limite les sources à l'application. L'aide est convertie à la compilation. Les adresses des sites ouverts par l'application sont fixées dans `support.rs`, jamais reçues de la fenêtre.
8. **Un site externe n'a aucun droit sur l'application.** Seul le paiement à Stripe s'ouvre dans une fenêtre de BackupMe, à part, nommée `support`. Ne l'ajoutez jamais à `capabilities/default.json`, et n'y injectez aucun script : l'application ne doit rien lire de ce qui s'y tape. Cette fenêtre ne garde rien une fois fermée, n'accepte que des sites chiffrés (la vérification d'une carte passe par le site de sa banque) et refuse les téléchargements. Aucune clé de Stripe ne va dans le code : le lien de paiement est public et suffit.

## Protections en place

| Protection | Où |
| --- | --- |
| Connexions réseau refusées sur le canal Windows | `platform.rs` |
| Données lisibles seulement par le système et les administrateurs | `install.rs` |
| Sous Windows, dossier de données préparé d'avance par un autre compte mis de côté à l'installation | `crates/account` |
| Identité de l'appelant demandée au système, et identité du service vérifiée par la fenêtre | `crates/account` |
| Tâches d'un autre compte invisibles et refusées | `tasks.rs` |
| Droits retirés avant toute lecture. Sous Windows, groupe des administrateurs et privilèges retirés, même sans contrôle de compte | `crates/account`, `worker.rs` |
| Clés confiées au service lisibles par le système seulement, et chiffrées par DPAPI sous Windows | `tasks.rs` |
| Taille des requêtes et nombre de connexions limités | `server.rs` |
| Mot de passe jamais enregistré. Le coffre a trois clés : mot de passe, clé de récupération et clé de l'ordinateur | `backups.rs` |
| Clé de l'ordinateur gardée par le trousseau du système | `app/src-tauri` |
| Mot de passe exigé pour restaurer et pour retirer un coffre chiffré | `backups.rs`, `app/src-tauri` |
| Mot de passe d'un serveur utilisé une fois, jamais enregistré. La clé SSH est tirée de la clé de l'ordinateur et n'est écrite nulle part | `server.rs` |
| Empreinte d'un serveur acceptée par la personne, puis exigée à chaque connexion, avant tout envoi de secret | `server.rs` |
| Clé ajoutée au serveur avec `restrict` : ni terminal, ni redirection de réseau | `server.rs` |
| Restauration dans un dossier d'attente, sans rien remplacer par défaut | `vault.rs` |
| Avertissement avant de garder des copies lisibles, et avant d'en ajouter une dans un cloud ou sur un serveur | `Wizard.svelte`, `Copies.svelte` |
| Chemins d'une liste de copies lisibles validés avant toute lecture ou écriture | `plain.rs` |
| Commandes et outils choisis par la personne lancés avec ses droits ordinaires, jamais avec ceux des fichiers ouverts | `preparation.rs`, `backups.rs`, `tasks.rs` |
| Nom de base ou de machine refusé s'il peut devenir une option | `preparation.rs` |
| Mot de passe de base de données jamais demandé ni gardé. Un fichier `~/.backupme/` lisible par d'autres est refusé (macOS, Linux) | `preparation/databases.rs` |
| Nom de machine ou de base jamais placé tel quel dans un script PowerShell ou du SQL | `preparation/` |
| Une copie garde ce que l'original a perdu sans ménage : elle a peut-être les seules données qui restent | `mirror.rs`, `plain.rs` |
| Essai de restauration mensuel relu en mémoire : aucune copie en clair n'est écrite | `trial.rs` |
| Texte cherché limité, et jamais pris pour une option de restic | `search.rs` |
| Réglages `RESTIC_*` de l'ordinateur ignorés | `restic.rs` |
| Empreinte SHA-256 de restic vérifiée au téléchargement | `scripts/fetch-restic.mjs` |
| Mise à jour installée seulement si sa signature répond à la clé publique de l'application. La clé privée n'est que dans les secrets GitHub et chez le responsable | `update.rs`, `publier.yml` |
| Fichier de réglages importé : aucun secret, commandes retirées, identifiants et chemins validés, sauvegardes suspendues | `transfer.rs` |
| Preuve publique que les installateurs viennent du code du dépôt | `publier.yml` |
| Restrictions systemd, dont `NoNewPrivileges` | `install.rs` |

## Limites connues

- Les copies lisibles ne sont pas chiffrées et n'ont aucun mot de passe. Leurs empreintes révèlent un fichier abîmé, pas une modification faite exprès par quelqu'un qui peut aussi changer les listes.
- restic ne lit une nouvelle clé que dans un fichier. La clé de récupération et celle de l'ordinateur passent par un fichier temporaire réservé au compte, effacé aussitôt.
- Tout programme lancé par la même personne peut demander la clé de l'ordinateur au trousseau, et donc lire ses sauvegardes sans mot de passe.
- Un export de base de données existe en clair, dans un dossier réservé au compte, le temps de la sauvegarde.
- Un programme lancé par la même personne peut changer les commandes d'une sauvegarde. Elles n'ont que les droits de cette personne.
- Un administrateur qui permet les fichiers ouverts donne à ses sauvegardes tous ses droits. Un programme lancé par la même personne pourrait en profiter pour lire des fichiers réservés aux administrateurs.
- Le pont SFTP reçoit la clé par une variable d'environnement, que les autres programmes de la même personne peuvent lire.
- La clé ajoutée au serveur donne accès à tous les fichiers de ce compte par SFTP. Un compte réservé aux sauvegardes limite le risque.
- Un client muet peut garder une connexion ouverte sous Windows, faute de délai d'attente.
- Une seule sauvegarde se fait à la fois. Un compte peut donc retarder celles des autres, sans jamais y toucher.
- Sur un Mac, l'application glissée dans Applications peut être remplacée par un programme de la même personne. L'installation du service, elle, en fait une copie réservée au système.
- Les programmes ne sont pas signés. La signature est prévue à la version 1.0.
- Un administrateur de l'ordinateur peut toujours lire ce que le service peut lire.

## Signaler une faille

Utilisez le [signalement privé de GitHub](https://github.com/domlemay/BackupMe/security/advisories/new). Ne décrivez jamais une faille dans un billet public. Si ce lien ne marche pas, ouvrez un billet qui demande seulement un contact privé.
