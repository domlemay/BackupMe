//! Pilote le programme externe restic.

use crate::{
    selection::Plan,
    server::{self, Login, Server},
};
use serde::{
    de::{Deserializer, SeqAccess, Visitor},
    Deserialize, Serialize,
};
use std::{
    ffi::OsStr,
    fmt, fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{ChildStdout, Command, ExitStatus, Output, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

#[derive(Debug)]
pub enum Error {
    /// restic est introuvable ou ne démarre pas.
    Start(io::Error),
    WrongPassword,
    /// Le dépôt n'existe pas ou son disque est débranché.
    RepositoryMissing,
    DiskFull,
    Cancelled,
    /// Un autre travail utilise le dépôt.
    Locked,
    /// Le serveur qui garde le dépôt a posé problème.
    Server(server::Error),
    /// restic a échoué, avec son message.
    Failed {
        code: Option<i32>,
        message: String,
    },
    UnexpectedOutput(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Start(e) => write!(f, "restic ne démarre pas : {e}"),
            Error::WrongPassword => write!(f, "mot de passe refusé"),
            Error::RepositoryMissing => write!(f, "dépôt introuvable"),
            Error::DiskFull => write!(f, "disque plein"),
            Error::Cancelled => write!(f, "opération annulée"),
            Error::Locked => write!(f, "dépôt déjà utilisé"),
            Error::Server(e) => write!(f, "serveur : {e:?}"),
            Error::Failed { code, message } => {
                write!(f, "restic a échoué (code {code:?}) : {message}")
            }
            Error::UnexpectedOutput(s) => write!(f, "réponse inattendue de restic : {s}"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupSummary {
    pub snapshot_id: String,
    pub files: u64,
    pub bytes: u64,
    /// Des fichiers n'ont pas pu être lus. À montrer à l'utilisateur, jamais à taire.
    pub incomplete: bool,
}

/// Résultat d'une sauvegarde de fichiers choisis.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackupReport {
    pub snapshot_id: String,
    pub files: u64,
    pub bytes: u64,
    /// Espace ajouté dans le dépôt.
    pub added: u64,
    pub problems: Problems,
    pub compared: Compared,
}

/// Ce que la sauvegarde a vu par rapport à la version d'avant.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Compared {
    /// Fichiers restés tels quels.
    pub same: u64,
    /// Contenus jamais vus. Un fichier seulement renommé n'en apporte pas.
    pub fresh: u64,
    /// Un emplacement coché était introuvable : ses fichiers ne sont pas
    /// forcément supprimés.
    pub partial: bool,
}

/// Fichiers qui n'ont pas pu être lus ou écrits. Seuls les premiers sont nommés.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problems {
    pub count: u64,
    pub first: Vec<String>,
    /// Certains noms sont refusés par la destination.
    #[serde(default)]
    pub names: bool,
}

impl Problems {
    pub fn add(&mut self, text: String) {
        self.count += 1;
        if self.first.len() < 50 {
            self.first.push(text);
        }
    }

    /// Un nom que la destination n'accepte pas.
    pub fn refuse(&mut self, text: String) {
        self.names = true;
        self.add(text);
    }

    pub fn merge(&mut self, other: Problems) {
        self.count += other.count;
        self.first.extend(other.first);
        self.first.truncate(50);
        self.names |= other.names;
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub percent_done: f64,
    pub total_files: u64,
    pub files_done: u64,
    pub total_bytes: u64,
    pub bytes_done: u64,
    /// La copie est finie : il reste à remettre en marche ce qui a été arrêté.
    pub closing: bool,
}

/// Une version enregistrée dans le dépôt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: String,
    pub time: String,
    pub hostname: String,
    pub paths: Vec<String>,
    #[serde(default)]
    pub summary: SnapshotSummary,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SnapshotSummary {
    pub total_files_processed: u64,
    pub total_bytes_processed: u64,
    pub data_added_packed: u64,
}

/// Un élément d'une version. `path` est le chemin dans le dépôt, avec des `/`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Entry {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub path: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub mtime: String,
}

/// Emplacement de restic : `BACKUPME_RESTIC`, sinon à côté de l'exécutable.
pub fn default_binary() -> PathBuf {
    if let Some(p) = std::env::var_os("BACKUPME_RESTIC") {
        return p.into();
    }
    bundled_binary()
}

/// restic rangé à côté de l'exécutable, sans tenir compte de l'environnement :
/// une personne ne doit pas pouvoir le remplacer dans un travail du service.
/// Son nom évite celui du paquet restic de Debian, rangé au même endroit.
pub fn bundled_binary() -> PathBuf {
    let file = if cfg!(windows) {
        "backupme-restic.exe"
    } else {
        "backupme-restic"
    };
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(file)))
        .unwrap_or_else(|| file.into())
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Place laissée aux autres programmes pendant un long travail.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    /// Priorité basse et la moitié des processeurs.
    #[default]
    Quiet,
    /// Priorité un peu basse et les trois quarts des processeurs.
    Normal,
    Max,
}

#[derive(Debug, Clone)]
pub struct Restic {
    binary: PathBuf,
    pub speed: Speed,
    /// Débit d'écriture au plus, en Mo par seconde. Zéro : sans limite.
    pub limit: u32,
    /// Lire les fichiers ouverts par un cliché du disque. Windows seulement,
    /// avec les droits d'administrateur.
    pub open_files: bool,
    /// Serveur qui garde le dépôt, et comment y entrer.
    pub remote: Option<(Server, Login)>,
    /// Programme lancé par restic pour joindre ce serveur : celui-ci même.
    pub bridge: PathBuf,
}

impl Restic {
    pub fn new(binary: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
            speed: Speed::Quiet,
            limit: 0,
            open_files: false,
            remote: None,
            bridge: std::env::current_exe().unwrap_or_default(),
        }
    }

    fn command(&self) -> Command {
        self.configure(Command::new(&self.binary))
    }

    /// Pour un long travail : laisse de la place aux autres programmes.
    fn quiet_command(&self) -> Command {
        #[cfg(unix)]
        let mut c = {
            let mut c = Command::new("/usr/bin/nice");
            let nice = match self.speed {
                Speed::Quiet => "10",
                Speed::Normal => "5",
                Speed::Max => "0",
            };
            c.args(["-n", nice]).arg(&self.binary);
            self.configure(c)
        };
        #[cfg(windows)]
        let mut c = {
            use std::os::windows::process::CommandExt;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            let mut c = self.command();
            c.creation_flags(match self.speed {
                Speed::Max => CREATE_NO_WINDOW,
                _ => CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS,
            });
            c
        };
        let cores = thread::available_parallelism().map_or(1, |n| n.get());
        let used = match self.speed {
            Speed::Quiet => cores / 2,
            Speed::Normal => cores * 3 / 4,
            Speed::Max => cores,
        };
        c.env("GOMAXPROCS", used.max(1).to_string())
            .env("RESTIC_PROGRESS_FPS", "2");
        c
    }

    fn configure(&self, mut c: Command) -> Command {
        // Les réglages restic de l'ordinateur ne doivent pas changer nos sauvegardes.
        for (key, _) in std::env::vars_os() {
            if key.to_string_lossy().to_uppercase().starts_with("RESTIC_") {
                c.env_remove(key);
            }
        }
        c.stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(CREATE_NO_WINDOW);
        }
        c
    }

    pub fn version(&self) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct Version {
            version: String,
        }
        let out = self
            .command()
            .args(["version", "--json"])
            .output()
            .map_err(Error::Start)?;
        let v: Version = parse(&succeed(out)?.stdout)?;
        Ok(v.version)
    }

    pub fn repository<'a>(
        &'a self,
        path: &'a Path,
        password: &'a str,
        cache: &'a Path,
    ) -> Repository<'a> {
        Repository {
            restic: self,
            path,
            password,
            cache,
        }
    }
}

pub struct Repository<'a> {
    restic: &'a Restic,
    path: &'a Path,
    password: &'a str,
    cache: &'a Path,
}

impl Repository<'_> {
    fn command<I, S>(&self, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.prepare(self.restic.command(), args)
    }

    fn prepare<I, S>(&self, mut c: Command, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        // Par l'environnement, et non en argument, que tous les comptes peuvent lire.
        c.env("RESTIC_PASSWORD", self.password).arg("--repo");
        match &self.restic.remote {
            None => c.arg(self.path),
            Some((server, login)) => {
                let bridge = self.restic.bridge.display();
                c.arg(format!("sftp:serveur:{}", self.path.display()))
                    .env(server::BRIDGE_ENV, server::route(server, login))
                    .arg("-o")
                    // restic lit cette option comme une ligne de CSV.
                    .arg(format!(
                        "\"sftp.command=\"\"{bridge}\"\" {}\"",
                        server::BRIDGE_ARG
                    ))
            }
        };
        c.arg("--cache-dir")
            .arg(self.cache)
            .arg("--json")
            .args(args);
        c
    }

    fn run<I, S>(&self, args: I) -> Result<Output, Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        succeed(self.command(args).output().map_err(Error::Start)?)
    }

    pub fn init(&self) -> Result<(), Error> {
        self.run(["init"]).map(drop)
    }

    /// Sauvegarde le contenu de `folder`, enregistré par rapport à ce dossier.
    pub fn backup(&self, folder: &Path) -> Result<BackupSummary, Error> {
        #[derive(Deserialize)]
        struct Summary {
            snapshot_id: String,
            total_files_processed: u64,
            total_bytes_processed: u64,
        }
        let out = self
            .command(["backup", "."])
            .current_dir(folder)
            .output()
            .map_err(Error::Start)?;
        // Code 3 : la version est créée, mais des fichiers n'ont pas pu être lus.
        let incomplete = out.status.code() == Some(3);
        let out = if incomplete { out } else { succeed(out)? };
        let line = out
            .stdout
            .split(|b| *b == b'\n')
            .rfind(|l| has_type(l, "summary"))
            .ok_or_else(|| Error::UnexpectedOutput("aucun résumé".into()))?;
        let s: Summary = parse(line)?;
        Ok(BackupSummary {
            snapshot_id: s.snapshot_id,
            files: s.total_files_processed,
            bytes: s.total_bytes_processed,
            incomplete,
        })
    }

    /// Vérifie que restic peut ouvrir `folder`, sans rien enregistrer ni lire
    /// le contenu des fichiers.
    #[cfg(unix)]
    pub fn can_open(&self, folder: &Path) -> Result<bool, Error> {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        // Tout exclure sous le dossier : restic l'ouvre, puis s'arrête là.
        let mut pattern = Vec::new();
        for b in folder.as_os_str().as_bytes() {
            if b"*?[]\\".contains(b) {
                pattern.push(b'\\');
            }
            pattern.push(*b);
        }
        pattern.extend(b"/*");
        let out = self
            .command(["backup", "--dry-run", "--exclude"])
            .arg(std::ffi::OsString::from_vec(pattern))
            .arg("--")
            .arg(folder)
            .output()
            .map_err(Error::Start)?;
        match out.status.code() {
            Some(3) => Ok(false),
            _ => succeed(out).map(|_| true),
        }
    }

    /// Contrôle le dépôt en relisant toutes ses données.
    pub fn check(&self) -> Result<(), Error> {
        self.run(["check", "--read-data"]).map(drop)
    }

    pub fn restore(&self, snapshot: &str, target: &Path) -> Result<(), Error> {
        self.run([
            OsStr::new("restore"),
            OsStr::new(snapshot),
            OsStr::new("--target"),
            target.as_os_str(),
        ])
        .map(drop)
    }
}

impl Repository<'_> {
    /// Vérifie le mot de passe et la présence du dépôt.
    pub fn open(&self) -> Result<(), Error> {
        self.run(["cat", "config"]).map(drop)
    }

    /// Ajoute une clé qui ouvre aussi le dépôt.
    pub fn add_key(&self, key: &str, user: &str, work: &Path) -> Result<(), Error> {
        // restic ne lit une nouvelle clé que dans un fichier. Celui-ci est
        // réservé à ce compte et effacé aussitôt.
        let file = temporary(work, key.as_bytes())?;
        self.run([
            OsStr::new("key"),
            OsStr::new("add"),
            OsStr::new("--user"),
            OsStr::new(user),
            OsStr::new("--new-password-file"),
            file.path().as_os_str(),
        ])
        .map(drop)
    }

    /// Retire les verrous laissés par un travail interrompu.
    pub fn unlock(&self) -> Result<(), Error> {
        self.run(["unlock"]).map(drop)
    }

    pub fn snapshots(&self) -> Result<Vec<Snapshot>, Error> {
        parse(&self.run(["snapshots"])?.stdout)
    }

    /// Contenu direct du dossier `path` d'une version.
    pub fn list(&self, snapshot: &str, path: &str) -> Result<Vec<Entry>, Error> {
        let out = self.run(["ls", "--", snapshot, path])?;
        let mut entries = Vec::new();
        for line in out.stdout.split(|b| *b == b'\n') {
            if has_type(line, "node") {
                let e: Entry = parse(line)?;
                if e.path != path {
                    entries.push(e);
                }
            }
        }
        Ok(entries)
    }

    /// Sauvegarde les fichiers choisis. `work` reçoit des listes temporaires.
    pub fn backup_plan(
        &self,
        plan: &Plan,
        work: &Path,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<BackupReport, Error> {
        #[derive(Deserialize)]
        struct Summary {
            snapshot_id: String,
            total_files_processed: u64,
            total_bytes_processed: u64,
            #[serde(default)]
            data_added_packed: u64,
            files_unmodified: u64,
            data_blobs: u64,
        }
        let mut sources = Vec::new();
        for s in &plan.sources {
            sources.extend_from_slice(s.as_os_str().as_encoded_bytes());
            sources.push(0);
        }
        let sources = temporary(work, &sources)?;
        let excludes = temporary(work, lines(&plan.excludes).as_bytes())?;
        let names = temporary(work, lines(&plan.name_excludes).as_bytes())?;
        let mut c = self.prepare(
            self.restic.quiet_command(),
            ["backup", "--tag", "backupme", "--group-by", "host"],
        );
        if self.restic.limit > 0 {
            // restic compte en Kio par seconde.
            c.arg("--limit-upload")
                .arg((u64::from(self.restic.limit) * 1_000_000 / 1024).to_string());
        }
        if self.restic.open_files && cfg!(windows) {
            c.arg("--use-fs-snapshot");
        }
        c.arg("--files-from-raw")
            .arg(sources.path())
            .arg("--exclude-file")
            .arg(excludes.path())
            .arg("--iexclude-file")
            .arg(names.path());
        let done = follow(c, cancel, on_progress)?;
        // Code 3 : la version est créée, mais des fichiers n'ont pas pu être lus.
        let mut problems = done.problems;
        if done.status.code() == Some(3) {
            problems.count = problems.count.max(1);
        } else {
            check_status(done.status, &done.stderr)?;
        }
        let line = done
            .summary
            .ok_or_else(|| Error::UnexpectedOutput("aucun résumé".into()))?;
        let s: Summary = parse(line.as_bytes())?;
        Ok(BackupReport {
            snapshot_id: s.snapshot_id,
            files: s.total_files_processed,
            bytes: s.total_bytes_processed,
            added: s.data_added_packed,
            problems,
            compared: Compared {
                same: s.files_unmodified,
                fresh: s.data_blobs,
                partial: false,
            },
        })
    }

    /// Chaque élément d'une version, un à la fois : la liste peut être longue.
    pub fn walk(
        &self,
        snapshot: &str,
        cancel: &AtomicBool,
        on_entry: &mut dyn FnMut(Entry),
    ) -> Result<(), Error> {
        let c = self.prepare(self.restic.quiet_command(), ["ls", "--", snapshot]);
        stream(c, cancel, |out| {
            for line in BufReader::new(out).split(b'\n') {
                let line = line.map_err(Error::Start)?;
                if has_type(&line, "node") {
                    on_entry(parse(&line)?);
                }
            }
            Ok(())
        })
    }

    /// Cherche des noms dans toutes les versions. `on_entry` reçoit aussi le
    /// contenu des dossiers trouvés : restic le donne avec eux.
    pub fn find(
        &self,
        patterns: &[String],
        cancel: &AtomicBool,
        on_entry: &mut dyn FnMut(&str, Entry),
    ) -> Result<(), Error> {
        let args = ["find", "--ignore-case", "--"];
        let args = args.into_iter().chain(patterns.iter().map(String::as_str));
        let c = self.prepare(self.restic.command(), args);
        stream(c, cancel, |out| {
            let mut reader = serde_json::Deserializer::from_reader(BufReader::new(out));
            reader
                .deserialize_seq(EachVersion(on_entry))
                .map_err(|e| Error::UnexpectedOutput(e.to_string()))
        })
    }

    /// Relit un fichier en entier sans l'écrire nulle part. Rend sa taille.
    pub fn read_back(&self, snapshot: &str, path: &str, cancel: &AtomicBool) -> Result<u64, Error> {
        let args = ["dump", "--", snapshot, path];
        let c = self.prepare(self.restic.quiet_command(), args);
        stream(c, cancel, |mut out| {
            io::copy(&mut out, &mut io::sink()).map_err(Error::Start)
        })
    }

    /// Contrôle la structure du dépôt et relit une partie de ses données.
    /// Les `of` parties couvrent ensemble tout le dépôt.
    pub fn check_part(&self, part: u32, of: u32, cancel: &AtomicBool) -> Result<(), Error> {
        let subset = format!("--read-data-subset={part}/{of}");
        self.long(["check", "--retry-lock", "1m", &subset], cancel)
    }

    /// Efface les versions de `host` que `keep` ne garde pas, et l'espace
    /// qu'elles occupaient.
    pub fn forget(&self, host: &str, keep: &[&str], cancel: &AtomicBool) -> Result<(), Error> {
        let fixed = ["forget", "--prune", "--retry-lock", "1m"];
        let filter = ["--tag", "backupme", "--group-by", "host", "--host", host];
        self.long(fixed.iter().chain(&filter).chain(keep), cancel)
    }

    /// Efface une version précise.
    pub fn forget_one(&self, id: &str, cancel: &AtomicBool) -> Result<(), Error> {
        self.long(["forget", "--prune", "--retry-lock", "1m", id], cancel)
    }

    fn long<I, S>(&self, args: I, cancel: &AtomicBool) -> Result<(), Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let c = self.prepare(self.restic.quiet_command(), args);
        let done = follow(c, cancel, &mut |_| {})?;
        check_status(done.status, &done.stderr)
    }

    /// Restaure `names`, pris dans le dossier `parent` d'une version, vers
    /// `target`, puis relit ce qui a été écrit. Sans nom, restaure tout le dossier.
    #[allow(clippy::too_many_arguments)]
    pub fn restore_items(
        &self,
        snapshot: &str,
        parent: &str,
        names: &[String],
        target: &Path,
        work: &Path,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Problems, Error> {
        let patterns: Vec<String> = names
            .iter()
            .map(|n| format!("/{}", crate::selection::escape(n, false)))
            .collect();
        let includes = temporary(work, lines(&patterns).as_bytes())?;
        let mut c = self.prepare(self.restic.quiet_command(), ["restore", "--verify"]);
        c.arg("--target").arg(target);
        if !names.is_empty() {
            c.arg("--include-file").arg(includes.path());
        }
        c.arg("--").arg(format!("{snapshot}:{parent}"));
        let done = follow(c, cancel, on_progress)?;
        if done.problems.count == 0 {
            check_status(done.status, &done.stderr)?;
        } else if done.stderr.to_lowercase().contains("no space left") {
            return Err(Error::DiskFull);
        }
        Ok(done.problems)
    }
}

fn lines(items: &[String]) -> String {
    items.iter().map(|i| format!("{i}\n")).collect()
}

fn temporary(work: &Path, content: &[u8]) -> Result<tempfile::NamedTempFile, Error> {
    let write = || {
        fs::create_dir_all(work)?;
        let mut f = tempfile::NamedTempFile::new_in(work)?;
        f.write_all(content)?;
        f.flush()?;
        Ok(f)
    };
    write().map_err(Error::Start)
}

struct Finished {
    status: ExitStatus,
    stderr: String,
    summary: Option<String>,
    problems: Problems,
}

/// Résultat de `restic find`, lu une version à la fois.
struct EachVersion<'a>(&'a mut dyn FnMut(&str, Entry));

impl<'de> Visitor<'de> for EachVersion<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("une liste de versions")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<(), A::Error> {
        #[derive(Deserialize)]
        struct Found {
            path: String,
            #[serde(rename = "type")]
            kind: String,
            #[serde(default)]
            size: u64,
            #[serde(default)]
            mtime: String,
        }
        #[derive(Deserialize)]
        struct Version {
            matches: Vec<Found>,
            snapshot: String,
        }
        while let Some(v) = all.next_element::<Version>()? {
            for m in v.matches {
                let entry = Entry {
                    name: m.path.rsplit('/').next().unwrap_or("").to_owned(),
                    kind: m.kind,
                    path: m.path,
                    size: m.size,
                    mtime: m.mtime,
                };
                (self.0)(&v.snapshot, entry);
            }
        }
        Ok(())
    }
}

/// Lance restic et lit sa sortie au fil de l'eau. L'arrête sur demande.
fn stream<T>(
    mut c: Command,
    cancel: &AtomicBool,
    read: impl FnOnce(ChildStdout) -> Result<T, Error>,
) -> Result<T, Error> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let mut child = c
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(Error::Start)?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let done = AtomicBool::new(false);
    let (value, status, stderr) = thread::scope(|s| {
        let errors = s.spawn(|| {
            let mut text = Vec::new();
            if let Some(mut e) = err {
                // La fin du message suffit, mais tout est lu pour ne pas bloquer restic.
                let _ = e.by_ref().take(64 * 1024).read_to_end(&mut text);
                let _ = io::copy(&mut e, &mut io::sink());
            }
            String::from_utf8_lossy(&text).into_owned()
        });
        let watch = s.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                if cancel.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            child.wait()
        });
        // Ferme la sortie en finissant : restic ne reste jamais à attendre.
        let value = out.map(read);
        done.store(true, Ordering::Relaxed);
        (value, watch.join(), errors.join().unwrap_or_default())
    });
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let status = status
        .unwrap_or_else(|_| Err(io::Error::other("restic")))
        .map_err(Error::Start)?;
    // L'échec de restic explique mieux qu'une sortie coupée.
    check_status(status, &stderr)?;
    value.unwrap_or_else(|| Err(Error::UnexpectedOutput(String::new())))
}

/// Lance restic, transmet sa progression et l'arrête sur demande.
fn follow(
    mut c: Command,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<Finished, Error> {
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    let mut child = c
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(Error::Start)?;
    let (send, lines) = mpsc::channel();
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let readers = [
        out.map(|s| read_lines(Box::new(s), false, send.clone())),
        err.map(|s| read_lines(Box::new(s), true, send)),
    ];
    let (mut summary, mut stderr, mut problems) = (None, String::new(), Problems::default());
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        let (is_err, line) = match lines.recv_timeout(Duration::from_millis(200)) {
            Ok(l) => l,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if let Some(text) = problem(&line) {
            problems.add(text);
        }
        if is_err {
            // La fin du message suffit pour expliquer un échec.
            if stderr.len() < 64 * 1024 {
                stderr.push_str(&line);
                stderr.push('\n');
            }
        } else if has_type(line.as_bytes(), "status") {
            if let Ok(p) = serde_json::from_str(&line) {
                on_progress(p);
            }
        } else if has_type(line.as_bytes(), "summary") {
            summary = Some(line);
        }
    }
    for r in readers.into_iter().flatten() {
        let _ = r.join();
    }
    Ok(Finished {
        status: child.wait().map_err(Error::Start)?,
        stderr,
        summary,
        problems,
    })
}

fn read_lines(
    stream: Box<dyn Read + Send>,
    is_err: bool,
    send: mpsc::Sender<(bool, String)>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line).trim_end().to_owned();
            if send.send((is_err, line)).is_err() {
                return;
            }
        }
    })
}

/// Texte d'une erreur qui touche un fichier, sans arrêter tout le travail.
fn problem(line: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Detail {
        message: String,
    }
    #[derive(Deserialize)]
    struct Message {
        message_type: String,
        error: Detail,
        #[serde(default)]
        item: String,
    }
    let m: Message = serde_json::from_str(line).ok()?;
    (m.message_type == "error").then(|| {
        if m.item.is_empty() || m.error.message.contains(&m.item) {
            m.error.message
        } else {
            format!("{} : {}", m.item, m.error.message)
        }
    })
}

fn has_type(line: &[u8], wanted: &str) -> bool {
    #[derive(Deserialize)]
    struct Message {
        message_type: String,
    }
    serde_json::from_slice::<Message>(line).is_ok_and(|m| m.message_type == wanted)
}

fn parse<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, Error> {
    serde_json::from_slice(bytes).map_err(|e| Error::UnexpectedOutput(e.to_string()))
}

fn succeed(out: Output) -> Result<Output, Error> {
    check_status(out.status, &String::from_utf8_lossy(&out.stderr))?;
    Ok(out)
}

fn check_status(status: ExitStatus, stderr: &str) -> Result<(), Error> {
    let lower = stderr.to_lowercase();
    if !status.success() {
        if let Some(e) = server::read_failure(stderr) {
            return Err(Error::Server(e));
        }
    }
    match status.code() {
        Some(0) => Ok(()),
        Some(10) => Err(Error::RepositoryMissing),
        Some(11) => Err(Error::Locked),
        Some(12) => Err(Error::WrongPassword),
        _ if lower.contains("no space left") || lower.contains("not enough space") => {
            Err(Error::DiskFull)
        }
        code => Err(Error::Failed {
            code,
            message: stderr.trim().to_owned(),
        }),
    }
}
