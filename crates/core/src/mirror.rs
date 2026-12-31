//! Copie d'un coffre ailleurs : autre disque, NAS, dossier cloud ou clé USB.
//!
//! Un dépôt restic est fait de fichiers qui ne changent jamais et dont le nom
//! est l'empreinte SHA-256. Copier ceux qui manquent suffit donc, sans mot de
//! passe, et chaque fichier est vérifié au passage. La copie s'ouvre avec les
//! mêmes clés que l'original.

use crate::backups::Error;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

/// Fichiers d'un coffre : chemin relatif et taille.
type Files = BTreeMap<PathBuf, u64>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Copied {
    pub files: u64,
    pub bytes: u64,
}

fn list(vault: &Path, kind: &str) -> io::Result<Files> {
    fn walk(vault: &Path, dir: &Path, out: &mut Files) -> io::Result<()> {
        let entries = match fs::read_dir(dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        for e in entries {
            let e = e?;
            let meta = e.metadata()?;
            if meta.is_dir() {
                walk(vault, &e.path(), out)?;
            } else if is_partial(&e.path()) {
                fs::remove_file(e.path())?;
            } else if e.file_name().to_str().is_some_and(is_hash) {
                if let Ok(p) = e.path().strip_prefix(vault) {
                    out.insert(p.to_owned(), meta.len());
                }
            }
        }
        Ok(())
    }
    let mut out = Files::new();
    walk(vault, &vault.join(kind), &mut out)?;
    Ok(out)
}

/// Reste d'une copie coupée par une panne.
fn is_partial(p: &Path) -> bool {
    name(p).starts_with("copie-") && name(p).ends_with(".partiel")
}

fn is_hash(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Fichiers de `from` absents de `to`, ou restés incomplets.
fn missing(from: &Files, to: &Files) -> Files {
    from.iter()
        .filter(|(p, size)| to.get(*p) != Some(size))
        .map(|(p, size)| (p.clone(), *size))
        .collect()
}

/// Octets à copier pour mettre `to` à jour.
pub fn needed(from: &Path, to: &Path) -> Result<u64, Error> {
    let mut total = 0;
    for kind in ["keys", "data", "index", "snapshots"] {
        total += missing(&list(from, kind)?, &list(to, kind)?)
            .values()
            .sum::<u64>();
    }
    Ok(total)
}

/// Copie un fichier et vérifie son empreinte. `false` si la source est abîmée.
fn copy_file(
    from: &Path,
    to: &Path,
    hash: Option<&str>,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<bool, Error> {
    let dir = to.parent().unwrap_or(to);
    fs::create_dir_all(dir)?;
    let mut source = File::open(from)?;
    // Un nom de passage : une copie coupée ne ressemble jamais à un vrai fichier.
    let mut part = tempfile::Builder::new()
        .prefix("copie-")
        .suffix(".partiel")
        .tempfile_in(dir)?;
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = source.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        sum.update(&buffer[..n]);
        part.write_all(&buffer[..n])?;
        on_bytes(n as u64);
    }
    if hash.is_some_and(|h| hex(&sum.finalize()) != h) {
        return Ok(false);
    }
    part.as_file().sync_all()?;
    part.persist(to).map_err(|e| e.error)?;
    Ok(true)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn name(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}

fn damaged(p: &Path) -> Error {
    Error::Other {
        detail: format!("{} est abîmé", p.display()),
    }
}

/// Rend `to` identique à `from`. À tout moment, même coupée, la copie reste un
/// coffre valide : les données arrivent avant les versions qui les citent, et
/// partent après elles.
pub fn mirror(
    from: &Path,
    to: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<Copied, Error> {
    let config = fs::read(from.join("config")).map_err(|_| Error::VaultMissing)?;
    match fs::read(to.join("config")) {
        // Un autre coffre ne doit jamais être mêlé à celui-ci, ni effacé.
        Ok(other) if other != config => return Err(Error::DestinationInUse),
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            for e in fs::read_dir(to).into_iter().flatten() {
                let p = e?.path();
                if !is_partial(&p) {
                    return Err(Error::DestinationInUse);
                }
                fs::remove_file(p)?;
            }
            copy_file(
                &from.join("config"),
                &to.join("config"),
                None,
                cancel,
                &mut |_| {},
            )?;
        }
        Err(e) => return Err(e.into()),
    }
    let total = needed(from, to)?;
    let mut copied = Copied::default();
    on_progress(0, total);

    let remove = |kind: &str| -> Result<(), Error> {
        let kept = list(from, kind)?;
        for p in list(to, kind)?.keys().filter(|p| !kept.contains_key(*p)) {
            fs::remove_file(to.join(p))?;
        }
        Ok(())
    };
    remove("snapshots")?;
    for kind in ["keys", "data", "index", "snapshots"] {
        for p in missing(&list(from, kind)?, &list(to, kind)?).keys() {
            let good = copy_file(
                &from.join(p),
                &to.join(p),
                Some(name(p)),
                cancel,
                &mut |n| {
                    copied.bytes += n;
                    on_progress(copied.bytes, total);
                },
            )?;
            if !good {
                return Err(damaged(&from.join(p)));
            }
            copied.files += 1;
        }
    }
    for kind in ["index", "data", "keys"] {
        remove(kind)?;
    }
    Ok(copied)
}

/// Relit chaque fichier d'un coffre et compare son empreinte à son nom.
pub fn verify(
    vault: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Error> {
    let mut all = Files::new();
    for kind in ["keys", "data", "index", "snapshots"] {
        all.append(&mut list(vault, kind)?);
    }
    let total = all.values().sum();
    let mut done = 0;
    let mut buffer = vec![0; 1 << 20];
    for p in all.keys() {
        let mut f = File::open(vault.join(p))?;
        let mut sum = Sha256::new();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let n = f.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            sum.update(&buffer[..n]);
            done += n as u64;
            on_progress(done, total);
        }
        if hex(&sum.finalize()) != name(p) {
            return Err(damaged(&vault.join(p)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    static GO: AtomicBool = AtomicBool::new(false);

    fn put(vault: &Path, kind: &str, content: &[u8]) -> PathBuf {
        let h = hex(&Sha256::digest(content));
        let p = match kind {
            "data" => vault.join(kind).join(&h[..2]).join(&h),
            _ => vault.join(kind).join(&h),
        };
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, content).unwrap();
        p
    }

    fn all(vault: &Path) -> Vec<Files> {
        let kinds = ["keys", "data", "index", "snapshots"];
        kinds.iter().map(|k| list(vault, k).unwrap()).collect()
    }

    #[test]
    fn follows_the_original_and_refuses_what_is_not_its_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::write(a.join("config"), b"un").unwrap();
        put(&a, "keys", b"cle");
        let old = put(&a, "data", b"vieux");
        put(&a, "snapshots", b"v1");
        let run = || mirror(&a, &b, &GO, &mut |_, _| {});
        assert_eq!(
            run().unwrap(),
            Copied {
                files: 3,
                bytes: 10
            }
        );
        assert_eq!(all(&a), all(&b));

        // Une version effacée part aussi, et une copie coupée est refaite.
        fs::remove_file(old).unwrap();
        let cut = put(&a, "data", b"nouveau");
        let there = b.join(cut.strip_prefix(&a).unwrap());
        fs::create_dir_all(there.parent().unwrap()).unwrap();
        fs::write(&there, b"nou").unwrap();
        let rest = there.with_file_name("copie-x.partiel");
        fs::write(&rest, b"reste").unwrap();
        assert_eq!(needed(&a, &b).unwrap(), 7);
        assert!(!rest.exists());
        run().unwrap();
        assert_eq!(all(&a), all(&b));
        verify(&b, &GO, &mut |_, _| {}).unwrap();
        fs::write(&there, b"NOUVEAU").unwrap();
        assert!(verify(&b, &GO, &mut |_, _| {}).is_err());

        // Un fichier abîmé à la source ne se propage pas.
        let bad = put(&a, "data", b"bon");
        fs::write(&bad, b"mal").unwrap();
        assert!(run().is_err());
        assert!(!b.join(bad.strip_prefix(&a).unwrap()).exists());

        fs::write(b.join("config"), b"deux").unwrap();
        assert_eq!(run(), Err(Error::DestinationInUse));
        let c = dir.path().join("c");
        fs::create_dir_all(&c).unwrap();
        fs::write(c.join("photo.jpg"), b"x").unwrap();
        assert_eq!(
            mirror(&a, &c, &GO, &mut |_, _| {}),
            Err(Error::DestinationInUse)
        );
    }
}
