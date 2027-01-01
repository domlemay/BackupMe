# Questions and glossary

## Common questions

### Does BackupMe back up my files on its own?

Yes, as often as you chose, even with the window closed. The service must be installed, the computer on and the drive plugged in.

### Can I open my backup without BackupMe?

Readable copies open directly in File Explorer or the Finder.

An encrypted vault opens too, with restic, a free program. The `LISEZ-MOI.txt` file next to the vault gives the command.

### Is BackupMe free?

Yes. It is free software under the GPL v3 licence. Its code is public: https://github.com/domlemay/BackupMe

### How can I support BackupMe?

With an amount you choose, if you wish. No feature is reserved for those who pay. Click **Support BackupMe**, at the bottom of the left menu, then **Choose an amount**. The payment opens in a BackupMe window. You pay once, by card, without creating an account.

Stripe, a payment company, receives your card. BackupMe does not read or keep any of it. If the window does not open, go to this address in your browser: https://buy.stripe.com/28E7sN8eKgEt0oagC8eEo00

To support BackupMe every month, or help without paying: https://github.com/domlemay/BackupMe/blob/main/docs/soutenir.md

![The Support BackupMe window, opened by the button of the same name](../images/en/soutenir.webp)

### Are my files sent anywhere?

Only to the places you choose, such as a cloud or a server. BackupMe collects no data about you. Once a day, it asks GitHub for the latest version number. You can stop this check in **Settings**.

### Does BackupMe slow the computer down?

Very little. At **Quiet** speed, a backup runs at low priority and leaves at least half of the processor to other programs. Only one job runs at a time. You can change the speed in **Settings**.

### Why does the service need administrator rights?

To start with the computer and work for every account, even when nobody is signed in. Each backup then runs with the rights of the person who created it, so one account can neither back up nor see another's files.

### Can I close the window?

Yes. Backups handled by the service continue. Only a restore, or a backup made without the service, stops, and BackupMe asks you first.

### Will BackupMe back up the whole system?

No, this is not planned for version 1. BackupMe focuses on your important files and folders.

## Glossary

| Word | Meaning |
| --- | --- |
| Backup | A copy of your files, kept elsewhere, to recover them if they are lost |
| Restore | The reverse: putting backed-up files back on the computer |
| Destination | Where the backup is stored: drive, USB key, NAS, cloud or server |
| Repository, or vault | The encrypted folder that holds the backed-up files and their versions |
| Readable copies | The same files and folders as on the computer, without encryption |
| Encryption | A transformation that makes files unreadable without the password |
| Version | The state of your files on a given date |
| Service | A program without a window that works in the background |
| restic | The free software that copies, encrypts and restores files for BackupMe |
| NAS | A small file server connected to the home or office network |
| SFTP | A secure way to send files to a server |
| Terminal, PowerShell | A window where you type commands |
