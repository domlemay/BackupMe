# Questions and glossary

## Common questions

### Is BackupMe backing up my files right now?

No. This version only runs a test on a sample folder.

### Is BackupMe free?

Yes. It is free software under the GPL v3 licence. Its code is public: https://github.com/domlemay/BackupMe

### Are my files sent anywhere?

No. This version sends nothing over the Internet and collects no data about you.

### Does BackupMe slow the computer down?

The service waits without doing anything and runs only one job at a time. On macOS and Linux, it also runs at low priority.

### Why does the service need administrator rights?

To start with the computer and be able to read the folders of every account, even when nobody is logged in.

### Can I close the window?

Yes. The service carries on without it.

### Will BackupMe back up the whole system?

No, this is not planned for version 1. BackupMe focuses on your important files and folders.

## Glossary

| Word | Meaning |
| --- | --- |
| Backup | A copy of your files, kept elsewhere, to recover them if they are lost |
| Restore | The reverse: putting backed-up files back on the computer |
| Destination | Where the backup is stored: drive, USB key, NAS, cloud or server |
| Repository, or vault | The encrypted folder that holds the backed-up files and their versions |
| Encryption | A transformation that makes files unreadable without the password |
| Version | The state of your files on a given date |
| Service | A program without a window that works in the background |
| restic | The free software that copies, encrypts and restores files for BackupMe |
| NAS | A small file server connected to the home or office network |
| SFTP | A secure way to send files to a server |
| Terminal, PowerShell | A window where you type commands |
