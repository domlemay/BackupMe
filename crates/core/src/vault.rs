//! Un coffre chiffré ouvert : parcourir ses versions et restaurer.

use crate::{
    backups,
    plain::Plain,
    restic::{Error, Problems, Progress, Repository, Restic, Snapshot, Speed},
    selection::Plan,
    settings::Keep,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// Sans 0, 1, I ni O, trop faciles à confondre sur papier.
const KEY_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const KEY_LENGTH: usize = 24;

/// Clé de récupération : 24 caractères, soit 120 bits de hasard.
pub fn new_recovery_key() -> io::Result<String> {
    let mut random = [0u8; KEY_LENGTH];
    getrandom::fill(&mut random).map_err(|e| io::Error::other(e.to_string()))?;
    let text: String = random
        .iter()
        .map(|b| KEY_ALPHABET[usize::from(b % 32)] as char)
        .collect();
    Ok(group(&text))
}

/// Remet en forme une clé tapée à la main. `None` si ce n'en est pas une.
pub fn normalize_recovery_key(typed: &str) -> Option<String> {
    let text: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '–' | '—'))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let valid = text.len() == KEY_LENGTH && text.bytes().all(|b| KEY_ALPHABET.contains(&b));
    valid.then(|| group(&text))
}

fn group(text: &str) -> String {
    text.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c))
        .collect::<Vec<_>>()
        .join("-")
}

#[derive(Clone)]
pub struct Vault {
    restic: Restic,
    pub path: PathBuf,
    secret: String,
    work: PathBuf,
    /// Copies lisibles, plutôt qu'un dépôt restic.
    plain: Option<Plain>,
    /// Vrai si les fichiers viennent de cet ordinateur.
    pub local: bool,
}

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault").field("path", &self.path).finish()
    }
}

/// Un élément d'une version, comparé au fichier actuel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    pub state: ItemState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemState {
    Same,
    Changed,
    Missing,
    /// Dossier, ou version d'un autre ordinateur.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", content = "folder", rename_all = "snake_case")]
pub enum Place {
    /// À côté de l'original, sans rien remplacer.
    Beside,
    Folder(PathBuf),
    Replace,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Restored {
    pub paths: Vec<PathBuf>,
    pub problems: Problems,
}

impl Vault {
    pub fn new(restic: Restic, path: PathBuf, secret: String, work: PathBuf, local: bool) -> Self {
        Self {
            restic,
            path,
            secret,
            work,
            plain: None,
            local,
        }
    }

    pub(crate) fn of_plain(plain: Plain, mut vault: Self) -> Self {
        vault.plain = Some(plain);
        vault
    }

    /// Copies lisibles : rien n'est chiffré, et aucun mot de passe n'existe.
    pub fn plain(&self) -> Option<&Plain> {
        self.plain.as_ref()
    }

    /// Ouvre le coffre avec le mot de passe ou la clé de récupération.
    pub fn unlock(mut self, typed: &str) -> Result<Self, Error> {
        if self.plain.is_some() {
            return Ok(self);
        }
        self.secret = typed.to_owned();
        let first = self.with(|r| r.open());
        if let (Err(Error::WrongPassword), Some(key)) = (&first, normalize_recovery_key(typed)) {
            self.secret = key;
            self.with(|r| r.open())?;
        } else {
            first?;
        }
        Ok(self)
    }

    pub(crate) fn tune(&mut self, speed: Speed, limit: u32, open_files: bool) {
        self.restic.speed = speed;
        self.restic.limit = limit;
        self.restic.open_files = open_files;
        if let Some(p) = &mut self.plain {
            (p.speed, p.limit) = (speed, limit);
        }
    }

    pub(crate) fn with<T>(&self, f: impl FnOnce(&Repository) -> T) -> T {
        let cache = self.work.join("cache");
        f(&self.restic.repository(&self.path, &self.secret, &cache))
    }

    pub(crate) fn init(&self) -> Result<(), Error> {
        self.with(|r| r.init())
    }

    pub(crate) fn add_key(&self, key: &str, user: &str) -> Result<(), Error> {
        self.with(|r| r.add_key(key, user, &self.work))
    }

    pub(crate) fn backup(
        &self,
        plan: &Plan,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<crate::restic::BackupReport, Error> {
        self.with(|r| {
            r.unlock()?;
            r.backup_plan(plan, &self.work, cancel, on_progress)
        })
    }

    pub fn check_part(&self, part: u32, of: u32, cancel: &AtomicBool) -> Result<(), Error> {
        if let Some(p) = &self.plain {
            return p.check_part(part, of, cancel).map_err(Error::from);
        }
        self.with(|r| r.check_part(part, of, cancel))
    }

    pub(crate) fn forget(&self, host: &str, keep: Keep, cancel: &AtomicBool) -> Result<(), Error> {
        if let Some(p) = &self.plain {
            return p.clean(keep, cancel).map_err(Error::from);
        }
        let keep: &[&str] = match keep {
            Keep::All => return Ok(()),
            Keep::History => &[
                "--keep-within",
                "1d",
                "--keep-daily",
                "7",
                "--keep-weekly",
                "4",
                "--keep-monthly",
                "12",
            ],
            Keep::Last => &["--keep-last", "1"],
        };
        self.with(|r| r.forget(host, keep, cancel))
    }

    /// Efface une version pour de bon, et la place qu'elle seule occupait.
    pub fn forget_one(&self, id: &str, cancel: &AtomicBool) -> Result<(), Error> {
        if let Some(p) = &self.plain {
            return p.remove(&[id.to_owned()], cancel).map_err(Error::from);
        }
        self.with(|r| r.forget_one(id, cancel))
    }

    /// Nom du dossier qui contient le coffre : celui de la sauvegarde.
    pub fn name(&self) -> String {
        let named = match self.path.file_name() {
            Some(n) if n == crate::backups::VAULT_FOLDER => self.path.parent(),
            _ => Some(self.path.as_path()),
        };
        named
            .and_then(Path::file_name)
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    /// Relit toutes les données du coffre.
    pub fn check(&self) -> Result<(), Error> {
        if let Some(p) = &self.plain {
            return p
                .check(&AtomicBool::new(false), &mut |_, _| {})
                .map_err(Error::from);
        }
        self.with(|r| r.check())
    }

    /// Versions, de la plus récente à la plus ancienne.
    pub fn versions(&self) -> Result<Vec<Snapshot>, Error> {
        let mut v = match &self.plain {
            Some(p) => p.versions()?,
            None => self.with(|r| r.snapshots())?,
        };
        v.sort_by_key(|s| std::cmp::Reverse(s.time.parse::<jiff::Timestamp>().ok()));
        Ok(v)
    }

    /// Contenu d'un dossier, ou les éléments sauvegardés si `folder` est vide.
    pub fn browse(&self, version: &Snapshot, folder: &str) -> Result<Vec<Item>, Error> {
        let mut entries = Vec::new();
        if let Some(p) = &self.plain {
            entries = p.browse(&version.id, folder)?;
        } else if folder.is_empty() {
            for (parent, names) in by_parent(&stored_paths(version)) {
                let list = self.with(|r| r.list(&version.id, &parent))?;
                entries.extend(
                    list.into_iter()
                        .filter(|e| names.is_empty() || names.contains(&e.name)),
                );
            }
        } else {
            entries = self.with(|r| r.list(&version.id, folder))?;
        }
        let mut items: Vec<Item> = entries
            .into_iter()
            .map(|e| Item {
                folder: e.kind == "dir",
                state: self.state(&e),
                name: e.name,
                path: e.path,
                size: e.size,
            })
            .collect();
        items.sort_by_key(|i| (!i.folder, i.name.to_lowercase()));
        Ok(items)
    }

    pub(crate) fn state(&self, e: &crate::restic::Entry) -> ItemState {
        let Some(original) = original_path(&e.path).filter(|_| self.local) else {
            return ItemState::Unknown;
        };
        let Ok(now) = fs::symlink_metadata(original) else {
            return ItemState::Missing;
        };
        if e.kind != "file" {
            return ItemState::Unknown;
        }
        let saved = e.mtime.parse::<jiff::Timestamp>().map(|t| t.as_second());
        let current = now
            .modified()
            .ok()
            .and_then(|t| jiff::Timestamp::try_from(t).ok())
            .map(|t| t.as_second());
        if now.len() == e.size && saved.ok() == current {
            ItemState::Same
        } else {
            ItemState::Changed
        }
    }

    /// Restaure `items`, ou toute la version si la liste est vide.
    /// `label` s'ajoute au nom d'un élément dont l'original existe encore.
    pub fn restore(
        &self,
        version: &Snapshot,
        items: &[String],
        place: &Place,
        label: &str,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Restored, Error> {
        let groups = if items.is_empty() {
            let paths = match &self.plain {
                Some(_) => version
                    .paths
                    .iter()
                    .filter_map(|p| crate::plain::stored(Path::new(p)))
                    .collect(),
                None => stored_paths(version),
            };
            by_parent(&paths)
        } else {
            by_parent(items)
        };
        let mut done = Restored::default();
        for (parent, names) in groups {
            let target = match place {
                Place::Folder(f) => f.clone(),
                _ => original_path(&parent)
                    .filter(|_| self.local)
                    .ok_or_else(|| failed("l'emplacement d'origine n'existe pas ici"))?,
            };
            fs::create_dir_all(&target).map_err(disk_error)?;
            let mut run = |to: &Path| {
                if let Some(p) = &self.plain {
                    let done = p.fetch(&version.id, &parent, &names, to, cancel, on_progress);
                    return done.map_err(Error::from);
                }
                self.with(|r| {
                    r.restore_items(
                        &version.id,
                        &parent,
                        &names,
                        to,
                        &self.work,
                        cancel,
                        on_progress,
                    )
                })
            };
            // Remplacer sur place détruirait l'original si la sauvegarde est
            // abîmée. C'est le dernier choix, faute de place pour une copie.
            let size = version.summary.total_bytes_processed;
            let direct = fs4::available_space(&target).is_ok_and(|free| {
                let total = fs4::total_space(&target).unwrap_or(0);
                free < size.saturating_add(backups::margin(total))
            });
            if *place == Place::Replace && direct {
                done.problems.merge(run(&target)?);
                done.paths.extend(names.iter().map(|n| target.join(n)));
                continue;
            }
            // Un dossier d'attente sur le même disque : rien d'incomplet
            // n'apparaît sous le vrai nom, et rien n'est jamais remplacé.
            let waiting = tempfile::Builder::new()
                .prefix(".backupme-")
                .tempdir_in(&target)
                .map_err(disk_error)?;
            let problems = run(waiting.path())?;
            let whole = problems.count == 0;
            done.problems.merge(problems);
            if *place == Place::Replace && whole {
                for entry in fs::read_dir(waiting.path()).map_err(disk_error)? {
                    let entry = entry.map_err(disk_error)?;
                    let to = target.join(entry.file_name());
                    put_over(&entry.path(), &to, &mut done.problems);
                    done.paths.push(to);
                }
                continue;
            }
            for entry in fs::read_dir(waiting.path()).map_err(disk_error)? {
                let entry = entry.map_err(disk_error)?;
                let to = free_name(&target, &entry.file_name().to_string_lossy(), label);
                fs::rename(entry.path(), &to).map_err(disk_error)?;
                done.paths.push(to);
            }
        }
        Ok(done)
    }
}

impl From<backups::Error> for Error {
    fn from(e: backups::Error) -> Self {
        use crate::server::Error as S;
        use backups::Error as B;
        match e {
            B::DiskFull => Error::DiskFull,
            B::Cancelled => Error::Cancelled,
            B::VaultMissing => Error::RepositoryMissing,
            B::Busy => Error::Locked,
            B::ServerUnreachable { detail } => Error::Server(S::Unreachable(detail)),
            B::ServerChanged { found } => Error::Server(S::Changed { found }),
            B::ServerRefused => Error::Server(S::Refused),
            B::Other { detail } | B::DestinationUnwritable { detail } => failed(&detail),
            e => failed(&format!("{e:?}")),
        }
    }
}

fn failed(message: &str) -> Error {
    Error::Failed {
        code: None,
        message: message.into(),
    }
}

pub(crate) fn disk_error(e: io::Error) -> Error {
    match e.kind() {
        io::ErrorKind::StorageFull => Error::DiskFull,
        _ => failed(&e.to_string()),
    }
}

/// Met `from` à la place de `to`. Un dossier qui existe garde ce qui n'est pas
/// dans `from`. Ce qui ne peut pas être remplacé reste intact et est signalé.
fn put_over(from: &Path, to: &Path, problems: &mut Problems) {
    let is_dir = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    let result = if is_dir(from) && is_dir(to) {
        fs::read_dir(from).and_then(|all| {
            for entry in all {
                let entry = entry?;
                put_over(&entry.path(), &to.join(entry.file_name()), problems);
            }
            Ok(())
        })
    } else {
        fs::rename(from, to)
    };
    if let Err(e) = result {
        problems.add(format!("{} : {e}", to.display()));
    }
}

/// `nom`, sinon `nom (label)`, sinon `nom (label) 2`, et ainsi de suite.
fn free_name(folder: &Path, name: &str, label: &str) -> PathBuf {
    let free = |p: &Path| fs::symlink_metadata(p).is_err();
    let plain = folder.join(name);
    if free(&plain) {
        return plain;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    };
    (1..)
        .map(|n| match n {
            1 => folder.join(format!("{stem} ({label}){ext}")),
            n => folder.join(format!("{stem} ({label}) {n}{ext}")),
        })
        .find(|p| free(p))
        .unwrap_or(plain)
}

/// Chemins sauvegardés, écrits comme dans le dépôt.
fn stored_paths(version: &Snapshot) -> Vec<String> {
    version.paths.iter().map(|p| stored_path(p)).collect()
}

/// `C:\Users` devient `/C/Users`, comme restic l'enregistre.
fn stored_path(native: &str) -> String {
    let b = native.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        let rest = native[2..].replace('\\', "/");
        let rest = rest.trim_matches('/');
        let drive = b[0] as char;
        return if rest.is_empty() {
            format!("/{drive}")
        } else {
            format!("/{drive}/{rest}")
        };
    }
    native.to_owned()
}

/// Emplacement d'origine sur cet ordinateur.
pub(crate) fn original_path(stored: &str) -> Option<PathBuf> {
    if !cfg!(windows) {
        return Some(stored.into());
    }
    if stored.starts_with("//") {
        return Some(stored.replace('/', "\\").into());
    }
    let (drive, rest) = stored
        .strip_prefix('/')?
        .split_once('/')
        .unwrap_or((stored.get(1..)?, ""));
    let letter = drive.len() == 1 && drive.as_bytes()[0].is_ascii_alphabetic();
    letter.then(|| format!("{drive}:\\{}", rest.replace('/', "\\")).into())
}

/// Regroupe par dossier parent, pour lancer restic une seule fois par groupe.
/// Une liste vide veut dire tout le dossier.
fn by_parent(paths: &[String]) -> BTreeMap<String, Vec<String>> {
    let all: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in &all {
        let inside_another = path
            .char_indices()
            .filter(|(i, c)| *c == '/' && *i > 0)
            .any(|(i, _)| all.contains(&path[..i]))
            || (*path != "/" && all.contains("/"));
        if inside_another {
            continue;
        }
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        let drive = parent.is_empty() && name.len() == 1 && cfg!(windows);
        if name.is_empty() || drive {
            groups.insert((*path).to_owned(), Vec::new());
        } else {
            let parent = if parent.is_empty() { "/" } else { parent };
            groups
                .entry(parent.to_owned())
                .or_default()
                .push(name.to_owned());
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_key_survives_hand_typing() {
        let key = new_recovery_key().unwrap();
        assert_eq!(key.len(), 29);
        assert_ne!(key, new_recovery_key().unwrap());
        let typed = format!(" {} ", key.to_lowercase().replace('-', " "));
        assert_eq!(normalize_recovery_key(&typed), Some(key));
        assert_eq!(normalize_recovery_key("un mot de passe"), None);
        assert_eq!(normalize_recovery_key(&"0".repeat(24)), None);
    }

    #[test]
    fn stored_paths_match_restic() {
        assert_eq!(stored_path("C:\\Users\\moi"), "/C/Users/moi");
        assert_eq!(stored_path("D:\\"), "/D");
        assert_eq!(stored_path("/home/moi"), "/home/moi");
    }

    #[test]
    fn groups_skip_nested_items() {
        let p = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let g = by_parent(&p(&["/h/a", "/h/a/b", "/h/a c", "/x/y"]));
        assert_eq!(g["/h"], ["a", "a c"]);
        assert_eq!(g["/x"], ["y"]);
        assert_eq!(g.len(), 2);
        assert_eq!(by_parent(&p(&["/", "/h"]))["/"], Vec::<String>::new());
    }

    #[test]
    fn never_reuses_a_taken_name() {
        let d = tempfile::tempdir().unwrap();
        let name = |n| free_name(d.path(), n, "restauré");
        assert_eq!(name("a.txt"), d.path().join("a.txt"));
        fs::write(d.path().join("a.txt"), "").unwrap();
        assert_eq!(name("a.txt"), d.path().join("a (restauré).txt"));
        fs::write(d.path().join("a (restauré).txt"), "").unwrap();
        assert_eq!(name("a.txt"), d.path().join("a (restauré) 2.txt"));
    }
}
