//! Copie d'un coffre ailleurs : autre disque, NAS, dossier cloud, clé USB ou
//! serveur.
//!
//! Un dépôt restic est fait de fichiers qui ne changent jamais et dont le nom
//! est l'empreinte SHA-256. Copier ceux qui manquent suffit donc, sans mot de
//! passe, et chaque fichier est vérifié au passage. La copie s'ouvre avec les
//! mêmes clés que l'original.

use crate::{backups::Error, spot::Spot};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    sync::atomic::{AtomicBool, Ordering},
};

/// Fichiers d'un coffre : chemin relatif et taille.
type Files = BTreeMap<String, u64>;

/// Les données d'abord : une version ne cite que ce qui est déjà là.
const KINDS: [&str; 4] = ["keys", "data", "index", "snapshots"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Copied {
    pub files: u64,
    pub bytes: u64,
}

fn list(vault: &Spot, kind: &str) -> Result<Files, Error> {
    let mut out = Files::new();
    for (p, size) in vault.join(kind).files()? {
        let p = format!("{kind}/{p}");
        if is_partial(&p) {
            vault.join(&p).remove_file()?;
        } else if is_hash(name(&p)) {
            out.insert(p, size);
        }
    }
    Ok(out)
}

fn list_all(vault: &Spot) -> Result<Vec<Files>, Error> {
    KINDS.iter().map(|k| list(vault, k)).collect()
}

/// Reste d'une copie coupée par une panne.
fn is_partial(p: &str) -> bool {
    name(p).starts_with("copie-") && name(p).ends_with(".partiel")
}

fn is_hash(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit())
}

fn name(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn damaged(p: &Spot) -> Error {
    Error::Other {
        detail: format!("{} est abîmé", p.path().display()),
    }
}

/// Lit `from` au complet et rend son empreinte.
fn read_through(
    from: &Spot,
    cancel: &AtomicBool,
    each: &mut dyn FnMut(&[u8]) -> Result<(), Error>,
) -> Result<String, Error> {
    let mut source = from.reader()?;
    let mut sum = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = source.read(&mut buffer)?;
        if n == 0 {
            return Ok(hex(&sum.finalize()));
        }
        sum.update(&buffer[..n]);
        each(&buffer[..n])?;
    }
}

/// Copie un fichier et vérifie son empreinte. `false` si la source est abîmée.
fn copy_file(
    from: &Spot,
    to: &Spot,
    folder: &Spot,
    hash: &str,
    cancel: &AtomicBool,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<bool, Error> {
    // Un nom de passage : une copie coupée ne ressemble jamais à un vrai fichier.
    let part = folder.join(&format!("copie-{hash}.partiel"));
    let mut write = || {
        let mut out = part.writer()?;
        let found = read_through(from, cancel, &mut |b| {
            out.write_all(b)?;
            on_bytes(b.len() as u64);
            Ok(())
        })?;
        out.finish()?;
        Ok(found == hash)
    };
    let result = write();
    if result == Ok(true) {
        part.rename(to)?;
    } else {
        let _ = part.remove_file();
    }
    result
}

/// Rend `to` identique à `from`. À tout moment, même coupée, la copie reste un
/// coffre valide : les données arrivent avant les versions qui les citent, et
/// partent après elles. Ce que l'original a perdu sans ménage reste dans la
/// copie, qui peut alors être la seule bonne. `check` reçoit la place requise avant toute écriture.
pub fn mirror(
    from: &Spot,
    to: &Spot,
    check: &dyn Fn(u64) -> Result<(), Error>,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<Copied, Error> {
    let config = from.join("config").read()?.ok_or(Error::VaultMissing)?;
    let known = match to.join("config").read()? {
        // Un autre coffre ne doit jamais être mêlé à celui-ci, ni effacé.
        Some(other) if other != config => return Err(Error::DestinationInUse),
        other => other.is_some(),
    };
    if !known && to.children()?.iter().any(|c| !is_partial(&c.name)) {
        return Err(Error::DestinationInUse);
    }
    let (source, there) = (list_all(from)?, list_all(to)?);
    let missing: Vec<Vec<(&String, u64)>> = source
        .iter()
        .zip(&there)
        .map(|(s, t)| {
            s.iter()
                // Absents, ou restés incomplets.
                .filter(|(p, size)| t.get(*p) != Some(size))
                .map(|(p, size)| (p, *size))
                .collect()
        })
        .collect();
    let total = missing.iter().flatten().map(|(_, size)| size).sum();
    check(total)?;
    if !known {
        let part = to.join("copie-config.partiel");
        part.write(&config)?;
        part.rename(&to.join("config"))?;
    }
    let mut copied = Copied::default();
    on_progress(0, total);

    let remove = |kind: usize| -> Result<(), Error> {
        for p in there[kind]
            .keys()
            .filter(|p| !source[kind].contains_key(*p))
        {
            to.join(p).remove_file()?;
        }
        Ok(())
    };
    // Un vrai ménage laisse toujours une version et une clé, et récrit l'index
    // avant d'effacer des données. Sinon, l'original a perdu des fichiers.
    let emptied = [0, 3]
        .iter()
        .any(|k| source[*k].is_empty() && !there[*k].is_empty());
    let pruned = !emptied && there[2].keys().any(|p| !source[2].contains_key(p));
    if !emptied {
        remove(3)?;
    }
    let mut made = std::collections::BTreeSet::new();
    for (p, _) in missing.iter().flatten() {
        let up = p.rsplit_once('/').map_or("", |(up, _)| up);
        let folder = to.join(up);
        if made.insert(up) {
            folder.create_folder()?;
        }
        let good = copy_file(
            &from.join(p),
            &to.join(p),
            &folder,
            name(p),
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
    if pruned {
        remove(2)?;
        remove(1)?;
    }
    if !emptied {
        remove(0)?;
    }
    Ok(copied)
}

/// Relit chaque fichier d'un coffre et compare son empreinte à son nom.
pub fn verify(
    vault: &Spot,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Error> {
    let all = list_all(vault)?;
    let total = all.iter().flat_map(|f| f.values()).sum();
    let mut done = 0;
    for p in all.iter().flat_map(|f| f.keys()) {
        let file = vault.join(p);
        let found = read_through(&file, cancel, &mut |b| {
            done += b.len() as u64;
            on_progress(done, total);
            Ok(())
        })?;
        if found != name(p) {
            return Err(damaged(&file));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::{Path, PathBuf},
    };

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
        list_all(&Spot::Disk(vault.into())).unwrap()
    }

    fn copy(from: &Path, to: &Path) -> Result<Copied, Error> {
        let (from, to) = (Spot::Disk(from.into()), Spot::Disk(to.into()));
        mirror(&from, &to, &|_| Ok(()), &GO, &mut |_, _| {})
    }

    fn check(vault: &Path) -> Result<(), Error> {
        verify(&Spot::Disk(vault.into()), &GO, &mut |_, _| {})
    }

    #[test]
    fn follows_the_original_and_refuses_what_is_not_its_copy() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::write(a.join("config"), b"un").unwrap();
        put(&a, "keys", b"cle");
        let old = put(&a, "data", b"vieux");
        let index = put(&a, "index", b"i1");
        let version = put(&a, "snapshots", b"v1");
        fs::create_dir_all(&b).unwrap();
        let run = || copy(&a, &b);
        assert_eq!(
            run().unwrap(),
            Copied {
                files: 4,
                bytes: 12
            }
        );
        assert_eq!(all(&a), all(&b));

        // Un fichier perdu sans ménage reste dans la copie.
        let kept = b.join(old.strip_prefix(&a).unwrap());
        fs::remove_file(old).unwrap();
        run().unwrap();
        assert!(kept.exists());
        fs::remove_file(&version).unwrap();
        fs::remove_file(&index).unwrap();
        run().unwrap();
        assert_eq!(all(&b)[3].len(), 1);
        assert!(kept.exists());

        // Après un vrai ménage, il part aussi, et une copie coupée est refaite.
        put(&a, "index", b"i2");
        put(&a, "snapshots", b"v2");
        let cut = put(&a, "data", b"nouveau");
        let there = b.join(cut.strip_prefix(&a).unwrap());
        fs::create_dir_all(there.parent().unwrap()).unwrap();
        fs::write(&there, b"nou").unwrap();
        let rest = there.with_file_name("copie-x.partiel");
        fs::write(&rest, b"reste").unwrap();
        // Sans la place requise, rien n'est écrit.
        let refuse = |required| Err(Error::NotEnoughSpace { required, free: 0 });
        let (from, to) = (Spot::Disk(a.clone()), Spot::Disk(b.clone()));
        assert_eq!(
            mirror(&from, &to, &refuse, &GO, &mut |_, _| {}),
            Err(Error::NotEnoughSpace {
                required: 11,
                free: 0
            })
        );
        assert_eq!(fs::read(&there).unwrap(), b"nou");
        assert!(!rest.exists());
        run().unwrap();
        assert_eq!(all(&a), all(&b));
        check(&b).unwrap();
        fs::write(&there, b"NOUVEAU").unwrap();
        assert!(check(&b).is_err());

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
        assert_eq!(copy(&a, &c), Err(Error::DestinationInUse));
    }
}
