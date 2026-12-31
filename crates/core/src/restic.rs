//! Pilote le programme externe restic.

use serde::Deserialize;
use std::{
    ffi::OsStr,
    fmt, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

#[derive(Debug)]
pub enum Error {
    /// restic est introuvable ou ne démarre pas.
    Start(io::Error),
    WrongPassword,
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

/// Emplacement de restic : `BACKUPME_RESTIC`, sinon à côté de l'exécutable.
pub fn default_binary() -> PathBuf {
    if let Some(p) = std::env::var_os("BACKUPME_RESTIC") {
        return p.into();
    }
    let file = if cfg!(windows) {
        "restic.exe"
    } else {
        "restic"
    };
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(file)))
        .unwrap_or_else(|| file.into())
}

#[derive(Debug, Clone)]
pub struct Restic {
    binary: PathBuf,
}

impl Restic {
    pub fn new(binary: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
        }
    }

    fn command(&self) -> Command {
        let mut c = Command::new(&self.binary);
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
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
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
        let mut c = self.restic.command();
        // Par l'environnement, et non en argument, que tous les comptes peuvent lire.
        c.env("RESTIC_PASSWORD", self.password)
            .arg("--repo")
            .arg(self.path)
            .arg("--cache-dir")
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
    match out.status.code() {
        Some(0) => Ok(out),
        Some(12) => Err(Error::WrongPassword),
        code => Err(Error::Failed {
            code,
            message: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        }),
    }
}
