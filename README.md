# BackupMe

Application de bureau pour sauvegarder automatiquement des fichiers et des dossiers sous Windows, macOS et Linux.

**État : étape 1, fondations.** L'application ne sauvegarde pas encore vos fichiers. Elle prouve qu'un service en arrière-plan peut sauvegarder et restaurer un dossier témoin sur les trois systèmes.

## Organisation

| Dossier | Rôle |
| --- | --- |
| `crates/core` | Code commun : protocole, pilotage de restic, essai sur dossier témoin |
| `crates/service` | Service en arrière-plan et son installation sur chaque système |
| `app` | Fenêtre Tauri en TypeScript. Elle ne fait qu'interroger le service |
| `scripts/fetch-restic.mjs` | Télécharge restic 0.20.0 et vérifie son empreinte |

## Développer

Il faut Rust, Node.js 22 et les [prérequis de Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
node scripts/fetch-restic.mjs
cargo build --release
cp vendor/restic/restic* target/release/

sudo target/release/backupme-service install     # terminal administrateur sous Windows, sans sudo
target/release/backupme-service selftest
sudo target/release/backupme-service uninstall

cd app && npm install && npx tauri dev
```

Tests, y compris le cycle complet avec restic :

```sh
BACKUPME_RESTIC="$PWD/vendor/restic/restic" cargo test -- --include-ignored
```

## Sécurité du service

- Le service tourne avec les droits du système. Il est copié dans un dossier que seul un administrateur peut modifier.
- Le canal local est ouvert à tous les comptes de l'ordinateur. Ses commandes n'acceptent donc ni chemin ni programme. L'identité de l'appelant devra être vérifiée avant d'en ajouter une qui touche aux fichiers d'un utilisateur.
- Le mot de passe d'un dépôt passe à restic par l'environnement, jamais en argument.

## Licence

[GPL v3](LICENSE). restic est distribué sous licence BSD 2.
