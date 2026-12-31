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
}
