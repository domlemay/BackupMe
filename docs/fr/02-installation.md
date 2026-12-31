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
node scripts/prepare-service.mjs
cd app
npm.cmd ci
npx.cmd tauri build --no-bundle
```

### 3. Ouvrir la fenêtre et installer le service

1. Double-cliquez sur `target\release\backupme-app.exe`.
2. Dans **Réglages**, cliquez sur **Installer le service**, puis acceptez la demande de Windows.
3. En bas de la page, vérifiez que **Le service fonctionne** s'affiche.

![L'encadré État du service, qui indique que le service fonctionne](../images/fr/service.webp)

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
node scripts/prepare-service.mjs
cd app
npm ci
npx tauri build --no-bundle
cd ..
```

### 3. Ouvrir la fenêtre et installer le service

```sh
./target/release/backupme-app
```

Dans **Réglages**, cliquez sur **Installer le service**, puis entrez votre mot de passe de Mac. En bas de la page, **Le service fonctionne** doit s'afficher.

### 4. Permettre l'accès à vos dossiers

macOS protège vos dossiers personnels contre tous les programmes, même un service de sauvegarde. Sans cette autorisation, le service ne peut lire ni Bureau, ni Documents, ni Téléchargements, ni Mail, ni iCloud Drive, ni la plupart des disques externes.

Le plus simple est de passer par BackupMe : dans **Réglages**, sous **Accès à vos dossiers**, cliquez sur **Donner l'accès**. Les Réglages de macOS et le Finder s'ouvrent. Glissez `backupme-service` dans la liste, puis activez son interrupteur.

![Sur un Mac, l'encadré Accès à vos dossiers avant l'autorisation, avec le bouton Donner l'accès](../images/fr/acces-mac.webp)

Pour le faire à la main :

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

L'accès complet permet au service de lire tous les fichiers du Mac. Vous pouvez le retirer au même endroit, à tout moment. Après une mise à jour de BackupMe, revenez voir **Accès à vos dossiers** : macOS pourrait vous le redemander.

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
node scripts/prepare-service.mjs
cd app
npm ci
npx tauri build --no-bundle
cd ..
```

### 3. Ouvrir la fenêtre et installer le service

```sh
./target/release/backupme-app
```

Dans **Réglages**, cliquez sur **Installer le service**, puis entrez le mot de passe d'un administrateur. En bas de la page, **Le service fonctionne** doit s'afficher.

## Mettre à jour

1. Quittez BackupMe avec l'icône près de l'horloge, puis **Quitter**.
2. Dans le dossier `BackupMe`, lancez `git pull`.
3. Refaites les étapes « Fabriquer l'application », sans la ligne `git clone`.
4. Rouvrez la fenêtre. Si elle affiche **Le service doit être mis à jour**, cliquez sur **Mettre à jour le service**.

Il n'est pas nécessaire de retirer l'ancien service avant.

## Désinstaller

Dans **Réglages**, cliquez sur **Retirer le service**, puis quittez BackupMe. Vos coffres restent sur leurs disques.

Vous pouvez aussi passer par un terminal, dans le dossier `BackupMe` :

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
