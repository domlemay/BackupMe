# Sécurité

Le service tourne avec les droits du système. Une erreur dans son code peut exposer tous les fichiers de l'ordinateur. Ces règles s'appliquent à tout changement.

## Règles

1. **Aucun chemin ni programme dans une commande** tant que l'identité de l'appelant n'est pas vérifiée. Le canal local est ouvert à tous les comptes de l'ordinateur.
2. **Aucun secret en argument.** Le mot de passe d'un dépôt passe à restic par `RESTIC_PASSWORD`. Les arguments d'un programme sont visibles par les autres comptes.
3. **Aucun programme privilégié dans un dossier modifiable par un simple utilisateur.** L'installation copie le service et restic dans un dossier réservé aux administrateurs.
4. **Aucune erreur cachée.** Un fichier qui n'a pas pu être lu doit être signalé, même si le reste a réussi. restic l'indique par le code de sortie 3.
5. **Aucun nom de compte ni contenu personnel dans une réponse ouverte à tous les comptes.**
6. **Aucun contenu externe dans la fenêtre.** Sa politique de contenu (CSP) limite les sources à l'application. L'aide est convertie à la compilation.

## Protections en place

| Protection | Où |
| --- | --- |
| Connexions réseau refusées sur le canal Windows | `platform.rs` |
| Données lisibles seulement par le système et les administrateurs | `install.rs` |
| Taille des requêtes et nombre de connexions limités | `server.rs` |
| Mot de passe jamais enregistré. Le coffre a trois clés : mot de passe, clé de récupération et clé de l'ordinateur | `backups.rs` |
| Clé de l'ordinateur gardée par le trousseau du système | `app/src-tauri` |
| Mot de passe exigé pour restaurer et pour retirer une sauvegarde | `backups.rs`, `app/src-tauri` |
| Restauration dans un dossier d'attente, sans rien remplacer par défaut | `vault.rs` |
| Réglages `RESTIC_*` de l'ordinateur ignorés | `restic.rs` |
| Empreinte SHA-256 de restic vérifiée au téléchargement | `scripts/fetch-restic.mjs` |
| Restrictions systemd, dont `NoNewPrivileges` | `install.rs` |

## Limites connues

- L'identité de l'appelant n'est pas encore vérifiée sur le canal local.
- restic ne lit une nouvelle clé que dans un fichier. La clé de récupération et celle de l'ordinateur passent par un fichier temporaire réservé au compte, effacé aussitôt.
- Tout programme lancé par la même personne peut demander la clé de l'ordinateur au trousseau, et donc lire ses sauvegardes sans mot de passe.
- Un client muet peut garder une connexion ouverte sous Windows, faute de délai d'attente.
- Les programmes ne sont pas signés. La signature est prévue à la version 1.0.
- Un administrateur de l'ordinateur peut toujours lire ce que le service peut lire.

## Signaler une faille

Le signalement privé de GitHub n'est pas encore activé sur ce dépôt. D'ici là, ouvrez un [billet](https://github.com/domlemay/BackupMe/issues) qui demande un contact privé, sans décrire la faille.
