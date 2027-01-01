//! Copies d'une sauvegarde ailleurs : après chaque sauvegarde, une fois par
//! mois à part des autres, ou tout de suite sur un disque branché.

use crate::{
    backups::{
        folder_name, is_vault, margin, random_hex, unwritable, Backup, Backups, Error, Format,
        PLAIN_README, README, VAULT_FOLDER,
    },
    disks,
    journal::{self, Action, Entry},
    mirror, plain,
    server::Server,
    spot::{check_plugged, Spot},
};
use serde::{Deserialize, Serialize};
use std::{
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
    /// Serveur où se trouve ce dossier, sinon un disque.
    #[serde(default)]
    pub server: Option<Server>,
    pub when: When,
    /// Dernière copie réussie.
    #[serde(default)]
    pub done: Option<String>,
    /// Raison du dernier échec, effacée par une réussite.
    #[serde(default)]
    pub error: Option<Error>,
}

/// Une sauvegarde et son mode d'emploi, dans `folder`.
fn write_copy(
    app: &Backups,
    from: &Spot,
    folder: &Spot,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<u64, Error> {
    let enough = |needed: u64| match folder.room() {
        Some(r) if needed.saturating_add(margin(r.total)) > r.free => Err(Error::NotEnoughSpace {
            required: needed.saturating_add(margin(r.total)),
            free: r.free,
        }),
        _ => Ok(()),
    };
    if from.join(plain::MARK).exists()? {
        let prefs = app.preferences()?;
        let mut main = app.plain(from.clone());
        (main.speed, main.limit) = (prefs.speed, prefs.limit);
        folder.create_folder()?;
        let to = app.plain(folder.clone());
        let bytes = main.mirror(&to, &enough, cancel, on_progress)?;
        folder
            .join("LISEZ-MOI.txt")
            .write(PLAIN_README.as_bytes())?;
        return Ok(bytes);
    }
    let to = folder.join(VAULT_FOLDER);
    to.create_folder()?;
    let vault = from.join(VAULT_FOLDER);
    let done = mirror::mirror(&vault, &to, &enough, cancel, on_progress)?;
    folder.join("LISEZ-MOI.txt").write(README.as_bytes())?;
    Ok(done.bytes)
}

/// Fichier qui distingue une sauvegarde de toutes les autres.
fn proof(b: Format) -> String {
    match b {
        Format::Vault => format!("{VAULT_FOLDER}/config"),
        Format::Plain => plain::MARK.to_owned(),
    }
}

/// `folder` contient une copie de `main`, et non d'une autre sauvegarde.
fn is_copy_of(main: &Spot, folder: &Spot) -> Result<bool, Error> {
    for f in [Format::Vault, Format::Plain] {
        if let Some(mine) = main.join(&proof(f)).read()? {
            return Ok(folder.join(&proof(f)).read()? == Some(mine));
        }
    }
    Ok(false)
}

fn is_free(folder: &Spot) -> Result<bool, Error> {
    Ok(folder.children()?.is_empty())
}

/// Mois des copies complètes, du plus vieux au plus récent.
fn months(main: &Spot, folder: &Spot) -> Result<Vec<String>, Error> {
    let mut all = Vec::new();
    for c in folder.children()? {
        if is_month(&c.name) && is_copy_of(main, &folder.join(&c.name))? {
            all.push(c.name);
        }
    }
    all.sort();
    Ok(all)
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
    pub fn add_copy(
        &self,
        id: &str,
        parent: &Path,
        server: Option<Server>,
        server_password: &str,
        when: When,
    ) -> Result<Copy, Error> {
        let b = self.get(id)?;
        if matches!(when, When::Month { keep } if keep == 0 || keep > MAX_MONTHS) {
            return Err(Error::InvalidSchedule);
        }
        if let Some(s) = &server {
            self.introduce(id, s, server_password)?;
        }
        let added = self.add_copy_to(&b, parent, &server, when);
        if added.is_err() {
            self.leave(&b, &server);
        }
        added
    }

    /// Le serveur oublie cet ordinateur, sauf si `b` l'utilise encore.
    fn leave(&self, b: &Backup, server: &Option<Server>) {
        let mut used = b.copies.iter().map(|c| &c.server).chain([&b.server]);
        let account =
            |s: &Option<Server>| s.as_ref().map(|s| (s.host.clone(), s.port, s.user.clone()));
        if !used.any(|s| account(s) == account(server)) {
            self.part_from(&b.id, server);
        }
    }

    fn add_copy_to(
        &self,
        b: &Backup,
        parent: &Path,
        server: &Option<Server>,
        when: When,
    ) -> Result<Copy, Error> {
        let id = &b.id;
        let parent = match self.spot(id, server, parent)? {
            Spot::Disk(p) => {
                let p = disks::resolve(&p);
                check_plugged(&p).map_err(|e| Error::DestinationUnwritable {
                    detail: e.to_string(),
                })?;
                Spot::Disk(p)
            }
            Spot::Server(link, p) => {
                let p = link.resolve(&p)?;
                Spot::Server(link, p)
            }
        };
        let name = folder_name(&b.name)?;
        let spot = parent.join(&match when {
            When::Backup => name,
            When::Month { .. } => format!("{name}, archives"),
        });
        let main = self.place(b)?;
        let folder = spot.path();
        let same = |s: &Option<Server>, f: &Path| s == server && f == folder;
        let used =
            same(&b.server, &b.folder) || b.copies.iter().any(|c| same(&c.server, &c.folder));
        // Un endroit retiré puis remis reprend ses copies.
        let known = match when {
            When::Backup => is_copy_of(&main, &spot)?,
            When::Month { .. } => spot.join(MONTHS_FILE).exists()?,
        };
        if used || !(known || is_free(&spot)?) {
            return Err(Error::DestinationInUse);
        }
        if !is_vault(&main)? {
            return Err(Error::VaultMissing);
        }
        let prepare = || match when {
            When::Backup => {
                let proof = proof(b.format);
                let content = main.join(&proof).read()?.ok_or(Error::VaultMissing)?;
                let folder = proof.rsplit_once('/').map_or("", |(up, _)| up);
                spot.join(folder).create_folder()?;
                spot.join(&proof).write(&content)
            }
            When::Month { .. } => {
                spot.create_folder()?;
                spot.join(MONTHS_FILE).write(b"")
            }
        };
        prepare().map_err(unwritable)?;
        let copy = Copy {
            id: random_hex(8)?,
            folder,
            server: server.clone(),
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
        let (gone, b) = self.change(id, |b| {
            let at = b.copies.iter().position(|c| c.id == copy);
            (at.map(|i| b.copies.remove(i)), b.clone())
        })?;
        if let Some(c) = gone.filter(|c| c.server.is_some()) {
            self.leave(&b, &c.server);
        }
        self.note(Action::EditCopies, Some(&b));
        Ok(())
    }

    /// Met les copies à jour. L'échec de l'une n'empêche pas les autres, et ne
    /// change pas le résultat de la sauvegarde.
    pub(crate) fn update_copies(&self, id: &str, cancel: &AtomicBool) -> Result<(), Error> {
        let b = self.get(id)?;
        if b.copies.is_empty() {
            return Ok(());
        }
        let now = jiff::ZonedDateTime::now();
        let month = format!("{:04}-{:02}", now.year(), now.month());
        let main = match self.place(&b) {
            Ok(m) => m,
            // La sauvegarde est faite : seules les copies attendent.
            Err(e) => {
                return self.change(id, |b| {
                    for c in &mut b.copies {
                        c.error = Some(e.clone());
                    }
                })
            }
        };
        for c in &b.copies {
            let spot = self.spot(id, &c.server, &c.folder);
            let keep = match c.when {
                When::Backup => None,
                When::Month { keep } => {
                    // Après un changement suspect, rien d'ancien ne s'efface.
                    let keep = if b.suspect.is_some() { u32::MAX } else { keep };
                    // Celle de ce mois est déjà faite, et n'est plus touchée.
                    if let Ok(s) = &spot {
                        if is_copy_of(&main, &s.join(&month)) == Ok(true) {
                            continue;
                        }
                    }
                    Some(keep)
                }
            };
            let entry = Entry::new(Action::Copy, journal::now()).of(&b.id, &b.name);
            let result = self.noted(entry, |e| {
                e.place = Some(c.folder.clone());
                let spot = spot?;
                e.added = match keep {
                    None => {
                        if !is_copy_of(&main, &spot)? {
                            return Err(Error::VaultMissing);
                        }
                        write_copy(self, &main, &spot, cancel, &mut |_, _| {})?
                    }
                    Some(keep) => copy_month(self, &main, &spot, &month, keep, cancel)?,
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
        let main = self.place(&b)?;
        if !is_vault(&main)? {
            return Err(Error::VaultMissing);
        }
        let parent = disks::resolve(parent);
        let spot = Spot::Disk(parent.join(folder_name(&b.name)?));
        let folder = spot.path();
        let itself = b.server.is_none() && folder == b.folder;
        if itself || !(is_free(&spot)? || is_copy_of(&main, &spot)?) {
            return Err(Error::DestinationInUse);
        }
        let _job = self.lock_job()?;
        let entry = Entry::new(Action::QuickCopy, journal::now()).of(&b.id, &b.name);
        self.noted(entry, |e| {
            e.place = Some(folder.clone());
            check_plugged(&parent).map_err(|e| Error::DestinationUnwritable {
                detail: e.to_string(),
            })?;
            e.added = write_copy(self, &main, &spot, cancel, on_progress)?;
            if verify && b.format == Format::Plain {
                self.plain(spot.clone()).check(cancel, on_progress)?;
            } else if verify {
                mirror::verify(&spot.join(VAULT_FOLDER), cancel, on_progress)?;
            }
            Ok(folder.clone())
        })
    }
}

fn copy_month(
    app: &Backups,
    main: &Spot,
    root: &Spot,
    month: &str,
    keep: u32,
    cancel: &AtomicBool,
) -> Result<u64, Error> {
    if !root.join(MONTHS_FILE).exists()? {
        return Err(Error::VaultMissing);
    }
    // Un nom à part jusqu'à la fin : une copie coupée ne compte pas pour le mois.
    let part = root.join(&format!("{month}{UNFINISHED}"));
    let added = write_copy(app, main, &part, cancel, &mut |_, _| {})?;
    part.rename(&root.join(month))?;
    let all = months(main, root)?;
    let extra = all.len().saturating_sub(keep as usize);
    for old in &all[..extra] {
        root.join(old).remove_folder()?;
    }
    Ok(added)
}
