//! Les sauvegardes créées par l'utilisateur : réglages, lancement, historique.
//!
//! Le fichier de réglages ne contient aucun secret. La clé de cet ordinateur
//! va dans le trousseau du système, et le mot de passe n'est jamais gardé.

use crate::{
    disks,
    restic::{Error as ResticError, Problems, Progress, Restic},
    selection::{temporary_folders, valid_name_pattern, Selection},
    vault::{disk_error, Vault},
};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Mutex, MutexGuard, PoisonError},
};

pub const MIN_PASSWORD: usize = 10;
const HISTORY: usize = 30;
/// Sous-dossier qui contient le dépôt restic.
const VAULT_FOLDER: &str = "coffre";

/// Garde les clés des coffres. En pratique, le trousseau du système.
pub trait Secrets: Send + Sync {
    fn set(&self, id: &str, secret: &str) -> Result<(), String>;
    fn get(&self, id: &str) -> Option<String>;
    fn delete(&self, id: &str);
}

/// Erreur montrée à l'utilisateur, traduite par la fenêtre selon son code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Error {
    InvalidName,
    InvalidPattern {
        pattern: String,
    },
    NameTaken,
    PasswordTooShort,
    NothingSelected,
    /// Les fichiers choisis n'existent plus ou leur disque est débranché.
    SourcesMissing,
    DestinationInUse,
    DestinationUnwritable {
        detail: String,
    },
    NotEnoughSpace {
        required: u64,
        free: u64,
    },
    /// La clé de cet ordinateur manque : il faut le mot de passe.
    KeyMissing,
    WrongPassword,
    VaultMissing,
    DiskFull,
    Cancelled,
    NotFound,
    Other {
        detail: String,
    },
}

impl From<ResticError> for Error {
    fn from(e: ResticError) -> Self {
        match e {
            ResticError::WrongPassword => Error::WrongPassword,
            ResticError::RepositoryMissing => Error::VaultMissing,
            ResticError::DiskFull => Error::DiskFull,
            ResticError::Cancelled => Error::Cancelled,
            e => Error::Other {
                detail: e.to_string(),
            },
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        disk_error(e).into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    pub name: String,
    pub selection: Selection,
    /// Dossier choisi, qui contient le coffre et son mode d'emploi.
    pub folder: PathBuf,
    /// Dernières exécutions, la plus récente en premier.
    #[serde(default)]
    pub runs: Vec<Run>,
}

impl Backup {
    pub fn vault_path(&self) -> PathBuf {
        self.folder.join(VAULT_FOLDER)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub started: String,
    pub finished: String,
    pub outcome: Outcome,
    pub files: u64,
    pub bytes: u64,
    pub added: u64,
    pub problems: Problems,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    /// Une version existe, mais des fichiers y manquent.
    Incomplete,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewBackup {
    pub name: String,
    pub selection: Selection,
    /// Dossier où ranger la sauvegarde. Un sous-dossier à son nom y est créé.
    pub destination: PathBuf,
}

/// Ce qu'il faut savoir d'une destination avant de la choisir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Destination {
    pub folder: PathBuf,
    pub free: Option<u64>,
    pub total: Option<u64>,
    /// Une panne de ce disque emporterait les originaux et la sauvegarde.
    pub same_disk: bool,
    pub in_use: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    version: u32,
    backups: Vec<Backup>,
}

pub struct Backups {
    dir: PathBuf,
    home: Option<PathBuf>,
    restic: Restic,
    secrets: Box<dyn Secrets>,
    settings: Mutex<()>,
}

impl Backups {
    /// `dir` appartient à l'utilisateur connecté.
    pub fn new(
        dir: PathBuf,
        home: Option<PathBuf>,
        restic: Restic,
        secrets: Box<dyn Secrets>,
    ) -> Self {
        Self {
            dir,
            home,
            restic,
            secrets,
            settings: Mutex::new(()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self) -> Result<Settings, Error> {
        match fs::read(self.dir.join("sauvegardes.json")) {
            // Un fichier illisible n'est jamais remplacé par une liste vide.
            Ok(b) => serde_json::from_slice(&b).map_err(|e| Error::Other {
                detail: e.to_string(),
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings {
                version: 1,
                backups: Vec::new(),
            }),
            Err(e) => Err(e.into()),
        }
    }

    fn write(&self, s: &Settings) -> Result<(), Error> {
        fs::create_dir_all(&self.dir)?;
        let mut f = tempfile::NamedTempFile::new_in(&self.dir)?;
        let json = serde_json::to_vec_pretty(s).map_err(io::Error::from)?;
        f.write_all(&json)?;
        f.as_file().sync_all()?;
        f.persist(self.dir.join("sauvegardes.json"))
            .map_err(|e| e.error)?;
        Ok(())
    }

    fn change<T>(&self, id: &str, f: impl FnOnce(&mut Backup) -> T) -> Result<T, Error> {
        let _guard = self.lock();
        let mut s = self.read()?;
        let b = s
            .backups
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or(Error::NotFound)?;
        let out = f(b);
        self.write(&s)?;
        Ok(out)
    }

    pub fn list(&self) -> Result<Vec<Backup>, Error> {
        let _guard = self.lock();
        Ok(self.read()?.backups)
    }

    pub fn get(&self, id: &str) -> Result<Backup, Error> {
        self.list()?
            .into_iter()
            .find(|b| b.id == id)
            .ok_or(Error::NotFound)
    }

    fn vault(&self, path: PathBuf, secret: String, local: bool) -> Vault {
        Vault::new(
            self.restic.clone(),
            path,
            secret,
            self.dir.join("travail"),
            local,
        )
    }

    /// Sélection réelle : sans les dossiers temporaires, et jamais le coffre.
    fn effective(&self, selection: &Selection, folder: Option<&Path>) -> Selection {
        let mut s = selection.clone();
        if s.skip_temporary {
            for p in self.home.iter().flat_map(|h| temporary_folders(h)) {
                s.exclude_by_default(p);
            }
        }
        if let Some(f) = folder {
            // Une règle placée sous le coffre ne doit pas le rouvrir.
            s.rules.retain(|p, _| !p.starts_with(f));
            s.rules.insert(f.to_owned(), false);
        }
        s
    }

    pub fn measure(
        &self,
        selection: &Selection,
        cancel: &AtomicBool,
    ) -> Option<crate::selection::Size> {
        self.effective(selection, None).measure(None, cancel)
    }

    pub fn destination(&self, new: &NewBackup) -> Result<Destination, Error> {
        let folder = disks::resolve(&new.destination).join(folder_name(&new.name)?);
        let disks = disks::list();
        let disk = disks::containing(&disks, &folder);
        let same_disk = disk.is_some_and(|d| {
            new.selection
                .sources()
                .iter()
                .any(|s| disks::containing(&disks, s).is_some_and(|o| o.mount == d.mount))
        });
        Ok(Destination {
            free: disk.map(|d| d.free),
            total: disk.map(|d| d.total),
            same_disk,
            in_use: !is_empty_or_absent(&folder),
            folder,
        })
    }

    /// Crée le coffre, avec trois clés : le mot de passe, la clé de récupération
    /// et une clé propre à cet ordinateur.
    pub fn create(
        &self,
        new: NewBackup,
        password: &str,
        recovery_key: &str,
    ) -> Result<Backup, Error> {
        let name = new.name.trim().to_owned();
        check_selection(&new.selection)?;
        if password.chars().count() < MIN_PASSWORD || password.contains('\0') {
            return Err(Error::PasswordTooShort);
        }
        if self.list()?.iter().any(|b| same_name(&b.name, &name)) {
            return Err(Error::NameTaken);
        }
        let place = self.destination(&new)?;
        if place.in_use {
            return Err(Error::DestinationInUse);
        }
        let backup = Backup {
            id: random_hex(16)?,
            name,
            selection: new.selection,
            folder: place.folder,
            runs: Vec::new(),
        };
        let unwritable = |e: io::Error| Error::DestinationUnwritable {
            detail: e.to_string(),
        };
        fs::create_dir_all(&backup.folder).map_err(unwritable)?;
        let made = self
            .fill_vault(&backup, password, recovery_key)
            .and_then(|()| {
                let _guard = self.lock();
                let mut s = self.read()?;
                s.backups.push(backup.clone());
                self.write(&s)
            });
        if let Err(e) = made {
            // Ce dossier était vide : tout son contenu vient d'être créé ici.
            let _ = fs::remove_dir_all(&backup.folder);
            self.secrets.delete(&backup.id);
            return Err(e);
        }
        Ok(backup)
    }

    fn fill_vault(&self, b: &Backup, password: &str, recovery_key: &str) -> Result<(), Error> {
        let vault = self.vault(b.vault_path(), password.to_owned(), true);
        vault.init()?;
        vault.add_key(recovery_key, "recuperation")?;
        fs::write(b.folder.join("LISEZ-MOI.txt"), README)?;
        self.remember(b, &vault)
    }

    /// Donne au coffre une clé gardée par le trousseau. Sans trousseau, le mot
    /// de passe sera demandé à chaque lancement.
    fn remember(&self, b: &Backup, vault: &Vault) -> Result<(), Error> {
        let key = random_hex(32)?;
        if self.secrets.set(&b.id, &key).is_ok() {
            if let Err(e) = vault.add_key(&key, "ordinateur") {
                self.secrets.delete(&b.id);
                return Err(e.into());
            }
        }
        Ok(())
    }

    /// Change les fichiers choisis. Les versions existantes restent intactes.
    pub fn update_selection(&self, id: &str, selection: Selection) -> Result<(), Error> {
        check_selection(&selection)?;
        self.change(id, |b| b.selection = selection)
    }

    /// Retire la sauvegarde de la liste. Le coffre reste sur son disque.
    pub fn forget(&self, id: &str, password: &str) -> Result<(), Error> {
        match self.unlock(id, password) {
            // Un coffre perdu ne peut plus vérifier de mot de passe.
            Ok(_) | Err(Error::VaultMissing) => {}
            Err(e) => return Err(e),
        }
        let _guard = self.lock();
        let mut s = self.read()?;
        s.backups.retain(|b| b.id != id);
        self.write(&s)?;
        self.secrets.delete(id);
        Ok(())
    }

    /// Coffre ouvert par cet ordinateur, pour parcourir les versions.
    pub fn known_vault(&self, id: &str) -> Result<Vault, Error> {
        let b = self.get(id)?;
        let secret = self.secrets.get(id).ok_or(Error::KeyMissing)?;
        Ok(self.vault(b.vault_path(), secret, true))
    }

    /// Coffre ouvert avec le mot de passe ou la clé de récupération.
    pub fn unlock(&self, id: &str, typed: &str) -> Result<Vault, Error> {
        let b = self.get(id)?;
        self.open(b.vault_path(), typed, true)
    }

    /// Ouvre un coffre qui n'est pas dans la liste, par exemple celui d'un
    /// ordinateur perdu.
    pub fn open_folder(&self, folder: &Path, typed: &str) -> Result<Vault, Error> {
        let inner = folder.join(VAULT_FOLDER);
        let path = if is_vault(&inner) {
            inner
        } else {
            folder.to_owned()
        };
        self.open(path, typed, false)
    }

    fn open(&self, path: PathBuf, typed: &str, local: bool) -> Result<Vault, Error> {
        if !is_vault(&path) {
            return Err(Error::VaultMissing);
        }
        if typed.is_empty() || typed.contains('\0') {
            return Err(Error::WrongPassword);
        }
        Ok(self.vault(path, String::new(), local).unlock(typed)?)
    }

    /// Lance une sauvegarde et note son résultat, réussi ou non.
    pub fn run(
        &self,
        id: &str,
        password: Option<&str>,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Run, Error> {
        let b = self.get(id)?;
        let started = jiff::Timestamp::now();
        let result = self.run_now(&b, password, cancel, on_progress);
        // Rien n'a commencé : la fenêtre demande le mot de passe.
        if let Err(e @ (Error::KeyMissing | Error::WrongPassword)) = result {
            return Err(e);
        }
        let mut run = Run {
            started: started.to_string(),
            finished: jiff::Timestamp::now().to_string(),
            outcome: Outcome::Failed,
            files: 0,
            bytes: 0,
            added: 0,
            problems: Problems::default(),
        };
        match &result {
            Ok(r) => {
                run.outcome = if r.problems.count == 0 {
                    Outcome::Success
                } else {
                    Outcome::Incomplete
                };
                (run.files, run.bytes, run.added) = (r.files, r.bytes, r.added);
                run.problems = r.problems.clone();
            }
            Err(Error::Cancelled) => run.outcome = Outcome::Cancelled,
            Err(_) => {}
        }
        self.change(id, |b| {
            b.runs.insert(0, run.clone());
            b.runs.truncate(HISTORY);
        })?;
        result.map(|_| run)
    }

    fn run_now(
        &self,
        b: &Backup,
        password: Option<&str>,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<crate::restic::BackupReport, Error> {
        if !is_vault(&b.vault_path()) {
            return Err(Error::VaultMissing);
        }
        let vault = match password {
            Some(p) => {
                let v = self.unlock(&b.id, p)?;
                if self.secrets.get(&b.id).is_none() {
                    self.remember(b, &v)?;
                }
                v
            }
            None => self.known_vault(&b.id)?,
        };
        let selection = self.effective(&b.selection, Some(&b.folder));
        let mut plan = selection.plan().map_err(|p| Error::Other {
            detail: p.display().to_string(),
        })?;
        let mut missing = Problems::default();
        plan.sources.retain(|s| {
            let there = fs::symlink_metadata(s).is_ok();
            if !there {
                missing.add(s.display().to_string());
            }
            there
        });
        if plan.sources.is_empty() {
            return Err(Error::SourcesMissing);
        }
        self.check_space(b, &selection, cancel)?;
        let mut report = vault.backup(&plan, cancel, on_progress)?;
        report.problems.merge(missing);
        Ok(report)
    }

    fn check_space(
        &self,
        b: &Backup,
        selection: &Selection,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let disks = disks::list();
        let Some(free) = disks::containing(&disks, &b.folder).map(|d| d.free) else {
            return Ok(());
        };
        let last = b
            .runs
            .iter()
            .find(|r| matches!(r.outcome, Outcome::Success | Outcome::Incomplete))
            .and_then(|r| r.started.parse::<jiff::Timestamp>().ok());
        let size = selection
            .measure(
                last.and_then(|t| std::time::SystemTime::try_from(t).ok()),
                cancel,
            )
            .ok_or(Error::Cancelled)?;
        let required = if last.is_some() {
            size.newer_bytes
        } else {
            // Une première copie interrompue reprend ce qui est déjà rangé.
            size.bytes
                .saturating_sub(folder_size(&b.vault_path(), cancel))
        };
        if required > free {
            return Err(Error::NotEnoughSpace { required, free });
        }
        Ok(())
    }
}

fn folder_size(path: &Path, cancel: &AtomicBool) -> u64 {
    Selection {
        rules: [(path.to_owned(), true)].into(),
        ..Selection::default()
    }
    .measure(None, cancel)
    .map_or(0, |s| s.bytes)
}

fn check_selection(s: &Selection) -> Result<(), Error> {
    if let Some(p) = s.skip_names.iter().find(|p| !valid_name_pattern(p)) {
        return Err(Error::InvalidPattern { pattern: p.clone() });
    }
    let plan = s.plan().map_err(|p| Error::Other {
        detail: p.display().to_string(),
    })?;
    if plan.sources.is_empty() || plan.sources.iter().any(|p| !p.is_absolute()) {
        return Err(Error::NothingSelected);
    }
    Ok(())
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn is_vault(path: &Path) -> bool {
    path.join("config").is_file() && path.join("keys").is_dir()
}

fn is_empty_or_absent(path: &Path) -> bool {
    match fs::read_dir(path) {
        Ok(mut d) => d.next().is_none(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

/// Nom de dossier accepté par tous les systèmes, pour qu'un disque passe de
/// l'un à l'autre.
fn folder_name(name: &str) -> Result<String, Error> {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .take(80)
        .collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let stem = clean.split('.').next().unwrap_or("").to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if clean.is_empty() {
        return Err(Error::InvalidName);
    }
    Ok(if reserved {
        format!("{clean}_")
    } else {
        clean.to_owned()
    })
}

fn random_hex(bytes: usize) -> Result<String, Error> {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).map_err(|e| Error::Other {
        detail: e.to_string(),
    })?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

const README: &str = "\
BackupMe
========

FR
Ce dossier contient une sauvegarde chiffrée. Ne modifiez rien dans « coffre ».
Pour récupérer vos fichiers, même sur un autre ordinateur : ouvrez BackupMe,
choisissez Restaurer, puis « Ouvrir une autre sauvegarde », et indiquez ce
dossier. Il faut le mot de passe ou la clé de récupération.
Sans BackupMe, le programme libre restic ouvre aussi « coffre » :
    restic -r coffre restore latest --target restauration
La clé de récupération se tape alors en majuscules, avec ses tirets.

EN
This folder holds an encrypted backup. Do not change anything in \"coffre\".
To get your files back, even on another computer: open BackupMe, choose
Restore, then \"Open another backup\", and select this folder. You need the
password or the recovery key.
Without BackupMe, the free program restic also opens \"coffre\":
    restic -r coffre restore latest --target restored
Type the recovery key in capital letters, with its dashes.
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_work_everywhere() {
        assert_eq!(folder_name(" Été: 2026/01 ").unwrap(), "Été- 2026-01");
        assert_eq!(folder_name("con").unwrap(), "con_");
        assert_eq!(folder_name("Comptes.").unwrap(), "Comptes");
        assert_eq!(folder_name(".."), Err(Error::InvalidName));
        assert_eq!(folder_name("  "), Err(Error::InvalidName));
    }
}
