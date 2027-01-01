//! Lancer les outils des bases de données et des machines virtuelles : les
//! trouver, les écouter, et les arrêter avec tout ce qu'ils ont lancé.

use std::{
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

/// Fin des messages d'un programme, assez pour comprendre un échec.
const SAID: usize = 2000;

/// Sous Linux, le service interdit à ce qu'il lance de gagner des droits, et
/// VirtualBox en a besoin pour démarrer une machine. Le gestionnaire de la
/// session de la personne la démarre alors, avec les droits de celle-ci.
#[cfg(target_os = "linux")]
pub(super) fn outside() -> Option<Command> {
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

pub(super) enum Stop {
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
pub(super) fn call(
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

pub(super) fn tail(text: &str, max: usize) -> &str {
    let skip = text.chars().count().saturating_sub(max);
    text.char_indices()
        .nth(skip)
        .map_or("", |(i, _)| &text[i..])
}

/// Cherche un outil dans le PATH, puis où ses installateurs le mettent. Le
/// service démarre avec un PATH très court.
pub(super) fn find(name: &str) -> Option<PathBuf> {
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
pub(super) fn search_path() -> std::ffi::OsString {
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
        "/Library/Frameworks/Firebird.framework/Resources/bin",
        "/opt/firebird/bin",
        "/Applications/VMware Fusion.app/Contents/Library",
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
            "MongoDB\\Tools\\*\\bin",
            "Firebird\\*",
            "Firebird\\*\\bin",
            "Redis",
            "Microsoft SQL Server\\Client SDK\\ODBC\\*\\Tools\\Binn",
            "Microsoft SQL Server\\*\\Tools\\Binn",
            "SqlCmd",
            "VMware\\VMware Workstation",
        ]
        .iter()
        .map(|p| programs.join(p))
        .chain(
            std::env::var_os("ProgramFiles(x86)")
                .map(|p| Path::new(&p).join("VMware\\VMware Workstation")),
        )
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
    fn keeps_only_the_end_of_a_message() {
        assert_eq!(tail("abcé", 2), "cé");
        assert_eq!(tail("ab", 5), "ab");
    }
}
