# User guide

This page describes the current version of BackupMe, screen by screen. It will grow with the application. The names and files in the pictures are examples.

## The menu on the left

- **My backups** shows your backups and their latest result.
- **Restore** lets you get files back.
- **History** shows everything that was done, and whether it worked.
- **Settings** controls speed and alerts, and shows whether the service is running.
- **Help** contains the pages you are reading now. They are included in the application and can be read offline.
- **Update** appears under **Help** only when a new version is ready.
- **Support BackupMe**, at the bottom, explains how to help the project. You never have to.

The version number is at the very bottom of the menu.

The window is in French if your system is in French, and in English otherwise.

## Create a backup

Click **New backup**. Creating one takes five screens, and you can go back at any time.

### 1. Files

Name the backup, then check the folders and files to protect. The arrow to the left of a folder shows what is inside.

- A checked box protects the whole folder, including anything added to it later.
- A dash means that only part of the folder is checked.
- **Show hidden items** shows the folders your system usually hides.
- **Skip temporary files** leaves out the trash, caches and `*.tmp` and `~$*` files, even if they are checked.
- **Exclude other files** takes one name per line. A star stands for anything: `*.iso` excludes all disk images.

The green box works out the space needed as you check items.

![Step 1: three folders checked in Documents, with the space needed on the right](../images/en/creer-1-fichiers.webp)

### 2. Destination

Choose a location and a folder. BackupMe creates a subfolder there with the name of the backup. A warning appears if the drive also holds your files or does not have enough space.

![Step 2: choosing the drive and the folder, with the free space](../images/en/creer-2-destination.webp)

| Location | Good to know |
| --- | --- |
| Drive or USB key | The simplest. BackupMe can write to it even when nobody is signed in |
| Cloud: OneDrive, Dropbox, iCloud or Google Drive | BackupMe writes to the cloud's folder on your computer, then the cloud uploads it. The backup therefore takes up space on the computer too |
| SharePoint library | Sync it with OneDrive first, then choose its folder with **Browse…** |
| NAS or shared folder | Connect to it first in File Explorer or the Finder, then choose it with **Browse…**. On Windows, an address such as `\\NAS\Backups` works too |
| Server or VPS | Choose **A server or a VPS (SFTP)…**. BackupMe connects to it by itself, even when nobody is signed in |

> **Cloud and NAS: stay signed in.** A NAS is connected to your session, and so is uploading to a cloud. If nobody is signed in at the planned time, a backup to a NAS fails and is tried again later. BackupMe cannot confirm that the cloud has finished uploading: check it in the cloud's icon.

#### On a server or a VPS

You need a server that accepts SFTP connections over SSH, and an account on that server. Your hosting provider or the person who runs the server gives you these details.

1. Choose **A server or a VPS (SFTP)…**.
2. Fill in **Server address**, **Port**, **User name**, **Server password** and **Folder on the server**, then click **Connect**.
3. When asked **Is this really your server?**, compare the fingerprint shown with the one your provider gives, then click **Yes, this is my server**.

![The form to connect to a server, with the fingerprint to check](../images/en/serveur.webp)

The server password is used only once and is never saved. BackupMe adds its own key to your account on the server, then uses that key. If the server's fingerprint ever changes, BackupMe refuses to connect and warns you.

In an encrypted vault, your files are encrypted before they leave. The free space is shown only if the server reports it, and space cannot be set aside there.

### 3. Protection

First choose the form in which your files are kept. This choice cannot be changed later.

| | Encrypted vault | Readable copies |
| --- | --- | --- |
| Opens without BackupMe | No | Yes, in the file explorer |
| Protected if the drive is stolen | Yes | No |
| Password | Yes, with a recovery key | None |
| Good for | Personal documents, clients, cloud | Photos or files to read anywhere |

#### With an encrypted vault

Choose a password of at least 10 characters. A phrase you remember easily works well.

BackupMe also gives you a **recovery key**, which opens the vault if you forget the password. Print it or save it on another device, then check **I stored the key somewhere other than this computer**. It is only shown here.

> **Without the password or the key, your files are lost.** BackupMe keeps no copy of either and cannot help you out.

![Step 3: the password on the left and the recovery key on the right](../images/en/creer-3-protection.webp)

#### With readable copies

![Step 3: readable copies chosen, with the warning that nothing is encrypted](../images/en/copies-lisibles.webp)

There is nothing else to choose. The backup folder then holds the folders below. Their names are in French in every language.

| Folder | Content |
| --- | --- |
| `Fichiers` (files) | Your latest backup, with the same folders as on the computer |
| `Anciennes versions` (earlier versions) | One folder per date, with the files changed or deleted since that date |
| `backupme` | The list of files in each version. Leave it alone |

Open and copy what you want, but change nothing there: your change would be lost. To see a whole date again, use **Restore** instead.

> **Anyone with access to that location can read your files.** Keep this in mind for a cloud, a server or a USB key.

- Some names are not accepted everywhere, for example with a `?` or a `:` on Windows and in OneDrive. BackupMe lists the files to rename.
- A symbolic link does not appear in `Fichiers`, but **Restore** puts it back.
- The **Open files** option does not apply to this format. For Outlook files, choose an encrypted vault.

### 4. Schedule

**Frequency**: every hour, every day, every week, every month or **By hand**. If the computer was off at the planned time, the backup runs when it is back.

**At each backup**, choose what happens to earlier versions:

| Choice | What is kept |
| --- | --- |
| Keep earlier versions | Every version from the last day, then one a day for 7 days, one a week for 4 weeks and one a month for 12 months |
| Replace the earlier version | Only the latest. A file deleted by mistake therefore leaves the backup at the next backup |

**If space runs out**, choose what BackupMe does:

- **Warn me and stop**: nothing is deleted without you.
- **Delete the oldest versions**: BackupMe makes room, always keeping at least the 5 latest.

**Reserve space on this disk** sets space aside so nothing else can fill it. BackupMe uses it when needed.

![Step 4: a backup every day at 8 PM that keeps earlier versions](../images/en/creer-4-horaire.webp)

### 5. Summary

Check everything, then click **Create and back up now**.

![Step 5: the summary of your choices, with an Edit link on each line](../images/en/creer-5-resume.webp)

## Follow your backups

**My backups** shows the latest result and the next date. The small bars on the right sum up the latest backups. To avoid waiting for the planned time, click **Back up now**. Only changes are copied.

![The My backups screen: the result, the next date and the bars of each backup](../images/en/accueil.webp)

| Result | Meaning |
| --- | --- |
| Successful | Every chosen file is in the backup |
| Done, with missing files | A version exists, but some files could not be read, or their name is not accepted. Click **See the list** |
| Failed | No new version. The message explains why, and earlier versions are intact |
| Stopped | You stopped the backup. The next one reuses what is already copied |

Planned backups run even when the window is closed and nobody is signed in. A planned backup that fails is tried again after 15 minutes, 1 hour, then 4 hours.

### The Details screen

Click **Details** to see the history, the schedule and the free space.

![The Details screen: latest backups on the left, schedule and free space on the right](../images/en/details.webp)

- **Change schedule** changes the frequency, the versions kept and what happens if space runs out. A backup created with an older version of BackupMe keeps every version until you change this choice.
- **Change files** changes the chosen files. Versions already saved do not change.
- **Suspend** stops the schedule of this backup until you click **Resume**.
- **Manage versions** lets you delete one.
- **Remove** takes the backup off the list. Its files stay where they are and can still be opened from **Restore**.

To delete a version or remove a backup, an encrypted vault asks for the password. Readable copies only ask you to confirm.

Once a week, BackupMe reads back part of the backup to check that your files are still intact. All of it is read within 12 weeks.

Once a month, BackupMe also runs a **restore test**: it recovers up to ten files picked at random from the latest version and checks that they are intact. Nothing is written to your drives, and your files are not touched. Files larger than 50 MB are not part of the test. If a file is damaged, an alert appears. Both dates are in **Details**, and each check is listed in **History**.

### If many files change at once

BackupMe compares each version with the one before. If at least half of your files have different content or are gone, it warns you. It may be a virus encrypting your files, or a folder deleted by mistake.

![The alert in Details, with what to do and the This is normal button](../images/en/suspect.webp)

Until you answer, BackupMe keeps backing up but no longer deletes any old version, neither on the destination nor in the copies. If you made the change, click **This is normal**.

Renaming a folder does not trigger the alert. A backup of fewer than 50 files is not watched, and a slow change spread over several backups may go unnoticed. So keep an antivirus too, and a copy on a drive that you unplug.

### Keep copies elsewhere

A backup on a single drive disappears with that drive. In **Details**, the **Copies elsewhere** section lets you keep more of them.

1. Click **Add a copy**.
2. Choose the location: another drive than the main backup, a cloud, a NAS or a server.
3. Choose when, then click **Add**.

| When | What is kept |
| --- | --- |
| After each backup | The same content as the main backup. A version deleted from one is deleted from the other too |
| One full copy a month | One folder a month, which nothing changes afterwards. The oldest are deleted beyond the number of months you choose |

The first copy is made at the next backup. A copy that fails, for example because its drive is unplugged, does not stop the main backup from succeeding. BackupMe warns you and tries again at the next backup.

![The Copies elsewhere section, with an up-to-date copy and a monthly copy](../images/en/copies.webp)

### Copy to a USB key right away

1. Plug in the key or drive.
2. In **Details**, click **Copy to a drive** and choose the location.
3. Leave **Verify the copy** checked so that everything is read back, then click **Copy now**.
4. Wait for the message that it is finished, then eject the key before unplugging it.

The key then holds the whole backup, with its versions. Copying to the same key again only adds the changes. BackupMe never copies to a key unless you ask.

Every copy opens like the main backup: in **Restore**, choose **Open another backup…**, then enter the same password or recovery key. A copy takes the form of the main backup: readable copies give readable copies, which open without a password.

### Databases and virtual machines

A running database or virtual machine changes all the time. Copying its files as they are often gives a copy that cannot be used. In **Details**, the **Databases and virtual machines** section solves this.

1. Click **Add** and choose the type.
2. Type the name of the database or machine, as its own program shows it. For SQLite and VMware, choose its file instead. Redis needs no name.
3. Click **Check and add**. BackupMe makes sure it can find it, without changing anything.

![The Databases and virtual machines section, with a MySQL database, a VirtualBox machine and the list of types](../images/en/preparations.webp)

| Type | What BackupMe does at each backup |
| --- | --- |
| MySQL or MariaDB | Exports the database to an `.sql` file, without stopping it |
| PostgreSQL | Exports the database to a `.dump` file, without stopping it |
| SQL Server, on Windows | Exports the database to a `.bak` file, without stopping it. The server must be on this computer |
| MongoDB | Exports the database to an `.archive` file, without stopping it |
| SQLite | Makes a complete copy of the file, even while a program is using it |
| Redis or Valkey | Exports all the data on the server to an `.rdb` file, without stopping it |
| Firebird | Exports the database to an `.fbk` file, without stopping it |
| VirtualBox | Pauses the machine if it is running, copies its folder and disks, then starts it again without a window. To see it again, click **Show** in VirtualBox |
| VMware Workstation or Fusion | Same as VirtualBox. Open the machine in VMware to see it again |
| Parallels, on a Mac | Pauses the machine if it is running, copies its folder and disks, then starts it again |
| KVM or QEMU, on Linux | Same as Parallels, plus the machine's description in an `.xml` file. For virt-manager and GNOME Boxes |
| Hyper-V, on Windows | Exports the machine in full, without stopping it |
| Your commands | Runs your commands before the copy, then the ones for after, even if the copy fails |

If one of these steps fails before the copy, the backup stops and BackupMe warns you. It never keeps an old export while letting you believe it is recent.

Exports go through the `BackupMe exports` folder in your home folder, and are deleted from it once copied. Keep enough space on the computer for the largest one.

> **Good to know:** these programs run with your ordinary rights. A backup that uses them therefore does not copy open files, even if that setting is on. Keep Outlook's files in another backup.

#### What some types need

- **SQL Server:** your Windows account must be allowed to back up the database. Under **Another user or another server**, type the instance name, such as `.\SQLEXPRESS`. Without a name, BackupMe uses the default instance.
- **MongoDB:** install the free “MongoDB Database Tools”, which are separate from the server.
- **Firebird:** type the path or alias of the database, then the address `localhost` if a server keeps it open.
- **Hyper-V:** add your account to the Windows group “Hyper-V Administrators”, then sign in again. The computer must have room for a full copy of the machine.
- **Parallels:** its commands may require the Pro or Business edition.
- **KVM:** your account must be allowed to manage the machines, like members of the `libvirt` group. Only disks kept in files are supported.

#### Oracle, UTM and the others

- **Oracle:** its exports are written to a folder on the server that only an Oracle administrator can choose. Ask them for a regular export with `expdp`, then tick that folder in your backup.
- **UTM, on a Mac:** its commands do not work when you are not signed in. Shut the machine down, then tick its `.utm` file in the backup.
- **Any other product** that has an export command goes through **Your commands**.

#### If the database asks for a password

BackupMe never asks for a database password and keeps none. It is stored once, in the file the tool expects.

- **MySQL:** open a terminal and run `mysql_config_editor set --login-path=client --user=NAME --password`, where `NAME` is the database user.
- **MariaDB, on macOS and Linux:** create the file `.my.cnf` in your home folder, with the lines `[client]`, `user=NAME` and `password=PASSWORD`. Then run `chmod 600 ~/.my.cnf`.
- **PostgreSQL:** add the line `localhost:5432:DATABASE:NAME:PASSWORD` to the file `~/.pgpass`, then run `chmod 600 ~/.pgpass`. On Windows, the file is `%APPDATA%\postgresql\pgpass.conf`. Under **Another user or another server**, also type the user name and the address `localhost`.

- **MongoDB, Redis and Firebird:** in your home folder, create a folder named `.backupme`, then a file named `mongodb`, `redis` or `firebird`, with no extension. Type only the password in it, on one line. On macOS and Linux, then run `chmod 600 ~/.backupme/*`. Type the user name under **Another user or another server**.
- **SQL Server and SQLite:** there is nothing to do. SQL Server recognizes your Windows account.

#### Put a database or machine back

First get its file or folder back in **Restore**, like any other. Then:

- **MySQL or MariaDB:** `mysql < shop.sql`. Tables with the same name are replaced.
- **PostgreSQL:** `pg_restore --create -d postgres shop.dump`. If the database still exists, rename it first.
- **SQL Server:** in SQL Server Management Studio, choose **Restore Database**, then the `.bak` file. First put it in a folder SQL Server can read.
- **MongoDB:** `mongorestore --archive=shop.archive`.
- **SQLite:** close the program, then put the file back in its place. Delete the files with the same name that end in `-wal` and `-shm`.
- **Redis:** stop the server, replace its `dump.rdb` file, then start it again. If “append only” mode is on, follow the Redis documentation instead.
- **Firebird:** `gbak -c shop.fbk localhost:/path/shop.fdb`, to a file that does not exist yet.
- **VirtualBox:** in the **Machine** menu, choose **Add**, then the `.vbox` file in the restored folder.
- **VMware and Parallels:** open the restored `.vmx` or `.pvm` file.
- **KVM:** put the disks back where the `.xml` file says, then run `virsh define machine.xml`.
- **Hyper-V:** in Hyper-V Manager, choose **Import Virtual Machine**, then the restored folder.

Try this once, on another computer if possible, before relying on the backup.

#### Your commands

Each line runs if the one before it succeeded. What you write to the `BACKUPME_EXPORT` folder is backed up, then deleted. For example, on macOS or Linux:

```
influx backup "$BACKUPME_EXPORT/influx"
```

On Windows, this folder is written `%BACKUPME_EXPORT%`. The commands for before have 4 hours to finish, and the ones for after, 30 minutes.

## See the history

**History** shows every action done by you or by BackupMe, newest first: backups, copies, restores, cleaning up old versions, data checks and changes to settings.

The buttons at the top narrow the list. **Problems** shows only what failed, what was interrupted and what has missing files. If you have several backups, the **Backup** menu lets you choose one.

![The History screen: a backup in progress, a successful restore and a failed backup](../images/en/historique.webp)

| Result | Meaning |
| --- | --- |
| In progress | The action is not finished |
| Successful | The action finished without a problem |
| Done, with missing files | Some files could not be read or restored |
| Failed | The action did not succeed. The reason is written below |
| Stopped | You stopped the action |
| Interrupted | BackupMe or the computer stopped during the action |
| Done | A change to the settings is saved |

When a planned backup fails several times on the same day for the same reason, a single line gives the number of attempts. The history shows the last 1,000 actions. It stays on your computer and contains no password.

## The icon near the clock

BackupMe stays active when you close the window, unless you clear **Keep BackupMe active in the background** in **Settings**. Its icon shows how your backups are doing, and its menu lets you:

- reopen the window, with **Open BackupMe**;
- get files back, with **Restore files**;
- pause for one hour, for example during a presentation;
- close BackupMe, with **Quit**. Planned backups continue, but you no longer get alerts.

## Alerts

BackupMe warns you when a backup fails, when nothing has succeeded for several days, when space is running low, when data in the backup is damaged or when many files change at once. The warning comes back once a day while the problem lasts.

In the window, click **See the problem** to read the cause and what to do.

![A backup that failed because the drive is unplugged, with what to do](../images/en/probleme.webp)

## Adjust BackupMe

The **Settings** screen applies to all your backups.

![The whole Settings screen, from startup to folder access](../images/en/reglages.webp)

| Setting | Effect |
| --- | --- |
| Keep BackupMe active in the background | When checked, the icon and alerts stay after you close the window. When cleared, closing the window quits BackupMe. Planned backups still run, through the service |
| Show the BackupMe icon when you sign in | Shows the icon and alerts as soon as you arrive |
| Speed | **Quiet** lets your other programs go first. **Maximum** finishes as fast as possible |
| Write limit | Slows down copying to the drive. 0 for no limit |
| Wait when the computer is on battery | The backup runs once the computer is plugged in |
| Alerts | The number of days without success and the free space that trigger a warning |

### Open files, such as Outlook's

On Windows, a program can lock the files it uses. Check **Back up files that are open, such as Outlook's** to copy them anyway. This needs an administrator account, and the service must be installed.

> **Good to know:** your backups then run with all the rights of your administrator account. Leave this box empty if you do not need it.

## Get files back

1. Open **Restore** and choose the backup.
2. Choose a version by its date.
3. Check the files or folders. The arrow on the right opens a folder. BackupMe shows what was changed or deleted since.
4. Choose where to put them.
5. Click **Restore**, or **Restore everything** for the whole version, then enter the password or the recovery key.

![The Restore screen: versions on the left, checked files on the right and where to put them](../images/en/restaurer.webp)

| Choice | What happens |
| --- | --- |
| Next to the original | Nothing is replaced. If the original still exists, the copy is marked "restored" with the date |
| In another folder | You choose the folder |
| Replace the original | The current file is replaced, after you confirm. Files added to a folder since then stay there. If the backup is damaged and the drive has enough room, the original is kept |

Every restored file is read back and verified.

### Search for a file

Not sure when a file disappeared, or which folder it was in? Search every version at once.

1. In **Restore**, enter part of the name, then click **Search**. Capital letters do not matter, but accents do. For a type of file, enter `*.xlsx` for example.
2. Each line is a different content, with the date it was modified. A file changed three times has three lines.
3. Click the right line. The version opens with the item already checked, and you only have to choose where to put it.

![Search results: three contents of the same file, and a file deleted since](../images/en/chercher.webp)

The search looks at names, not at what is inside the files. It shows at most 200 results.

### On another computer

If the computer is lost or broken, install BackupMe on another one, then plug in the backup drive. In **Restore**, choose **Open another backup…**, select the folder that has the name of the backup, then enter the password or the recovery key.

If the backup is on a server, choose **Open a backup on a server…** instead and connect with the server password.

### Get your settings back on a new computer

To continue the same backups after changing computers or reinstalling, take your settings along too.

1. On the old computer, open **Settings**. Under **Change computers**, click **Export settings** and put the file on a USB key.
2. On the new one, install BackupMe, then click **Import settings** and choose that file.
3. For each backup, open **Details** and check the files and the place. They are no longer right if your user name or the drive letter changed: create a new backup instead.
4. Click **Resume**, then run the backup once. BackupMe asks for the vault password. For a server, click **Reconnect** first.

The file holds no password and none of your files. It does show the names of your folders and servers. Backups arrive paused, and your commands are not carried over: add them again. Never import someone else's file: your backups could go to them.

Then remove BackupMe from the old computer. Two computers must not use the same backup at the same time.

## Update BackupMe

Once a day, BackupMe asks GitHub for the latest version number. When there is a new one, the **Update** button appears in the menu on the left. Click it, then click **Install**: BackupMe checks the file's signature, installs it, then opens again. It refuses during a backup.

![The Update button in the menu on the left, and the window that offers to install the new version](../images/en/mise-a-jour.webp)

In **Settings**, under **Updates**, you can check right away or stop the automatic check.

## Is the service running?

The service runs the backups, with the rights of the person who created them. Without it you can still back up by hand, but nothing happens on its own.

If it is missing or too old, **My backups** and **Settings** show a button to install or update it. An administrator must approve.

![The warning shown when the service is missing, with the Install the service button](../images/en/installer-service.webp)

The **Service status** box, in **Settings**, gives the answer.

| Message | Meaning | What to do |
| --- | --- | --- |
| Checking… | The window is waiting for the service to answer | Wait a moment |
| The service is running | All is well | Nothing |
| The service is not responding | It is stopped or not installed | See [Troubleshooting](04-troubleshooting.md) |

When the service is running, three details appear:

- **Service version**: useful when you ask for help.
- **restic engine**: the version of the program that copies and encrypts files. If it says "Not found", the installation must be redone.
- **Running for**: the time since the service started.

The service keeps running when the window is closed.

## Run a backup test

The test proves that your computer can back up and recover files without damaging them.

1. Open **Settings**, then scroll down to **Backup test**.
2. Click **Run the test**.
3. Wait for the result. The test usually takes a few seconds, sometimes more on a slow computer.

BackupMe uses a small sample folder of about 7 MB, which it creates and then deletes. It does not touch your files. Each line of the result is one check:

| Step | What is checked |
| --- | --- |
| Prepare the sample folder | The service can write in its own folder |
| Create the encrypted repository | The "vault" that receives the files can be created |
| Back up | The files are copied into the vault |
| Read the repository back | Everything in the vault is readable and intact |
| Reject a wrong password | The vault does not open without the right password |
| Restore | The files come back out of the vault |
| Compare the files | Each restored file is identical to the original |

A ✓ means the step passed, a ✕ means it failed. Times are in milliseconds: 1,000 ms is one second.

![A successful test, with all seven checks passed](../images/en/essai.webp)

## Check access to your folders

The **Access to your folders** section shows whether the service can read common folders. It only tries to open them. It copies nothing.

| Result | Meaning |
| --- | --- |
| Access allowed | The service can read this folder |
| Access denied | The system blocks reading |
| Partial access | Some accounts or drives can be read, others cannot |
| No folder | This folder does not exist on the computer |

The check covers every account on the computer. On a Mac, a refusal is normal until the permission is granted. Click **Give access**, follow the steps, then click **Check again**. Details are in [Installation](02-installation.md).

## Protect your files well from today

This advice applies to any backup tool.

- **Follow the 3-2-1 rule.** Keep 3 copies of your important files, on 2 different media, 1 of them away from your home or office.
- **Keep one copy unplugged.** An external drive stored elsewhere survives a virus, a power surge and a fire.
- **Do not confuse syncing with backing up.** With OneDrive, Google Drive or iCloud, a file deleted on the computer is deleted in the cloud too.
- **Try recovering a file from time to time.** A backup you have never restored is not a certainty.
- **Write your passwords somewhere other than the computer you back up.**
