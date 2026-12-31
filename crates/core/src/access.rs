//! Vérifie quels dossiers personnels le service peut lire.
//!
//! Sous macOS, le système protège ces dossiers même contre root tant que
//! l'utilisateur n'a pas accordé l'accès complet au disque.

use crate::{
    protocol::{AccessReport, FolderAccess},
    restic::Restic,
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(target_os = "macos")]
const FOLDERS: &[&str] = &[
    "Desktop",
    "Documents",
    "Downloads",
    "Library/Mail",
    "Library/Mobile Documents",
];
#[cfg(not(target_os = "macos"))]
const FOLDERS: &[&str] = &["Desktop", "Documents", "Downloads"];

fn homes_root() -> PathBuf {
    if cfg!(windows) {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        PathBuf::from(format!("{drive}\\Users"))
    } else if cfg!(target_os = "macos") {
        "/Users".into()
    } else {
        "/home".into()
    }
}

/// Vérifie l'accès du service et, sous macOS, celui de restic lancé par le service.
pub fn check(restic: &Restic, work_root: &Path) -> AccessReport {
    let targets = targets(&homes_root());
    let folders = tally(&targets, read_access);
    #[cfg(target_os = "macos")]
    let engine = engine_access(restic, work_root, &targets).ok();
    #[cfg(not(target_os = "macos"))]
    let engine = {
        let _ = (restic, work_root);
        None
    };
    AccessReport { folders, engine }
}

#[cfg(unix)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn engine_access(
    restic: &Restic,
    work_root: &Path,
    targets: &[(String, Vec<PathBuf>)],
) -> Result<Vec<FolderAccess>, Box<dyn std::error::Error>> {
    // Un dépôt vide et jetable : restic en exige un, même pour un essai à blanc.
    let work = tempfile::Builder::new()
        .prefix("essai-")
        .tempdir_in(work_root)?;
    let (path, cache) = (work.path().join("depot"), work.path().join("cache"));
    let repo = restic.repository(&path, "jetable", &cache);
    repo.init()?;
    Ok(tally(targets, |folder| {
        read_access(folder).map(|_| repo.can_open(folder).unwrap_or(false))
    }))
}

fn targets(root: &Path) -> Vec<(String, Vec<PathBuf>)> {
    let homes = subfolders(root);
    let mut targets: Vec<_> = FOLDERS
        .iter()
        .map(|name| {
            let paths = homes.iter().map(|h| h.join(name)).collect();
            ((*name).to_owned(), paths)
        })
        .collect();
    if cfg!(target_os = "macos") {
        // Les disques externes ont leur propre protection sous macOS.
        let volumes = subfolders(Path::new("/Volumes"));
        targets.push(("/Volumes".to_owned(), volumes));
    }
    targets
}

fn tally(
    targets: &[(String, Vec<PathBuf>)],
    can_read: impl Fn(&Path) -> Option<bool>,
) -> Vec<FolderAccess> {
    targets
        .iter()
        .map(|(name, paths)| {
            let results: Vec<bool> = paths.iter().filter_map(|p| can_read(p)).collect();
            let readable = results.iter().filter(|ok| **ok).count() as u32;
            FolderAccess {
                folder: name.clone(),
                readable,
                denied: results.len() as u32 - readable,
            }
        })
        .collect()
}

/// Sous-dossiers réels : les liens et les jonctions sont ignorés.
fn subfolders(root: &Path) -> Vec<PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

/// `None` si le dossier n'existe pas.
fn read_access(folder: &Path) -> Option<bool> {
    // Ouvrir ne suffit pas : certains refus n'arrivent qu'à la première lecture.
    match fs::read_dir(folder).and_then(|mut d| d.next().transpose()) {
        Ok(_) => Some(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(_) => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_existing_folders_and_ignores_missing_ones() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("a/Documents")).unwrap();
        fs::create_dir_all(root.path().join("b/Documents")).unwrap();
        let folders = tally(&targets(root.path()), read_access);
        let get = |n: &str| folders.iter().find(|f| f.folder == n).unwrap();
        assert_eq!((get("Documents").readable, get("Documents").denied), (2, 0));
        assert_eq!((get("Desktop").readable, get("Desktop").denied), (0, 0));
    }

    /// Exige `BACKUPME_RESTIC` et un compte sans droits particuliers pour le refus.
    #[test]
    #[cfg(unix)]
    #[ignore = "demande le programme restic"]
    fn restic_opens_allowed_folders_only() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let ok = root.path().join("permis [1]");
        let no = root.path().join("refusé");
        fs::create_dir(&ok).unwrap();
        fs::write(ok.join("fichier"), "x").unwrap();
        fs::create_dir(&no).unwrap();
        fs::set_permissions(&no, fs::Permissions::from_mode(0o000)).unwrap();
        // root ignore les permissions : le refus n'y est pas vérifiable.
        let is_root = fs::read_dir(&no).is_ok();
        let targets = vec![("d".to_owned(), vec![ok, no.clone()])];
        let restic = Restic::new(crate::restic::default_binary());
        let got = engine_access(&restic, root.path(), &targets).unwrap();
        fs::set_permissions(&no, fs::Permissions::from_mode(0o700)).unwrap();
        let expected = if is_root { (2, 0) } else { (1, 1) };
        assert_eq!((got[0].readable, got[0].denied), expected);
    }
}
