//! Essai de restauration : récupère pour vrai quelques fichiers au hasard.
//!
//! Rien n'est écrit sur un disque : une copie en clair pourrait rester.

use crate::{
    restic::{Entry, Error, Snapshot},
    vault::Vault,
};
use std::sync::atomic::AtomicBool;

const FILES: usize = 10;
/// Un fichier plus gros rendrait l'essai trop long.
const MAX_SIZE: u64 = 50_000_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trial {
    /// Fichiers relus en entier.
    pub files: u64,
    /// Premier fichier abîmé, et pourquoi.
    pub bad: Option<(String, String)>,
}

/// Quelques fichiers au hasard, sans garder toute la liste.
struct Sample {
    first: Option<Entry>,
    picked: Vec<Entry>,
    seen: u64,
}

impl Sample {
    fn offer(&mut self, e: Entry, again: Option<&str>) {
        // restic remplace par U+FFFD ce qu'un nom a d'illisible : ce chemin ne
        // le retrouverait pas.
        if e.kind != "file" || e.path.contains('\u{FFFD}') {
            return;
        }
        if again == Some(e.path.as_str()) {
            self.first = Some(e);
            return;
        }
        if e.size == 0 || e.size > MAX_SIZE {
            return;
        }
        self.seen += 1;
        if self.picked.len() < FILES {
            self.picked.push(e);
        } else if let Ok(n) = getrandom::u64().map(|n| (n % self.seen) as usize) {
            if let Some(place) = self.picked.get_mut(n) {
                *place = e;
            }
        }
    }
}

impl Vault {
    /// Relit quelques fichiers de `version`, la plus récente, et `again` s'il y
    /// est toujours.
    pub(crate) fn try_restoring(
        &self,
        version: &Snapshot,
        again: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<Trial, Error> {
        let mut sample = Sample {
            first: None,
            picked: Vec::new(),
            seen: 0,
        };
        let mut offer = |e| sample.offer(e, again);
        match self.plain() {
            Some(p) => p.walk(&version.id, &mut offer)?,
            None => self.with(|r| r.walk(&version.id, cancel, &mut offer))?,
        }
        let all: Vec<Entry> = sample.first.into_iter().chain(sample.picked).collect();
        let mut done = Trial::default();
        if let Some(p) = self.plain() {
            let paths: Vec<&str> = all.iter().map(|e| e.path.as_str()).collect();
            let bad = p.read_back(&paths, cancel)?;
            done.files = (all.len() - bad.len()) as u64;
            done.bad = bad.into_iter().next().map(|p| (p.clone(), p));
            return Ok(done);
        }
        for e in all {
            match self.with(|r| r.read_back(&version.id, &e.path, cancel)) {
                Ok(n) if n == e.size => done.files += 1,
                Ok(_) => done.bad = Some((e.path.clone(), e.path)),
                // Un nom que restic ne sait pas retrouver n'est pas abîmé.
                Err(Error::Failed { message, .. }) if message.contains("not found in snapshot") => {
                    continue
                }
                Err(Error::Failed { message, .. }) => {
                    done.bad = Some((e.path.clone(), format!("{} : {message}", e.path)));
                }
                Err(e) => return Err(e),
            }
            if done.bad.is_some() {
                break;
            }
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, size: u64) -> Entry {
        Entry {
            name: String::new(),
            kind: "file".into(),
            path: path.into(),
            size,
            mtime: String::new(),
        }
    }

    #[test]
    fn samples_a_few_small_files_and_the_one_that_failed() {
        let mut s = Sample {
            first: None,
            picked: Vec::new(),
            seen: 0,
        };
        s.offer(file("/gros", MAX_SIZE + 1), Some("/gros"));
        s.offer(file("/autre", MAX_SIZE + 1), Some("/gros"));
        s.offer(file("/a\u{FFFD}", 1), None);
        for n in 0..500 {
            s.offer(file(&format!("/{n}"), 1), None);
        }
        assert_eq!(s.first.map(|e| e.path).as_deref(), Some("/gros"));
        assert_eq!((s.picked.len(), s.seen), (FILES, 500));
    }
}
