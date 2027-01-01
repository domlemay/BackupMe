//! Chercher un nom dans toutes les versions d'une sauvegarde.

use crate::{
    plain::{nfc, nfd},
    restic::{Entry, Error},
    selection::{escape, matches},
    vault::{ItemState, Vault},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    sync::atomic::{AtomicBool, Ordering},
};

/// Montrés au plus. Au-delà, mieux vaut préciser la recherche.
const SHOWN: usize = 200;
/// Gardés au plus pendant la recherche, pour limiter la mémoire.
const HELD: usize = 20_000;
const MAX_LENGTH: usize = 200;

/// Un contenu différent d'un même fichier, ou un dossier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Match {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    /// Dernière modification du fichier.
    pub modified: String,
    pub state: ItemState,
    /// Version la plus récente qui le contient, et le nombre de versions.
    pub version: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Matches {
    pub found: Vec<Match>,
    /// Il y en a d'autres, qui ne sont pas montrés.
    pub more: bool,
}

/// Le texte tapé : une partie du nom, ou un motif avec `*` et `?`.
fn wanted(text: &str) -> Option<String> {
    let text = text.trim();
    let useful = text.chars().filter(|c| !matches!(c, '*' | '?')).count();
    if useful < 2 || text.len() > MAX_LENGTH || text.contains(['/', '\0']) {
        return None;
    }
    Some(if text.contains(['*', '?']) {
        text.to_owned()
    } else {
        format!("*{text}*")
    })
}

fn fold(s: &str) -> String {
    nfc(&s.to_lowercase())
}

/// Le motif tel que restic le comprend. macOS peut garder les accents
/// décomposés : les deux écritures sont cherchées.
fn for_restic(pattern: &str) -> Vec<String> {
    // `escape` double `$` pour un fichier de motifs, pas ici.
    let one = |p: String| escape(&p, true).replace("$$", "$");
    let apart = nfd(pattern);
    let mut all = vec![one(nfc(pattern))];
    if apart != nfc(pattern) {
        all.push(one(apart));
    }
    all
}

impl Vault {
    /// Cherche `text` dans les noms de fichiers et de dossiers, sans tenir
    /// compte des majuscules.
    pub fn search(&self, text: &str, cancel: &AtomicBool) -> Result<Matches, Error> {
        let Some(pattern) = wanted(text) else {
            return Ok(Matches::default());
        };
        let folded = fold(&pattern);
        let versions = self.versions()?;
        // La place d'une version : 0 est la plus récente.
        let order: HashMap<&str, usize> = versions
            .iter()
            .enumerate()
            .map(|(n, v)| (v.id.as_str(), n))
            .collect();
        // Chemin, dossier, taille et date : un contenu. Ensuite, sa version la
        // plus récente et le nombre de versions.
        let mut all: BTreeMap<(String, bool, u64, String), (usize, u32)> = BTreeMap::new();
        let mut more = false;
        let mut keep = |n: usize, e: Entry| {
            if !matches(&folded, &fold(&e.name)) {
                return;
            }
            let folder = e.kind == "dir";
            // La date d'un dossier change avec son contenu : une seule ligne.
            let date = if folder { String::new() } else { e.mtime };
            let key = (e.path, folder, e.size, date);
            if all.len() >= HELD && !all.contains_key(&key) {
                more = true;
                return;
            }
            let seen = all.entry(key).or_insert((n, 0));
            seen.0 = seen.0.min(n);
            seen.1 += 1;
        };
        if let Some(p) = self.plain() {
            for (n, v) in versions.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                p.walk(&v.id, &mut |e| keep(n, e))?;
            }
        } else {
            self.with(|r| {
                r.find(&for_restic(&pattern), cancel, &mut |id, e| {
                    if let Some(n) = order.get(id) {
                        keep(*n, e);
                    }
                })
            })?;
        }
        let mut rows: Vec<_> = all.into_iter().collect();
        // Par nom, puis par endroit; le contenu le plus récent en premier.
        rows.sort_by_cached_key(|((path, ..), (n, _))| {
            let name = path.rsplit('/').next().unwrap_or("");
            (fold(name), path.clone(), *n)
        });
        more |= rows.len() > SHOWN;
        rows.truncate(SHOWN);
        let found = rows
            .into_iter()
            .map(|((path, folder, size, modified), (n, count))| {
                let entry = Entry {
                    name: path.rsplit('/').next().unwrap_or("").to_owned(),
                    kind: if folder { "dir" } else { "file" }.into(),
                    path,
                    size,
                    mtime: modified,
                };
                Match {
                    state: self.state(&entry),
                    folder,
                    size,
                    version: versions[n].id.clone(),
                    count,
                    name: entry.name,
                    path: entry.path,
                    modified: entry.mtime,
                }
            })
            .collect();
        Ok(Matches { found, more })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_text_becomes_a_safe_pattern() {
        assert_eq!(wanted(" Budget ").as_deref(), Some("*Budget*"));
        assert_eq!(wanted("*.xlsx").as_deref(), Some("*.xlsx"));
        for bad in ["", "a", "*?*", "a/b", &"x".repeat(201)] {
            assert_eq!(wanted(bad), None, "{bad:?}");
        }
        assert_eq!(for_restic("*a[1]$*"), ["*a[[]1]$*"]);
        assert_eq!(for_restic("*é*"), ["*é*", "*e\u{301}*"]);
    }
}
