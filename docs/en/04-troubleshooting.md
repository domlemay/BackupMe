# Troubleshooting

Find the message you see, then follow the steps in order.

## Backup not found

The backup drive is probably unplugged. Plug it in, then try again. On Windows, also check that its letter has not changed. If it has, give it the same one again in Windows **Disk Management**. To only get files back, use **Open another backup…** in **Restore**.

![The Details screen when the backup is not found, with what to do](../images/en/probleme.webp)

## The server is not answering or refuses the connection

The versions already saved are not affected.

- **The server is not answering**: check your Internet connection, then that the server is on and that its address and port have not changed. A planned backup is tried again later.
- **The server refuses the user name, the password or this computer**: BackupMe's key may have been removed from the server. In **Details**, click **Restore the connection** and enter the server password.
- **This server no longer has the same fingerprint**: the server was reinstalled, or another computer is posing as it. Ask your provider for the new fingerprint. Use **Restore the connection** only if it matches the one shown.
- **This server does not accept SSH keys**: ask your provider to turn them on. BackupMe needs them, because it does not save your password.
- **This computer's keychain is not available**: on Linux, install GNOME Keyring or KWallet, then sign in again.

## A copy is out of date

The main backup is not affected. In **Details**, the **Copies elsewhere** section gives the reason.

1. Plug the drive of the copy back in. For a NAS, open its folder in File Explorer or the Finder to reconnect it.
2. Click **Back up now**. The copy is made at the end.
3. If that location no longer exists, click **Remove** next to the copy, then add another one.

## A database or virtual machine causes a problem

The message gives the name of the item and what its program answered.

- **The program cannot be found.** Install the database tools on this computer, such as `mysqldump`, `pg_dump`, `mongodump` or `sqlcmd`. For a virtual machine, install its program's commands, such as `vmrun`, `prlctl` or `virsh`.
- **Access is denied.** Store the password as explained in the “If the database asks for a password” part of the [user guide](03-user-guide.md).
- **BackupMe cannot prepare this item.** SQL Server must be on this computer, and the disks of a KVM machine must be files. Otherwise, use **Your commands**.
- **Starting things again failed.** Your files are backed up, but the machine may still be stopped. Start it from its own program. On Linux, this happens if you are not signed in during the backup.

## Not enough space

BackupMe stops before filling the drive and deletes nothing without your approval. You have three choices:

- free up space on the drive, then click **I freed up space, resume**;
- delete old versions with **Manage versions**, in **Details**;
- choose **Delete the oldest versions** in **Change schedule**.

If none of this is enough, create a new backup on a larger drive.

## Some files could not be read

Click **See the list**. The most common causes:

- a file open in another program, especially on Windows: close it, then run the backup again. With an administrator account, the **Open files** option in **Settings** can also copy it;
- an unplugged drive;
- on a Mac, a folder protected by macOS: in **Settings**, under **Access to your folders**, click **Give access**.

## The destination does not accept some names

This happens with readable copies. Windows and several clouds refuse some signs, such as `?`, `:` or `"`. A drive may also confuse two names that differ only by capital letters.

1. Click **See the list**.
2. Rename these files on your computer, then click **Back up now**.

An encrypted vault accepts every name.

## A planned backup did not run

1. In **My backups**, see whether a message asks you to install or update the service.
2. Check that the backup is not **Suspended** and that BackupMe is not paused.
3. Check that the drive was plugged in and the computer was on. On battery, BackupMe waits until the computer is plugged in, unless you uncheck that setting.
4. Click **Back up now**. If it fails, the message explains why.

## Many files changed at once

At least half of your files have changed or are gone since the version before. No old version is deleted while waiting for your answer.

- **You made the change**, for example a big clean-up or a program that converted your files: in **Details**, click **This is normal**.
- **You do not know where it comes from**:

1. Open a few files. If they no longer open, or if their names have an unknown ending, a virus may have encrypted them.
2. Unplug the backup disk, then disconnect from the Internet.
3. Have the computer cleaned before plugging the disk back in.
4. In **Restore**, choose a version from before the date shown in the alert.
5. Once everything is back, click **This is normal**.

If space runs out in the meantime, BackupMe stops instead of deleting old versions.

## Some data in the backup is damaged

BackupMe read back part of the backup and some data no longer matches. The drive may be failing.

1. Do not delete anything. Intact files can still be restored.
2. Create a new backup, preferably on another drive.
3. Keep the old backup as long as you might need an earlier version.

## The password is rejected

Check the Caps Lock key and check **Show**. You can also enter the recovery key in the same place, with or without dashes. Without either, the vault cannot be opened.

## This computer does not have the key to this vault

BackupMe keeps a key in the system keychain so it does not ask for the password at every backup. If it is missing, enter the password. On Linux, a keychain such as GNOME Keyring or KWallet is needed, otherwise the password is asked every time.

## The service is not responding

1. If a button offers to install or update the service, click it. Otherwise, click **Check again**. Right after start-up, the service may need a moment.
2. Restart the computer, then reopen BackupMe.
3. If the message comes back, restart the service by hand:

| System | How |
| --- | --- |
| Windows | Open the **Services** app, find **BackupMe**, right-click it, then **Start** |
| macOS | In Terminal: `sudo launchctl kickstart -k system/app.backupme.service` |
| Linux | In a terminal: `sudo systemctl restart backupme` |

4. If the command says the service does not exist, click **Install the service** in **Settings**.

## restic engine: Not found

The restic program is missing next to the service. In **Settings**, click **Remove the service**, then **Install the service**. If the message comes back, download BackupMe again and install it over the old one. See [Installation](02-installation.md).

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
- **Linux**: install BackupMe with `apt`, as on the [Installation](02-installation.md) page. It adds what is missing, including WebKitGTK 4.1.

## The update does not install

1. Check your Internet connection and wait for running backups to finish, then try again.
2. If the error comes back, download the new version and install it over the old one. See [Installation](02-installation.md).

BackupMe refuses a file whose signature is not the right one. The version in place keeps working.

## Find the log

The log holds the service's technical messages.

| System | Where to look |
| --- | --- |
| Windows | No log yet in this version |
| macOS | `/Library/Logs/BackupMe.log` |
| Linux | In a terminal: `sudo journalctl -u backupme` |

## Ask for help

Open an issue on GitHub: https://github.com/domlemay/BackupMe/issues/new/choose

Include:

- your system and its version, for example Windows 11 or macOS 27;
- the service version, shown at the bottom of **Settings**;
- the exact message, or a screenshot;
- what you were doing just before.

Issues are public. Never include a password, and hide any file or personal names you do not want to show.
