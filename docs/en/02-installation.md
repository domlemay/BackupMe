# Installation

> **BackupMe is in beta.** Also keep your current backup method until version 1.0.

Download the latest version from GitHub: https://github.com/domlemay/BackupMe/releases/latest

| Your computer | File to take, under **Assets** |
| --- | --- |
| Windows 10 or 11, 64-bit Intel or AMD | `BackupMe_…_x64-setup.exe` |
| Mac with an Apple chip | `BackupMe_…_aarch64.dmg` |
| Mac with an Intel processor | `BackupMe_…_x64.dmg` |
| Ubuntu or Debian, 64-bit Intel or AMD | `BackupMe_…_amd64.deb` |
| Ubuntu or Debian, 64-bit ARM | `BackupMe_…_arm64.deb` |

On a Mac, the Apple menu, then **About This Mac**, shows the chip or processor. You need macOS 13 or later, Ubuntu 22.04 or later, or Debian 12 or later. Windows on ARM is not supported.

An administrator of the computer must approve during installation.

## Why a warning appears

Windows and macOS recognize applications whose author paid for a signature. BackupMe's is planned for version 1.0. Until then, a warning is normal. Only download BackupMe from the address above.

## Windows

1. Open the downloaded file.
2. If Windows shows "Windows protected your PC", click **More info**, then **Run anyway**.
3. Accept the Windows prompt, then follow the screens.
4. Open BackupMe from the Start menu.

The service is installed at the same time. If you had a test version of BackupMe from before the beta, remove it first in **Settings**, **Apps**. Your backups stay in the list.

## macOS

### 1. Install the application

1. Open the downloaded file, then drag BackupMe to **Applications**.
2. Open BackupMe. macOS refuses the first time: click **Done**, not **Move to Trash**.
3. Open **System Settings**, then **Privacy & Security**. At the bottom of the page, next to BackupMe, click **Open Anyway** and enter your password.

### 2. Install the service

In BackupMe, open **Settings** and click **Install the service**, then enter your Mac password.

### 3. Allow access to your folders

macOS protects your personal folders from every program, even a backup service. Without this permission, the service cannot read Desktop, Documents, Downloads, Mail, iCloud Drive or most external drives.

The easiest way is through BackupMe: in **Settings**, under **Access to your folders**, click **Give access**. The macOS settings and the Finder open. Drag `backupme-service` into the list, then turn on its switch.

![On a Mac, the Access to your folders box before permission is given, with the Give access button](../images/en/acces-mac.webp)

To do it by hand:

1. Open the Apple menu, then **System Settings**.
2. Choose **Privacy & Security**, then **Full Disk Access**.
3. Click the **+** button.
4. Press **Command + Shift + G**, paste `/Library/Application Support/BackupMe/bin`, then press Return.
5. Choose `backupme-service` and check that its switch is on.
6. Restart the service in Terminal:

```sh
sudo launchctl kickstart -k system/app.backupme.service
```

From macOS 27.3, the system may offer to limit access to some folders. BackupMe was tested with full access. A folder you leave out cannot be read.

Full access lets the service read every file on the Mac. You can remove it in the same place at any time. After a BackupMe update, look at **Access to your folders** again: macOS may ask for it again.

## Linux (Ubuntu and Debian)

In a terminal, in the download folder:

```sh
sudo apt install ./BackupMe_*.deb
```

Then open BackupMe from the list of applications. The service is installed at the same time. It needs systemd, present on a normal Ubuntu or Debian installation.

## Check the installation

In **Settings**, at the bottom of the page, **The service is running** should appear. Then click **Run the test**.

![The Service status box, showing that the service is running](../images/en/service.webp)

## Update

When a new version is ready, BackupMe shows it in **My backups** and in **Settings**. Click **Install**. BackupMe checks that the file really comes from its authors, installs it, then opens again. Your backups and settings stay.

On a Mac, then click **Update the service** if BackupMe asks, and look at **Access to your folders** again.

You can also download the new version and install it over the old one.

## Uninstall

Your backups stay where they are, on their drives or servers. Keep their passwords or recovery keys.

| System | How |
| --- | --- |
| Windows | **Settings**, **Apps**, **BackupMe**, **Uninstall** |
| macOS | In BackupMe's **Settings**, click **Remove the service**. Quit BackupMe, then move it to the Trash |
| Linux | `sudo apt remove backup-me`, or `sudo apt purge backup-me` to also delete the service data |

What is left, and that you can delete:

| System | Service data | Your settings |
| --- | --- | --- |
| Windows | `C:\ProgramData\BackupMe` | `%LOCALAPPDATA%\app.backupme.desktop` |
| macOS | `/Library/Application Support/BackupMe`, `/Library/Logs/BackupMe.log` and the permission in System Settings | `~/Library/Application Support/app.backupme.desktop` |
| Linux | `/var/lib/backupme` | `~/.local/share/app.backupme.desktop` |

## Check the download

This step is optional. The `SHA256SUMS.txt` file, next to the installers, gives the fingerprint of each one. GitHub also keeps proof that the file was built from the public code:

```sh
gh attestation verify BackupMe_* --repo domlemay/BackupMe
```

To build the application yourself, follow the developer page, in French: https://github.com/domlemay/BackupMe/blob/main/docs/dev/environnement.md
