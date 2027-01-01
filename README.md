# BackupMe

Application de bureau pour sauvegarder automatiquement des fichiers et des dossiers sous Windows, macOS et Linux.

*Desktop application for automatic file and folder backups on Windows, macOS and Linux. [English documentation](docs/en/01-quick-start.md).*

> **État : étape 7 sur 8, la bêta publique.** L'application sauvegarde les fichiers choisis selon un horaire, dans un coffre chiffré ou sous forme de copies lisibles, et les restaure. Elle peut aussi exporter une base MySQL ou PostgreSQL et copier une machine VirtualBox. La sauvegarde va sur un disque, un NAS, un serveur SFTP ou dans un dossier cloud, avec des copies ailleurs. Gardez votre méthode de sauvegarde actuelle jusqu'à la version 1.0.

![L'écran Mes sauvegardes de BackupMe, avec trois sauvegardes d'exemple](docs/images/fr/accueil.webp)

## Télécharger

La [dernière version](https://github.com/domlemay/BackupMe/releases/latest) existe pour Windows 10 et 11, macOS 13 et plus récent, Ubuntu et Debian. La page [Installation](docs/fr/02-installation.md) dit quel fichier prendre et quoi faire de l'avertissement de Windows ou de macOS.

Un problème ou une idée ? [Dites-le-nous](https://github.com/domlemay/BackupMe/issues/new/choose).

## Aperçu

| Choisir quoi protéger | Choisir quand et combien de temps |
| --- | --- |
| ![Première étape : cocher les dossiers à sauvegarder](docs/images/fr/creer-1-fichiers.webp) | ![Quatrième étape : l'horaire et les versions gardées](docs/images/fr/creer-4-horaire.webp) |
| **Récupérer un fichier** | **Comprendre un problème** |
| ![L'écran Restaurer, avec les versions et les fichiers cochés](docs/images/fr/restaurer.webp) | ![Une sauvegarde échouée, avec la cause et les gestes à faire](docs/images/fr/probleme.webp) |

Les noms et les fichiers montrés sont des exemples. L'interface existe aussi en anglais.

## Documentation

| Vous êtes | Commencez par |
| --- | --- |
| Utilisateur ou utilisatrice | [Démarrage rapide](docs/fr/01-demarrage-rapide.md), puis le [mode d'emploi](docs/fr/03-mode-emploi.md) |
| À l'étape d'installer | [Installation sous Windows, macOS et Linux](docs/fr/02-installation.md) |
| Développeur ou développeuse | [Contribuer](CONTRIBUTING.md) et [Architecture](docs/dev/architecture.md) |

Toutes les pages sont dans l'[index de la documentation](docs/README.md). Le guide d'utilisation est aussi dans l'application, sous **Aide**.

## Soutenir

BackupMe est gratuit, sans publicité, et le restera. Si l'application vous sert, vous pouvez [soutenir le projet](docs/soutenir.md). *[Support BackupMe](docs/soutenir.md).*

## Licence

[GPL v3](LICENSE). restic est distribué sous licence BSD 2.
