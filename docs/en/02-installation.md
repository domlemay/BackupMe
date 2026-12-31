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
cargo build --release
Copy-Item vendor\restic\restic.exe target\release\
cd app
npm.cmd ci
npx.cmd tauri build --no-bundle
```

### 3. Install the service

Open PowerShell with **Run as administrator**, go to the `BackupMe` folder, then:

```powershell
.\target\release\backupme-service.exe install
.\target\release\backupme-service.exe status
```

The second command should print the service version.

### 4. Open the window

Double-click `target\release\backupme-app.exe`.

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
cargo build --release
cp vendor/restic/restic target/release/
cd app
npm ci
npx tauri build --no-bundle
cd ..
```

### 3. Install the service

You will be asked for your Mac password.

```sh
sudo target/release/backupme-service install
target/release/backupme-service status
```

The second command should print the service version.

### 4. Allow access to your folders

macOS protects your personal folders from every program, even a backup service. Without this permission, the service cannot read Desktop, Documents, Downloads, Mail, iCloud Drive or most external drives.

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

Full access lets the service read every file on the Mac. You can remove it in the same place at any time. After a BackupMe update, macOS may ask for it again.

### 5. Open the window

```sh
./target/release/backupme-app
```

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
cargo build --release
cp vendor/restic/restic target/release/
cd app
npm ci
npx tauri build --no-bundle
cd ..
```

### 3. Install the service

```sh
sudo target/release/backupme-service install
target/release/backupme-service status
```

The second command should print the service version.

### 4. Open the window

```sh
./target/release/backupme-app
```

## Update

1. Close the BackupMe window.
2. In the `BackupMe` folder, run `git pull`.
3. Repeat the "Build the application" steps, without the `git clone` line, then "Install the service".

Installing replaces the service already in place. You do not need to remove it first.

## Uninstall

In the `BackupMe` folder:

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
