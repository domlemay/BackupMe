//! Vérifie quels dossiers personnels le service peut lire.
//!
//! Sous macOS, le système protège ces dossiers même contre root tant que
//! l'utilisateur n'a pas accordé l'accès complet au disque.

use crate::protocol::{AccessReport, FolderAccess};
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

pub fn check() -> AccessReport {
    let mut report = check_in(&homes_root());
    if cfg!(target_os = "macos") {
        // Les disques externes ont leur propre protection sous macOS.
        let mut volumes = FolderAccess {
            folder: "/Volumes".into(),
            readable: 0,
            denied: 0,
        };
        for v in subfolders(Path::new("/Volumes")) {
            count(&v, &mut volumes);
        }
        report.folders.push(volumes);
    }
    report
}

fn check_in(root: &Path) -> AccessReport {
    let homes = subfolders(root);
    let folders = FOLDERS
        .iter()
        .map(|name| {
            let mut access = FolderAccess {
                folder: (*name).to_owned(),
                readable: 0,
                denied: 0,
            };
            for home in &homes {
                count(&home.join(name), &mut access);
            }
            access
        })
        .collect();
    AccessReport { folders }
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

fn count(folder: &Path, access: &mut FolderAccess) {
    // Ouvrir ne suffit pas : certains refus n'arrivent qu'à la première lecture.
    match fs::read_dir(folder).and_then(|mut d| d.next().transpose()) {
        Ok(_) => access.readable += 1,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => access.denied += 1,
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
        let report = check_in(root.path());
        let get = |n: &str| report.folders.iter().find(|f| f.folder == n).unwrap();
        assert_eq!((get("Documents").readable, get("Documents").denied), (2, 0));
        assert_eq!((get("Desktop").readable, get("Desktop").denied), (0, 0));
    }
}
