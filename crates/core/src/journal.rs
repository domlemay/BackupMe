//! Historique : chaque action faite dans l'application ou par elle, et sa fin.
//!
//! Une ligne JSON au début d'une action, une autre à la fin. La dernière ligne
//! d'un même identifiant compte. Un marqueur verrouillé prouve qu'une action
//! est vraiment en cours : le système le libère si le programme disparaît.
//! Aucun secret n'y entre, et un historique impossible à écrire n'empêche
//! jamais une sauvegarde.

use crate::{backups::Error, lock::Lock};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Au-delà, les plus vieilles lignes partent.
const MAX_SIZE: u64 = 2_000_000;
/// Assez pour lire un message, pas tout ce que dit un programme en panne.
const MAX_DETAIL: usize = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Create,
    Backup,
    /// Vieilles versions effacées selon les réglages.
    Clean,
    Check,
    /// Quelques fichiers relus en entier, comme pour une restauration.
    Trial,
    /// Mise à jour d'une copie, après une sauvegarde.
    Copy,
    QuickCopy,
    Restore,
    DeleteVersion,
    EditFiles,
    EditOptions,
    EditCopies,
    EditPreparations,
    Pause,
    Resume,
    Remove,
    Preferences,
    ExportSettings,
    ImportSettings,
    PauseAll,
    ResumeAll,
    InstallService,
    RemoveService,
    AllowOpenFiles,
    DenyOpenFiles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Running,
    Success,
    /// Fait, mais des fichiers manquent.
    Incomplete,
    Failed,
    Cancelled,
    /// Le programme ou l'ordinateur s'est arrêté pendant l'action.
    Interrupted,
    /// Rien n'a commencé : jamais montré.
    Dropped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub action: Action,
    pub state: State,
    pub started: String,
    pub finished: Option<String>,
    /// Sauvegarde touchée. Son nom reste lisible une fois qu'elle est retirée.
    pub backup: Option<String>,
    pub name: Option<String>,
    /// Lancée par l'horaire, et non à la main.
    #[serde(default)]
    pub scheduled: bool,
    #[serde(default)]
    pub error: Option<Error>,
    #[serde(default)]
    pub files: u64,
    /// Octets ajoutés au coffre.
    #[serde(default)]
    pub added: u64,
    /// Fichiers impossibles à lire ou à écrire.
    #[serde(default)]
    pub missing: u64,
    /// Versions effacées.
    #[serde(default)]
    pub removed: u64,
    /// Date de la version restaurée ou effacée.
    #[serde(default)]
    pub version: Option<String>,
    /// Où les fichiers ont été restaurés.
    #[serde(default)]
    pub place: Option<PathBuf>,
    /// Le même échec répété le même jour ne prend qu'une ligne.
    #[serde(default = "one")]
    pub times: u32,
}

fn one() -> u32 {
    1
}

impl Entry {
    pub fn new(action: Action, started: String) -> Self {
        Self {
            id: String::new(),
            action,
            state: State::Running,
            started,
            finished: None,
            backup: None,
            name: None,
            scheduled: false,
            error: None,
            files: 0,
            added: 0,
            missing: 0,
            removed: 0,
            version: None,
            place: None,
            times: 1,
        }
    }

    pub fn of(mut self, id: &str, name: &str) -> Self {
        self.backup = Some(id.to_owned());
        self.name = Some(name.to_owned());
        self
    }

    /// Fin sans détail : réussite, arrêt demandé ou échec.
    pub fn conclude<T>(&mut self, result: &Result<T, Error>) {
        self.state = match result {
            Ok(_) if self.missing > 0 => State::Incomplete,
            Ok(_) => State::Success,
            Err(Error::Cancelled) => State::Cancelled,
            Err(e) => {
                self.error = Some(shorten(e.clone()));
                State::Failed
            }
        };
    }

    fn repeats(&self, older: &Entry) -> bool {
        let day = |e: &Entry| e.started.get(..10).map(str::to_owned);
        self.scheduled
            && older.scheduled
            && self.state == State::Failed
            && older.state == State::Failed
            && self.action == older.action
            && self.backup == older.backup
            && self.error == older.error
            && day(self) == day(older)
    }
}

fn shorten(e: Error) -> Error {
    match e {
        Error::Other { detail } if detail.chars().count() > MAX_DETAIL => Error::Other {
            detail: detail.chars().take(MAX_DETAIL).chain(['…']).collect(),
        },
        e => e,
    }
}

pub fn now() -> String {
    jiff::Timestamp::now().to_string()
}

pub struct Journal {
    dir: PathBuf,
}

/// Action commencée. Sans `finish`, elle sera montrée comme interrompue.
pub struct Ongoing {
    dir: PathBuf,
    pub entry: Entry,
    marker: Option<File>,
}

impl Ongoing {
    pub fn finish(mut self) {
        self.entry.finished = Some(now());
        self.close();
    }

    /// Oublie une action qui n'a finalement rien commencé.
    pub fn forget(mut self) {
        self.entry.state = State::Dropped;
        self.close();
    }

    fn close(mut self) {
        let journal = Journal::new(&self.dir);
        // Sous le même verrou : un lecteur ne voit jamais l'un sans l'autre.
        let guard = journal.lock();
        warn(journal.append(&self.entry));
        drop(self.marker.take());
        let _ = fs::remove_file(journal.marker(&self.entry.id));
        drop(guard);
    }
}

fn warn(result: io::Result<()>) {
    if let Err(e) = result {
        eprintln!("Historique : {e}");
    }
}

impl Journal {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_owned(),
        }
    }

    fn file(&self) -> PathBuf {
        self.dir.join("historique.jsonl")
    }

    fn marker(&self, id: &str) -> PathBuf {
        self.dir.join("en-cours").join(id)
    }

    /// La fenêtre et le service écrivent dans le même historique.
    fn lock(&self) -> io::Result<Lock> {
        fs::create_dir_all(&self.dir)?;
        Lock::wait(private().open(self.dir.join("historique.verrou"))?)
    }

    fn append(&self, e: &Entry) -> io::Result<()> {
        // Le retour de ligne vient avant : une ligne coupée par une panne ne
        // gâche pas la suivante.
        let mut line = vec![b'\n'];
        serde_json::to_writer(&mut line, e)?;
        private().append(true).open(self.file())?.write_all(&line)
    }

    /// Note le début d'une action.
    pub fn start(&self, mut entry: Entry) -> Ongoing {
        let mut marker = None;
        let result = (|| {
            entry.id = new_id()?;
            let _guard = self.lock()?;
            self.shrink()?;
            let path = self.marker(&entry.id);
            fs::create_dir_all(self.dir.join("en-cours"))?;
            let f = private().open(path)?;
            f.lock()?;
            marker = Some(f);
            self.append(&entry)
        })();
        warn(result);
        Ongoing {
            dir: self.dir.clone(),
            entry,
            marker,
        }
    }

    /// Note une action déjà faite.
    pub fn done(&self, mut entry: Entry) {
        warn((|| {
            entry.id = new_id()?;
            entry.finished = Some(now());
            let _guard = self.lock()?;
            self.shrink()?;
            self.append(&entry)
        })());
    }

    /// Dernier état de chaque action, de la plus vieille à la plus récente.
    fn read(&self) -> io::Result<Vec<Entry>> {
        let bytes = match fs::read(self.file()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            other => other?,
        };
        let mut all: Vec<Entry> = Vec::new();
        let mut places = HashMap::new();
        for line in bytes.split(|b| *b == b'\n') {
            // Une ligne vide, coupée ou d'une version plus récente est ignorée.
            let Ok(e) = serde_json::from_slice::<Entry>(line) else {
                continue;
            };
            match places.get(&e.id) {
                Some(&i) => all[i] = e,
                None => {
                    places.insert(e.id.clone(), all.len());
                    all.push(e);
                }
            }
        }
        all.retain(|e| e.state != State::Dropped);
        Ok(all)
    }

    /// Ne garde que les actions récentes quand le fichier devient gros.
    fn shrink(&self) -> io::Result<()> {
        if fs::metadata(self.file()).map_or(0, |m| m.len()) < MAX_SIZE {
            return Ok(());
        }
        let mut kept = Vec::new();
        let mut size = 0;
        for e in self.read()?.iter().rev() {
            let mut line = vec![b'\n'];
            serde_json::to_writer(&mut line, e)?;
            size += line.len() as u64;
            // Une action en cours doit garder sa ligne de début.
            if size > MAX_SIZE / 2 && e.state != State::Running {
                continue;
            }
            kept.push(line);
        }
        kept.reverse();
        let mut f = tempfile::NamedTempFile::new_in(&self.dir)?;
        f.write_all(&kept.concat())?;
        f.as_file().sync_all()?;
        f.persist(self.file()).map_err(|e| e.error)?;
        Ok(())
    }

    fn is_alive(&self, id: &str) -> bool {
        let path = self.marker(id);
        let Ok(f) = OpenOptions::new().write(true).open(&path) else {
            return false;
        };
        if matches!(f.try_lock(), Err(TryLockError::WouldBlock)) {
            return true;
        }
        drop(f);
        let _ = fs::remove_file(path);
        false
    }

    /// Les `limit` dernières actions, la plus récente en premier. `older` vient
    /// des réglages : ce que l'historique connaît déjà y est ignoré.
    pub fn list(&self, older: Vec<Entry>, limit: usize) -> io::Result<Vec<Entry>> {
        let _guard = self.lock()?;
        let mut all = self.read()?;
        for e in &mut all {
            if e.state == State::Running && !self.is_alive(&e.id) {
                e.state = State::Interrupted;
                self.append(e)?;
            }
        }
        let known: HashSet<String> = all.iter().map(|e| e.started.clone()).collect();
        all.extend(older.into_iter().filter(|e| !known.contains(&e.started)));
        let time = |e: &Entry| e.started.parse::<jiff::Timestamp>().ok();
        // À la même seconde, la dernière écrite passe devant.
        all.reverse();
        all.sort_by_key(|e| std::cmp::Reverse(time(e)));
        let mut out: Vec<Entry> = Vec::new();
        // Dernière ligne montrée pour chaque sauvegarde.
        let mut last: HashMap<Option<String>, usize> = HashMap::new();
        for e in all {
            if let Some(newer) = last.get(&e.backup).map(|&i| &mut out[i]) {
                if newer.repeats(&e) {
                    newer.times += e.times;
                    continue;
                }
            }
            last.insert(e.backup.clone(), out.len());
            out.push(e);
        }
        out.truncate(limit);
        Ok(out)
    }
}

/// Lisible par cette personne seulement : des noms de dossiers y figurent.
fn private() -> OpenOptions {
    let mut o = OpenOptions::new();
    o.create(true).truncate(false).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o
}

fn new_id() -> io::Result<String> {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).map_err(io::Error::other)?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(at: &str) -> Entry {
        let mut e = Entry::new(Action::Backup, at.into()).of("a", "Photos");
        e.scheduled = true;
        e.conclude::<()>(&Err(Error::VaultMissing));
        e
    }

    #[test]
    fn tells_running_from_interrupted() {
        let dir = tempfile::tempdir().unwrap();
        let j = Journal::new(dir.path());
        let states = || -> Vec<State> {
            let all = j.list(Vec::new(), 10).unwrap();
            all.iter().map(|e| e.state).collect()
        };
        let lost = j.start(Entry::new(Action::Restore, now()));
        assert_eq!(states(), [State::Running]);
        drop(lost);
        assert_eq!(states(), [State::Interrupted]);
        let mut ok = j.start(Entry::new(Action::Backup, now()));
        j.start(Entry::new(Action::Backup, now())).forget();
        ok.entry.conclude(&Ok(()));
        ok.finish();
        assert_eq!(states(), [State::Success, State::Interrupted]);
        assert_eq!(
            fs::read_dir(dir.path().join("en-cours")).unwrap().count(),
            0
        );
    }

    #[test]
    fn repeated_failures_take_one_line_and_broken_lines_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let j = Journal::new(dir.path());
        for at in ["2026-01-01T10:00:00Z", "2026-01-01T10:15:00Z"] {
            j.done(failure(at));
            let mut f = OpenOptions::new().append(true).open(j.file()).unwrap();
            f.write_all(b"\n{\"id\":\"coup").unwrap();
        }
        let older = vec![failure("2025-12-31T10:00:00Z")];
        let all = j.list(older, 10).unwrap();
        let seen: Vec<_> = all.iter().map(|e| (e.times, &e.started[..16])).collect();
        assert_eq!(seen, [(2, "2026-01-01T10:15"), (1, "2025-12-31T10:00")]);
    }

    #[test]
    fn a_big_history_keeps_recent_and_running_actions() {
        let dir = tempfile::tempdir().unwrap();
        let j = Journal::new(dir.path());
        let running = j.start(Entry::new(Action::Restore, "2026-01-01T00:00:00Z".into()));
        let mut text = Vec::new();
        for n in 0..9000 {
            let mut e = Entry::new(Action::Preferences, "2026-01-02T00:00:00Z".into());
            (e.id, e.state) = (n.to_string(), State::Success);
            text.push(b'\n');
            serde_json::to_writer(&mut text, &e).unwrap();
        }
        let mut f = OpenOptions::new().append(true).open(j.file()).unwrap();
        f.write_all(&text).unwrap();
        drop(f);
        j.done(failure("2026-01-03T00:00:00Z"));
        assert!(fs::metadata(j.file()).unwrap().len() < MAX_SIZE);
        let all = j.list(Vec::new(), 99_999).unwrap();
        assert_eq!(all[0].action, Action::Backup);
        assert_eq!(all[1].id, "8999");
        assert_eq!(all.last().unwrap().state, State::Running);
        drop(running);
    }
}
