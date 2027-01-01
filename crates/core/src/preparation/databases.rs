//! Exporter chaque sorte de base de données, sans l'arrêter.

use super::{failed, tools, Database, Preparation, Prepared, Reason, BEFORE, CHECK};
use crate::backups::{folder_name, Error};
use rusqlite::{backup::Backup, Connection, OpenFlags};
use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

/// Mots de passe que la personne range elle-même, un fichier par sorte de
/// base, pour les outils qui n'ont pas leur propre fichier.
const PASSWORDS: &str = ".backupme";

impl Database {
    /// Un nom ne doit jamais être pris pour une option de l'outil. libpq lirait
    /// un nom avec `=` ou `://` comme une adresse, mot de passe compris.
    pub(super) fn is_valid(&self) -> bool {
        let plain =
            |s: &str| !s.starts_with('-') && !s.contains("://") && !s.chars().any(char::is_control);
        !self.database.contains('=')
            && [&self.database, &self.user, &self.host]
                .iter()
                .all(|s| plain(s))
    }

    /// Adresse et utilisateur, avec les noms d'options de l'outil.
    fn options(&self, host: &str, port: &str, user: &str) -> Vec<OsString> {
        let port_text = self.port.map(|p| p.to_string()).unwrap_or_default();
        [(host, &self.host), (port, &port_text), (user, &self.user)]
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .flat_map(|(option, v)| {
                if option.ends_with('=') {
                    vec![format!("{option}{v}").into()]
                } else {
                    vec![(*option).into(), (*v).into()]
                }
            })
            .collect()
    }
}

impl Preparation {
    /// L'outil trouve la base. Rien n'est changé.
    pub(super) fn check_database(&self, cancel: &AtomicBool) -> Result<(), Error> {
        let dir = tempfile::tempdir()?;
        let to = dir.path().join("essai");
        match self {
            Preparation::Mysql(d) => self.mysql(d, &to, true, cancel),
            Preparation::Postgres(d) => self.postgres(d, &to, true, cancel),
            Preparation::Firebird(d) => self.firebird(d, &to, true, cancel),
            Preparation::Mongodb(d) => match self.mongodb(d, &to, CHECK, cancel) {
                // L'outil n'a pas d'essai à blanc. Encore occupé après une
                // minute, c'est qu'il a trouvé une grosse base.
                Err(Error::PreparationFailed {
                    reason: Reason::TooLong,
                    ..
                }) => Ok(()),
                result => result,
            },
            Preparation::Redis(d) => {
                let mut c = self.redis(d)?;
                c.arg("PING");
                let said = self.call(c, CHECK, cancel)?;
                // Un refus ne change pas le code de sortie.
                if said.contains("PONG") {
                    Ok(())
                } else {
                    Err(failed(&self.label(), Reason::Failed, said.trim()))
                }
            }
            Preparation::Sqlserver(d) => {
                let name = quoted(&bracketed(&d.database));
                let said = self.sql_server(
                    d,
                    &format!(
                        "SET NOCOUNT ON; SELECT CASE WHEN DB_ID({}) IS NULL THEN 'absente' ELSE \
                         'droit ' + ISNULL(CAST(HAS_PERMS_BY_NAME({name}, 'DATABASE', \
                         'BACKUP DATABASE') AS varchar(9)), '0') END",
                        quoted(&d.database)
                    ),
                    CHECK,
                    cancel,
                )?;
                if said.contains("droit 1") {
                    Ok(())
                } else {
                    Err(failed(&self.label(), Reason::Failed, said.trim()))
                }
            }
            Preparation::Sqlite { file } => self.open_sqlite(file).map(drop),
            _ => Ok(()),
        }
    }

    /// Exporte la base dans le dossier des exports.
    pub(super) fn export(&self, into: &Prepared, cancel: &AtomicBool) -> Result<(), Error> {
        let to = |name: &str, end: &str| into.file(name, end);
        match self {
            Preparation::Mysql(d) => self.mysql(d, &to(&d.database, "sql")?, false, cancel),
            Preparation::Postgres(d) => self.postgres(d, &to(&d.database, "dump")?, false, cancel),
            Preparation::Firebird(d) => {
                self.firebird(d, &to(stem(&d.database), "fbk")?, false, cancel)
            }
            Preparation::Mongodb(d) => {
                self.mongodb(d, &to(&d.database, "archive")?, BEFORE, cancel)
            }
            Preparation::Redis(d) => {
                let to = to("redis", "rdb")?;
                let mut c = self.redis(d)?;
                c.arg("--rdb").arg(&to);
                self.call(c, BEFORE, cancel)?;
                self.filled(&to)
            }
            Preparation::Sqlserver(d) => {
                let folder = self.sql_server_folder(d, &into.folder, cancel)?;
                let to = folder.join(format!("{}.bak", folder_name(&d.database)?));
                let text = format!(
                    "BACKUP DATABASE {} TO DISK = {} WITH COPY_ONLY, INIT, CHECKSUM",
                    bracketed(&d.database),
                    quoted(&to.to_string_lossy())
                );
                self.sql_server(d, &text, BEFORE, cancel)?;
                self.filled(&to)
            }
            Preparation::Sqlite { file } => {
                let (name, end) = match file.file_name().and_then(|n| n.to_str()) {
                    Some(n) => n.rsplit_once('.').unwrap_or((n, "db")),
                    None => ("base", "db"),
                };
                self.sqlite(file, &to(name, end)?)
            }
            _ => Ok(()),
        }
    }

    fn mysql(
        &self,
        d: &Database,
        to: &Path,
        structure_only: bool,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let mut args: Vec<OsString> = [
            "--single-transaction",
            "--quick",
            "--routines",
            "--events",
            "--triggers",
            "--hex-blob",
            "--no-tablespaces",
        ]
        .map(Into::into)
        .into();
        args.extend(d.options("--host=", "--port=", "--user="));
        if structure_only {
            args.push("--no-data".into());
        }
        // L'outil écrit lui-même le fichier : l'encodage reste le sien.
        args.push(joined("--result-file=", to));
        args.extend(["--databases".into(), (&d.database).into()]);
        let limit = if structure_only { CHECK } else { BEFORE };
        self.program(&["mysqldump", "mariadb-dump"], &args, limit, cancel)?;
        self.filled(to)
    }

    fn postgres(
        &self,
        d: &Database,
        to: &Path,
        structure_only: bool,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        // Jamais de question : personne n'est là pour y répondre.
        let mut args: Vec<OsString> = ["--format=custom", "--no-password"].map(Into::into).into();
        args.extend(d.options("--host=", "--port=", "--username="));
        if structure_only {
            args.push("--schema-only".into());
        }
        args.push(joined("--file=", to));
        args.push(format!("--dbname={}", d.database).into());
        let limit = if structure_only { CHECK } else { BEFORE };
        self.program(&["pg_dump"], &args, limit, cancel)?;
        self.filled(to)
    }

    fn firebird(
        &self,
        d: &Database,
        to: &Path,
        structure_only: bool,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let mut c = self.tool(&["gbak"])?;
        c.arg("-b");
        if structure_only {
            c.arg("-m");
        }
        if !d.user.is_empty() {
            c.arg("-user").arg(&d.user);
        }
        if let Some(p) = self.password()? {
            c.env("ISC_PASSWORD", p);
        }
        let port = d.port.map(|p| format!("/{p}")).unwrap_or_default();
        let base = match (d.host.as_str(), port.as_str()) {
            ("", "") => d.database.clone(),
            ("", port) => format!("localhost{port}:{}", d.database),
            (host, port) => format!("{host}{port}:{}", d.database),
        };
        c.arg(base).arg(to);
        let limit = if structure_only { CHECK } else { BEFORE };
        self.call(c, limit, cancel)?;
        self.filled(to)
    }

    fn mongodb(
        &self,
        d: &Database,
        to: &Path,
        limit: Duration,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let mut args = vec![
            OsString::from(format!("--db={}", d.database)),
            joined("--archive=", to),
        ];
        args.extend(d.options("--host=", "--port=", "--username="));
        // Un argument se voit de tous les comptes, pas ce fichier.
        let secret = tempfile::tempdir()?;
        if let Some(p) = self.password()?.filter(|_| !d.user.is_empty()) {
            let file = secret.path().join("mongodb.yml");
            let text = serde_json::to_string(&p).unwrap_or_default();
            fs::File::create(&file)?.write_all(format!("password: {text}\n").as_bytes())?;
            args.push(joined("--config=", &file));
            args.push("--authenticationDatabase=admin".into());
        }
        let said = self.program(&["mongodump"], &args, limit, cancel)?;
        // Une base absente donne un fichier presque vide, sans erreur.
        if said.contains("done dumping") {
            self.filled(to)
        } else {
            let detail = format!(
                "base introuvable ou vide. {}",
                super::tail(said.trim(), 200)
            );
            Err(failed(&self.label(), Reason::Failed, detail))
        }
    }

    fn redis(&self, d: &Database) -> Result<std::process::Command, Error> {
        let mut c = self.tool(&["redis-cli", "valkey-cli"])?;
        c.args(d.options("-h", "-p", "--user"));
        if let Some(p) = self.password()? {
            c.env("REDISCLI_AUTH", p);
        }
        Ok(c)
    }

    /// Lance du SQL avec le compte Windows de la personne.
    fn sql_server(
        &self,
        d: &Database,
        text: &str,
        limit: Duration,
        cancel: &AtomicBool,
    ) -> Result<String, Error> {
        let host = if d.host.is_empty() { "." } else { &d.host };
        let server = match d.port {
            Some(p) => format!("{host},{p}"),
            None => host.to_owned(),
        };
        // -C : le serveur est sur cet ordinateur, et son certificat est
        // presque toujours fait par lui-même. -x : pas de variables `$(…)`.
        let args = [
            "-S", &server, "-E", "-C", "-b", "-x", "-h", "-1", "-W", "-l", "30", "-Q", text,
        ]
        .map(OsString::from);
        self.program(&["sqlcmd"], &args, limit, cancel)
    }

    /// Le serveur écrit lui-même son export, avec son propre compte : il reçoit
    /// un dossier à lui dans celui de la personne.
    fn sql_server_folder(
        &self,
        d: &Database,
        exports: &Path,
        cancel: &AtomicBool,
    ) -> Result<PathBuf, Error> {
        let server = if d.host.is_empty() { "." } else { &d.host };
        let folder = (1..)
            .map(|n| exports.join(format!("SQL Server {n}")))
            .find(|p| !p.exists())
            .ok_or(Error::InvalidName)?;
        fs::create_dir(&folder)?;
        if let Some(account) = sql_server_account(server) {
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
            let program = Path::new(&root).join("System32").join("icacls.exe");
            let mut c = std::process::Command::new(program);
            c.arg(&folder)
                .arg("/grant")
                .arg(format!("{account}:(OI)(CI)M"));
            self.call(c, CHECK, cancel)?;
        }
        Ok(folder)
    }

    fn open_sqlite(&self, file: &Path) -> Result<Connection, Error> {
        let wrong = |e: rusqlite::Error| failed(&self.label(), Reason::Failed, e.to_string());
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let base = Connection::open_with_flags(file, flags).map_err(wrong)?;
        base.busy_timeout(CHECK).map_err(wrong)?;
        // L'ouverture seule ne lit rien.
        base.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
            .map_err(wrong)?;
        Ok(base)
    }

    fn sqlite(&self, file: &Path, to: &Path) -> Result<(), Error> {
        let wrong = |e: rusqlite::Error| failed(&self.label(), Reason::Failed, e.to_string());
        let from = self.open_sqlite(file)?;
        let mut copy = Connection::open(to).map_err(wrong)?;
        // D'un seul coup : par morceaux, une base très occupée ferait
        // recommencer la copie sans fin.
        let copying = Backup::new(&from, &mut copy).map_err(wrong)?;
        copying
            .run_to_completion(i32::MAX, Duration::from_millis(100), None)
            .map_err(wrong)?;
        drop(copying);
        copy.close().map_err(|(_, e)| wrong(e))?;
        self.filled(to)
    }

    fn filled(&self, to: &Path) -> Result<(), Error> {
        if fs::metadata(to).map_or(0, |m| m.len()) == 0 {
            return Err(failed(&self.label(), Reason::Failed, "export vide"));
        }
        Ok(())
    }

    /// Lit le mot de passe rangé par la personne, s'il y en a un.
    fn password(&self) -> Result<Option<String>, Error> {
        let name = match self {
            Preparation::Mongodb(_) => "mongodb",
            Preparation::Redis(_) => "redis",
            Preparation::Firebird(_) => "firebird",
            _ => return Ok(None),
        };
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
        let Some(home) = home else { return Ok(None) };
        let path = Path::new(&home).join(PASSWORDS).join(name);
        let Ok(file) = fs::File::open(&path) else {
            return Ok(None);
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if file.metadata()?.permissions().mode() & 0o077 != 0 {
                let detail = format!("chmod 600 {}", path.display());
                return Err(failed(&self.label(), Reason::Failed, detail));
            }
        }
        let mut text = String::new();
        file.take(4096).read_to_string(&mut text)?;
        Ok(text.lines().next().map(str::to_owned))
    }

    pub(super) fn tool(&self, names: &[&str]) -> Result<std::process::Command, Error> {
        names
            .iter()
            .find_map(|n| tools::find(n))
            .map(std::process::Command::new)
            .ok_or_else(|| failed(&self.label(), Reason::ProgramMissing, names[0]))
    }
}

fn joined(option: &str, path: &Path) -> OsString {
    let mut s = OsString::from(option);
    s.push(path);
    s
}

fn bracketed(name: &str) -> String {
    format!("[{}]", name.replace(']', "]]"))
}

fn quoted(text: &str) -> String {
    format!("N'{}'", text.replace('\'', "''"))
}

/// Nom d'un fichier sans son dossier ni sa fin, quel que soit le système.
pub(super) fn stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(n, _)| n)
}

/// Le serveur est sur cet ordinateur : il ne peut écrire l'export que là.
pub(super) fn is_local(host: &str) -> bool {
    let name = host.split(['\\', ',']).next().unwrap_or_default();
    let here = std::env::var("COMPUTERNAME").unwrap_or_default();
    ["", ".", "(local)", "localhost", "127.0.0.1", "(localdb)"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
        || (!here.is_empty() && name.eq_ignore_ascii_case(&here))
}

/// Compte de service d'une instance. LocalDB tourne déjà avec celui de la
/// personne.
fn sql_server_account(host: &str) -> Option<String> {
    let (name, instance) = host.split_once('\\').unwrap_or((host, ""));
    if name.eq_ignore_ascii_case("(localdb)") {
        return None;
    }
    let instance = instance.split(',').next().unwrap_or_default();
    Some(if instance.is_empty() {
        "NT SERVICE\\MSSQLSERVER".into()
    } else {
        format!("NT SERVICE\\MSSQL${instance}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sql_server_names_stay_names() {
        assert_eq!(bracketed("a]; DROP"), "[a]]; DROP]");
        assert_eq!(quoted("l'été"), "N'l''été'");
        assert!(is_local(".\\SQLEXPRESS") && is_local("localhost,1433") && is_local(""));
        assert!(!is_local("serveur.exemple.com") && !is_local("10.0.0.2\\X"));
        assert_eq!(
            sql_server_account(".\\SQLEXPRESS").unwrap(),
            "NT SERVICE\\MSSQL$SQLEXPRESS"
        );
        assert_eq!(
            sql_server_account("localhost").unwrap(),
            "NT SERVICE\\MSSQLSERVER"
        );
        assert_eq!(sql_server_account("(localdb)\\MSSQLLocalDB"), None);
    }

    #[test]
    fn a_path_from_any_system_gives_a_short_name() {
        assert_eq!(stem("C:\\bases\\clients.fdb"), "clients");
        assert_eq!(stem("/srv/clients.fdb"), "clients");
        assert_eq!(stem("employee"), "employee");
    }
}
