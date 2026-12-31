# Architecture

BackupMe est formé de trois programmes : une fenêtre sans privilèges, un service privilégié et restic.

```mermaid
flowchart LR
  F["Fenêtre<br/>Tauri + TypeScript"] -->|"canal local, JSON"| S["Service<br/>Rust, droits du système"]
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
| `crates/core/src/selftest.rs` | Essai complet sur un dossier témoin |
| `crates/core/src/access.rs` | Lecture des dossiers personnels permise ou non |
| `crates/service/src/server.rs` | Écoute, limites et exécution des commandes |
| `crates/service/src/platform.rs` | Ce qui change d'un système à l'autre : dossiers, droits du canal, service Windows |
| `crates/service/src/install.rs` | Installation et retrait sur chaque système |
| `app/src-tauri` | Coquille Tauri. Une seule commande, `call_service` |
| `app/src` | Interface, textes dans `i18n.ts`, aide dans `help.ts` |
| `docs` | Documentation, dont les pages affichées dans l'aide |

## Trajet d'une commande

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
