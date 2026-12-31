//! Contenu d'un dossier, pour choisir quoi sauvegarder.

use serde::Serialize;
use std::{fs, io, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub hidden: bool,
    pub size: u64,
}

/// Dossiers d'abord, par ordre alphabétique. Un lien n'est jamais suivi. Un nom
/// illisible n'est pas montré, mais il est sauvegardé avec son dossier.
pub fn list(folder: &Path) -> io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = fs::read_dir(folder)?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let name = e.file_name().into_string().ok()?;
            Some(Entry {
                path: e.path().into_os_string().into_string().ok()?,
                folder: m.is_dir(),
                hidden: name.starts_with('.') || is_hidden(&m),
                size: if m.is_file() { m.len() } else { 0 },
                name,
            })
        })
        .collect();
    entries.sort_by_cached_key(|e| (!e.folder, e.name.to_lowercase()));
    Ok(entries)
}

#[cfg(windows)]
fn is_hidden(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
    m.file_attributes() & HIDDEN_OR_SYSTEM != 0
}

#[cfg(not(windows))]
fn is_hidden(_: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_first() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.txt"), "abc").unwrap();
        fs::write(d.path().join(".cache"), "").unwrap();
        fs::create_dir(d.path().join("Z")).unwrap();
        let l = list(d.path()).unwrap();
        let names: Vec<_> = l.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Z", ".cache", "a.txt"]);
        assert!(l[0].folder && l[1].hidden && l[2].size == 3);
        assert!(list(&d.path().join("absent")).is_err());
    }
}
