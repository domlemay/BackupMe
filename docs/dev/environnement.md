# Environnement de développement

## Outils

| Outil | Version | Notes |
| --- | --- | --- |
| Rust | Stable | Sous Windows, chaîne `stable-msvc` |
| Node.js | 22 | Celle des vérifications automatiques |
| Prérequis de Tauri | v2 | Voir plus bas et la [page officielle](https://v2.tauri.app/start/prerequisites/) |

Par système :

- **Windows** : [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), avec « Développement Desktop en C++ ».
- **macOS** : `xcode-select --install`.
- **Ubuntu et Debian** :

```sh
sudo apt install git build-essential curl wget file bzip2 libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

## Première compilation

```sh
node scripts/fetch-restic.mjs        # restic 0.20.0, empreinte vérifiée, pour le service et la fenêtre
cargo build                          # le service et ses bibliothèques
node scripts/prepare-service.mjs --debug   # le service, pour la fenêtre
cd app && npm ci
```

`cargo build` à la racine ne compile pas la fenêtre. Celle-ci dépend de WebKitGTK sous Linux et passe par `npx tauri`.

## Fabriquer l'application complète

```sh
node scripts/fetch-restic.mjs
node scripts/prepare-service.mjs
cd app && npm ci
npx tauri build                 # l'installateur, dans target/release/bundle
npx tauri build --no-bundle     # ou seulement target/release/backupme-app
```

Sous Windows PowerShell, utilisez `npm.cmd` et `npx.cmd`. Sans installateur, le service s'installe avec le bouton de **Réglages**.

Une copie fabriquée ainsi se met à jour comme les autres si `tauri.conf.json` contient la clé publique. Voir [Publier](publier.md).

## Lancer sans rien installer

Trois variables d'environnement remplacent les emplacements du système. Le service tourne alors dans votre terminal, sans droits d'administrateur :

```sh
export BACKUPME_ENDPOINT=/tmp/backupme.sock
export BACKUPME_DATA=/tmp/backupme-data
export BACKUPME_RESTIC="$PWD/vendor/restic/restic"

target/debug/backupme-service run
```

Dans un deuxième terminal, avec la même valeur de `BACKUPME_ENDPOINT` :

```sh
target/debug/backupme-service status
cd app && npx tauri dev
```

| Variable | Rôle | Valeur par défaut |
| --- | --- | --- |
| `BACKUPME_ENDPOINT` | Adresse du canal local | Voir [Protocole](protocole.md) |
| `BACKUPME_DATA` | Données du service | Dossier du système, voir [Architecture](architecture.md) |
| `BACKUPME_RESTIC` | Programme restic | À côté de l'exécutable |

Sous Windows, l'adresse est un canal nommé, par exemple `\\.\pipe\backupme-dev`.

## Commandes du service

| Commande | Effet |
| --- | --- |
| `run` | Lance le service dans le terminal |
| `install`, `uninstall` | Installe ou retire le service. Droits d'administrateur requis |
| `status` | État du service, en JSON |
| `selftest` | Essai complet sur un dossier témoin, par le service |
| `access` | Dossiers que le service peut lire |
| `tasks` | Vos sauvegardes confiées au service |
| `allow-open-files`, `deny-open-files` | Permet ou interdit les fichiers ouverts à un compte. Windows, administrateur |
| `selftest-local`, `access-local` | Les mêmes vérifications, sans passer par le service |

Le code de sortie est 0 si tout va bien. `install` copie aussi restic, nommé `backupme-restic` : placez-le d'abord à côté du service, par exemple dans `target/release`.

## Vérifier avant de proposer un changement

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
BACKUPME_RESTIC="$PWD/vendor/restic/restic" cargo test --locked -- --include-ignored
node scripts/check-docs.mjs
cd app && npm run build
```

Les essais avec un vrai produit ne font rien sans leur variable. Le contenu d'essai est effacé, puis recréé. `.github/workflows/ci.yml` montre comment préparer chacun.

| Variable | Valeur |
| --- | --- |
| `BACKUPME_MYSQL`, `BACKUPME_POSTGRES`, `BACKUPME_MONGODB` | Nom d'une base d'essai |
| `BACKUPME_REDIS` | `1`, avec un serveur local sans mot de passe |
| `BACKUPME_FIREBIRD` | Chemin d'une base à créer. Le mot de passe de SYSDBA est dans `~/.backupme/firebird` |
| `BACKUPME_LIBVIRT` | Nom d'une machine en marche, avec un disque `<nom>.qcow2` |
| `BACKUPME_SQLSERVER` | Nom du serveur, sous Windows |
| `BACKUPME_HYPERV` | Nom d'une machine, sous Windows |

Sans `--include-ignored`, les tests qui demandent restic sont sautés.

`cargo run -p backupme-service --example parcours -- <dossier>` essaie le service en place, du lancement à l'horaire. Il lui faut environ deux minutes.

## Vérifications automatiques

`.github/workflows/ci.yml` tourne sur chaque demande de fusion et sur `main` :

| Tâche | Contenu |
| --- | --- |
| Service, sur Windows, macOS et Linux | Format, clippy, tests avec restic, puis installation réelle, essai avec deux comptes, fichier ouvert sous Windows, réinstallation et retrait |
| Fenêtre, sous Linux | Types et composants Svelte, clippy et tests |
| Installateurs, sur Windows, Mac Intel et Apple, Linux Intel et ARM | Fabrication, installation réelle, essai, mise à jour par-dessus et retrait. Clippy de la fenêtre sous Windows et macOS |
| Debian 12 et 13, Ubuntu 24.04 et 26.04 | Installation du paquet et ouverture de la fenêtre |
| Documentation | Liens, index et pages présentes dans les deux langues |

Les installateurs restent téléchargeables 14 jours dans la page de chaque exécution, pour les essais à la main. `scripts/essai-mac/essai.sh` guide l'essai sur un Mac, y compris l'accès complet au disque.
