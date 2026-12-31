# Installation

> **Il n'y a pas encore d'installateur à télécharger.** Un installateur habituel est prévu avec la bêta publique. D'ici là, il faut fabriquer l'application à partir de son code, avec les étapes ci-dessous. Si vous n'êtes pas à l'aise avec un terminal, demandez de l'aide ou attendez la bêta.

## Systèmes visés

| Système | Versions | Particularité |
| --- | --- | --- |
| Windows | 10 et 11, processeur Intel ou AMD 64 bits | Windows sur ARM n'est pas pris en charge |
| macOS | Les trois dernières versions, Apple Silicon ou Intel | Une autorisation est à accorder à la main |
| Linux | Ubuntu et Debian, Intel, AMD ou ARM 64 bits | systemd et WebKitGTK 4.1 sont requis |

Il faut un compte administrateur pour installer le service, et une connexion Internet pour l'installation.

## Windows

### 1. Installer les outils

- [Git](https://git-scm.com/downloads)
- [Node.js 22](https://nodejs.org/en/download)
- [Rust](https://rustup.rs), avec la version « MSVC » proposée par défaut
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), en cochant « Développement Desktop en C++ »

### 2. Fabriquer l'application

Dans PowerShell :

```powershell
git clone https://github.com/domlemay/BackupMe.git
cd BackupMe
node scripts/fetch-restic.mjs
cargo build --release
Copy-Item vendor\restic\restic.exe target\release\
cd app
npm.cmd ci
npx.cmd tauri build --no-bundle
```

### 3. Installer le service

Ouvrez PowerShell avec **Exécuter en tant qu'administrateur**, allez dans le dossier `BackupMe`, puis :

```powershell
.\target\release\backupme-service.exe install
.\target\release\backupme-service.exe status
```

La deuxième commande doit afficher la version du service.

### 4. Ouvrir la fenêtre

Double-cliquez sur `target\release\backupme-app.exe`.

## macOS

### 1. Installer les outils

- Les outils d'Apple, dans Terminal : `xcode-select --install`
- [Node.js 22](https://nodejs.org/en/download)
- [Rust](https://rustup.rs)

### 2. Fabriquer l'application

Dans Terminal :

```sh
git clone https://github.com/domlemay/BackupMe.git
cd BackupMe
node scripts/fetch-restic.mjs
cargo build --release
cp vendor/restic/restic target/release/
cd app
npm ci
npx tauri build --no-bundle
cd ..
```

### 3. Installer le service

Votre mot de passe de Mac est demandé.

```sh
sudo target/release/backupme-service install
target/release/backupme-service status
```

La deuxième commande doit afficher la version du service.

### 4. Permettre l'accès à vos dossiers

macOS protège vos dossiers personnels contre tous les programmes, même un service de sauvegarde. Sans cette autorisation, le service ne peut lire ni Bureau, ni Documents, ni Téléchargements, ni Mail, ni iCloud Drive, ni la plupart des disques externes.

1. Ouvrez le menu Pomme, puis **Réglages Système**.
2. Choisissez **Confidentialité et sécurité**, puis **Accès complet au disque**.
3. Cliquez sur le bouton **+**.
4. Appuyez sur **Commande + Majuscule + G**, collez `/Library/Application Support/BackupMe/bin`, puis appuyez sur Entrée.
5. Choisissez `backupme-service` et vérifiez que son interrupteur est activé.
6. Redémarrez le service dans Terminal :

```sh
sudo launchctl kickstart -k system/app.backupme.service
```

À partir de macOS 27.3, le système peut proposer de limiter l'accès à certains dossiers. L'essai de BackupMe a été fait avec l'accès complet. Un dossier que vous n'incluez pas ne pourra pas être lu.

L'accès complet permet au service de lire tous les fichiers du Mac. Vous pouvez le retirer au même endroit, à tout moment. Après une mise à jour de BackupMe, macOS pourrait vous le redemander.

### 5. Ouvrir la fenêtre

```sh
./target/release/backupme-app
```

## Linux (Ubuntu et Debian)

### 1. Installer les outils

```sh
sudo apt update
sudo apt install git build-essential curl wget file bzip2 libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Ajoutez [Node.js 22](https://nodejs.org/en/download) et [Rust](https://rustup.rs).

### 2. Fabriquer l'application

```sh
git clone https://github.com/domlemay/BackupMe.git
cd BackupMe
node scripts/fetch-restic.mjs
cargo build --release
cp vendor/restic/restic target/release/
cd app
npm ci
npx tauri build --no-bundle
cd ..
```

### 3. Installer le service

```sh
sudo target/release/backupme-service install
target/release/backupme-service status
```

La deuxième commande doit afficher la version du service.

### 4. Ouvrir la fenêtre

```sh
./target/release/backupme-app
```

## Mettre à jour

1. Fermez la fenêtre de BackupMe.
2. Dans le dossier `BackupMe`, lancez `git pull`.
3. Refaites les étapes « Fabriquer l'application », sans la ligne `git clone`, puis « Installer le service ».

L'installation remplace le service en place. Il n'est pas nécessaire de le retirer avant.

## Désinstaller

Dans le dossier `BackupMe` :

| Système | Commande |
| --- | --- |
| Windows, PowerShell administrateur | `.\target\release\backupme-service.exe uninstall` |
| macOS et Linux | `sudo target/release/backupme-service uninstall` |

Cette commande retire le service et le moteur restic. Elle laisse les données du service, que vous pouvez effacer ensuite :

| Système | Ce qui reste |
| --- | --- |
| Windows | `C:\ProgramData\BackupMe` |
| macOS | `/Library/Application Support/BackupMe/data`, `/Library/Logs/BackupMe.log` et l'autorisation dans les Réglages |
| Linux | `/var/lib/backupme` |

Vous pouvez aussi effacer le dossier `BackupMe` qui contient le code.
