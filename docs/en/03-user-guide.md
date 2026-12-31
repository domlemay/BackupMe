# User guide

This page describes the current version of BackupMe, part by part. It will grow with the application.

> **Reminder:** this version does not back up your files yet. Keep your current backup method.

## The menu on the left

- **Status** shows whether the service is running and lets you run a test.
- **Help** contains the pages you are reading now. They are included in the application and can be read offline.

The window is in French if your system is in French, and in English otherwise.

## Is the service running?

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

You can close the window. The service keeps running.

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
