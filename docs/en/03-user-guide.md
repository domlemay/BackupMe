# User guide

This page describes the current version of BackupMe, screen by screen. It will grow with the application.

> **Reminder:** you start backups by hand in this version. BackupMe does not do it for you.

## The menu on the left

- **My backups** shows your backups and their latest result.
- **Restore** lets you get files back.
- **Status** shows whether the service is running and lets you run a test.
- **Help** contains the pages you are reading now. They are included in the application and can be read offline.

The window is in French if your system is in French, and in English otherwise.

## Create a backup

Click **New backup**. Creating one takes four screens, and you can go back at any time.

### 1. Files

Name the backup, then check the folders and files to protect. The arrow to the left of a folder shows what is inside.

- A checked box protects the whole folder, including anything added to it later.
- A dash means that only part of the folder is checked.
- **Show hidden items** shows the folders your system usually hides.
- **Skip temporary files** leaves out the trash, caches and `*.tmp` and `~$*` files, even if they are checked.
- **Exclude other files** takes one name per line. A star stands for anything: `*.iso` excludes all disk images.

The green box works out the space needed as you check items.

### 2. Destination

Choose a drive and a folder. BackupMe creates a subfolder there with the name of the backup. A warning appears if the drive also holds your files or does not have enough space.

### 3. Protection

Choose a password of at least 10 characters. A phrase you remember easily works well.

BackupMe also gives you a **recovery key**, which opens the vault if you forget the password. Print it or save it on another device, then check **I stored the key somewhere other than this computer**. It is only shown here.

> **Without the password or the key, your files are lost.** BackupMe keeps no copy of either and cannot help you out.

### 4. Summary

Check everything, then click **Create and back up now**.

## Run a backup

In **My backups**, click **Back up now**. Only changes are copied, and older versions stay available.

| Result | Meaning |
| --- | --- |
| Successful | Every chosen file is in the vault |
| Done, with missing files | A version exists, but some files could not be read. Click **See the list** |
| Failed | No new version. The message explains why, and earlier versions are intact |
| Stopped | You stopped the backup. The next one reuses what is already copied |

Keep the window open during a backup. If you close it, BackupMe first asks whether you want to stop everything.

- **Edit** changes the chosen files. Versions already saved do not change.
- **Remove** takes the backup off the list, after asking for the password. The vault stays on its drive and can still be opened from **Restore**.

Old versions are not deleted automatically yet, so the vault grows with your changes.

## Get files back

1. Open **Restore** and choose the backup.
2. Choose a version by its date.
3. Check the files or folders. The arrow on the right opens a folder. BackupMe shows what was changed or deleted since.
4. Choose where to put them.
5. Click **Restore**, or **Restore everything** for the whole version, then enter the password or the recovery key.

| Choice | What happens |
| --- | --- |
| Next to the original | Nothing is replaced. If the original still exists, the copy is marked "restored" with the date |
| In another folder | You choose the folder |
| Replace the original | The current file is replaced, after you confirm. Files added to a folder since then stay there |

Every restored file is read back and verified.

### On another computer

If the computer is lost or broken, install BackupMe on another one, then plug in the backup drive. In **Restore**, choose **Open another backup…**, select the folder that has the name of the backup, then enter the password or the recovery key.

## Is the service running?

The service will handle the automatic backups of the next step. In this version it does not touch your files, and your backups work even when it is stopped.

The first box gives the answer.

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

1. Open **Status**.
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

## Check access to your folders

The **Access to your folders** section shows whether the service will be able to read common folders. It only tries to open them. It copies nothing.

| Result | Meaning |
| --- | --- |
| Access allowed | The service can read this folder |
| Access denied | The system blocks reading |
| Partial access | Some accounts or drives can be read, others cannot |
| No folder | This folder does not exist on the computer |

The check covers every account on the computer. On a Mac, a refusal is normal until the permission is granted. The steps are in [Installation](02-installation.md).

To repeat the check after a change, close and reopen the window.

## Protect your files well from today

This advice applies to any backup tool.

- **Follow the 3-2-1 rule.** Keep 3 copies of your important files, on 2 different media, 1 of them away from your home or office.
- **Keep one copy unplugged.** An external drive stored elsewhere survives a virus, a power surge and a fire.
- **Do not confuse syncing with backing up.** With OneDrive, Google Drive or iCloud, a file deleted on the computer is deleted in the cloud too.
- **Try recovering a file from time to time.** A backup you have never restored is not a certainty.
- **Write your passwords somewhere other than the computer you back up.**
