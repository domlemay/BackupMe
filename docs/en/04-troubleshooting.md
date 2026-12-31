# Troubleshooting

Find the message you see, then follow the steps in order.

## The service is not responding

1. Click **Check again**. Right after start-up, the service may need a moment.
2. Restart the computer, then reopen BackupMe.
3. If the message comes back, restart the service by hand:

| System | How |
| --- | --- |
| Windows | Open the **Services** app, find **BackupMe**, right-click it, then **Start** |
| macOS | In Terminal: `sudo launchctl kickstart -k system/app.backupme.service` |
| Linux | In a terminal: `sudo systemctl restart backupme` |

4. If the command says the service does not exist, it is not installed. Follow the [Installation](02-installation.md) page.

## restic engine: Not found

The restic program is missing next to the service. Repeat the "Build the application" and "Install the service" steps of the [Installation](02-installation.md) page. The most common cause is skipping the line that copies `restic` into `target/release`.

An antivirus may also have quarantined restic. Check its history.

## Access denied

- **On a Mac**, grant Full Disk Access to `backupme-service`, then restart the service. The steps are in [Installation](02-installation.md). If access was already granted and stopped working after an update, remove `backupme-service` from the list with the **−** button, then add it again.
- **On Windows or Linux**, this result is unusual. The folder may be on a network drive or protected by other software. Report it with the details requested below.

## Test failed

1. See which step has a ✕. The detail is written next to it.
2. Check that at least 100 MB is free on the system drive.
3. Run the test again.
4. If it still fails at the same step, report the problem.

If the message says a check is already running (« une vérification est déjà en cours »), wait a few seconds and try again. The service runs one check at a time so it does not slow the computer. In this version, technical details are in French only.

## The window is empty or does not open

- **Windows**: the window needs Microsoft Edge WebView2, normally already present. Install Windows updates, then try again.
- **Linux**: the WebKitGTK 4.1 package is required. Repeat the first step of the [Installation](02-installation.md) page.

## Find the log

The log holds the service's technical messages.

| System | Where to look |
| --- | --- |
| Windows | No log yet in this version |
| macOS | `/Library/Logs/BackupMe.log` |
| Linux | In a terminal: `sudo journalctl -u backupme` |

## Ask for help

Open an issue on GitHub: https://github.com/domlemay/BackupMe/issues

Include:

- your system and its version, for example Windows 11 or macOS 27;
- the service version, shown under **Status**;
- the exact message, or a screenshot;
- what you were doing just before.

Issues are public. Never include a password, and hide any file or personal names you do not want to show.
