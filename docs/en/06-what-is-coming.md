# What is coming

> **Nothing on this page is available in the application yet.** It describes planned screens, which may change. When a feature arrives, its explanation moves to the [user guide](03-user-guide.md).

## Create a backup

Creating a backup will take five screens:

1. **Name and files.** You give a name, then check the folders and files to protect. The space needed is worked out as you go.
2. **Destination.** You choose where to store the backup. You will be able to add copies elsewhere.
3. **Protection.** You choose between an encrypted vault and readable copies.
4. **Schedule and retention.** You choose when to back up and how many old versions to keep.
5. **Summary.** You check everything, then start the first backup.

## Encrypted vault or readable copies

| | Encrypted vault | Readable copies |
| --- | --- | --- |
| Opens without BackupMe | No | Yes |
| Protected if the drive is stolen | Yes | No |
| Good for | Personal documents, clients, cloud | Photos or files to read anywhere |

With a vault, you will receive a **recovery key** to store somewhere other than the computer. If you lose both the password and the key, nobody will be able to recover your files.

## Where to store the backup

- **Drive or USB key**, with a button for a quick copy.
- **NAS**, a shared folder on the network.
- **Cloud**: OneDrive, SharePoint, Google Drive or iCloud, through their folder on the computer, on Windows and macOS. The backup then takes up space on the computer too.
- **Server or VPS**, over an SFTP connection.

## Recover files

You will choose a date, then the files to recover. By default, they will be placed beside the originals without replacing anything. The password will be required to restore and to delete.

## The planned order

| Step | What it brings |
| --- | --- |
| 1. Foundations | The service, the window and the test. This is the current version |
| 2. Back up and restore | Your real files, in an encrypted vault on a local drive, started by hand |
| 3. Automatic and monitored | Schedule, alerts, disk space and old versions: 7 days, 4 weeks and 12 months by default |
| 4. Every destination | USB, NAS, cloud, server and extra copies |
| 5. Readable copies | Copies that open without BackupMe |
| 6. Databases and virtual machines | Commands before and after the backup |
| 7. Public beta | Installers for Windows, macOS and Linux |
| 8. Version 1.0 | Signed applications, recognized by Windows and macOS |

No date is promised. Each step is tested before moving on to the next.
