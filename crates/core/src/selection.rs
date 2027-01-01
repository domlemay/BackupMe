//! Ce que l'utilisateur a coché, et sa traduction pour restic.
//!
//! La règle la plus proche décide : cocher un dossier inclut tout ce qu'il
//! contient, y compris ce qui s'y ajoutera, sauf ce qui est décoché dessous.
//! Le calcul de la taille et restic doivent toujours suivre les mêmes règles.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

/// Noms ignorés avec « Ignorer les fichiers temporaires ».
const TEMPORARY_NAMES: &[&str] = &[
    "*.tmp",
    "~$*",
    "Thumbs.db",
    ".DS_Store",
    "$RECYCLE.BIN",
    "System Volume Information",
    ".Trashes",
    ".Trash-*",
    ".Spotlight-V100",
    ".fseventsd",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    /// Vrai pour un élément coché, faux pour un élément décoché.
    pub rules: BTreeMap<PathBuf, bool>,
    pub skip_temporary: bool,
    /// Noms à ignorer partout, avec `*` et `?`.
    #[serde(default)]
    pub skip_names: Vec<String>,
}

/// Entrées à donner à restic.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub sources: Vec<PathBuf>,
    pub excludes: Vec<String>,
    /// Comparés sans tenir compte des majuscules.
    pub name_excludes: Vec<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Size {
    pub files: u64,
    pub bytes: u64,
    /// Part de `bytes` modifiée depuis la date donnée.
    pub newer_bytes: u64,
    /// Éléments que ce compte ne peut pas lire.
    pub unreadable: u64,
}

#[derive(Default)]
struct Node {
    rule: Option<bool>,
    children: BTreeMap<OsString, Node>,
}

impl Node {
    fn has_included(&self) -> bool {
        self.children
            .values()
            .any(|c| c.rule == Some(true) || c.has_included())
    }
}

/// Un nom à ignorer doit rester un simple nom.
pub fn valid_name_pattern(p: &str) -> bool {
    !p.trim().is_empty()
        && p.trim() == p
        && !p.chars().any(|c| c == '/' || c == '\\' || c.is_control())
        && p.chars().any(|c| c != '*' && c != '?')
}

/// Dossiers temporaires de ce compte, ignorés sauf s'ils sont cochés eux-mêmes.
pub fn temporary_folders(home: &Path) -> Vec<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &[
            "AppData/Local/Temp",
            "AppData/Local/Microsoft/Windows/INetCache",
        ]
    } else if cfg!(target_os = "macos") {
        &["Library/Caches", ".Trash", ".cache"]
    } else {
        &[".cache", ".local/share/Trash"]
    };
    names
        .iter()
        .map(|n| n.split('/').fold(home.to_owned(), |p, c| p.join(c)))
        .collect()
}

impl Selection {
    /// Décoche `path`, sauf si l'utilisateur a déjà décidé pour cet élément.
    pub fn exclude_by_default(&mut self, path: PathBuf) {
        self.rules.entry(path).or_insert(false);
    }

    fn names(&self) -> Vec<&str> {
        let builtin: &[&str] = if self.skip_temporary {
            TEMPORARY_NAMES
        } else {
            &[]
        };
        builtin
            .iter()
            .copied()
            .chain(self.skip_names.iter().map(String::as_str))
            .collect()
    }

    /// Le nom à ignorer qui vise ce fichier, s'il y en a un.
    pub(crate) fn skips(&self, name: &str) -> Option<String> {
        let name = name.to_lowercase();
        let mut names = self.names().into_iter();
        names
            .find(|n| matches(&n.to_lowercase(), &name))
            .map(str::to_owned)
    }

    fn tree(&self) -> Node {
        let mut root = Node::default();
        for (path, included) in &self.rules {
            let mut node = &mut root;
            for part in path.components() {
                node = node
                    .children
                    .entry(part.as_os_str().to_owned())
                    .or_default();
            }
            node.rule = Some(*included);
        }
        root
    }

    /// Éléments cochés qui ne sont pas déjà dans un autre élément coché.
    pub fn sources(&self) -> Vec<PathBuf> {
        self.plan().map(|p| p.sources).unwrap_or_default()
    }

    /// Échoue avec le chemin qui ne peut pas être exprimé pour restic.
    pub fn plan(&self) -> Result<Plan, PathBuf> {
        let mut plan = Plan::default();
        find_sources(&self.tree(), &mut PathBuf::new(), &mut plan)?;
        for source in &plan.sources {
            // Limité à chaque source : un nom ignoré ne doit pas viser un
            // dossier parent et vider toute la sauvegarde.
            let base = pattern(source).ok_or_else(|| source.clone())?;
            let base = base.trim_end_matches(['/', '\\']);
            for name in self.names() {
                plan.name_excludes
                    .push(format!("{base}/**/{}", escape(name, true)));
            }
        }
        Ok(plan)
    }

    /// Parcourt les éléments cochés sans suivre les liens. `None` si annulé.
    pub fn measure(&self, since: Option<SystemTime>, cancel: &AtomicBool) -> Option<Size> {
        let mut size = Size::default();
        self.visit(cancel, &mut |_, m| match m {
            Some(m) => size.add(m, since),
            None => size.unreadable += 1,
        })?;
        Some(size)
    }

    /// Appelle `see` pour chaque élément coché, dossiers compris et avant leur
    /// contenu. Sans détails, l'élément ne peut pas être lu. `None` si annulé.
    pub fn visit(
        &self,
        cancel: &AtomicBool,
        see: &mut dyn FnMut(&Path, Option<&fs::Metadata>),
    ) -> Option<()> {
        let names: Vec<String> = self.names().iter().map(|n| n.to_lowercase()).collect();
        let tree = self.tree();
        let mut walk = Walk { names, cancel, see };
        for source in self.sources() {
            let node = source
                .components()
                .try_fold(&tree, |n, c| n.children.get(c.as_os_str()));
            match fs::symlink_metadata(&source) {
                Ok(m) => {
                    (walk.see)(&source, Some(&m));
                    if m.is_dir() {
                        walk.folder(&source, node, true)?;
                    }
                }
                Err(_) => (walk.see)(&source, None),
            }
        }
        Some(())
    }
}

struct Walk<'a> {
    names: Vec<String>,
    cancel: &'a AtomicBool,
    see: &'a mut dyn FnMut(&Path, Option<&fs::Metadata>),
}

impl Size {
    fn add(&mut self, m: &fs::Metadata, since: Option<SystemTime>) {
        if m.is_dir() {
            return;
        }
        self.files += 1;
        if m.is_file() {
            self.bytes += m.len();
            if since.is_some_and(|s| m.modified().is_ok_and(|t| t > s)) {
                self.newer_bytes += m.len();
            }
        }
    }
}

impl Walk<'_> {
    fn folder(&mut self, path: &Path, node: Option<&Node>, included: bool) -> Option<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return None;
        }
        let Ok(entries) = fs::read_dir(path) else {
            (self.see)(path, None);
            return Some(());
        };
        for entry in entries {
            let Ok(entry) = entry else {
                (self.see)(path, None);
                continue;
            };
            let name = entry.file_name();
            let lower = name.to_string_lossy().to_lowercase();
            if self.names.iter().any(|n| matches(n, &lower)) {
                continue;
            }
            let child = node.and_then(|n| n.children.get(&name));
            let included = child.and_then(|c| c.rule).unwrap_or(included);
            if !included && !child.is_some_and(Node::has_included) {
                continue;
            }
            match entry.metadata() {
                Ok(m) if m.is_dir() => {
                    let inner = entry.path();
                    (self.see)(&inner, Some(&m));
                    self.folder(&inner, child, included)?;
                }
                Ok(m) if included => (self.see)(&entry.path(), Some(&m)),
                Ok(_) => {}
                Err(_) => (self.see)(&entry.path(), None),
            }
        }
        Some(())
    }
}

fn find_sources(node: &Node, path: &mut PathBuf, plan: &mut Plan) -> Result<(), PathBuf> {
    for (name, child) in &node.children {
        path.push(name);
        if child.rule == Some(true) {
            plan.sources.push(path.clone());
            find_excludes(child, true, path, plan)?;
        } else {
            find_sources(child, path, plan)?;
        }
        pop(path, name);
    }
    Ok(())
}

/// restic n'entre jamais dans un dossier exclu. Pour garder un élément coché
/// sous un dossier décoché, on exclut donc le contenu, puis on rouvre le chemin.
fn find_excludes(
    node: &Node,
    parent_included: bool,
    path: &mut PathBuf,
    plan: &mut Plan,
) -> Result<(), PathBuf> {
    for (name, child) in &node.children {
        path.push(name);
        let included = child.rule.unwrap_or(parent_included);
        let p = pattern(path).ok_or_else(|| path.clone())?;
        let reopened = !included && child.has_included();
        if !parent_included && (included || reopened) {
            plan.excludes.push(format!("!{p}"));
        }
        if reopened {
            plan.excludes.push(format!("{p}/*"));
        } else if parent_included && !included {
            plan.excludes.push(p);
        }
        find_excludes(child, included, path, plan)?;
        pop(path, name);
    }
    Ok(())
}

/// `PathBuf::pop` ne retire ni la racine ni la lettre du disque.
fn pop(path: &mut PathBuf, last: &OsStr) {
    if !path.pop() {
        let mut parts: Vec<_> = path.components().collect();
        if parts.last().is_some_and(|p| p.as_os_str() == last) {
            parts.pop();
        }
        *path = parts.iter().collect();
    }
}

fn pattern(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    // Le fichier d'exclusions se lit ligne par ligne.
    (!text.contains(['\n', '\r'])).then(|| escape(text, false))
}

/// Prépare un chemin pour un fichier de motifs restic : jokers neutralisés, `$`
/// doublé (restic y remplace les variables) et espaces de bout de ligne gardés.
pub(crate) fn escape(text: &str, keep_wildcards: bool) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '*' | '?' if keep_wildcards => out.push(c),
            '*' | '?' | '[' => {
                out.push('[');
                out.push(c);
                out.push(']');
            }
            '$' => out.push_str("$$"),
            '\\' if !cfg!(windows) => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    if let Some(last) = out.chars().last().filter(|c| c.is_whitespace()) {
        out.truncate(out.len() - last.len_utf8());
        out.push('[');
        out.push(last);
        out.push(']');
    }
    out
}

/// Comparaison avec `*` et `?`, sur des textes déjà en minuscules.
pub(crate) fn matches(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < n.len() {
        if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            i += 1;
            j += 1;
        } else if let Some((si, sj)) = star {
            star = Some((si, sj + 1));
            i = si + 1;
            j = sj + 1;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(root: &Path, rules: &[(&str, bool)]) -> Selection {
        Selection {
            rules: rules.iter().map(|(p, on)| (root.join(p), *on)).collect(),
            ..Selection::default()
        }
    }

    #[test]
    fn name_wildcards() {
        assert!(matches("*.tmp", "a.tmp"));
        assert!(matches("~$*", "~$rapport.docx"));
        assert!(matches("a*b*c", "axxbyybzc"));
        assert!(!matches("*.tmp", "a.tmp.txt"));
        assert!(!matches("a?", "a"));
        assert!(valid_name_pattern("*.iso"));
        for bad in ["", " ", "*", "a/b", "a\\b", "a\nb", " a"] {
            assert!(!valid_name_pattern(bad), "{bad:?}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn plan_reopens_only_what_is_checked() {
        let s = selection(
            Path::new("/h"),
            &[
                ("a", true),
                ("a/x", false),
                ("a/x/y/z", true),
                ("b/c", true),
                ("d", false),
            ],
        );
        let p = s.plan().unwrap();
        assert_eq!(p.sources, [PathBuf::from("/h/a"), "/h/b/c".into()]);
        assert_eq!(
            p.excludes,
            ["/h/a/x/*", "!/h/a/x/y", "/h/a/x/y/*", "!/h/a/x/y/z"]
        );
        assert_eq!(
            selection(Path::new("/"), &[("", true)]).sources(),
            [PathBuf::from("/")]
        );
    }

    #[test]
    #[cfg(unix)]
    fn special_characters_are_neutralised() {
        assert_eq!(escape("/a[1]*?$x\\ ", false), "/a[[]1][*][?]$$x\\\\[ ]");
        assert_eq!(
            selection(Path::new("/h"), &[("a", true), ("a/b\nc", false)]).plan(),
            Err("/h/a/b\nc".into())
        );
    }

    #[test]
    fn measure_follows_the_rules() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        fs::create_dir_all(r.join("a/x/y")).unwrap();
        for (f, n) in [
            ("a/1", 1),
            ("a/x/2", 10),
            ("a/x/y/3", 100),
            ("a/T.TMP", 1000),
        ] {
            fs::write(r.join(f), vec![0; n]).unwrap();
        }
        let mut s = selection(r, &[("a", true), ("a/x", false), ("a/x/y", true)]);
        let go = AtomicBool::new(false);
        assert_eq!(s.measure(None, &go).unwrap().bytes, 1101);
        s.skip_temporary = true;
        let size = s.measure(Some(SystemTime::UNIX_EPOCH), &go).unwrap();
        assert_eq!((size.files, size.bytes, size.newer_bytes), (2, 101, 101));
        go.store(true, Ordering::Relaxed);
        assert_eq!(s.measure(None, &go), None);
    }
}
