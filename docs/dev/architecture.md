# Architecture

BackupMe est formé de trois programmes : une fenêtre sans privilèges, un service privilégié et restic.

```mermaid
flowchart LR
  F["Fenêtre<br/>Tauri + Svelte"] -->|"sauvegardes lancées à la main"| R
  F -->|"canal local, JSON"| S["Service<br/>Rust, droits du système"]
  C["Ligne de commande<br/>backupme-service status"] -->|"canal local, JSON"| S
  S -->|"processus"| R["restic"]
  R --> D[("Dépôt chiffré")]
```

## Organisation du code

| Chemin | Rôle |
| --- | --- |
| `crates/core/src/protocol.rs` | Messages entre la fenêtre et le service |
| `crates/core/src/endpoint.rs`, `client.rs` | Adresse du canal local et client |
| `crates/core/src/restic.rs` | Seul endroit qui lance restic |
| `crates/core/src/selection.rs` | Éléments cochés, leur taille et leur traduction en motifs restic |
| `crates/core/src/backups.rs` | Sauvegardes de l'utilisateur : réglages, création, lancement, historique |
| `crates/core/src/vault.rs` | Coffre ouvert : versions, contenu, restauration, clé de récupération |
| `crates/core/src/disks.rs`, `explorer.rs` | Disques, espace libre et contenu des dossiers |
| `crates/core/tests/sauvegarde.rs` | Parcours complets avec le vrai restic |
| `crates/core/src/selftest.rs` | Essai complet sur un dossier témoin |
| `crates/core/src/access.rs` | Lecture des dossiers personnels permise ou non |
| `crates/service/src/server.rs` | Écoute, limites et exécution des commandes |
| `crates/service/src/platform.rs` | Ce qui change d'un système à l'autre : dossiers, droits du canal, service Windows |
| `crates/service/src/install.rs` | Installation et retrait sur chaque système |
| `app/src-tauri` | Coquille Tauri : commandes de la fenêtre, trousseau du système, fermeture prudente |
| `app/src` | Interface Svelte : écrans dans `views`, textes dans `i18n.ts`, règles de cochage dans `rules.ts`, aide dans `help.ts` |
| `docs` | Documentation, dont les pages affichées dans l'aide |

## Trajet d'une sauvegarde lancée à la main

Elle ne passe pas par le service. La fenêtre lance restic elle-même, avec les droits de la personne connectée. Un compte ne peut donc ni sauvegarder ni restaurer les fichiers d'un autre.

1. `backups.rs` lit la clé de cet ordinateur dans le trousseau du système.
2. `selection.rs` calcule l'espace requis et produit la liste des sources et des exclusions.
3. `restic.rs` lance restic en priorité basse, transmet la progression et l'arrête sur demande.
4. Le résultat s'ajoute à l'historique, réussi ou non.

`selection.rs` et `rules.ts` appliquent la même règle : la case la plus proche décide. Changez les deux ensemble.

## Trajet d'une commande au service

1. La fenêtre appelle `call_service` avec une commande.
2. Le client de `crates/core` ouvre le canal local et envoie une ligne JSON.
3. Le service vérifie la version, puis la commande. Les travaux lourds passent un à la fois.
4. La réponse revient en une ligne JSON, puis la connexion se ferme.

## Emplacements sur chaque système

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Programmes | `C:\Program Files\BackupMe` | `/Library/Application Support/BackupMe/bin` | `/usr/local/lib/backupme` |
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
| `unsafe` interdit dans nos crates | Règle du `Cargo.toml` racine |

Pour changer de version de restic, modifiez `VERSION` et les empreintes `SHA256` dans `scripts/fetch-restic.mjs`, à partir du fichier `SHA256SUMS` publié par restic.
