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
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    time::Duration,
};
use tools::{call, tail, Stop};

mod databases;
mod machines;
mod tools;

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
const SHOWN: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Preparation {
    /// MySQL ou MariaDB.
    Mysql(Database),
    Postgres(Database),
    /// Microsoft SQL Server, sur cet ordinateur Windows.
    Sqlserver(Database),
    Mongodb(Database),
    /// Le serveur au complet : il n'y a pas de nom de base.
    Redis(Database),
    Firebird(Database),
    Sqlite {
        file: PathBuf,
    },
    Virtualbox {
        machine: String,
    },
    Parallels {
        machine: String,
    },
    /// KVM ou QEMU, avec virt-manager ou GNOME Machines.
    Libvirt {
        machine: String,
    },
    Hyperv {
        machine: String,
    },
    /// Fichier `.vmx` de la machine.
    Vmware {
        file: PathBuf,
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
    #[serde(default)]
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
    /// Ce produit, ou ce réglage, ne peut pas marcher ici.
    Unsupported,
}

/// Façon de traiter une préparation.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Database,
    /// Arrêtée, copiée, puis remise en marche.
    Machine,
    Hyperv,
    Command,
}

fn failed(step: &str, reason: Reason, detail: impl Into<String>) -> Error {
    Error::PreparationFailed {
        step: step.to_owned(),
        reason,
        detail: detail.into(),
    }
}

impl Preparation {
    /// Nom montré dans une erreur, le même dans toutes les langues.
    pub fn label(&self) -> String {
        match self {
            Preparation::Mysql(d) => format!("MySQL, {}", d.database),
            Preparation::Postgres(d) => format!("PostgreSQL, {}", d.database),
            Preparation::Sqlserver(d) => format!("SQL Server, {}", d.database),
            Preparation::Mongodb(d) => format!("MongoDB, {}", d.database),
            Preparation::Redis(d) if d.host.is_empty() => "Redis".into(),
            Preparation::Redis(d) => format!("Redis, {}", d.host),
            Preparation::Firebird(d) => format!("Firebird, {}", databases::stem(&d.database)),
            Preparation::Sqlite { file } => format!("SQLite, {}", file_name(file)),
            Preparation::Virtualbox { machine } => format!("VirtualBox, {machine}"),
            Preparation::Parallels { machine } => format!("Parallels, {machine}"),
            Preparation::Libvirt { machine } => format!("KVM, {machine}"),
            Preparation::Hyperv { machine } => format!("Hyper-V, {machine}"),
            Preparation::Vmware { file } => format!("VMware, {}", file_name(file)),
            Preparation::Command { before, after } => {
                let line = before
                    .lines()
                    .chain(after.lines())
                    .find(|l| !l.trim().is_empty());
                line.unwrap_or_default().trim().chars().take(60).collect()
            }
        }
    }

    fn family(&self) -> Family {
        match self {
            Preparation::Mysql(_)
            | Preparation::Postgres(_)
            | Preparation::Sqlserver(_)
            | Preparation::Mongodb(_)
            | Preparation::Redis(_)
            | Preparation::Firebird(_)
            | Preparation::Sqlite { .. } => Family::Database,
            Preparation::Virtualbox { .. }
            | Preparation::Parallels { .. }
            | Preparation::Libvirt { .. }
            | Preparation::Vmware { .. } => Family::Machine,
            Preparation::Hyperv { .. } => Family::Hyperv,
            Preparation::Command { .. } => Family::Command,
        }
    }

    pub fn validate(&self) -> Result<(), Error> {
        let ok = match self {
            Preparation::Redis(d) => d.is_valid(),
            Preparation::Sqlserver(d) => {
                if !databases::is_local(&d.host) || !cfg!(windows) {
                    return Err(failed(&self.label(), Reason::Unsupported, ""));
                }
                !d.database.trim().is_empty() && d.is_valid()
            }
            Preparation::Mysql(d)
            | Preparation::Postgres(d)
            | Preparation::Mongodb(d)
            | Preparation::Firebird(d) => !d.database.trim().is_empty() && d.is_valid(),
            Preparation::Sqlite { file } => file.is_absolute(),
            Preparation::Vmware { file } => {
                file.is_absolute()
                    && file
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("vmx"))
            }
            Preparation::Virtualbox { machine }
            | Preparation::Parallels { machine }
            | Preparation::Libvirt { machine }
            | Preparation::Hyperv { machine } => {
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
        match self.family() {
            Family::Database => self.check_database(&go),
            Family::Machine => self.machine(&go).map(drop),
            Family::Hyperv => self.hyperv(None, &go),
            Family::Command => Ok(()),
        }
    }

    /// Lance le premier de ces programmes qui existe, et rend ce qu'il a dit.
    fn program(
        &self,
        names: &[&str],
        args: &[OsString],
        limit: Duration,
        cancel: &AtomicBool,
    ) -> Result<String, Error> {
        let mut c = self.tool(names)?;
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
            c.env("PATH", tools::search_path());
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

/// Ce qu'il faut défaire après la sauvegarde.
enum Undo {
    Start(Preparation),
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
            match p.family() {
                Family::Database => p.export(self, cancel)?,
                Family::Hyperv => p.hyperv(Some(&self.folder), cancel)?,
                Family::Machine => {
                    let mut m = p.machine(cancel)?;
                    match &m.state {
                        machines::State::Running => {
                            // Noté d'abord : l'arrêt peut être coupé après son effet.
                            self.undo.push(Undo::Start(p.clone()));
                            p.pause(&m, cancel)?;
                            // Ce qui se lit peut changer une fois arrêtée.
                            m = p.machine(cancel)?;
                        }
                        machines::State::Stopped => {}
                        machines::State::Other(s) => {
                            return Err(failed(&p.label(), Reason::Failed, s.as_str()))
                        }
                    }
                    m.fetch(p, self, cancel)?;
                    self.places.extend(m.places);
                }
                Family::Command => {
                    if let Preparation::Command { before, after } = p {
                        self.undo.push(Undo::Command(p.clone(), after.clone()));
                        p.shell(before, &self.folder, BEFORE, cancel)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Nouveau fichier d'export, jamais un qui existe.
    fn file(&self, name: &str, end: &str) -> Result<PathBuf, Error> {
        let base = folder_name(name)?;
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
                Undo::Start(p) => p.restart(&go),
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
}
