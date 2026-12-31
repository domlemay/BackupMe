# Installation

> **There is no installer to download yet.** A regular installer is planned for the public beta. Until then, the application must be built from its code with the steps below. If you are not comfortable with a terminal, ask for help or wait for the beta.

## Target systems

| System | Versions | Note |
| --- | --- | --- |
| Windows | 10 and 11, 64-bit Intel or AMD processor | Windows on ARM is not supported |
| macOS | The three latest versions, Apple Silicon or Intel | One permission must be granted by hand |
| Linux | Ubuntu and Debian, 64-bit Intel, AMD or ARM | Requires systemd and WebKitGTK 4.1 |

You need an administrator account to install the service, and an Internet connection during installation.

## Windows

### 1. Install the tools

- [Git](https://git-scm.com/downloads)
- [Node.js 22](https://nodejs.org/en/download)
- [Rust](https://rustup.rs), with the default "MSVC" version
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), with "Desktop development with C++" checked

### 2. Build the application

In PowerShell:

```powershell
git clone https://github.com/domlemay/BackupMe.git
cd BackupMe
node scripts/fetch-restic.mjs
node scripts/prepare-service.mjs
cd app
npm.cmd ci
npx.cmd tauri build --no-bundle
```

### 3. Open the window and install the service

1. Double-click `target\release\backupme-app.exe`.
2. In **Settings**, click **Install the service**, then accept the Windows prompt.
3. At the bottom of the page, check that **The service is running** appears.

![The Service status box, showing that the service is running](../images/en/service.webp)

## macOS

### 1. Install the tools

- Apple's tools, in Terminal: `xcode-select --install`
- [Node.js 22](https://nodejs.org/en/download)
- [Rust](https://rustup.rs)

### 2. Build the application

In Terminal:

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

### 3. Open the window and install the service

```sh
./target/release/backupme-app
```

In **Settings**, click **Install the service**, then enter your Mac password. **The service is running** should appear at the bottom of the page.

### 4. Allow access to your folders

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

### 1. Install the tools

```sh
sudo apt update
sudo apt install git build-essential curl wget file bzip2 libwebkit2gtk-4.1-dev \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

Add [Node.js 22](https://nodejs.org/en/download) and [Rust](https://rustup.rs).

### 2. Build the application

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

### 3. Open the window and install the service

```sh
./target/release/backupme-app
```

In **Settings**, click **Install the service**, then enter an administrator's password. **The service is running** should appear at the bottom of the page.

## Update

1. Quit BackupMe with the icon near the clock, then **Quit**.
2. In the `BackupMe` folder, run `git pull`.
3. Repeat the "Build the application" steps, without the `git clone` line.
4. Reopen the window. If it shows **The service needs an update**, click **Update the service**.

You do not need to remove the old service first.

## Uninstall

In **Settings**, click **Remove the service**, then quit BackupMe. Your vaults stay on their drives.

You can also use a terminal, in the `BackupMe` folder:

| System | Command |
| --- | --- |
| Windows, administrator PowerShell | `.\target\release\backupme-service.exe uninstall` |
| macOS and Linux | `sudo target/release/backupme-service uninstall` |

This command removes the service and the restic engine. It leaves the service data, which you can then delete:

| System | What is left |
| --- | --- |
| Windows | `C:\ProgramData\BackupMe` |
| macOS | `/Library/Application Support/BackupMe/data`, `/Library/Logs/BackupMe.log` and the permission in System Settings |
| Linux | `/var/lib/backupme` |

You can also delete the `BackupMe` folder that holds the code.
