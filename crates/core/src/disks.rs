//! Disques de l'ordinateur et espace libre.

use serde::Serialize;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Disk {
    pub mount: PathBuf,
    pub name: String,
    pub free: u64,
    pub total: u64,
    pub removable: bool,
}

pub fn list() -> Vec<Disk> {
    let Ok(found) = Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut disks: Vec<Disk> = found
        .iter()
        .filter(|d| {
            // macOS scelle « / » en lecture seule, mais les données y sont montées.
            let root = d.mount_point() == Path::new("/");
            d.total_space() > 0 && (root || !d.is_read_only())
        })
        .map(|d| Disk {
            mount: d.mount_point().to_owned(),
            name: d.name().to_string_lossy().into_owned(),
            free: d.available_space(),
            total: d.total_space(),
            removable: d.is_removable(),
        })
        .filter(|d| !is_internal(&d.mount))
        .collect();
    disks.sort_by(|a, b| a.mount.cmp(&b.mount));
    disks.dedup_by(|a, b| a.mount == b.mount);
    disks
}

/// Dossier qu'un service cloud synchronise sur cet ordinateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cloud {
    pub name: String,
    pub path: PathBuf,
}

/// Dossiers cloud trouvés dans le dossier personnel et parmi les disques.
pub fn clouds(home: &Path, disks: &[Disk]) -> Vec<Cloud> {
    let mut found: Vec<Cloud> = Vec::new();
    let mut add = |name: String, path: PathBuf| {
        if path.is_dir() && !found.iter().any(|c| c.path == path) {
            found.push(Cloud { name, path });
        }
    };
    let folders = |dir: &Path| -> Vec<(String, PathBuf)> {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| Some((e.file_name().into_string().ok()?, e.path())))
            .collect();
        v.sort();
        v
    };
    // macOS y range OneDrive, SharePoint, Google Drive et Dropbox.
    for (name, path) in folders(&home.join("Library/CloudStorage")) {
        match my_drive(&path) {
            Some(mine) => add("Google Drive".into(), mine),
            // La racine de Google Drive ne s'écrit pas.
            None if name.starts_with("GoogleDrive") => {}
            None => add(name.replacen('-', " ", 1), path),
        }
    }
    add(
        "iCloud Drive".into(),
        home.join("Library/Mobile Documents/com~apple~CloudDocs"),
    );
    add("iCloud Drive".into(), home.join("iCloudDrive"));
    for (name, path) in folders(home) {
        if name.starts_with("OneDrive") || name == "Dropbox" {
            add(name, path);
        }
    }
    // Sous Windows, Google Drive est un disque à part.
    if cfg!(windows) {
        for d in disks {
            if let Some(mine) = my_drive(&d.mount) {
                add("Google Drive".into(), mine);
            }
        }
    }
    found
}

/// « Mon Drive », selon la langue de Google Drive.
fn my_drive(root: &Path) -> Option<PathBuf> {
    ["Mon Drive", "Mon disque", "My Drive"]
        .iter()
        .map(|n| root.join(n))
        .find(|p| p.is_dir())
}

/// Volumes que le système réserve à son propre usage.
fn is_internal(mount: &Path) -> bool {
    let hidden: &[&str] = if cfg!(target_os = "macos") {
        &["/System/Volumes", "/private/var/vm"]
    } else if cfg!(windows) {
        &[]
    } else {
        &["/boot", "/snap", "/var/lib", "/run/user", "/etc", "/proc"]
    };
    hidden.iter().any(|h| mount.starts_with(h))
}

/// Disque qui contient `path`, même si ce dossier n'existe pas encore.
pub fn containing<'a>(disks: &'a [Disk], path: &Path) -> Option<&'a Disk> {
    let real = existing_ancestor(path);
    disks
        .iter()
        .filter(|d| real.starts_with(&d.mount))
        .max_by_key(|d| d.mount.components().count())
}

/// Chemin réel de `path`, dont la fin peut ne pas exister.
pub fn resolve(path: &Path) -> PathBuf {
    let base = path.ancestors().find(|a| a.exists());
    match base.and_then(|b| Some((dunce::canonicalize(b).ok()?, path.strip_prefix(b).ok()?))) {
        Some((real, rest)) if rest.as_os_str().is_empty() => real,
        Some((real, rest)) => real.join(rest),
        None => path.to_owned(),
    }
}

fn existing_ancestor(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|a| dunce::canonicalize(a).ok())
        .unwrap_or_else(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_disk_of_a_future_folder() {
        let dir = tempfile::tempdir().unwrap();
        let disks = list();
        let d = containing(&disks, &dir.path().join("a/b")).expect("aucun disque trouvé");
        assert!(d.total >= d.free && d.total > 0);
        assert!(resolve(&dir.path().join("a/b")).ends_with("a/b"));
    }

    #[test]
    fn finds_synced_folders() {
        let home = tempfile::tempdir().unwrap();
        for d in [
            "OneDrive - Atelier",
            "Library/CloudStorage/OneDrive-Personal",
            "Library/CloudStorage/GoogleDrive-a/My Drive",
            "Library/CloudStorage/GoogleDrive-vide",
            "Documents",
        ] {
            std::fs::create_dir_all(home.path().join(d)).unwrap();
        }
        let names: Vec<_> = clouds(home.path(), &[])
            .into_iter()
            .map(|c| c.name)
            .collect();
        assert_eq!(
            names,
            ["Google Drive", "OneDrive Personal", "OneDrive - Atelier"]
        );
    }
}
