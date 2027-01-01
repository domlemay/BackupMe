# Installation

> **BackupMe est en bêta.** Gardez aussi votre méthode de sauvegarde actuelle jusqu'à la version 1.0.

Téléchargez la dernière version sur GitHub : https://github.com/domlemay/BackupMe/releases/latest

| Votre ordinateur | Fichier à prendre, sous **Assets** |
| --- | --- |
| Windows 10 ou 11, Intel ou AMD 64 bits | `BackupMe_…_x64-setup.exe` |
| Mac avec une puce Apple | `BackupMe_…_aarch64.dmg` |
| Mac avec un processeur Intel | `BackupMe_…_x64.dmg` |
| Ubuntu ou Debian, Intel ou AMD 64 bits | `BackupMe_…_amd64.deb` |
| Ubuntu ou Debian, ARM 64 bits | `BackupMe_…_arm64.deb` |

Sur un Mac, le menu Pomme, puis **À propos de ce Mac**, montre la puce ou le processeur. Il faut macOS 13 ou plus récent, Ubuntu 22.04 ou plus récent, ou Debian 12 ou plus récent. Windows sur ARM n'est pas pris en charge.

Un administrateur de l'ordinateur doit donner son accord pendant l'installation.

## Pourquoi un avertissement s'affiche

Windows et macOS reconnaissent les applications dont l'auteur a payé une signature. Celle de BackupMe est prévue pour la version 1.0. D'ici là, un avertissement est normal. Téléchargez BackupMe seulement à l'adresse ci-dessus.

## Windows

1. Ouvrez le fichier téléchargé.
2. Si Windows affiche « Windows a protégé votre ordinateur », cliquez sur **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Acceptez la demande de Windows, puis suivez les écrans.
4. Ouvrez BackupMe avec le menu Démarrer.

Le service s'installe en même temps. Si vous aviez une version d'essai de BackupMe d'avant la bêta, retirez-la d'abord dans **Paramètres**, **Applications**. Vos sauvegardes restent dans la liste.

## macOS

### 1. Installer l'application

1. Ouvrez le fichier téléchargé, puis glissez BackupMe dans **Applications**.
2. Ouvrez BackupMe. macOS refuse la première fois : cliquez sur **Terminé**, et non sur **Placer dans la corbeille**.
3. Ouvrez **Réglages Système**, puis **Confidentialité et sécurité**. En bas de la page, à côté de BackupMe, cliquez sur **Ouvrir quand même** et entrez votre mot de passe.

### 2. Installer le service

Dans BackupMe, ouvrez **Réglages** et cliquez sur **Installer le service**, puis entrez votre mot de passe de Mac.

### 3. Permettre l'accès à vos dossiers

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

Dans un terminal, dans le dossier du téléchargement :

```sh
sudo apt install ./BackupMe_*.deb
```

Ouvrez ensuite BackupMe dans la liste des applications. Le service s'installe en même temps. Il lui faut systemd, présent sur une installation normale d'Ubuntu ou de Debian.

## Vérifier l'installation

Dans **Réglages**, au bas de la page, **Le service fonctionne** doit s'afficher. Cliquez ensuite sur **Lancer l'essai**.

![L'encadré État du service, qui indique que le service fonctionne](../images/fr/service.webp)

## Mettre à jour

Quand une nouvelle version est prête, BackupMe l'affiche dans **Mes sauvegardes** et dans **Réglages**. Cliquez sur **Installer**. BackupMe vérifie que le fichier vient bien de ses auteurs, l'installe, puis se rouvre. Vos sauvegardes et vos réglages restent.

Sur un Mac, cliquez ensuite sur **Mettre à jour le service** si BackupMe le demande, et revenez voir **Accès à vos dossiers**.

Vous pouvez aussi télécharger la nouvelle version et l'installer par-dessus l'ancienne.

## Désinstaller

Vos sauvegardes restent à leur place, sur leurs disques ou leurs serveurs. Gardez leurs mots de passe ou leurs clés de récupération.

| Système | Comment faire |
| --- | --- |
| Windows | **Paramètres**, **Applications**, **BackupMe**, **Désinstaller** |
| macOS | Dans **Réglages** de BackupMe, cliquez sur **Retirer le service**. Quittez BackupMe, puis mettez-le à la corbeille |
| Linux | `sudo apt remove backup-me`, ou `sudo apt purge backup-me` pour effacer aussi les données du service |

Ce qui reste, et que vous pouvez effacer :

| Système | Données du service | Vos réglages |
| --- | --- | --- |
| Windows | `C:\ProgramData\BackupMe` | `%LOCALAPPDATA%\app.backupme.desktop` |
| macOS | `/Library/Application Support/BackupMe`, `/Library/Logs/BackupMe.log` et l'autorisation dans les Réglages | `~/Library/Application Support/app.backupme.desktop` |
| Linux | `/var/lib/backupme` | `~/.local/share/app.backupme.desktop` |

## Vérifier le téléchargement

Cette étape est facultative. Le fichier `SHA256SUMS.txt`, à côté des installateurs, donne l'empreinte de chacun. GitHub garde aussi une preuve que le fichier a été fabriqué à partir du code public :

```sh
gh attestation verify BackupMe_* --repo domlemay/BackupMe
```

Pour fabriquer l'application vous-même, suivez la page pour les développeurs : https://github.com/domlemay/BackupMe/blob/main/docs/dev/environnement.md
