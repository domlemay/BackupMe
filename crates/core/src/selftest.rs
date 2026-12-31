//! Essai complet sur un dossier témoin : sauvegarder, restaurer, comparer.
//! Aucun fichier de l'utilisateur n'est touché.

use crate::{
    protocol::{SelfTestReport, Step, StepResult},
    restic::{Error, Restic},
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
    time::Instant,
};

type Tree = BTreeMap<String, Option<[u8; 32]>>;

struct Recorder(Vec<StepResult>);

impl Recorder {
    fn step<T>(&mut self, step: Step, f: impl FnOnce() -> Result<T, String>) -> Option<T> {
        let start = Instant::now();
        let result = f();
        self.0.push(StepResult {
            step,
            ok: result.is_ok(),
            millis: start.elapsed().as_millis() as u64,
            detail: result.as_ref().err().cloned(),
        });
        result.ok()
    }
}

/// `work_root` doit appartenir au service. Le dossier de travail est effacé à la fin.
pub fn run(restic: &Restic, work_root: &Path) -> SelfTestReport {
    let mut rec = Recorder(Vec::new());
    let totals = run_steps(restic, work_root, &mut rec);
    let (files, bytes) = totals.unwrap_or_default();
    SelfTestReport {
        ok: totals.is_some() && rec.0.iter().all(|s| s.ok),
        files,
        bytes,
        steps: rec.0,
    }
}

fn run_steps(restic: &Restic, work_root: &Path, rec: &mut Recorder) -> Option<(u64, u64)> {
    let (work, password, expected) = rec.step(Step::Prepare, || {
        let work = tempfile::Builder::new()
            .prefix("essai-")
            .tempdir_in(work_root)
            .map_err(text)?;
        let source = work.path().join("source");
        write_sample(&source).map_err(text)?;
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(text)?;
        let expected = read_tree(&source).map_err(text)?;
        Ok((work, hex(&key), expected))
    })?;
    let at = |n: &str| work.path().join(n);
    let (source, repo_path, cache, restored) =
        (at("source"), at("depot"), at("cache"), at("restauration"));
    let repo = restic.repository(&repo_path, &password, &cache);

    rec.step(Step::CreateRepository, || repo.init().map_err(text))?;
    let summary = rec.step(Step::Backup, || {
        let s = repo.backup(&source).map_err(text)?;
        if s.incomplete {
            return Err("des fichiers n'ont pas pu être lus".into());
        }
        Ok(s)
    })?;
    rec.step(Step::Verify, || repo.check().map_err(text))?;
    rec.step(Step::RejectWrongPassword, || {
        match restic
            .repository(&repo_path, "mauvais mot de passe", &cache)
            .check()
        {
            Err(Error::WrongPassword) => Ok(()),
            Err(e) => Err(text(e)),
            Ok(()) => Err("le dépôt s'est ouvert avec un mauvais mot de passe".into()),
        }
    })?;
    rec.step(Step::Restore, || {
        repo.restore(&summary.snapshot_id, &restored).map_err(text)
    })?;
    rec.step(Step::Compare, || {
        compare(&expected, &read_tree(&restored).map_err(text)?)
    })?;
    Some((summary.files, summary.bytes))
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn write_sample(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root.join("Factures 2026/été"))?;
    fs::create_dir_all(root.join("dossier vide"))?;
    fs::write(root.join("vide.txt"), b"")?;
    fs::write(
        root.join("Factures 2026/été/reçu n° 1.txt"),
        "Noël, garçon, œuvre, 日本語\n",
    )?;
    fs::write(root.join("répétitif.bin"), vec![0x42u8; 2 * 1024 * 1024])?;
    let mut noise = vec![0u8; 5 * 1024 * 1024];
    getrandom::fill(&mut noise).map_err(|e| io::Error::other(e.to_string()))?;
    fs::write(root.join("aléatoire.bin"), noise)
}

/// Empreinte de chaque fichier, ou `None` pour un dossier.
fn read_tree(root: &Path) -> io::Result<Tree> {
    fn walk(root: &Path, dir: &Path, out: &mut Tree) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let key = path
                .strip_prefix(root)
                .map_err(io::Error::other)?
                .to_string_lossy()
                .into_owned();
            if entry.file_type()?.is_dir() {
                out.insert(key, None);
                walk(root, &path, out)?;
            } else {
                out.insert(key, Some(hash(&path)?));
            }
        }
        Ok(())
    }
    let mut tree = Tree::new();
    walk(root, root, &mut tree)?;
    Ok(tree)
}

fn hash(path: &Path) -> io::Result<[u8; 32]> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match file.read(&mut buf)? {
            0 => return Ok(hasher.finalize().into()),
            n => hasher.update(&buf[..n]),
        }
    }
}

fn compare(expected: &Tree, actual: &Tree) -> Result<(), String> {
    for (path, content) in expected {
        match actual.get(path) {
            None => return Err(format!("absent après restauration : {path}")),
            Some(c) if c != content => return Err(format!("contenu différent : {path}")),
            Some(_) => {}
        }
    }
    match actual.keys().find(|k| !expected.contains_key(*k)) {
        Some(extra) => Err(format!("élément inattendu : {extra}")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_detects_missing_changed_and_extra() {
        let good = Tree::from([("a".into(), Some([1; 32])), ("d".into(), None)]);
        assert!(compare(&good, &good).is_ok());
        let mut missing = good.clone();
        missing.remove("a");
        assert!(compare(&good, &missing).unwrap_err().contains("absent"));
        let mut changed = good.clone();
        changed.insert("a".into(), Some([2; 32]));
        assert!(compare(&good, &changed).unwrap_err().contains("différent"));
        let mut extra = good.clone();
        extra.insert("z".into(), None);
        assert!(compare(&good, &extra).unwrap_err().contains("inattendu"));
    }

    #[test]
    fn missing_restic_is_reported_not_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let report = run(&Restic::new(dir.path().join("absent")), dir.path());
        assert!(!report.ok);
        let last = report.steps.last().unwrap();
        assert_eq!(last.step, Step::CreateRepository);
        assert!(last.detail.as_ref().unwrap().contains("ne démarre pas"));
    }

    /// Exige `BACKUPME_RESTIC` : voir scripts/fetch-restic.mjs.
    #[test]
    #[ignore = "demande le programme restic"]
    fn full_cycle_with_real_restic() {
        let dir = tempfile::tempdir().unwrap();
        let report = run(&Restic::new(crate::restic::default_binary()), dir.path());
        assert!(report.ok, "{report:#?}");
        assert_eq!(report.files, 4);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0, "reste effacé");
    }
}
