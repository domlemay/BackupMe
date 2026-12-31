//! Copies d'une sauvegarde ailleurs : après chaque sauvegarde, une fois par
//! mois à part des autres, ou tout de suite sur un disque branché.

use crate::{
    backups::{
        floor, folder_name, is_vault, random_hex, Backup, Backups, Error, README, VAULT_FOLDER,
    },
    disks,
    journal::{self, Action, Entry},
    mirror,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub const MAX_MONTHS: u32 = 24;
/// Prouve que le disque des copies du mois est branché. Sans lui, un dossier
/// serait créé par erreur sur le disque du système.
const MONTHS_FILE: &str = "copies-du-mois.backupme";
const UNFINISHED: &str = " (incomplète)";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "every", rename_all = "snake_case")]
pub enum When {
    /// Suit la sauvegarde principale, versions effacées comprises.
    Backup,
    /// Une copie complète par mois, que rien ne modifie ensuite.
    Month { keep: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Copy {
    pub id: String,
    /// Dossier créé pour cette copie.
    pub folder: PathBuf,
    pub when: When,
    /// Dernière copie réussie.
    #[serde(default)]
    pub done: Option<String>,
    /// Raison du dernier échec, effacée par une réussite.
    #[serde(default)]
    pub error: Option<Error>,
}

/// Un coffre et son mode d'emploi, dans `folder`.
fn write_copy(
    b: &Backup,
    folder: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<u64, Error> {
    let to = folder.join(VAULT_FOLDER);
    let required = mirror::needed(&b.vault_path(), &to)?.saturating_add(floor(folder));
    if let Ok(free) = fs4::available_space(folder) {
        if required > free {
            return Err(Error::NotEnoughSpace { required, free });
        }
    }
    let done = mirror::mirror(&b.vault_path(), &to, cancel, on_progress)?;
    fs::write(folder.join("LISEZ-MOI.txt"), README)?;
    Ok(done.bytes)
}

/// Copie de ce coffre-ci, et non d'un autre.
fn is_copy_of(b: &Backup, folder: &Path) -> bool {
    let config = |vault: PathBuf| fs::read(vault.join("config")).ok();
    let mine = config(b.vault_path());
    mine.is_some() && mine == config(folder.join(VAULT_FOLDER))
}

/// Le dossier existe, ou au moins celui qui le contient. Plus haut, ce serait
/// l'emplacement vide d'un disque débranché.
fn check_plugged(folder: &Path) -> std::io::Result<()> {
    match folder.parent() {
        Some(up) if !folder.exists() => fs::metadata(up).map(drop),
        _ => fs::metadata(folder).map(drop),
    }
}

fn is_free(folder: &Path) -> bool {
    fs::read_dir(folder).map_or(true, |mut d| d.next().is_none())
}

/// Mois des copies complètes, du plus vieux au plus récent.
fn months(b: &Backup, folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| is_month(n) && is_copy_of(b, &folder.join(n)))
        .collect();
    all.sort();
    all
}

fn is_month(name: &str) -> bool {
    name.len() == 7
        && name.bytes().enumerate().all(|(i, c)| {
            if i == 4 {
                c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

impl Backups {
    /// Ajoute un endroit de copie, dans un sous-dossier de `parent`.
    pub fn add_copy(&self, id: &str, parent: &Path, when: When) -> Result<Copy, Error> {
        let b = self.get(id)?;
        if matches!(when, When::Month { keep } if keep == 0 || keep > MAX_MONTHS) {
            return Err(Error::InvalidSchedule);
        }
        let unwritable = |e: std::io::Error| Error::DestinationUnwritable {
            detail: e.to_string(),
        };
        let parent = disks::resolve(parent);
        check_plugged(&parent).map_err(unwritable)?;
        let name = folder_name(&b.name)?;
        let folder = match when {
            When::Backup => parent.join(name),
            When::Month { .. } => parent.join(format!("{name}, copies du mois")),
        };
        let used = b.folder == folder || b.copies.iter().any(|c| c.folder == folder);
        // Un endroit retiré puis remis reprend ses copies.
        let known = match when {
            When::Backup => is_copy_of(&b, &folder),
            When::Month { .. } => folder.join(MONTHS_FILE).is_file(),
        };
        if used || !(known || is_free(&folder)) {
            return Err(Error::DestinationInUse);
        }
        if !is_vault(&b.vault_path()) {
            return Err(Error::VaultMissing);
        }
        match when {
            When::Backup => {
                let vault = folder.join(VAULT_FOLDER);
                fs::create_dir_all(&vault).map_err(unwritable)?;
                fs::copy(b.vault_path().join("config"), vault.join("config"))
                    .map_err(unwritable)?;
            }
            When::Month { .. } => {
                fs::create_dir_all(&folder).map_err(unwritable)?;
                fs::write(folder.join(MONTHS_FILE), b"").map_err(unwritable)?;
            }
        }
        let copy = Copy {
            id: random_hex(8)?,
            folder,
            when,
            done: None,
            error: None,
        };
        let b = self.change(id, |b| {
            b.copies.push(copy.clone());
            b.clone()
        })?;
        self.note(Action::EditCopies, Some(&b));
        Ok(copy)
    }

    /// Retire un endroit de copie. Ce qui y est déjà reste.
    pub fn remove_copy(&self, id: &str, copy: &str) -> Result<(), Error> {
        let b = self.change(id, |b| {
            b.copies.retain(|c| c.id != copy);
            b.clone()
        })?;
        self.note(Action::EditCopies, Some(&b));
        Ok(())
    }

    /// Met les copies à jour. L'échec de l'une n'empêche pas les autres, et ne
    /// change pas le résultat de la sauvegarde.
    pub(crate) fn update_copies(&self, id: &str, cancel: &AtomicBool) -> Result<(), Error> {
        let b = self.get(id)?;
        let now = jiff::ZonedDateTime::now();
        let month = format!("{:04}-{:02}", now.year(), now.month());
        for c in &b.copies {
            let keep = match c.when {
                When::Backup => None,
                // Celle de ce mois est déjà faite, et n'est plus touchée.
                When::Month { .. } if is_copy_of(&b, &c.folder.join(&month)) => continue,
                When::Month { keep } => Some(keep),
            };
            let entry = Entry::new(Action::Copy, journal::now()).of(&b.id, &b.name);
            let result = self.noted(entry, |e| {
                e.place = Some(c.folder.clone());
                e.added = match keep {
                    None => {
                        if !is_copy_of(&b, &c.folder) {
                            return Err(Error::VaultMissing);
                        }
                        write_copy(&b, &c.folder, cancel, &mut |_, _| {})?
                    }
                    Some(keep) => copy_month(&b, &c.folder, &month, keep, cancel)?,
                };
                Ok(())
            });
            if result == Err(Error::Cancelled) {
                return Err(Error::Cancelled);
            }
            self.change(id, |b| {
                if let Some(c) = b.copies.iter_mut().find(|x| x.id == c.id) {
                    c.error = result.err();
                    if c.error.is_none() {
                        c.done = Some(journal::now());
                    }
                }
            })?;
        }
        Ok(())
    }

    /// Copie tout de suite une sauvegarde sur un disque branché.
    pub fn quick_copy(
        &self,
        id: &str,
        parent: &Path,
        verify: bool,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PathBuf, Error> {
        let b = self.get(id)?;
        if !is_vault(&b.vault_path()) {
            return Err(Error::VaultMissing);
        }
        let parent = disks::resolve(parent);
        let folder = parent.join(folder_name(&b.name)?);
        if folder == b.folder || !(is_free(&folder) || is_copy_of(&b, &folder)) {
            return Err(Error::DestinationInUse);
        }
        let _job = self.lock_job()?;
        let entry = Entry::new(Action::QuickCopy, journal::now()).of(&b.id, &b.name);
        self.noted(entry, |e| {
            e.place = Some(folder.clone());
            let unwritable = |e: std::io::Error| Error::DestinationUnwritable {
                detail: e.to_string(),
            };
            check_plugged(&parent).map_err(unwritable)?;
            fs::create_dir_all(&folder).map_err(unwritable)?;
            e.added = write_copy(&b, &folder, cancel, on_progress)?;
            if verify {
                mirror::verify(&folder.join(VAULT_FOLDER), cancel, on_progress)?;
            }
            Ok(folder.clone())
        })
    }
}

fn copy_month(
    b: &Backup,
    root: &Path,
    month: &str,
    keep: u32,
    cancel: &AtomicBool,
) -> Result<u64, Error> {
    if !root.join(MONTHS_FILE).is_file() {
        return Err(Error::VaultMissing);
    }
    // Un nom à part jusqu'à la fin : une copie coupée ne compte pas pour le mois.
    let part = root.join(format!("{month}{UNFINISHED}"));
    fs::create_dir_all(&part)?;
    let added = write_copy(b, &part, cancel, &mut |_, _| {})?;
    fs::rename(&part, root.join(month))?;
    let all = months(b, root);
    let extra = all.len().saturating_sub(keep as usize);
    for old in &all[..extra] {
        fs::remove_dir_all(root.join(old))?;
    }
    Ok(added)
}
