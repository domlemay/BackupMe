//! Copies lisibles : les mêmes fichiers et dossiers, à ouvrir sans BackupMe.
//!
//! `Fichiers` montre la dernière sauvegarde. Un fichier changé ou effacé depuis
//! passe dans `Anciennes versions`, sous la date de la dernière version qui
//! l'avait. Le contenu d'une version se trouve donc toujours dans le premier de
//! ces dossiers, à partir de sa date, qui a le fichier; sinon dans `Fichiers`.
//! `backupme` garde la liste des fichiers de chaque version, avec leur empreinte.

use crate::{
    backups::{random_hex, Error},
    restic::{Compared, Problems, Progress, Snapshot, SnapshotSummary, Speed},
    selection::Selection,
    settings::Keep,
    spot::Spot,
};
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use jiff::{tz::TimeZone, Timestamp};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant, UNIX_EPOCH},
};
use unicode_normalization::UnicodeNormalization;

const FILES: &str = "Fichiers";
const OLD: &str = "Anciennes versions";
const DATA: &str = "backupme";
/// Prouve que ce dossier est une copie lisible, et laquelle.
pub(crate) const MARK: &str = "backupme/copie.json";
const INDEX: &str = "backupme/versions.json";
const PARTIAL: &str = ".backupme-partiel";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Kind {
    #[serde(rename = "f")]
    File,
    #[serde(rename = "d")]
    Folder,
    /// Gardé dans la liste seulement : un lien ne se copie pas partout.
    #[serde(rename = "l")]
    Link,
}

/// Un élément d'une version. `path` suit la forme de restic : `/C/Users/…`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Item {
    #[serde(rename = "p")]
    path: String,
    #[serde(rename = "k")]
    kind: Kind,
    #[serde(rename = "s", default)]
    size: u64,
    #[serde(rename = "m", default)]
    seconds: i64,
    #[serde(rename = "n", default)]
    nanos: u32,
    #[serde(rename = "h", default)]
    sum: String,
    /// Droits Unix. Zéro : inconnus.
    #[serde(rename = "x", default)]
    mode: u32,
    #[serde(rename = "t", default)]
    target: String,
}

impl Item {
    fn same(&self, other: &Item) -> bool {
        (self.kind, self.size, self.seconds, self.nanos)
            == (other.kind, other.size, other.seconds, other.nanos)
            && self.target == other.target
    }

    fn is_file(&self) -> bool {
        self.kind == Kind::File
    }
}

type Items = BTreeMap<String, Item>;
/// Fichiers trouvés sous un dossier : chemin relatif et taille.
type Tree = BTreeMap<String, u64>;
/// Dossiers trouvés avec eux.
type Folders = BTreeSet<String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Mark {
    version: u32,
    id: String,
    /// Dossier personnel d'origine, montré sous « Dossier personnel ».
    #[serde(default)]
    home: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    shown: Snapshot,
    /// Nom de sa liste de fichiers, jamais réutilisé.
    list: String,
    /// Suppression commencée, à finir.
    #[serde(default)]
    removing: bool,
}

/// Du plus vieux au plus récent.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Index {
    versions: Vec<Kept>,
}

#[derive(Clone)]
pub struct Plain {
    spot: Spot,
    /// Dossier de travail sur cet ordinateur.
    work: PathBuf,
    /// Un cloud refuse certains noms sans le dire.
    pub cloud: bool,
    pub speed: Speed,
    /// Mo par seconde. Zéro : sans limite.
    pub limit: u32,
}

/// Ce qu'une sauvegarde va faire, calculé avant d'écrire.
pub struct Job {
    index: Index,
    mark: Mark,
    /// Contenu actuel de `Fichiers`, selon les listes.
    now: Items,
    /// Contenu actuel de `Fichiers`, vu sur place.
    there: Tree,
    folders: Folders,
    wanted: Items,
    changed: Vec<(Item, PathBuf)>,
    problems: Problems,
    sources: Vec<String>,
    pub required: u64,
}

pub struct Done {
    pub id: String,
    pub files: u64,
    pub bytes: u64,
    pub added: u64,
    pub problems: Problems,
    pub compared: Compared,
}

fn broken(detail: impl std::fmt::Display) -> Error {
    Error::Other {
        detail: detail.to_string(),
    }
}

fn hold<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn nfc(s: &str) -> String {
    s.nfc().collect()
}

pub(crate) fn nfd(s: &str) -> String {
    s.nfd().collect()
}

/// Un seul nom, qui ne peut mener ailleurs. La liste peut venir d'un disque
/// préparé par quelqu'un d'autre.
fn is_safe(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && !name.contains(['/', '\0'])
        && !(cfg!(windows) && name.contains(['\\', ':']))
}

/// Nom que Windows, OneDrive ou SharePoint refusent.
fn is_refused(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").to_uppercase();
    let numbered = stem.len() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.ends_with(|c: char| c.is_ascii_digit());
    numbered
        || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || name.starts_with(' ')
        || name.ends_with(['.', ' '])
        || name.contains(['"', '*', ':', '<', '>', '?', '|', '\\'])
        || name.chars().any(char::is_control)
}

/// Chemin d'un fichier, écrit comme dans une version. `None` : pas du texte.
pub(crate) fn stored(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    if !cfg!(windows) {
        return Some(text.to_owned());
    }
    let text = text.replace('\\', "/");
    let b = text.as_bytes();
    if b.len() >= 2 && b[1] == b':' {
        return Some(format!(
            "/{}{}",
            b[0] as char,
            text[2..].trim_end_matches('/')
        ));
    }
    Some(text)
}

impl Mark {
    /// Endroit d'un élément sous `Fichiers`. Deux chemins différents n'ont
    /// jamais le même endroit.
    fn place(&self, path: &str) -> String {
        if let Some(home) = self.home.as_deref().filter(|h| h.len() > 1) {
            if let Some(rest) = path.strip_prefix(home) {
                if rest.is_empty() || rest.starts_with('/') {
                    return format!("Dossier personnel{rest}");
                }
            }
        }
        if let Some(rest) = path.strip_prefix("//") {
            return format!("Réseau/{rest}");
        }
        let rest = path.trim_start_matches('/');
        let drive = rest.split('/').next().unwrap_or("");
        // `/C/…` vient de Windows. Ailleurs, un dossier d'une seule lettre à la
        // racine y ressemble, sans jamais se confondre avec un autre.
        if drive.len() == 1 && drive.as_bytes()[0].is_ascii_alphabetic() {
            return format!("Disque {rest}");
        }
        format!("Ordinateur/{rest}")
            .trim_end_matches('/')
            .to_owned()
    }
}

fn check_index(i: &Index) -> Result<(), Error> {
    let bad = |k: &Kept| !is_safe(&k.shown.id) || !is_safe(&k.list);
    match i.versions.iter().any(bad) {
        true => Err(broken("la liste des versions est abîmée")),
        false => Ok(()),
    }
}

fn read_items(source: impl Read) -> Result<Items, Error> {
    let mut all = Items::new();
    for line in BufReader::new(source).lines() {
        let item: Item = serde_json::from_str(&line?).map_err(broken)?;
        let names = item.path.trim_start_matches('/');
        if !item.path.starts_with('/') || !(names.is_empty() || names.split('/').all(is_safe)) {
            return Err(broken("la liste des fichiers est abîmée"));
        }
        all.insert(item.path.clone(), item);
    }
    Ok(all)
}

fn write_items<'a>(items: impl Iterator<Item = &'a Item>) -> Result<Vec<u8>, Error> {
    let mut out = GzEncoder::new(Vec::new(), Compression::default());
    for i in items {
        serde_json::to_writer(&mut out, i).map_err(broken)?;
        out.write_all(b"\n")?;
    }
    Ok(out.finish()?)
}

/// Remplace un petit fichier d'un seul coup.
fn replace(to: &Spot, name: &str, content: &[u8]) -> Result<(), Error> {
    let part = to.join(&format!("{name}{PARTIAL}"));
    part.write(content)?;
    part.rename(&to.join(name))
}

/// Tous les fichiers sous `root`. Les restes d'une copie coupée sont effacés.
fn walk(root: &Spot) -> Result<Tree, Error> {
    walk_all(root).map(|(files, _)| files)
}

fn walk_all(root: &Spot) -> Result<(Tree, Folders), Error> {
    let (mut all, mut folders) = (Tree::new(), Folders::new());
    let mut level = vec![String::new()];
    while !level.is_empty() {
        let spots: Vec<Spot> = level
            .iter()
            .map(|f| {
                if f.is_empty() {
                    root.clone()
                } else {
                    root.join(f)
                }
            })
            .collect();
        let found = Spot::children_of(&spots)?;
        let mut next = Vec::new();
        for (folder, children) in level.iter().zip(found) {
            for c in children {
                let path = match folder.as_str() {
                    "" => c.name,
                    f => format!("{f}/{}", c.name),
                };
                if c.folder {
                    folders.insert(path.clone());
                    next.push(path);
                } else if path.ends_with(PARTIAL) {
                    root.join(&path).remove_file()?;
                } else {
                    all.insert(path, c.size);
                }
            }
        }
        level = next;
    }
    Ok((all, folders))
}

/// `path` dans `tree`. Certains disques réécrivent les accents autrement.
struct Names<'a> {
    tree: &'a Tree,
    other: HashMap<String, &'a str>,
}

impl<'a> Names<'a> {
    fn new(tree: &'a Tree) -> Self {
        let other = tree
            .keys()
            .filter(|k| !k.is_ascii())
            .map(|k| (nfc(k), k.as_str()))
            .collect();
        Self { tree, other }
    }

    fn size(&self, path: &str) -> Option<u64> {
        self.tree.get(path).copied().or_else(|| {
            let k = self.other.get(&nfc(path))?;
            self.tree.get(*k).copied()
        })
    }
}

/// Fait `f` pour chaque élément, à plusieurs. S'arrête à la première erreur.
/// `tick` est appelé régulièrement, dans le fil de l'appelant.
fn each<T: Sync>(
    items: &[T],
    workers: usize,
    f: impl Fn(&T) -> Result<(), Error> + Sync,
    tick: &mut dyn FnMut(),
) -> Result<(), Error> {
    let (next, stop) = (AtomicUsize::new(0), AtomicBool::new(false));
    let first: Mutex<Option<Error>> = Mutex::new(None);
    thread::scope(|s| {
        let all: Vec<_> = (0..workers.min(items.len()))
            .map(|_| {
                s.spawn(|| {
                    while !stop.load(Ordering::Relaxed) {
                        let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) else {
                            return;
                        };
                        if let Err(e) = f(item) {
                            stop.store(true, Ordering::Relaxed);
                            hold(&first).get_or_insert(e);
                        }
                    }
                })
            })
            .collect();
        let mut told = Instant::now();
        while all.iter().any(|t| !t.is_finished()) {
            thread::sleep(Duration::from_millis(5));
            if told.elapsed() > Duration::from_millis(250) {
                told = Instant::now();
                tick();
            }
        }
    });
    tick();
    let failed = hold(&first).take();
    failed.map_or(Ok(()), Err)
}

/// Respecte le débit demandé, tous fils confondus.
struct Pace {
    per_second: f64,
    next: Mutex<Instant>,
}

impl Pace {
    fn new(limit: u32) -> Self {
        Self {
            per_second: f64::from(limit) * 1e6,
            next: Mutex::new(Instant::now()),
        }
    }

    fn spend(&self, bytes: usize) {
        if self.per_second == 0.0 {
            return;
        }
        let now = Instant::now();
        let until = {
            let mut next = hold(&self.next);
            *next = (*next).max(now) + Duration::from_secs_f64(bytes as f64 / self.per_second);
            *next
        };
        thread::sleep(until.saturating_duration_since(now));
    }
}

/// Une erreur de lecture concerne un fichier; une erreur d'écriture, tout.
enum Trouble {
    Reading(io::Error),
    Writing(Error),
}

/// Lit tout et rend la taille et l'empreinte.
fn pour(
    from: &mut dyn Read,
    cancel: &AtomicBool,
    each: &mut dyn FnMut(&[u8]) -> Result<(), Error>,
) -> Result<(u64, String), Trouble> {
    let mut buffer = vec![0; 1 << 18];
    let (mut size, mut sum) = (0, Sha256::new());
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Trouble::Writing(Error::Cancelled));
        }
        let n = match from.read(&mut buffer) {
            Ok(0) => return Ok((size, hex(&sum.finalize()))),
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Trouble::Reading(e)),
        };
        size += n as u64;
        sum.update(&buffer[..n]);
        each(&buffer[..n]).map_err(Trouble::Writing)?;
    }
}

/// Empreinte d'un fichier. `None` s'il n'existe pas.
fn sum_of(file: &Spot, cancel: &AtomicBool, on: &AtomicU64) -> Result<Option<String>, Error> {
    if !file.exists()? {
        return Ok(None);
    }
    let mut count = |b: &[u8]| {
        on.fetch_add(b.len() as u64, Ordering::Relaxed);
        Ok(())
    };
    match pour(&mut *file.reader()?, cancel, &mut count) {
        Ok((_, sum)) => Ok(Some(sum)),
        Err(Trouble::Reading(e)) => Err(e.into()),
        Err(Trouble::Writing(e)) => Err(e),
    }
}

/// Dossiers déjà créés pendant ce travail.
#[derive(Default)]
struct Made(Mutex<HashSet<String>>);

impl Made {
    fn folder(&self, root: &Spot, path: &str) -> Result<(), Error> {
        // Gardé pendant la création : deux fils ne créent pas le même dossier.
        let mut made = hold(&self.0);
        if !made.contains(path) {
            root.join(path).create_folder()?;
            made.insert(path.to_owned());
        }
        Ok(())
    }

    fn above(&self, root: &Spot, path: &str) -> Result<(), Error> {
        match path.rsplit_once('/') {
            Some((up, _)) => self.folder(root, up),
            None => Ok(()),
        }
    }
}

fn part_name() -> Result<String, Error> {
    Ok(format!("{}{PARTIAL}", random_hex(6)?))
}

fn beside(path: &str, name: &str) -> String {
    match path.rsplit_once('/') {
        Some((up, _)) => format!("{up}/{name}"),
        None => name.to_owned(),
    }
}

fn old(version: &str, place: &str) -> String {
    format!("{OLD}/{version}/{place}")
}

fn current(place: &str) -> String {
    format!("{FILES}/{place}")
}

/// Versions à effacer, comme le ferait restic : tout le dernier jour, puis une
/// par jour, par semaine et par mois. `times` va du plus récent au plus vieux.
fn surplus(times: &[Timestamp], keep: Keep, zone: &TimeZone) -> Vec<usize> {
    let Some(last) = times.first() else {
        return Vec::new();
    };
    let kept: BTreeSet<usize> = match keep {
        Keep::All => return Vec::new(),
        Keep::Last => [0].into(),
        Keep::History => {
            let mut kept: BTreeSet<usize> = times
                .iter()
                .enumerate()
                .filter(|(_, t)| last.duration_since(**t).as_hours() < 24)
                .map(|(i, _)| i)
                .collect();
            let day = |t: &Timestamp| t.to_zoned_datetime(zone.clone()).date();
            type Key<'a> = &'a dyn Fn(&Timestamp) -> String;
            let rules: [(usize, Key); 3] = [
                (7, &|t| day(t).to_string()),
                (4, &|t| {
                    let w = day(t).iso_week_date();
                    format!("{}-{}", w.year(), w.week())
                }),
                (12, &|t| format!("{}-{}", day(t).year(), day(t).month())),
            ];
            for (most, key) in rules {
                let mut seen = Vec::new();
                for (i, t) in times.iter().enumerate() {
                    let k = key(t);
                    if seen.last() != Some(&k) && seen.len() < most {
                        seen.push(k);
                        kept.insert(i);
                    }
                }
            }
            kept
        }
    };
    (0..times.len()).filter(|i| !kept.contains(i)).collect()
}

/// Nom de dossier d'une version, lisible et trié par date.
fn version_name(at: Timestamp, taken: &Index) -> String {
    let base = at
        .to_zoned_datetime(TimeZone::system())
        .strftime("%Y-%m-%d %Hh%M")
        .to_string();
    // Jamais un nom libéré par une version effacée : l'ordre des noms suit celui
    // des sauvegardes.
    let last = taken.versions.iter().filter_map(|v| {
        let rest = v.shown.id.strip_prefix(&base)?;
        match rest {
            "" => Some(1),
            r => r.strip_prefix(" (")?.strip_suffix(')')?.parse::<u32>().ok(),
        }
    });
    match last.max() {
        None => base,
        Some(n) => format!("{base} ({})", n + 1),
    }
}

fn describe(path: &Path, m: &fs::Metadata) -> Option<Item> {
    let kind = if m.is_dir() {
        Kind::Folder
    } else if m.is_symlink() {
        Kind::Link
    } else if m.is_file() {
        Kind::File
    } else {
        // Une prise ou un tuyau n'a pas de contenu à garder.
        return None;
    };
    let mut item = Item {
        path: stored(path)?,
        kind,
        size: 0,
        seconds: 0,
        nanos: 0,
        sum: String::new(),
        mode: 0,
        target: String::new(),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        item.mode = m.permissions().mode() & 0o777;
    }
    if kind == Kind::File {
        item.size = m.len();
        let t = m.modified().ok().and_then(|t| Timestamp::try_from(t).ok());
        if let Some(t) = t {
            // La partie sous la seconde reste positive, même avant 1970.
            let n = t.as_nanosecond();
            item.seconds = n.div_euclid(1_000_000_000) as i64;
            item.nanos = n.rem_euclid(1_000_000_000) as u32;
        }
    }
    if kind == Kind::Link {
        item.target = fs::read_link(path).ok()?.to_str()?.to_owned();
    }
    Some(item)
}

fn stamp(file: &File, item: &Item) {
    let nanos = Duration::from_nanos(item.nanos.into());
    let at = if item.seconds >= 0 {
        UNIX_EPOCH.checked_add(Duration::from_secs(item.seconds.unsigned_abs()))
    } else {
        UNIX_EPOCH.checked_sub(Duration::from_secs(item.seconds.unsigned_abs()))
    };
    if let Some(t) = at.and_then(|t| t.checked_add(nanos)) {
        let _ = file.set_modified(t);
    }
}

/// Éléments de `all` sous `folder`, lui compris.
fn under<'a>(all: &'a Items, folder: &str) -> impl Iterator<Item = &'a Item> {
    let inside = format!("{}/", folder.trim_end_matches('/'));
    let itself = all.get(folder).filter(|_| folder != "/");
    itself.into_iter().chain(
        all.range(inside.clone()..)
            .take_while(move |(p, _)| p.starts_with(&inside))
            .map(|(_, i)| i)
            .filter(|i| i.path != "/"),
    )
}

/// Prépare un dossier vide à recevoir des copies lisibles.
pub(crate) fn init(folder: &Spot, home: Option<&Path>) -> Result<(), Error> {
    let mark = Mark {
        version: 1,
        id: random_hex(16)?,
        home: home.and_then(stored),
    };
    for f in [DATA, FILES] {
        folder.join(f).create_folder()?;
    }
    folder
        .join(MARK)
        .write(&serde_json::to_vec_pretty(&mark).map_err(broken)?)
}

impl Plain {
    pub fn new(spot: Spot, work: PathBuf) -> Self {
        Self {
            spot,
            work,
            cloud: false,
            speed: Speed::default(),
            limit: 0,
        }
    }

    fn workers(&self) -> usize {
        match (&self.spot, self.speed) {
            // Presque tout le temps y passe à attendre le serveur.
            (Spot::Server(..), _) => 8,
            (_, Speed::Quiet) => 1,
            (_, Speed::Normal) => 2,
            (_, Speed::Max) => 4,
        }
    }

    fn mark(&self) -> Result<Mark, Error> {
        let content = self.spot.join(MARK).read()?.ok_or(Error::VaultMissing)?;
        let m: Mark = serde_json::from_slice(&content).map_err(broken)?;
        if m.version != 1 {
            return Err(broken(
                "cette copie vient d'une version plus récente de BackupMe",
            ));
        }
        if !is_safe(&m.id) {
            return Err(broken("la copie est abîmée"));
        }
        Ok(m)
    }

    /// Un index absent veut dire : aucune version. Le dossier, lui, est vérifié.
    fn index(&self) -> Result<Index, Error> {
        match self.spot.join(INDEX).read()? {
            None => self.mark().map(|_| Index::default()),
            Some(b) => {
                let i = serde_json::from_slice(&b).map_err(broken)?;
                check_index(&i)?;
                Ok(i)
            }
        }
    }

    fn save_index(&self, i: &Index) -> Result<(), Error> {
        let content = serde_json::to_vec(i).map_err(broken)?;
        replace(&self.spot, INDEX, &content)
    }

    fn list_place(k: &Kept) -> String {
        format!("{DATA}/{}.jsonl.gz", k.list)
    }

    /// Liste d'une version. Celle d'un serveur est gardée ici pour ne pas la
    /// demander à chaque dossier ouvert.
    fn items(&self, k: &Kept) -> Result<Items, Error> {
        let file = self.spot.join(&Self::list_place(k));
        let kept = match &self.spot {
            Spot::Server(..) => Some(self.work.join(format!("{}.jsonl.gz", k.list))),
            Spot::Disk(_) => None,
        };
        if let Some(Ok(all)) = kept
            .as_ref()
            .and_then(|p| File::open(p).ok())
            .map(|f| read_items(GzDecoder::new(f)))
        {
            return Ok(all);
        }
        let content = file
            .read()?
            .ok_or_else(|| broken(format!("la liste de {} manque", k.shown.id)))?;
        let all = read_items(GzDecoder::new(&content[..]))?;
        if let Some(p) = kept {
            let _ = fs::create_dir_all(&self.work).and_then(|()| fs::write(p, &content));
        }
        Ok(all)
    }

    pub fn versions(&self) -> Result<Vec<Snapshot>, Error> {
        let all = self.index()?.versions;
        Ok(all
            .into_iter()
            .filter(|k| !k.removing)
            .map(|k| k.shown)
            .collect())
    }

    fn find<'a>(index: &'a Index, id: &str) -> Result<(usize, &'a Kept), Error> {
        let mut all = index.versions.iter().enumerate();
        all.find(|(_, k)| k.shown.id == id && !k.removing)
            .ok_or(Error::NotFound)
    }

    /// Contenu direct de `folder`, ou les éléments choisis s'il est vide.
    pub fn browse(&self, id: &str, folder: &str) -> Result<Vec<crate::restic::Entry>, Error> {
        let index = self.index()?;
        let (_, k) = Self::find(&index, id)?;
        let all = self.items(k)?;
        let found: Vec<&Item> = if folder.is_empty() {
            k.shown
                .paths
                .iter()
                .filter_map(|p| all.get(&stored(Path::new(p))?))
                .collect()
        } else {
            let depth = folder.trim_end_matches('/').len() + 1;
            under(&all, folder)
                .filter(|i| i.path.len() > depth && !i.path[depth..].contains('/'))
                .collect()
        };
        Ok(found.into_iter().map(entry).collect())
    }

    /// Chaque élément d'une version.
    pub(crate) fn walk(
        &self,
        id: &str,
        on_entry: &mut dyn FnMut(crate::restic::Entry),
    ) -> Result<(), Error> {
        let index = self.index()?;
        let (_, k) = Self::find(&index, id)?;
        self.items(k)?.values().map(entry).for_each(on_entry);
        Ok(())
    }

    /// Relit des fichiers de la dernière version. Rend ceux qui sont abîmés.
    pub(crate) fn read_back(
        &self,
        paths: &[&str],
        cancel: &AtomicBool,
    ) -> Result<Vec<String>, Error> {
        let (index, mark) = (self.index()?, self.mark()?);
        let all = index
            .versions
            .last()
            .map_or(Ok(Items::new()), |k| self.items(k))?;
        let mine: Vec<(String, Item)> = paths
            .iter()
            .filter_map(|p| all.get(*p))
            .map(|i| (current(&mark.place(&i.path)), i.clone()))
            .collect();
        let bad = self.verify(&mine, cancel, &mut |_, _| {})?;
        Ok(bad.into_iter().map(|(_, i)| i.path.clone()).collect())
    }

    /// Avancement d'une sauvegarde coupée, gardé sur cet ordinateur.
    fn trace(&self, mark: &Mark) -> PathBuf {
        self.work.join(format!("{}.en-cours", mark.id))
    }

    /// Compare les fichiers choisis à la dernière version. N'écrit rien, sauf
    /// pour finir une suppression coupée.
    pub fn prepare(&self, selection: &Selection, cancel: &AtomicBool) -> Result<Job, Error> {
        let mark = self.mark()?;
        self.finish_removals(cancel)?;
        let index = self.index()?;
        let last = index.versions.last();
        let mut now = last.map_or(Ok(Items::new()), |k| self.items(k))?;
        // Ce que la dernière tentative a déjà copié.
        if let Ok(f) = File::open(self.trace(&mark)) {
            let mut lines = BufReader::new(f).lines();
            let from = lines.next().and_then(Result::ok);
            if from.as_deref() == Some(last.map_or("", |k| &k.list)) {
                for line in lines.map_while(Result::ok) {
                    // La dernière ligne peut être coupée.
                    let Ok(i) = serde_json::from_str::<Item>(&line) else {
                        break;
                    };
                    now.insert(i.path.clone(), i);
                }
            }
        }
        let (there, folders) = walk_all(&self.spot.join(FILES))?;

        let mut problems = Problems::default();
        let mut found: Vec<(Item, PathBuf)> = Vec::new();
        let mut unread: Vec<PathBuf> = Vec::new();
        selection
            .visit(cancel, &mut |path, meta| match meta {
                Some(m) if m.is_dir() || m.is_file() || m.is_symlink() => match describe(path, m) {
                    Some(i) => found.push((i, path.to_owned())),
                    None => unread.push(path.to_owned()),
                },
                Some(_) => {}
                None => unread.push(path.to_owned()),
            })
            .ok_or(Error::Cancelled)?;
        let mut wanted = Items::new();
        let mut changed = Vec::new();
        let folds = self.folds_case()?;
        let mut taken: HashSet<String> = HashSet::new();
        let names = Names::new(&there);
        for (mut item, path) in found {
            let place = mark.place(&item.path);
            // Deux noms que ce disque ne distingue pas : le second écraserait
            // le premier.
            if folds && !taken.insert(nfc(&place).to_lowercase()) {
                problems.refuse(path.display().to_string());
                continue;
            }
            let refused = path.file_name().and_then(|n| n.to_str());
            if self.cloud && refused.is_some_and(is_refused) {
                problems.refuse(path.display().to_string());
            }
            if item.is_file() {
                let here = names.size(&place) == Some(item.size);
                match now.get(&item.path).filter(|n| here && n.same(&item)) {
                    Some(n) => item.sum.clone_from(&n.sum),
                    None => changed.push((item.clone(), path)),
                }
            }
            wanted.insert(item.path.clone(), item);
        }
        // Un élément illisible aujourd'hui garde sa dernière copie.
        for p in unread {
            problems.add(p.display().to_string());
            for i in stored(&p).iter().flat_map(|s| under(&now, s)) {
                wanted.entry(i.path.clone()).or_insert_with(|| i.clone());
            }
        }
        let required = changed.iter().map(|(i, _)| i.size).sum();
        let sources = selection
            .sources()
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        Ok(Job {
            index,
            mark,
            now,
            there,
            folders,
            wanted,
            changed,
            problems,
            sources,
            required,
        })
    }

    /// Même travail, après un ménage des vieilles versions.
    pub fn refresh(&self, mut job: Job) -> Result<Job, Error> {
        job.index = self.index()?;
        Ok(job)
    }

    /// Ce disque confond-il `A` et `a` ?
    fn folds_case(&self) -> Result<bool, Error> {
        let data = self.spot.join(DATA);
        let probe = data.join(&format!("Casse{PARTIAL}"));
        probe.write(b"")?;
        let folds = data.join(&format!("cASSE{PARTIAL}")).exists()?;
        probe.remove_file()?;
        Ok(folds)
    }

    /// Met `place` de côté sous la dernière version, qui l'avait. `false` s'il
    /// n'appartient à aucune version.
    fn retire(&self, version: Option<&Kept>, place: &str, made: &Made) -> Result<(), Error> {
        let now = self.spot.join(&current(place));
        if let Some(k) = version {
            let to = old(&k.shown.id, place);
            // Déjà là : le fichier actuel vient d'une sauvegarde coupée.
            if !self.spot.join(&to).exists()? {
                made.above(&self.spot, &to)?;
                return now.rename(&self.spot.join(&to));
            }
        }
        now.remove_file()
    }

    pub fn backup(
        &self,
        job: Job,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Done, Error> {
        let Job {
            mut index,
            mark,
            now,
            there,
            folders,
            mut wanted,
            changed,
            problems,
            sources,
            required,
        } = job;
        let started = Timestamp::now();
        let last = index.versions.last().cloned();
        let of_last = last.as_ref().map_or(Ok(Items::new()), |k| self.items(k))?;
        let names = Names::new(&there);
        let made = Made::default();
        // Un fichier dont la taille a changé sur place n'est plus celui de la
        // dernière version : il ne doit pas en prendre le nom.
        let owner = |path: &str, place: &str| {
            let i = of_last.get(path).filter(|i| i.is_file());
            last.as_ref()
                .filter(|_| i.is_some_and(|i| names.size(place) == Some(i.size)))
        };

        // Les disparus d'abord : un nouveau venu peut prendre leur nom.
        let gone: Vec<&Item> = now
            .values()
            .filter(|i| wanted.get(&i.path).is_none_or(|w| w.kind != i.kind))
            .collect();
        let gone_files: Vec<&&Item> = gone.iter().filter(|i| i.is_file()).collect();
        each(
            &gone_files,
            self.workers(),
            |i| {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Error::Cancelled);
                }
                let place = mark.place(&i.path);
                match names.size(&place) {
                    Some(_) => self.retire(owner(&i.path, &place), &place, &made),
                    None => Ok(()),
                }
            },
            &mut || {},
        )?;
        // Les plus profonds d'abord. Un dossier où quelqu'un a ajouté un fichier reste.
        for i in gone.iter().rev().filter(|i| i.kind == Kind::Folder) {
            self.spot
                .join(&current(&mark.place(&i.path)))
                .remove_empty_folder();
        }

        let problems = Mutex::new(problems);
        let results: Mutex<Vec<(String, Option<Item>)>> = Mutex::new(Vec::new());
        fs::create_dir_all(&self.work)?;
        let trace = {
            let path = self.trace(&mark);
            let head = last.as_ref().map_or("", |k| &k.list);
            // Ce que la tentative précédente a fait reste vrai.
            let known = fs::read_to_string(&path).unwrap_or_default();
            let mut f = if known.lines().next() == Some(head) {
                let mut f = File::options().append(true).open(&path)?;
                // Une ligne coupée ne doit pas avaler la suivante.
                if !known.ends_with('\n') {
                    f.write_all(b"\n")?;
                }
                f
            } else {
                let mut f = File::create(&path)?;
                writeln!(f, "{head}")?;
                f
            };
            f.flush()?;
            Mutex::new(f)
        };
        let (bytes, files) = (AtomicU64::new(0), AtomicU64::new(0));
        let pace = Pace::new(self.limit);
        let total_files = changed.len() as u64;
        let mut tick = || {
            let done = bytes.load(Ordering::Relaxed);
            on_progress(Progress {
                percent_done: match required {
                    0 => 1.0,
                    r => (done as f64 / r as f64).min(1.0),
                },
                total_files,
                files_done: files.load(Ordering::Relaxed),
                total_bytes: required,
                bytes_done: done.min(required),
                closing: false,
            });
        };
        tick();
        let copy = |(item, from): &(Item, PathBuf)| -> Result<(), Error> {
            let place = mark.place(&item.path);
            let to = current(&place);
            let done = self.copy_in(from, item, &to, &made, cancel, &mut |n| {
                bytes.fetch_add(n as u64, Ordering::Relaxed);
                pace.spend(n);
            });
            files.fetch_add(1, Ordering::Relaxed);
            let (part, item) = match done {
                Ok(v) => v,
                Err(Trouble::Reading(_)) => {
                    hold(&problems).add(from.display().to_string());
                    hold(&results).push((item.path.clone(), None));
                    return Ok(());
                }
                Err(Trouble::Writing(Error::InvalidName)) => {
                    hold(&problems).refuse(from.display().to_string());
                    hold(&results).push((item.path.clone(), None));
                    return Ok(());
                }
                Err(Trouble::Writing(e)) => return Err(e),
            };
            if names.size(&place).is_some() {
                let known = now.get(&item.path).is_some_and(Item::is_file);
                self.retire(owner(&item.path, &place).filter(|_| known), &place, &made)?;
            }
            match part.rename(&self.spot.join(&to)) {
                // Certains disques ne refusent un nom qu'ici.
                Err(Error::InvalidName) => {
                    let _ = part.remove_file();
                    hold(&problems).refuse(from.display().to_string());
                    hold(&results).push((item.path.clone(), None));
                    return Ok(());
                }
                other => other?,
            }
            let mut line = serde_json::to_vec(&item).map_err(broken)?;
            line.push(b'\n');
            hold(&trace).write_all(&line)?;
            hold(&results).push((item.path.clone(), Some(item)));
            Ok(())
        };
        each(&changed, self.workers(), copy, &mut tick)?;

        for (path, item) in hold(&results).drain(..) {
            match item.or_else(|| {
                // Illisible : la copie d'avant reste, si elle est encore là.
                let i = now.get(&path).filter(|i| i.is_file())?;
                (names.size(&mark.place(&path)) == Some(i.size)).then(|| i.clone())
            }) {
                Some(i) => wanted.insert(path, i),
                None => wanted.remove(&path),
            };
        }
        for i in wanted.values().filter(|i| i.kind == Kind::Folder) {
            let place = mark.place(&i.path);
            if folders.contains(&place) {
                continue;
            }
            let made = made.folder(&self.spot, &current(&place));
            if let Err(e) = made {
                match e {
                    Error::InvalidName => hold(&problems).refuse(i.path.clone()),
                    e => return Err(e),
                }
            }
        }

        let (mut count, mut size) = (0, 0);
        let mut compared = Compared::default();
        let known: HashSet<_> = of_last.values().map(|i| &i.sum).collect();
        for i in wanted.values().filter(|i| i.is_file()) {
            count += 1;
            size += i.size;
            if of_last.get(&i.path).is_some_and(|o| o.sum == i.sum) {
                compared.same += 1;
            } else if !known.contains(&i.sum) {
                compared.fresh += 1;
            }
        }
        let added = bytes.into_inner();
        let kept = Kept {
            shown: Snapshot {
                id: version_name(started, &index),
                time: started.to_string(),
                hostname: sysinfo::System::host_name().unwrap_or_default(),
                paths: sources,
                summary: SnapshotSummary {
                    total_files_processed: count,
                    total_bytes_processed: size,
                    data_added_packed: added,
                },
            },
            list: random_hex(8)?,
            removing: false,
        };
        self.spot
            .join(&Self::list_place(&kept))
            .write(&write_items(wanted.values())?)?;
        let id = kept.shown.id.clone();
        index.versions.push(kept);
        self.save_index(&index)?;
        // Fermé avant d'être effacé : Windows l'exige.
        drop(trace);
        let _ = fs::remove_file(self.trace(&mark));
        Ok(Done {
            id,
            files: count,
            bytes: size,
            added,
            problems: problems
                .into_inner()
                .unwrap_or_else(PoisonError::into_inner),
            compared,
        })
    }

    /// Copie un fichier choisi sous un nom de passage, à côté de sa place.
    fn copy_in(
        &self,
        from: &Path,
        item: &Item,
        to: &str,
        made: &Made,
        cancel: &AtomicBool,
        on_bytes: &mut dyn FnMut(usize),
    ) -> Result<(Spot, Item), Trouble> {
        let mut source = File::open(from).map_err(Trouble::Reading)?;
        // Un nom refusé se voit avant de copier pour rien.
        made.above(&self.spot, to).map_err(Trouble::Writing)?;
        if let Spot::Disk(p) = self.spot.join(to) {
            if let Err(e) = fs::symlink_metadata(p) {
                if is_name_error(&e) {
                    return Err(Trouble::Writing(Error::InvalidName));
                }
            }
        }
        let name = part_name().map_err(Trouble::Writing)?;
        let part = self.spot.join(&beside(to, &name));
        let mut out = part.writer().map_err(Trouble::Writing)?;
        let poured = pour(&mut source, cancel, &mut |b| {
            out.write_all(b)?;
            on_bytes(b.len());
            Ok(())
        });
        let result = poured.and_then(|(size, sum)| {
            if let crate::spot::Writer::Disk(f) = &out {
                stamp(f, item);
            }
            out.finish().map_err(Trouble::Writing)?;
            Ok(Item {
                size,
                sum,
                ..item.clone()
            })
        });
        match result {
            Ok(i) => Ok((part, i)),
            Err(e) => {
                let _ = part.remove_file();
                Err(e)
            }
        }
    }

    /// Endroit de chaque fichier de la version `at`.
    fn locate<'a>(
        &self,
        index: &Index,
        at: usize,
        mark: &Mark,
        items: impl Iterator<Item = &'a Item>,
    ) -> Result<Vec<(&'a Item, Option<String>)>, Error> {
        let mut left: Vec<(&Item, String)> = items
            .filter(|i| i.is_file())
            .map(|i| (i, mark.place(&i.path)))
            .collect();
        let mut out = Vec::new();
        for k in &index.versions[at..] {
            let tree = walk(&self.spot.join(OLD).join(&k.shown.id))?;
            if tree.is_empty() {
                continue;
            }
            let names = Names::new(&tree);
            left.retain(|(i, place)| {
                let here = names.size(place).is_some();
                if here {
                    out.push((*i, Some(old(&k.shown.id, place))));
                }
                !here
            });
        }
        // `Fichiers` peut être grand : seulement pour ce qui y est cherché.
        for (i, place) in left {
            out.push((i, Some(current(&place))));
        }
        Ok(out)
    }

    /// Écrit dans `to` les éléments `names` du dossier `parent`, ou tout son
    /// contenu si la liste est vide. Chaque fichier est vérifié.
    #[allow(clippy::too_many_arguments)]
    pub fn fetch(
        &self,
        id: &str,
        parent: &str,
        names: &[String],
        to: &Path,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Problems, Error> {
        let mark = self.mark()?;
        let index = self.index()?;
        let (at, k) = Self::find(&index, id)?;
        let all = self.items(k)?;
        let base = parent.trim_end_matches('/');
        let mut chosen: Vec<&Item> = Vec::new();
        if names.is_empty() {
            chosen.extend(under(&all, parent).filter(|i| i.path != parent));
        }
        for n in names {
            chosen.extend(under(&all, &format!("{base}/{n}")));
        }
        let target = |i: &Item| {
            i.path[base.len()..]
                .split('/')
                .filter(|n| !n.is_empty())
                .fold(to.to_owned(), |p, n| p.join(n))
        };
        for i in chosen.iter().filter(|i| i.kind == Kind::Folder) {
            fs::create_dir_all(target(i))?;
        }
        let files = self.locate(&index, at, &mark, chosen.iter().copied())?;
        let total: u64 = files.iter().map(|(i, _)| i.size).sum();
        let (bytes, count) = (AtomicU64::new(0), AtomicU64::new(0));
        let problems = Mutex::new(Problems::default());
        let mut tick = || {
            let done = bytes.load(Ordering::Relaxed).min(total);
            on_progress(Progress {
                percent_done: match total {
                    0 => 1.0,
                    t => done as f64 / t as f64,
                },
                total_files: files.len() as u64,
                files_done: count.load(Ordering::Relaxed),
                total_bytes: total,
                bytes_done: done,
                closing: false,
            });
        };
        let give = |(i, from): &(&Item, Option<String>)| -> Result<(), Error> {
            let to = target(i);
            let good = match from {
                Some(f) => self.copy_out(i, &self.spot.join(f), &to, cancel, &bytes)?,
                None => false,
            };
            count.fetch_add(1, Ordering::Relaxed);
            if !good {
                hold(&problems).add(to.display().to_string());
            }
            Ok(())
        };
        each(&files, self.workers(), give, &mut tick)?;
        let mut problems = problems
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        // Les liens en dernier : aucun fichier ne doit être écrit à travers eux.
        for i in chosen.iter().filter(|i| i.kind == Kind::Link) {
            let to = target(i);
            if make_link(&i.target, &to).is_err() {
                problems.add(to.display().to_string());
            }
        }
        Ok(problems)
    }

    /// `false` si la copie manque ou n'est plus celle qui a été enregistrée.
    fn copy_out(
        &self,
        item: &Item,
        from: &Spot,
        to: &Path,
        cancel: &AtomicBool,
        bytes: &AtomicU64,
    ) -> Result<bool, Error> {
        if !from.exists()? {
            return Ok(false);
        }
        let folder = to.parent().ok_or(Error::NotFound)?;
        fs::create_dir_all(folder)?;
        let mut source = from.reader()?;
        let mut out = tempfile::Builder::new()
            .prefix(".backupme-")
            .tempfile_in(folder)?;
        let poured = pour(&mut *source, cancel, &mut |b| {
            out.write_all(b)?;
            bytes.fetch_add(b.len() as u64, Ordering::Relaxed);
            Ok(())
        });
        match poured {
            Ok((_, sum)) if sum == item.sum => {}
            Ok(_) => return Ok(false),
            Err(Trouble::Reading(e)) if self.spot.exists()? => {
                eprintln!("{} : {e}", to.display());
                return Ok(false);
            }
            Err(Trouble::Reading(_)) => return Err(Error::VaultMissing),
            Err(Trouble::Writing(e)) => return Err(e),
        }
        stamp(out.as_file(), item);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = if item.mode == 0 { 0o644 } else { item.mode };
            fs::set_permissions(out.path(), fs::Permissions::from_mode(mode & 0o777))?;
        }
        out.persist(to).map_err(|e| e.error)?;
        Ok(true)
    }

    /// Efface les versions que `keep` ne garde pas.
    pub fn clean(&self, keep: Keep, cancel: &AtomicBool) -> Result<(), Error> {
        let mut all = self.versions()?;
        all.reverse();
        let times = all
            .iter()
            .map(|v| v.time.parse::<Timestamp>().map_err(broken))
            .collect::<Result<Vec<_>, _>>()?;
        let ids: Vec<String> = surplus(&times, keep, &TimeZone::system())
            .into_iter()
            .map(|i| all[i].id.clone())
            .collect();
        self.remove(&ids, cancel)
    }

    pub fn remove(&self, ids: &[String], cancel: &AtomicBool) -> Result<(), Error> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut index = self.index()?;
        for k in &mut index.versions {
            k.removing |= ids.contains(&k.shown.id);
        }
        // Notée d'abord : une suppression coupée sera finie plus tard.
        self.save_index(&index)?;
        self.finish_removals(cancel)
    }

    /// Finit les suppressions notées, de la plus vieille à la plus récente. Un
    /// fichier qu'une version gardée partage lui est rendu avant d'être effacé.
    fn finish_removals(&self, cancel: &AtomicBool) -> Result<(), Error> {
        let mut index = self.index()?;
        if !index.versions.iter().any(|k| k.removing) {
            return Ok(());
        }
        let mark = self.mark()?;
        let made = Made::default();
        while let Some(at) = index.versions.iter().position(|k| k.removing) {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let k = index.versions[at].clone();
            // Les plus vieilles sont déjà parties : celle d'avant est gardée.
            let before = at.checked_sub(1).map(|i| &index.versions[i]);
            let of_before = before.map_or(Ok(Items::new()), |b| self.items(b))?;
            if at + 1 == index.versions.len() {
                self.step_back(&mark, &k, before, &of_before, &made)?;
            } else if let Some(b) = before {
                let mine = self.items(&k)?;
                let tree = walk(&self.spot.join(OLD).join(&k.shown.id))?;
                let names = Names::new(&tree);
                let shared: Vec<String> = mine
                    .values()
                    .filter(|i| i.is_file())
                    .filter(|i| of_before.get(&i.path).is_some_and(|o| o.same(i)))
                    .map(|i| mark.place(&i.path))
                    .filter(|p| names.size(p).is_some())
                    .collect();
                each(
                    &shared,
                    self.workers(),
                    |p| {
                        let to = old(&b.shown.id, p);
                        if self.spot.join(&to).exists()? {
                            return Ok(());
                        }
                        made.above(&self.spot, &to)?;
                        let from = self.spot.join(&old(&k.shown.id, p));
                        from.rename(&self.spot.join(&to))
                    },
                    &mut || {},
                )?;
            }
            self.spot.join(OLD).join(&k.shown.id).remove_folder()?;
            index.versions.remove(at);
            self.save_index(&index)?;
            self.spot.join(&Self::list_place(&k)).remove_file()?;
            let _ = fs::remove_file(self.work.join(format!("{}.jsonl.gz", k.list)));
        }
        Ok(())
    }

    /// La version la plus récente part : `Fichiers` revient à celle d'avant.
    fn step_back(
        &self,
        mark: &Mark,
        gone: &Kept,
        before: Option<&Kept>,
        of_before: &Items,
        made: &Made,
    ) -> Result<(), Error> {
        let mine = match self.items(gone) {
            Ok(m) => m,
            // Sa liste est perdue : rien ne dit quoi effacer.
            Err(_) if before.is_none() => Items::new(),
            Err(e) => return Err(e),
        };
        // Une sauvegarde coupée a pu ajouter des fichiers depuis.
        let _ = fs::remove_file(self.trace(mark));
        for i in mine.values().rev() {
            if of_before.get(&i.path).is_some_and(|o| o.same(i)) {
                continue;
            }
            let at = self.spot.join(&current(&mark.place(&i.path)));
            match i.kind {
                Kind::File => at.remove_file()?,
                Kind::Folder => at.remove_empty_folder(),
                Kind::Link => {}
            }
        }
        // Un fichier mis de côté par une sauvegarde coupée reprend sa place.
        let kept = [Some(gone), before];
        for k in kept.into_iter().flatten() {
            let tree = walk(&self.spot.join(OLD).join(&k.shown.id))?;
            let names = Names::new(&tree);
            for i in of_before.values().filter(|i| i.is_file()) {
                let place = mark.place(&i.path);
                let shared =
                    k.shown.id != gone.shown.id || mine.get(&i.path).is_some_and(|m| m.same(i));
                if shared && names.size(&place).is_some() {
                    let to = current(&place);
                    made.above(&self.spot, &to)?;
                    let from = self.spot.join(&old(&k.shown.id, &place));
                    from.rename(&self.spot.join(&to))?;
                }
            }
        }
        Ok(())
    }

    /// Chaque fichier rangé, dans `Fichiers` comme dans les anciennes versions.
    fn contents(&self, index: &Index, mark: &Mark) -> Result<BTreeMap<String, Item>, Error> {
        self.contents_and_lost(index, mark).map(|(all, _)| all)
    }

    /// Aussi, un fichier qu'une ancienne version devrait avoir, et qui n'est
    /// plus nulle part.
    fn contents_and_lost(
        &self,
        index: &Index,
        mark: &Mark,
    ) -> Result<(BTreeMap<String, Item>, Option<String>), Error> {
        let (mut all, mut lost) = (BTreeMap::new(), None);
        // Ce que donne chaque endroit, vu de la version examinée. On remonte de
        // la plus récente à la plus ancienne, à l'inverse de `locate`.
        let mut seen: HashMap<String, String> = HashMap::new();
        for (n, k) in index.versions.iter().enumerate().rev() {
            let last = n + 1 == index.versions.len();
            let tree = walk(&self.spot.join(OLD).join(&k.shown.id))?;
            let names = Names::new(&tree);
            for (_, i) in self.items(k)?.into_iter().filter(|(_, i)| i.is_file()) {
                let place = mark.place(&i.path);
                let here = names.size(&place).is_some();
                if here || last {
                    seen.insert(nfc(&place), i.sum.clone());
                    let at = if here {
                        old(&k.shown.id, &place)
                    } else {
                        current(&place)
                    };
                    all.insert(at, i);
                } else if !k.removing && seen.get(&nfc(&place)) != Some(&i.sum) {
                    lost.get_or_insert_with(|| old(&k.shown.id, &place));
                }
            }
        }
        Ok((all, lost))
    }

    /// Relit une part des fichiers. Un fichier abîmé est recopié si l'original
    /// n'a pas changé; sinon, le contrôle échoue.
    pub fn check_part(&self, part: u32, of: u32, cancel: &AtomicBool) -> Result<(), Error> {
        let (index, mark) = (self.index()?, self.mark()?);
        let (all, lost) = self.contents_and_lost(&index, &mark)?;
        if let Some(p) = lost {
            return Err(damaged(&p));
        }
        let all: Vec<(String, Item)> = all
            .into_iter()
            .filter(|(_, i)| {
                let n = i.sum.get(..4).and_then(|h| u32::from_str_radix(h, 16).ok());
                n.unwrap_or(0) % of == part - 1
            })
            .collect();
        let bad = self.verify(&all, cancel, &mut |_, _| {})?;
        let made = Made::default();
        for (place, i) in bad {
            let original = crate::vault::original_path(&i.path)
                .filter(|_| place.starts_with(FILES))
                .and_then(|p| Some((describe(&p, &fs::symlink_metadata(&p).ok()?)?, p)))
                .filter(|(o, _)| o.same(i));
            let again = original.map(|(_, p)| {
                self.copy_in(&p, i, place, &made, cancel, &mut |_| {})
                    .map(|(part, copied)| (part, copied.sum == i.sum))
            });
            match again {
                Some(Ok((part, true))) => part.rename(&self.spot.join(place))?,
                Some(Ok((part, false))) => {
                    let _ = part.remove_file();
                    return Err(damaged(place));
                }
                Some(Err(Trouble::Writing(e))) => return Err(e),
                Some(Err(Trouble::Reading(_))) | None => return Err(damaged(place)),
            }
        }
        Ok(())
    }

    /// Relit tout.
    pub fn check(
        &self,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<(), Error> {
        let (index, mark) = (self.index()?, self.mark()?);
        let (all, lost) = self.contents_and_lost(&index, &mark)?;
        if let Some(p) = lost {
            return Err(damaged(&p));
        }
        let all: Vec<_> = all.into_iter().collect();
        match self.verify(&all, cancel, on_progress)?.first() {
            Some((place, _)) => Err(damaged(place)),
            None => Ok(()),
        }
    }

    fn verify<'a>(
        &self,
        all: &'a [(String, Item)],
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<Vec<&'a (String, Item)>, Error> {
        let total = all.iter().map(|(_, i)| i.size).sum();
        let done = AtomicU64::new(0);
        let bad: Mutex<Vec<&(String, Item)>> = Mutex::new(Vec::new());
        // `each` prête ses éléments moins longtemps que `all`.
        let numbers: Vec<usize> = (0..all.len()).collect();
        each(
            &numbers,
            self.workers(),
            |n| {
                let one = &all[*n];
                if sum_of(&self.spot.join(&one.0), cancel, &done)?.as_ref() != Some(&one.1.sum) {
                    hold(&bad).push(one);
                }
                Ok(())
            },
            &mut || on_progress(done.load(Ordering::Relaxed), total),
        )?;
        Ok(bad.into_inner().unwrap_or_else(PoisonError::into_inner))
    }

    /// Rend `to` identique à cette copie, versions comprises. Rend le nombre
    /// d'octets copiés. `check` reçoit la place requise avant toute écriture.
    pub fn mirror(
        &self,
        to: &Plain,
        check: &dyn Fn(u64) -> Result<(), Error>,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> Result<u64, Error> {
        self.finish_removals(cancel)?;
        let (index, mark) = (self.index()?, self.mark()?);
        let content = self.spot.join(MARK).read()?.ok_or(Error::VaultMissing)?;
        match to.spot.join(MARK).read()? {
            Some(c) if c == content => {}
            Some(_) => return Err(Error::DestinationInUse),
            None if !to.spot.children()?.is_empty() => return Err(Error::DestinationInUse),
            None => {}
        }
        let (wanted, lost) = self.contents_and_lost(&index, &mark)?;
        let known = match to.spot.join(INDEX).read()? {
            None => BTreeMap::new(),
            Some(_) => {
                let theirs = to.index()?;
                to.contents(&theirs, &mark)?
            }
        };
        let mut there = Tree::new();
        let (files, folders) = walk_all(&to.spot.join(FILES))?;
        for (top, tree) in [(FILES, files), (OLD, walk(&to.spot.join(OLD))?)] {
            there.extend(
                tree.into_iter()
                    .map(|(p, size)| (format!("{top}/{p}"), size)),
            );
        }
        let names = Names::new(&there);
        let missing: Vec<(&String, &Item)> = wanted
            .iter()
            .filter(|(p, i)| {
                names.size(p) != Some(i.size) || known.get(*p).is_none_or(|k| k.sum != i.sum)
            })
            .collect();
        let total = missing.iter().map(|(_, i)| i.size).sum();
        let new = missing
            .iter()
            .filter(|(p, i)| names.size(p) != Some(i.size))
            .map(|(_, i)| i.size)
            .sum();
        check(new)?;
        for f in [DATA, FILES] {
            to.spot.join(f).create_folder()?;
        }
        if to.spot.join(MARK).read()?.is_none() {
            replace(&to.spot, MARK, &content)?;
        }
        let made = Made::default();
        let (bytes, copied) = (AtomicU64::new(0), AtomicU64::new(0));
        let pace = Pace::new(self.limit);
        each(
            &missing,
            self.workers().max(to.workers()),
            |(p, i)| {
                let (from, there) = (self.spot.join(p), to.spot.join(p));
                // Copié par une tentative coupée, qui n'a pas pu le noter.
                if names.size(p) == Some(i.size) {
                    let skipped = AtomicU64::new(0);
                    if sum_of(&there, cancel, &skipped)?.as_ref() == Some(&i.sum) {
                        bytes.fetch_add(i.size, Ordering::Relaxed);
                        return Ok(());
                    }
                }
                made.above(&to.spot, p)?;
                let part = to.spot.join(&beside(p, &part_name()?));
                let write = || {
                    let mut out = part.writer()?;
                    let poured = pour(&mut *from.reader()?, cancel, &mut |b| {
                        out.write_all(b)?;
                        bytes.fetch_add(b.len() as u64, Ordering::Relaxed);
                        pace.spend(b.len());
                        Ok(())
                    });
                    if let crate::spot::Writer::Disk(f) = &out {
                        stamp(f, i);
                    }
                    out.finish()?;
                    match poured {
                        Ok((_, sum)) if sum == i.sum => part.rename(&there),
                        Ok(_) => Err(damaged(p)),
                        Err(Trouble::Reading(e)) => Err(e.into()),
                        Err(Trouble::Writing(e)) => Err(e),
                    }
                };
                let result = write();
                if result.is_err() {
                    let _ = part.remove_file();
                }
                copied.fetch_add(i.size, Ordering::Relaxed);
                result
            },
            &mut || on_progress(bytes.load(Ordering::Relaxed).min(total), total),
        )?;
        // Les dossiers vides de la dernière version, puis les listes, puis
        // l'index, qui fait foi. Le superflu part à la fin.
        let mut kept = Folders::new();
        if let Some(k) = index.versions.last() {
            let all = self.items(k)?;
            kept.extend(
                all.values()
                    .filter(|i| i.kind == Kind::Folder)
                    .map(|i| mark.place(&i.path)),
            );
        }
        for p in kept.difference(&folders) {
            made.folder(&to.spot, &current(p))?;
        }
        for k in &index.versions {
            let list = Self::list_place(k);
            if !to.spot.join(&list).exists()? {
                let c = self.spot.join(&list).read()?;
                let c = c.ok_or_else(|| damaged(&list))?;
                replace(&to.spot, &list, &c)?;
            }
        }
        to.save_index(&index)?;
        // L'original a perdu des fichiers : la copie garde tout, car elle a
        // peut-être les seuls qui restent.
        if lost.is_some() {
            return Ok(copied.into_inner());
        }
        for p in there
            .keys()
            .filter(|p| known.contains_key(*p) && !wanted.contains_key(*p))
        {
            to.spot.join(p).remove_file()?;
        }
        // Les plus profonds d'abord. Seuls les dossiers vides partent.
        let above = |p: &&String| {
            let inside = format!("{p}/");
            !kept.contains(*p) && !kept.iter().any(|k| k.starts_with(&inside))
        };
        for p in folders.iter().rev().filter(above) {
            to.spot.join(&current(p)).remove_empty_folder();
        }
        let lists: HashSet<String> = index.versions.iter().map(Self::list_place).collect();
        for c in to.spot.join(DATA).children()? {
            let p = format!("{DATA}/{}", c.name);
            if c.name.ends_with(".jsonl.gz") && !lists.contains(&p) {
                to.spot.join(&p).remove_file()?;
            }
        }
        for c in to.spot.join(OLD).children()? {
            let inside = format!("{OLD}/{}/", c.name);
            let used = wanted.range(inside.clone()..).next();
            if c.folder && used.is_none_or(|(p, _)| !p.starts_with(&inside)) {
                to.spot.join(OLD).join(&c.name).remove_folder()?;
            }
        }
        Ok(copied.into_inner())
    }
}

fn damaged(place: &str) -> Error {
    broken(format!("{place} est abîmé"))
}

fn entry(i: &Item) -> crate::restic::Entry {
    let at = Timestamp::new(i.seconds, i.nanos as i32);
    crate::restic::Entry {
        name: i.path.rsplit('/').next().unwrap_or("").to_owned(),
        kind: match i.kind {
            Kind::File => "file",
            Kind::Folder => "dir",
            Kind::Link => "symlink",
        }
        .into(),
        path: i.path.clone(),
        size: i.size,
        mtime: at.map(|t| t.to_string()).unwrap_or_default(),
    }
}

pub(crate) fn is_name_error(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::InvalidFilename | io::ErrorKind::InvalidInput
    )
}

#[cfg(unix)]
fn make_link(target: &str, at: &Path) -> io::Result<()> {
    if fs::symlink_metadata(at).is_ok_and(|m| m.is_symlink()) {
        fs::remove_file(at)?;
    }
    std::os::unix::fs::symlink(target, at)
}

#[cfg(windows)]
fn make_link(target: &str, at: &Path) -> io::Result<()> {
    // Windows réserve souvent les liens aux administrateurs.
    if at.parent().is_some_and(|p| p.join(target).is_dir()) {
        std::os::windows::fs::symlink_dir(target, at)
    } else {
        std::os::windows::fs::symlink_file(target, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_never_collide_and_names_never_escape() {
        let m = Mark {
            version: 1,
            id: "a".into(),
            home: Some("/C/Users/Alex".into()),
        };
        for (path, place) in [
            (
                "/C/Users/Alex/Documents/a.txt",
                "Dossier personnel/Documents/a.txt",
            ),
            ("/C/Users/Alexandre/a", "Disque C/Users/Alexandre/a"),
            ("/C/Users/Alex", "Dossier personnel"),
            ("/D", "Disque D"),
            ("/home/x", "Ordinateur/home/x"),
            ("/", "Ordinateur"),
            ("//nas/part/x", "Réseau/nas/part/x"),
        ] {
            assert_eq!(m.place(path), place);
        }
        for bad in ["/a/../b", "a", "/a//b", "/."] {
            let line = format!("{{\"p\":\"{bad}\",\"k\":\"f\"}}\n");
            assert!(read_items(line.as_bytes()).is_err(), "{bad}");
        }
        assert!(["a:b", "con.txt", "fin.", "COM1", " a", "a?"]
            .iter()
            .all(|n| is_refused(n)));
        assert!(!["été.txt", ".git", "~$a.docx", "console"]
            .iter()
            .any(|n| is_refused(n)));
    }

    #[test]
    fn keeps_days_weeks_and_months() {
        let t = |s: &str| s.parse::<Timestamp>().unwrap();
        let last = t("2026-12-31T20:00:00Z");
        // Deux par jour pendant 400 jours.
        let times: Vec<Timestamp> = (0..800)
            .map(|n| last - jiff::SignedDuration::from_hours(12 * n))
            .collect();
        let gone = surplus(&times, Keep::History, &TimeZone::UTC);
        let kept: Vec<usize> = (0..800).filter(|i| !gone.contains(i)).collect();
        assert_eq!(kept[..3], [0, 1, 2]);
        // 2 du dernier jour, 6 autres jours, puis semaines et mois.
        assert!((20..=24).contains(&kept.len()), "{kept:?}");
        assert!(times[*kept.last().unwrap()] < t("2026-02-01T00:00:00Z"));
        assert_eq!(surplus(&times, Keep::Last, &TimeZone::UTC).len(), 799);
        assert!(surplus(&times, Keep::All, &TimeZone::UTC).is_empty());
    }
}
