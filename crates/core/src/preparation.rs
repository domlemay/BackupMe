//! Ce qui se fait juste avant et juste après une sauvegarde : exporter une base
//! de données, mettre une machine virtuelle en pause, ou lancer une commande.
//!
//! Tout se passe avec les droits de la personne. Un mot de passe de base de
//! données n'est jamais demandé ni gardé : les outils lisent leur propre
//! fichier, comme `~/.pgpass`.

use crate::{
    backups::{folder_name, Error},
    selection::Selection,
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

/// Dossier des exports, dans le dossier personnel. Visible, pour qu'une base
/// restaurée se trouve facilement.
const EXPORTS: &str = "BackupMe exports";
/// Donné aux commandes : ce qu'elles y écrivent est sauvegardé, puis effacé.
const EXPORT_ENV: &str = "BACKUPME_EXPORT";
pub const MAX_PREPARATIONS: usize = 20;
/// Un programme bloqué ne doit pas retenir les autres sauvegardes pour toujours.
const BEFORE: Duration = Duration::from_secs(4 * 3600);
const AFTER: Duration = Duration::from_secs(30 * 60);
const CHECK: Duration = Duration::from_secs(60);
/// Fin des messages d'un programme, assez pour comprendre un échec.
const SAID: usize = 2000;
const SHOWN: usize = 400;
/// Disques de machine virtuelle, qui peuvent être hors de son dossier.
const DISKS: &[&str] = &["vdi", "vmdk", "vhd", "vhdx", "hdd", "qcow", "qed"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Preparation {
    /// MySQL ou MariaDB.
    Mysql(Database),
    Postgres(Database),
    Virtualbox {
        machine: String,
    },
    /// Chaque ligne se lance si la précédente a réussi.
    Command {
        #[serde(default)]
        before: String,
        #[serde(default)]
        after: String,
    },
}

/// Base à exporter. Ce qui est vide suit les réglages de l'outil.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Database {
    pub database: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// L'outil n'est pas installé sur cet ordinateur.
    ProgramMissing,
    Failed,
    TooLong,
    /// Un réglage vide, ou qui contient un signe interdit.
    Invalid,
}

fn failed(step: &str, reason: Reason, detail: impl Into<String>) -> Error {
    Error::PreparationFailed {
        step: step.to_owned(),
        reason,
        detail: detail.into(),
    }
}

impl Database {
    /// Un nom ne doit jamais être pris pour une option de l'outil. libpq lirait
    /// un nom avec `=` ou `://` comme une adresse, mot de passe compris.
    fn is_valid(&self) -> bool {
        let plain = |s: &str| !s.starts_with('-') && !s.chars().any(char::is_control);
        !self.database.trim().is_empty()
            && !self.database.contains('=')
            && !self.database.contains("://")
            && [&self.database, &self.user, &self.host]
                .iter()
                .all(|s| plain(s))
    }

    fn address(&self) -> Vec<String> {
        let mut args = Vec::new();
        if !self.host.is_empty() {
            args.push(format!("--host={}", self.host));
        }
        if let Some(p) = self.port {
            args.push(format!("--port={p}"));
        }
        args
    }
}

impl Preparation {
    /// Nom montré dans une erreur, le même dans toutes les langues.
    pub fn label(&self) -> String {
        match self {
            Preparation::Mysql(d) => format!("MySQL, {}", d.database),
            Preparation::Postgres(d) => format!("PostgreSQL, {}", d.database),
            Preparation::Virtualbox { machine } => format!("VirtualBox, {machine}"),
            Preparation::Command { before, after } => {
                let line = before
                    .lines()
                    .chain(after.lines())
                    .find(|l| !l.trim().is_empty());
                line.unwrap_or_default().trim().chars().take(60).collect()
            }
        }
    }

    pub fn validate(&self) -> Result<(), Error> {
        let ok = match self {
            Preparation::Mysql(d) | Preparation::Postgres(d) => d.is_valid(),
            Preparation::Virtualbox { machine } => {
                !machine.trim().is_empty()
                    && !machine.starts_with('-')
                    && !machine.chars().any(char::is_control)
            }
            Preparation::Command { before, after } => {
                let text = [before, after];
                text.iter().any(|t| !t.trim().is_empty())
                    && text.iter().all(|t| t.len() <= 4000 && !t.contains('\0'))
            }
        };
        if ok {
            Ok(())
        } else {
            Err(failed(&self.label(), Reason::Invalid, ""))
        }
    }

    /// Essaie sans rien changer : l'outil existe, et il trouve la base ou la
    /// machine. Une commande ne peut pas être essayée sans la lancer.
    pub fn check(&self) -> Result<(), Error> {
        self.validate()?;
        let go = AtomicBool::new(false);
        match self {
            Preparation::Mysql(d) | Preparation::Postgres(d) => {
                let dir = tempfile::tempdir()?;
                self.dump(d, &dir.path().join("essai"), true, &go)
            }
            Preparation::Virtualbox { machine } => self.machine(machine, &go).map(drop),
            Preparation::Command { .. } => Ok(()),
        }
    }

    fn dump(
        &self,
        d: &Database,
        to: &Path,
        structure_only: bool,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let mysql = matches!(self, Preparation::Mysql(_));
        let (names, mut args): (&[&str], Vec<OsString>) = if mysql {
            let options = [
                "--single-transaction",
                "--quick",
                "--routines",
                "--events",
                "--triggers",
                "--hex-blob",
                "--no-tablespaces",
            ];
            (
                &["mysqldump", "mariadb-dump"],
                options.iter().map(Into::into).collect(),
            )
        } else {
            // Jamais de question : personne n'est là pour y répondre.
            let options = ["--format=custom", "--no-password"];
            (&["pg_dump"], options.iter().map(Into::into).collect())
        };
        args.extend(d.address().into_iter().map(Into::into));
        let user = if mysql { "--user=" } else { "--username=" };
        if !d.user.is_empty() {
            args.push(format!("{user}{}", d.user).into());
        }
        if structure_only {
            let only = if mysql { "--no-data" } else { "--schema-only" };
            args.push(only.into());
        }
        // L'outil écrit lui-même le fichier : l'encodage reste le sien.
        let mut file = OsString::from(if mysql { "--result-file=" } else { "--file=" });
        file.push(to);
        args.push(file);
        if mysql {
            args.push("--databases".into());
            args.push((&d.database).into());
        } else {
            args.push(format!("--dbname={}", d.database).into());
        }
        let limit = if structure_only { CHECK } else { BEFORE };
        self.program(names, &args, limit, cancel)?;
        if fs::metadata(to).map_or(0, |m| m.len()) == 0 {
            return Err(failed(&self.label(), Reason::Failed, "export vide"));
        }
        Ok(())
    }

    fn machine(&self, name: &str, cancel: &AtomicBool) -> Result<Machine, Error> {
        let args = ["showvminfo", name, "--machinereadable"].map(OsString::from);
        let said = self.program(&["VBoxManage"], &args, CHECK, cancel)?;
        Machine::read(&said)
            .ok_or_else(|| failed(&self.label(), Reason::Failed, "réponse inattendue"))
    }

    /// Lance le premier de ces programmes qui existe, et rend ce qu'il a dit.
    fn program(
        &self,
        names: &[&str],
        args: &[OsString],
        limit: Duration,
        cancel: &AtomicBool,
    ) -> Result<String, Error> {
        let Some(path) = names.iter().find_map(|n| find(n)) else {
            return Err(failed(&self.label(), Reason::ProgramMissing, names[0]));
        };
        let mut c = Command::new(path);
        c.args(args);
        self.call(c, limit, cancel)
    }

    fn shell(
        &self,
        text: &str,
        folder: &Path,
        limit: Duration,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        #[cfg(unix)]
        let mut c = {
            let mut c = Command::new("/bin/sh");
            c.arg("-ec").arg(lines.join("\n"));
            c.env("PATH", search_path());
            c
        };
        #[cfg(windows)]
        let mut c = {
            use std::os::windows::process::CommandExt;
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
            let mut c = Command::new(Path::new(&root).join("System32").join("cmd.exe"));
            // Tel quel : cmd ne lit pas les guillemets comme les autres programmes.
            c.raw_arg(format!("/D /S /C \"{}\"", lines.join(" && ")));
            c
        };
        c.env(EXPORT_ENV, folder);
        self.call(c, limit, cancel).map(drop)
    }

    fn call(&self, mut c: Command, limit: Duration, cancel: &AtomicBool) -> Result<String, Error> {
        let label = self.label();
        match call(&mut c, limit, cancel) {
            Ok((status, said)) if status.success() => Ok(said),
            Ok((status, said)) => {
                // VirtualBox ajoute des lignes qui n'aident que ses auteurs.
                let useful: Vec<&str> = said
                    .lines()
                    .filter(|l| !l.contains("error: Details:") && !l.contains("error: Context:"))
                    .collect();
                let useful = useful.join("\n");
                let end = tail(useful.trim(), SHOWN);
                let detail = if end.is_empty() {
                    status.to_string()
                } else {
                    end.to_owned()
                };
                Err(failed(&label, Reason::Failed, detail))
            }
            Err(Stop::Cancelled) => Err(Error::Cancelled),
            Err(Stop::TooLong) => Err(failed(&label, Reason::TooLong, "")),
            Err(Stop::Io(e)) => Err(failed(&label, Reason::Failed, e.to_string())),
        }
    }
}

/// Ce que VirtualBox dit d'une machine.
#[derive(Debug, PartialEq, Eq)]
struct Machine {
    state: String,
    /// Dossier de la machine, puis ses disques rangés ailleurs.
    places: Vec<PathBuf>,
}

impl Machine {
    fn read(said: &str) -> Option<Self> {
        let value = |v: &str| {
            let v = v.trim().trim_matches('"');
            // VirtualBox double les barres inversées sous Windows.
            v.replace("\\\\", "\\")
        };
        let (mut state, mut folder, mut disks) = (None, None, Vec::new());
        for (key, v) in said.lines().filter_map(|l| l.split_once('=')) {
            let v = value(v);
            match key.trim().trim_matches('"') {
                "VMState" => state = Some(v),
                "CfgFile" => folder = Path::new(&v).parent().map(Path::to_owned),
                "SnapFldr" if Path::new(&v).is_absolute() && Path::new(&v).is_dir() => {
                    disks.push(v.into())
                }
                _ => {
                    let p = PathBuf::from(&v);
                    let kind = p.extension().and_then(OsStr::to_str).map(str::to_lowercase);
                    if p.is_absolute() && kind.is_some_and(|k| DISKS.contains(&k.as_str())) {
                        disks.push(p);
                    }
                }
            }
        }
        let folder = folder.filter(|f| f.is_absolute())?;
        disks.retain(|d| !d.starts_with(&folder));
        disks.sort();
        disks.dedup();
        Some(Self {
            state: state?,
            places: std::iter::once(folder).chain(disks).collect(),
        })
    }
}

/// Ce qu'il faut défaire après la sauvegarde.
enum Undo {
    Start(Preparation, String),
    Command(Preparation, String),
}

/// Travail fait avant une sauvegarde. `finish` est toujours appelé, même si la
/// sauvegarde échoue : une machine arrêtée par nous doit repartir.
pub(crate) struct Prepared {
    undo: Vec<Undo>,
    folder: PathBuf,
    /// Présent tant que le dossier des exports nous appartient.
    mark: PathBuf,
    /// À sauvegarder en plus des fichiers cochés.
    pub places: Vec<PathBuf>,
}

impl Prepared {
    /// `name` nomme le dossier des exports, et `mark` prouve qu'il est à nous.
    pub fn new(root: &Path, name: &str, mark: PathBuf) -> Result<Self, Error> {
        let folder = root.join(EXPORTS).join(folder_name(name)?);
        if mark.exists() {
            // Reste d'une sauvegarde coupée.
            remove(&folder)?;
        } else if fs::symlink_metadata(&folder).is_ok() {
            // Des exports restaurés ici par la personne : on n'y touche pas.
            let aside = (2..)
                .map(|n| folder.with_file_name(format!("{} ({n})", file_name(&folder))))
                .find(|p| fs::symlink_metadata(p).is_err());
            if let Some(p) = aside {
                fs::rename(&folder, p)?;
            }
        }
        if let Some(p) = mark.parent() {
            fs::create_dir_all(p)?;
        }
        fs::write(&mark, "")?;
        create_private(&folder)?;
        Ok(Self {
            undo: Vec::new(),
            places: vec![folder.clone()],
            folder,
            mark,
        })
    }

    pub fn before(&mut self, all: &[Preparation], cancel: &AtomicBool) -> Result<(), Error> {
        for p in all {
            p.validate()?;
            match p {
                Preparation::Mysql(d) | Preparation::Postgres(d) => {
                    let to = self.file(d, p)?;
                    p.dump(d, &to, false, cancel)?;
                }
                Preparation::Virtualbox { machine } => {
                    let m = p.machine(machine, cancel)?;
                    match m.state.as_str() {
                        "running" | "paused" => {
                            // Noté d'abord : l'arrêt peut être coupé après son effet.
                            self.undo.push(Undo::Start(p.clone(), machine.clone()));
                            let args = ["controlvm", machine, "savestate"].map(OsString::from);
                            p.program(&["VBoxManage"], &args, BEFORE, cancel)?;
                        }
                        "poweroff" | "aborted" | "aborted-saved" | "saved" => {}
                        other => return Err(failed(&p.label(), Reason::Failed, other)),
                    }
                    self.places.extend(m.places);
                }
                Preparation::Command { before, after } => {
                    self.undo.push(Undo::Command(p.clone(), after.clone()));
                    p.shell(before, &self.folder, BEFORE, cancel)?;
                }
            }
        }
        Ok(())
    }

    fn file(&self, d: &Database, p: &Preparation) -> Result<PathBuf, Error> {
        let end = match p {
            Preparation::Mysql(_) => "sql",
            _ => "dump",
        };
        let base = folder_name(&d.database)?;
        // La même base sur deux serveurs ne doit pas s'écraser.
        let names = std::iter::once(format!("{base}.{end}"))
            .chain((2..).map(|n| format!("{base} ({n}).{end}")));
        names
            .map(|n| self.folder.join(n))
            .find(|p| !p.exists())
            .ok_or(Error::InvalidName)
    }

    /// Ajoute les exports et les machines aux fichiers cochés.
    pub fn add_to(&self, s: &mut Selection) -> Result<(), Error> {
        for e in fs::read_dir(&self.folder)? {
            // Un export que personne ne sauvegarde serait une fausse sécurité.
            if let Some(pattern) = s.skips(&e?.file_name().to_string_lossy()) {
                return Err(Error::InvalidPattern { pattern });
            }
        }
        for p in &self.places {
            if p == &self.folder && fs::read_dir(p)?.next().is_none() {
                continue;
            }
            s.rules.retain(|r, _| !r.starts_with(p));
            s.rules.insert(p.clone(), true);
        }
        Ok(())
    }

    /// Remet tout en marche, du dernier au premier, et rend le premier échec.
    /// Ne s'arrête pas sur demande : rien ne doit rester arrêté.
    pub fn finish(self) -> Option<Error> {
        let go = AtomicBool::new(false);
        let mut first = None;
        for u in self.undo.iter().rev() {
            let result = match u {
                Undo::Start(p, machine) => restart(p, machine, &go),
                Undo::Command(p, after) => p.shell(after, &self.folder, AFTER, &go),
            };
            if let Err(e) = result {
                first.get_or_insert(e);
            }
        }
        let cleaned = remove(&self.folder).and_then(|()| fs::remove_file(&self.mark));
        if let Some(parent) = self.folder.parent() {
            // Seulement s'il est vide.
            let _ = fs::remove_dir(parent);
        }
        first.or(cleaned.err().map(Error::from))
    }
}

/// Repart sans fenêtre : il n'y a peut-être personne devant l'ordinateur.
fn restart(p: &Preparation, machine: &str, go: &AtomicBool) -> Result<(), Error> {
    // L'arrêt demandé a pu échouer : une machine en marche n'est pas une erreur.
    if p.machine(machine, go).is_ok_and(|m| m.state == "running") {
        return Ok(());
    }
    let args = ["startvm", machine, "--type", "headless"].map(OsString::from);
    #[cfg(target_os = "linux")]
    if let Some((c, program)) = outside().zip(find("VBoxManage")) {
        let mut c = c;
        c.arg(program).args(&args);
        return p.call(c, AFTER, go).map(drop);
    }
    p.program(&["VBoxManage"], &args, AFTER, go).map(drop)
}

/// Sous Linux, le service interdit à ce qu'il lance de gagner des droits, et
/// VirtualBox en a besoin pour démarrer une machine. Le gestionnaire de la
/// session de la personne la démarre alors, avec les droits de celle-ci.
#[cfg(target_os = "linux")]
fn outside() -> Option<Command> {
    use std::os::unix::fs::MetadataExt;
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let limited = |l: &str| l.strip_prefix("NoNewPrivs:").map(str::trim) == Some("1");
    if !status.lines().any(limited) {
        return None;
    }
    let runtime = format!("/run/user/{}", fs::metadata("/proc/self").ok()?.uid());
    let mut c = Command::new("/usr/bin/systemd-run");
    c.args(["--user", "--quiet", "--collect", "--wait", "--pipe"])
        // La machine doit survivre à la commande qui l'a démarrée.
        .args(["--property=KillMode=process", "--"])
        .env("XDG_RUNTIME_DIR", runtime);
    Some(c)
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Un export n'est pas chiffré : les autres comptes ne doivent pas le lire.
fn create_private(folder: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(folder)
}

enum Stop {
    Cancelled,
    TooLong,
    Io(io::Error),
}

impl From<io::Error> for Stop {
    fn from(e: io::Error) -> Self {
        Stop::Io(e)
    }
}

/// Lance un programme sans entrée, et garde la fin de ce qu'il dit.
fn call(
    c: &mut Command,
    limit: Duration,
    cancel: &AtomicBool,
) -> Result<(ExitStatus, String), Stop> {
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = c.spawn()?;
    let said = Arc::new(Mutex::new(Vec::new()));
    let readers = [
        child.stdout.take().map(|o| listen(o, &said)),
        child.stderr.take().map(|o| listen(o, &said)),
    ];
    let started = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        let stop = if cancel.load(Ordering::Relaxed) {
            Some(Stop::Cancelled)
        } else {
            (started.elapsed() > limit).then_some(Stop::TooLong)
        };
        if let Some(why) = stop {
            end(&mut child);
            return Err(why);
        }
        thread::sleep(Duration::from_millis(50));
    };
    // Un programme laissé en arrière-plan peut garder la sortie ouverte.
    let ended = Instant::now();
    while ended.elapsed() < Duration::from_secs(1)
        && readers.iter().flatten().any(|r| !r.is_finished())
    {
        thread::sleep(Duration::from_millis(5));
    }
    let said = said.lock().unwrap_or_else(PoisonError::into_inner);
    Ok((status, String::from_utf8_lossy(&said).into_owned()))
}

fn listen(
    mut from: impl Read + Send + 'static,
    said: &Arc<Mutex<Vec<u8>>>,
) -> thread::JoinHandle<()> {
    let said = Arc::clone(said);
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(n @ 1..) = from.read(&mut buffer) {
            let mut all = said.lock().unwrap_or_else(PoisonError::into_inner);
            all.extend_from_slice(&buffer[..n]);
            // La description d'une machine est longue ; un bavardage sans fin, non.
            let extra = all.len().saturating_sub(SAID * 100);
            all.drain(..extra);
        }
    })
}

/// Arrête un programme et tout ce qu'il a lancé.
fn end(child: &mut Child) {
    let id = child.id();
    let quiet = |program: &Path, args: &[&str]| {
        let mut c = Command::new(program);
        c.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let _ = c.status();
    };
    #[cfg(unix)]
    {
        let group = format!("-{id}");
        quiet(Path::new("/bin/kill"), &["-TERM", "--", &group]);
        for _ in 0..30 {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        quiet(Path::new("/bin/kill"), &["-KILL", "--", &group]);
    }
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let program = Path::new(&root).join("System32").join("taskkill.exe");
        quiet(&program, &["/T", "/F", "/PID", &id.to_string()]);
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn tail(text: &str, max: usize) -> &str {
    let skip = text.chars().count().saturating_sub(max);
    text.char_indices()
        .nth(skip)
        .map_or("", |(i, _)| &text[i..])
}

/// Cherche un outil dans le PATH, puis où ses installateurs le mettent. Le
/// service démarre avec un PATH très court.
fn find(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    folders()
        .into_iter()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}

#[cfg(unix)]
fn search_path() -> OsString {
    std::env::join_paths(folders()).unwrap_or_default()
}

fn folders() -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    // Jamais le dossier courant, que le PATH peut désigner par un vide.
    let mut all: Vec<PathBuf> = std::env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .collect();
    #[cfg(unix)]
    let known = [
        "/usr/local/bin",
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
        "/opt/homebrew/bin",
        "/usr/local/mysql/bin",
        "/opt/local/bin",
        "/Applications/Postgres.app/Contents/Versions/latest/bin",
        "/opt/homebrew/opt/*/bin",
        "/usr/local/opt/*/bin",
        "/Library/PostgreSQL/*/bin",
    ]
    .map(PathBuf::from);
    #[cfg(windows)]
    let known: Vec<PathBuf> = {
        let programs =
            std::env::var_os("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into());
        let programs = Path::new(&programs);
        [
            "Oracle\\VirtualBox",
            "PostgreSQL\\*\\bin",
            "MySQL\\*\\bin",
            "MariaDB*\\bin",
        ]
        .iter()
        .map(|p| programs.join(p))
        .chain(["C:\\xampp\\mysql\\bin".into()])
        .collect()
    };
    for k in known {
        for p in expand(&k) {
            if !all.contains(&p) {
                all.push(p);
            }
        }
    }
    all
}

/// Remplace la partie qui finit par `*`, la plus récente version en premier :
/// un vieil outil refuse une base plus récente que lui.
fn expand(path: &Path) -> Vec<PathBuf> {
    let parts: Vec<_> = path.components().collect();
    let star = parts
        .iter()
        .position(|c| c.as_os_str().to_string_lossy().ends_with('*'));
    let Some(i) = star else {
        return vec![path.to_owned()];
    };
    let base: PathBuf = parts[..i].iter().collect();
    let rest: PathBuf = parts[i + 1..].iter().collect();
    let start = parts[i].as_os_str().to_string_lossy();
    let start = start.trim_end_matches('*');
    let mut names: Vec<String> = fs::read_dir(&base)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with(start))
        .collect();
    names.sort_by_key(|n| std::cmp::Reverse(version(n)));
    names.iter().map(|n| base.join(n).join(&rest)).collect()
}

fn version(name: &str) -> Vec<u32> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter_map(|n| n.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database(name: &str) -> Database {
        Database {
            database: name.into(),
            ..Database::default()
        }
    }

    #[test]
    fn names_never_become_options_or_addresses() {
        assert!(Preparation::Mysql(database("clients 2026"))
            .validate()
            .is_ok());
        for bad in [
            "",
            " ",
            "--all",
            "a\nb",
            "host=x password=y",
            "postgres://x",
        ] {
            let p = Preparation::Postgres(database(bad));
            assert!(p.validate().is_err(), "{bad:?}");
        }
        let vm = |m: &str| Preparation::Virtualbox { machine: m.into() };
        assert!(vm("-x").validate().is_err());
        assert!(vm("Serveur web").validate().is_ok());
    }

    #[test]
    fn newest_tools_come_first() {
        let d = tempfile::tempdir().unwrap();
        for v in ["9.6", "17", "16"] {
            fs::create_dir_all(d.path().join(v)).unwrap();
        }
        let found = expand(&d.path().join("*").join("bin"));
        let want = ["17", "16", "9.6"].map(|v| d.path().join(v).join("bin"));
        assert_eq!(found, want);
    }

    #[test]
    #[cfg(unix)]
    fn reads_what_virtualbox_says() {
        let said = "name=\"Web\"\nCfgFile=\"/vm/Web/Web.vbox\"\nSnapFldr=\"/vm/Web/Snapshots\"\nVMState=\"running\"\n\
                    \"SATA-0-0\"=\"/vm/Web/Web.vdi\"\n\"SATA-1-0\"=\"/autre/Données.VMDK\"\n\
                    \"IDE-0-0\"=\"/iso/debian.iso\"\n\"IDE-1-0\"=\"none\"\n";
        let m = Machine::read(said).unwrap();
        assert_eq!(m.state, "running");
        assert_eq!(
            m.places,
            [PathBuf::from("/vm/Web"), "/autre/Données.VMDK".into()]
        );
        assert_eq!(Machine::read("bonjour"), None);
    }

    #[test]
    fn keeps_only_the_end_of_a_message() {
        assert_eq!(tail("abcé", 2), "cé");
        assert_eq!(tail("ab", 5), "ab");
    }
}
