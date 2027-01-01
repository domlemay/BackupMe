//! Sauvegardes confiées au service : registre, clés et lancement à l'heure.

use crate::worker::{Job, Report};
use backupme_account::{Account, Worker};
use backupme_core::{
    backups::Error,
    protocol::{Enrollment, Secret, Task, TaskList, TaskState},
    restic::Progress,
    schedule::Schedule,
};
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, VecDeque},
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::Duration,
};

const MAX_TASKS_PER_ACCOUNT: usize = 100;
/// Laisse aux disques le temps d'apparaître après le démarrage.
const GRACE: Duration = Duration::from_secs(60);
/// Plus long message accepté d'un exécutant.
const MAX_REPORT: u64 = 1 << 20;
const TICK: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    account: Account,
    id: String,
    data_dir: PathBuf,
    schedule: Schedule,
    /// Les moments d'avant cette date ne sont pas rattrapés.
    since: Timestamp,
    #[serde(default)]
    retry: Option<Timestamp>,
    #[serde(default)]
    failures: usize,
}

impl Entry {
    fn is(&self, account: &Account, id: &str) -> bool {
        self.account == *account && self.id == id
    }

    fn is_due(&self, now: &ZonedDateTime) -> bool {
        self.retry.is_some_and(|t| t <= now.timestamp())
            || self
                .schedule
                .latest(now)
                .is_some_and(|t| t.timestamp() > self.since)
    }

    fn next(&self, now: &ZonedDateTime) -> Option<Timestamp> {
        let planned = self.schedule.next(now).map(|z| z.timestamp());
        [planned, self.retry].into_iter().flatten().min()
    }

    /// Note la fin d'un lancement automatique et décide du prochain essai.
    fn settle(&mut self, result: &Result<(), Error>, now: Timestamp) {
        let wait = match result {
            Ok(()) | Err(Error::Cancelled) => {
                self.failures = 0;
                self.retry = None;
                return;
            }
            // Ni un échec ni une réussite : on revient bientôt.
            Err(Error::Deferred | Error::Busy) => 10,
            Err(_) => {
                self.failures += 1;
                match self.failures {
                    1 => 15,
                    2 => 60,
                    _ => 240,
                }
            }
        };
        self.retry = now.checked_add(i64::from(wait).minutes()).ok();
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Register {
    entries: Vec<Entry>,
    /// Comptes autorisés par un administrateur à lire les fichiers ouverts.
    #[serde(default)]
    open_files: BTreeSet<Account>,
}

struct Running {
    account: Account,
    id: String,
    progress: Option<Progress>,
    worker: Arc<Mutex<Worker>>,
    /// Le fermer demande l'arrêt.
    input: Option<File>,
    /// Remet en marche ce que la personne avait fait arrêter.
    closing: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    register: Register,
    queue: VecDeque<(Account, String)>,
    running: Option<Running>,
}

pub struct Tasks {
    dir: PathBuf,
    program: PathBuf,
    state: Mutex<State>,
    wake: Condvar,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Invalid,
    Unknown,
    Io(String),
}

impl From<io::Error> for Refusal {
    fn from(e: io::Error) -> Self {
        Refusal::Io(e.to_string())
    }
}

/// L'identifiant sert de nom de fichier : rien d'autre que de l'hexadécimal.
fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Tasks {
    pub fn load(dir: &Path, program: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(dir.join("cles"))?;
        let register = match fs::read(dir.join("taches.json")) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Register::default(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            dir: dir.to_owned(),
            program,
            state: Mutex::new(State {
                register,
                ..State::default()
            }),
            wake: Condvar::new(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, r: &Register) -> io::Result<()> {
        write_private(
            &self.dir.join("taches.json"),
            &serde_json::to_vec_pretty(r)?,
        )
    }

    fn key_path(&self, account: &Account, id: &str) -> io::Result<PathBuf> {
        let name = serde_json::to_string(account)?;
        Ok(self
            .dir
            .join("cles")
            .join(format!("{}-{id}", name.trim_matches('"'))))
    }

    pub fn list(&self, account: &Account) -> TaskList {
        let s = self.state();
        let now = ZonedDateTime::now();
        TaskList {
            tasks: s
                .register
                .entries
                .iter()
                .filter(|e| e.account == *account)
                .map(|e| Task {
                    id: e.id.clone(),
                    schedule: e.schedule,
                    next: e.next(&now),
                    state: s.state_of(e),
                })
                .collect(),
            open_files: s.register.open_files.contains(account),
            account: account.clone(),
        }
    }

    pub fn enroll(&self, account: &Account, e: Enrollment) -> Result<(), Refusal> {
        if !valid_id(&e.id)
            || !e.data_dir.is_absolute()
            || !e.schedule.is_valid()
            || e.key.0.is_empty()
            || e.key.0.len() > 200
            || e.key.0.contains('\0')
        {
            return Err(Refusal::Invalid);
        }
        let mut s = self.state();
        let entries = &mut s.register.entries;
        let known = entries.iter().position(|x| x.is(account, &e.id));
        if known.is_none()
            && entries.iter().filter(|x| x.account == *account).count() >= MAX_TASKS_PER_ACCOUNT
        {
            return Err(Refusal::Invalid);
        }
        let sealed = backupme_account::protect(e.key.0.as_bytes())?;
        write_private(&self.key_path(account, &e.id)?, &sealed)?;
        let now = Timestamp::now();
        match known {
            Some(i) => {
                let old = &mut entries[i];
                old.data_dir = e.data_dir;
                if old.schedule != e.schedule {
                    old.schedule = e.schedule;
                    // Un nouvel horaire ne rattrape pas un moment déjà passé.
                    old.since = now;
                    old.retry = None;
                }
            }
            None => entries.push(Entry {
                account: account.clone(),
                id: e.id,
                data_dir: e.data_dir,
                schedule: e.schedule,
                since: now,
                retry: None,
                failures: 0,
            }),
        }
        self.save(&s.register)?;
        Ok(())
    }

    pub fn withdraw(&self, account: &Account, id: &str) -> Result<(), Refusal> {
        if !valid_id(id) {
            return Err(Refusal::Invalid);
        }
        self.cancel(account, id);
        let mut s = self.state();
        s.register.entries.retain(|e| !e.is(account, id));
        self.save(&s.register)?;
        match fs::remove_file(self.key_path(account, id)?) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    pub fn request(&self, account: &Account, id: &str) -> Result<(), Refusal> {
        let mut s = self.state();
        if !s.register.entries.iter().any(|e| e.is(account, id)) {
            return Err(Refusal::Unknown);
        }
        if !s.is_busy(account, id) {
            s.queue.push_back((account.clone(), id.to_owned()));
            self.wake.notify_all();
        }
        Ok(())
    }

    pub fn cancel(&self, account: &Account, id: &str) {
        let mut s = self.state();
        s.queue.retain(|(a, i)| !(a == account && i == id));
        let Some(r) = s
            .running
            .as_mut()
            .filter(|r| r.account == *account && r.id == id)
        else {
            return;
        };
        if r.input.take().is_some() {
            let worker = Arc::clone(&r.worker);
            let closing = Arc::clone(&r.closing);
            thread::spawn(move || {
                // Le temps d'arrêter restic proprement, puis plus de discussion.
                // La remise en marche, elle, a sa propre limite de temps.
                let mut waited = 0;
                while waited < 60 {
                    thread::sleep(Duration::from_millis(500));
                    if !hold(&worker).is_running() {
                        return;
                    }
                    if !closing.load(Ordering::Relaxed) {
                        waited += 1;
                    }
                }
                hold(&worker).kill();
            });
        }
    }

    pub fn allow_open_files(&self, account: Account, allow: bool) -> Result<(), Refusal> {
        let mut s = self.state();
        if allow {
            s.register.open_files.insert(account);
        } else {
            s.register.open_files.remove(&account);
        }
        self.save(&s.register)?;
        Ok(())
    }

    /// Boucle du service : une seule sauvegarde à la fois pour tout l'ordinateur.
    /// `job` est partagé avec les autres travaux lourds.
    pub fn work(&self, job: &Mutex<()>) {
        let started = std::time::Instant::now();
        loop {
            let (account, id, scheduled) = {
                let mut s = self.state();
                loop {
                    if let Some((a, i)) = s.queue.pop_front() {
                        break (a, i, false);
                    }
                    let now = ZonedDateTime::now();
                    let due = s.register.entries.iter().find(|e| e.is_due(&now));
                    if let Some(e) = due.filter(|_| started.elapsed() >= GRACE) {
                        break (e.account.clone(), e.id.clone(), true);
                    }
                    // Un temps court : l'horloge avance aussi pendant la veille.
                    s = self
                        .wake
                        .wait_timeout(s, TICK)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
            };
            let _alone = hold(job);
            let begun = Timestamp::now();
            let result = self.launch(&account, &id, scheduled);
            if let Err(e) = &result {
                eprintln!("Sauvegarde non terminée : {}", code(e));
            }
            let mut s = self.state();
            s.running = None;
            if result == Err(Error::NotFound) {
                // Retirée des réglages de la personne pendant que le service était arrêté.
                s.register.entries.retain(|e| !e.is(&account, &id));
                if let Ok(p) = self.key_path(&account, &id) {
                    let _ = fs::remove_file(p);
                }
            } else if let Some(e) = s.register.entries.iter_mut().find(|e| e.is(&account, &id)) {
                if scheduled {
                    e.since = begun;
                    e.settle(&result, Timestamp::now());
                } else if result.is_ok() {
                    // Une réussite à la main remplace les nouveaux essais prévus.
                    e.since = begun;
                    e.settle(&result, begun);
                }
            }
            if let Err(e) = self.save(&s.register) {
                eprintln!("Registre non enregistré : {e}");
            }
        }
    }

    fn launch(&self, account: &Account, id: &str, scheduled: bool) -> Result<(), Error> {
        let open_files = self.state().register.open_files.contains(account);
        match self.attempt(account, id, scheduled, open_files) {
            // Des programmes choisis par la personne ne reçoivent jamais ces droits.
            Err(Error::TooManyRights) => self.attempt(account, id, scheduled, false),
            result => result,
        }
    }

    fn attempt(
        &self,
        account: &Account,
        id: &str,
        scheduled: bool,
        open_files: bool,
    ) -> Result<(), Error> {
        let failed = |e: io::Error| Error::Other {
            detail: e.to_string(),
        };
        let data_dir = {
            let s = self.state();
            let e = s.register.entries.iter().find(|e| e.is(account, id));
            let Some(e) = e else {
                return Err(Error::Cancelled);
            };
            e.data_dir.clone()
        };
        let sealed =
            fs::read(self.key_path(account, id).map_err(failed)?).map_err(|_| Error::KeyMissing)?;
        let key = backupme_account::unprotect(&sealed)
            .ok()
            .and_then(|k| String::from_utf8(k).ok())
            .ok_or(Error::KeyMissing)?;
        let mut worker = backupme_account::spawn(account, &self.program, &["worker"], open_files)
            .map_err(failed)?;
        let mut input = worker.input.take().ok_or(Error::Cancelled)?;
        let output = worker.output.take().ok_or(Error::Cancelled)?;
        let mut line = serde_json::to_vec(&Job {
            id: id.to_owned(),
            data_dir,
            key: Secret(key),
            scheduled,
            open_files,
        })
        .map_err(|e| failed(e.into()))?;
        line.push(b'\n');
        input.write_all(&line).map_err(failed)?;
        self.state().running = Some(Running {
            account: account.clone(),
            id: id.to_owned(),
            progress: None,
            worker: Arc::new(Mutex::new(worker)),
            input: Some(input),
            closing: Arc::default(),
        });
        let mut result = Err(Error::Other {
            detail: "le travail s'est arrêté sans réponse".into(),
        });
        let mut output = BufReader::new(output);
        loop {
            // La personne peut agir sur ce programme : rien d'illimité.
            let mut line = Vec::new();
            let read = output
                .by_ref()
                .take(MAX_REPORT)
                .read_until(b'\n', &mut line);
            if !matches!(read, Ok(1..)) {
                break;
            }
            match serde_json::from_slice(&line) {
                Ok(Report::Progress(p)) => {
                    if let Some(r) = self.state().running.as_mut() {
                        r.closing.store(p.closing, Ordering::Relaxed);
                        r.progress = Some(p);
                    }
                }
                Ok(Report::Finished(None)) => result = Ok(()),
                Ok(Report::Finished(Some(e))) => result = Err(e),
                Err(_) => {}
            }
        }
        result
    }
}

impl State {
    fn is_busy(&self, account: &Account, id: &str) -> bool {
        self.queue.iter().any(|(a, i)| a == account && i == id)
            || self
                .running
                .as_ref()
                .is_some_and(|r| r.account == *account && r.id == id)
    }

    fn state_of(&self, e: &Entry) -> TaskState {
        match &self.running {
            Some(r) if e.is(&r.account, &r.id) => TaskState::Running {
                progress: r.progress,
            },
            _ if self.is_busy(&e.account, &e.id) => TaskState::Queued,
            _ if e.retry.is_some() => TaskState::Retrying,
            _ => TaskState::Idle,
        }
    }
}

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Code d'une erreur, sans les chemins qu'elle peut contenir : le journal est
/// lisible par d'autres comptes.
fn code(e: &Error) -> String {
    serde_json::to_value(e)
        .ok()
        .and_then(|v| Some(v.get("code")?.as_str()?.to_owned()))
        .unwrap_or_default()
}

/// Écrit un fichier que seul le service peut lire, sans jamais le laisser à moitié.
fn write_private(path: &Path, content: &[u8]) -> io::Result<()> {
    let temp = path.with_extension("nouveau");
    let _ = fs::remove_file(&temp);
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(&temp)?;
    f.write_all(content)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn account(n: &str) -> Account {
        serde_json::from_value(n.into()).unwrap()
    }

    fn tasks() -> (tempfile::TempDir, Tasks) {
        let dir = tempfile::tempdir().unwrap();
        let t = Tasks::load(dir.path(), "absent".into()).unwrap();
        (dir, t)
    }

    fn enrollment(id: &str, dir: &Path) -> Enrollment {
        Enrollment {
            id: id.into(),
            data_dir: dir.to_owned(),
            key: Secret("cle".into()),
            schedule: Schedule::Day {
                hour: 20,
                minute: 0,
            },
        }
    }

    #[test]
    fn one_account_never_reaches_the_tasks_of_another() {
        let (dir, t) = tasks();
        let (a, b) = (account("501"), account("502"));
        t.enroll(&a, enrollment(ID, dir.path())).unwrap();
        assert_eq!(t.list(&a).tasks.len(), 1);
        assert!(t.list(&b).tasks.is_empty());
        assert_eq!(t.request(&b, ID), Err(Refusal::Unknown));
        t.withdraw(&b, ID).unwrap();
        assert_eq!(t.list(&a).tasks.len(), 1);
        // Relu après un redémarrage du service.
        let again = Tasks::load(dir.path(), "absent".into()).unwrap();
        assert_eq!(again.list(&a).tasks.len(), 1);
        t.withdraw(&a, ID).unwrap();
        assert_eq!(fs::read_dir(dir.path().join("cles")).unwrap().count(), 0);
    }

    #[test]
    fn refuses_ids_that_could_name_another_file() {
        let (dir, t) = tasks();
        let a = account("501");
        for id in ["", "../../etc/passwd", &"g".repeat(32), &"a".repeat(33)] {
            assert_eq!(
                t.enroll(&a, enrollment(id, dir.path())),
                Err(Refusal::Invalid)
            );
            assert_eq!(t.withdraw(&a, id), Err(Refusal::Invalid));
        }
        assert_eq!(
            t.enroll(&a, enrollment(ID, Path::new("relatif"))),
            Err(Refusal::Invalid)
        );
    }

    #[test]
    fn keys_stay_out_of_the_register() {
        let (dir, t) = tasks();
        t.enroll(&account("501"), enrollment(ID, dir.path()))
            .unwrap();
        let text = fs::read_to_string(dir.path().join("taches.json")).unwrap();
        assert!(!text.contains("cle"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let key = dir.path().join("cles").join(format!("501-{ID}"));
            assert_eq!(
                fs::metadata(key).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn catches_up_once_then_waits_for_the_next_time() {
        let at = |s: &str| {
            format!("{s}[America/Toronto]")
                .parse::<ZonedDateTime>()
                .unwrap()
        };
        let mut e = Entry {
            account: account("501"),
            id: ID.into(),
            data_dir: "/".into(),
            schedule: Schedule::Day {
                hour: 20,
                minute: 0,
            },
            since: at("2026-12-28T21:00:00").timestamp(),
            retry: None,
            failures: 0,
        };
        assert!(!e.is_due(&at("2026-12-29T19:59:00")));
        // Ordinateur éteint deux jours : un seul rattrapage.
        let back = at("2026-12-31T09:00:00");
        assert!(e.is_due(&back));
        e.since = back.timestamp();
        e.settle(&Ok(()), back.timestamp());
        assert!(!e.is_due(&at("2026-12-31T19:59:00")));
        assert!(e.is_due(&at("2026-12-31T20:00:00")));

        // Un échec est réessayé, puis de moins en moins souvent.
        let now = at("2026-12-31T20:01:00");
        e.since = now.timestamp();
        e.settle(&Err(Error::VaultMissing), now.timestamp());
        assert!(!e.is_due(&at("2026-12-31T20:15:00")));
        assert!(e.is_due(&at("2026-12-31T20:16:00")));
        e.settle(&Err(Error::VaultMissing), now.timestamp());
        assert_eq!(e.next(&now), Some(at("2026-12-31T21:01:00").timestamp()));
        e.settle(&Err(Error::Deferred), now.timestamp());
        assert_eq!(e.failures, 2);
    }
}
