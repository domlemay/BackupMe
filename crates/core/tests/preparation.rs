//! Bases de données, machines virtuelles et commandes autour d'une sauvegarde.
//! Exige `BACKUPME_RESTIC`. Chaque produit réel demande une variable, décrite
//! dans `docs/dev/environnement.md`. Sans elle, son test ne fait rien.

use backupme_core::{
    backups::{Backup, Backups, Error, Format, Launch, NewBackup, Outcome, Run, Secrets},
    preparation::{Database, Preparation, Reason},
    restic::{default_binary, Restic},
    selection::Selection,
    settings::Options,
    vault::{new_recovery_key, Place},
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};

const PASSWORD: &str = "une bonne phrase été";
static GO: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Memory(Mutex<HashMap<String, String>>);
impl Secrets for Memory {
    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(id.into(), secret.into());
        Ok(())
    }
    fn get(&self, id: &str) -> Option<String> {
        self.0.lock().unwrap().get(id).cloned()
    }
    fn delete(&self, _: &str) {}
}

struct Lab {
    _dir: tempfile::TempDir,
    root: PathBuf,
    app: Backups,
    backup: Backup,
}

fn lab() -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let root = dunce::canonicalize(dir.path()).unwrap();
    fs::create_dir_all(root.join("moi/Documents")).unwrap();
    fs::write(root.join("moi/Documents/a.txt"), "bonjour").unwrap();
    let app = Backups::new(
        root.join("reglages"),
        Some(root.join("moi")),
        Restic::new(default_binary()),
        Box::new(Memory::default()),
    );
    let new = NewBackup {
        name: "Essai".into(),
        selection: Selection {
            rules: [(root.join("moi/Documents"), true)].into(),
            ..Selection::default()
        },
        format: Format::Vault,
        destination: root.join("disque"),
        server: None,
        options: Options::default(),
    };
    let backup = app
        .create(new, PASSWORD, &new_recovery_key().unwrap(), "")
        .unwrap();
    Lab {
        _dir: dir,
        root,
        app,
        backup,
    }
}

impl Lab {
    fn exports(&self) -> PathBuf {
        self.root.join("moi/BackupMe exports")
    }

    fn add(&self, p: Preparation) {
        self.app.add_preparation(&self.backup.id, p).unwrap();
    }

    fn run(&self) -> Result<Run, Error> {
        self.app
            .run(&self.backup.id, Launch::default(), &GO, &mut |_| {})
    }

    /// Restaure la dernière version dans un nouveau dossier.
    fn restore(&self) -> PathBuf {
        let vault = self.app.known_vault(&self.backup.id).unwrap();
        let version = vault.versions().unwrap().remove(0);
        let to = self.root.join("retour");
        fs::create_dir_all(&to).unwrap();
        vault
            .restore(
                &version,
                &[],
                &Place::Folder(to.clone()),
                "restauré",
                &GO,
                &mut |_| {},
            )
            .unwrap();
        to
    }
}

fn find(root: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(root).ok()?.flatten().find_map(|e| {
        let p = e.path();
        if e.file_name() == name {
            return Some(p);
        }
        p.is_dir().then(|| find(&p, name)).flatten()
    })
}

fn command(before: &str, after: &str) -> Preparation {
    Preparation::Command {
        before: before.into(),
        after: after.into(),
    }
}

/// Écrit `text` dans `file` du dossier des exports, sur chaque système.
fn export(text: &str, file: &str) -> String {
    if cfg!(windows) {
        format!("echo {text}> \"%BACKUPME_EXPORT%\\{file}\"")
    } else {
        format!("echo {text} > \"$BACKUPME_EXPORT/{file}\"")
    }
}

#[test]
#[ignore = "demande le programme restic"]
fn commands_run_around_a_backup() {
    let l = lab();
    let trace = l.root.join("trace.txt");
    let note = |t: &str| format!("echo {t}>> \"{}\"", trace.display());
    l.add(command(
        &format!("{}\n\n{}", note("avant1"), export("donnees", "base.txt")),
        &note("apres1"),
    ));
    l.add(command(&note("avant2"), &note("apres2")));
    let r = l.run().unwrap();
    assert_eq!((r.outcome, r.after), (Outcome::Success, None));
    let said = fs::read_to_string(&trace).unwrap();
    let said: Vec<_> = said.split_whitespace().collect();
    assert_eq!(said, ["avant1", "avant2", "apres2", "apres1"]);
    // L'export est dans la sauvegarde, et nulle part ailleurs.
    assert!(!l.exports().exists());
    let copy = find(&l.restore(), "base.txt").unwrap();
    assert_eq!(fs::read_to_string(copy).unwrap().trim(), "donnees");
}

#[test]
#[ignore = "demande le programme restic"]
fn a_failed_command_stops_the_backup_but_not_the_restart() {
    let l = lab();
    let back = l.root.join("repart.txt");
    let again = format!("echo oui> \"{}\"", back.display());
    l.add(command("echo panne\nexit 3", &again));
    let Err(Error::PreparationFailed { reason, detail, .. }) = l.run() else {
        panic!("la sauvegarde aurait dû échouer");
    };
    assert_eq!((reason, detail.as_str()), (Reason::Failed, "panne"));
    assert!(back.exists());
    assert!(l
        .app
        .known_vault(&l.backup.id)
        .unwrap()
        .versions()
        .unwrap()
        .is_empty());

    // Un échec après la copie ne la cache pas, mais il est signalé.
    let p = l.app.get(&l.backup.id).unwrap().preparations.remove(0);
    l.app.remove_preparation(&l.backup.id, &p).unwrap();
    l.add(command("", "exit 4"));
    let r = l.run().unwrap();
    assert_eq!(r.outcome, Outcome::Success);
    assert!(matches!(r.after, Some(Error::PreparationFailed { .. })));
}

#[test]
#[ignore = "demande le programme restic"]
fn stopping_ends_the_command_and_runs_what_comes_after() {
    let l = lab();
    let back = l.root.join("repart.txt");
    let wait = if cfg!(windows) {
        "ping -n 60 127.0.0.1"
    } else {
        "sleep 60 | cat"
    };
    l.add(command(wait, &format!("echo oui> \"{}\"", back.display())));
    let cancel = AtomicBool::new(false);
    let started = std::time::Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_secs(2));
            cancel.store(true, Ordering::Relaxed);
        });
        let r = l
            .app
            .run(&l.backup.id, Launch::default(), &cancel, &mut |_| {});
        assert_eq!(r, Err(Error::Cancelled));
    });
    assert!(started.elapsed() < Duration::from_secs(30));
    assert!(back.exists());
}

#[test]
#[ignore = "demande le programme restic"]
fn restored_exports_are_never_erased() {
    let l = lab();
    l.add(command(&export("neuf", "base.txt"), ""));
    let mine = l.exports().join("Essai/base.txt");
    fs::create_dir_all(mine.parent().unwrap()).unwrap();
    fs::write(&mine, "restauré par la personne").unwrap();
    l.run().unwrap();
    assert!(!mine.exists());
    let kept = l.exports().join("Essai (2)/base.txt");
    assert_eq!(
        fs::read_to_string(kept).unwrap(),
        "restauré par la personne"
    );
}

#[test]
#[ignore = "demande le programme restic"]
fn an_excluded_export_is_an_error() {
    let l = lab();
    let mut s = l.backup.selection.clone();
    s.skip_names = vec!["*.TXT".into()];
    l.app.update_selection(&l.backup.id, s).unwrap();
    l.add(command(&export("x", "base.txt"), ""));
    assert_eq!(
        l.run(),
        Err(Error::InvalidPattern {
            pattern: "*.TXT".into()
        })
    );
}

#[test]
#[ignore = "demande le programme restic"]
fn chosen_programs_never_get_administrator_rights() {
    let l = lab();
    let trace = l.root.join("trace.txt");
    l.add(command(&format!("echo x> \"{}\"", trace.display()), ""));
    let launch = Launch {
        open_files: true,
        ..Launch::default()
    };
    let r = l.app.run(&l.backup.id, launch, &GO, &mut |_| {});
    assert_eq!(r, Err(Error::TooManyRights));
    assert!(!trace.exists());
}

#[test]
fn settings_of_a_newer_version_are_kept() {
    let l = lab();
    let file = l.root.join("reglages/sauvegardes.json");
    let text = fs::read_to_string(&file).unwrap();
    let newer = text.replacen("\"preparations\"", "\"futur\": [1], \"preparations\"", 1);
    assert_ne!(text, newer);
    fs::write(&file, newer).unwrap();
    l.add(command("", "cd ."));
    assert!(fs::read_to_string(&file).unwrap().contains("futur"));
}

/// De faux programmes, qui gardent l'état de leur machine dans un fichier.
#[cfg(unix)]
fn fake_programs() {
    use std::os::unix::fs::PermissionsExt;
    static READY: std::sync::Once = std::sync::Once::new();
    let dir = Path::new(concat!(env!("CARGO_TARGET_TMPDIR"), "/machines"));
    let start =
        r#"[ -e "$vm/refuse" ] && { echo "no driver" >&2; exit 1; }; echo running > "$vm/etat""#;
    let scripts = [
        (
            "VBoxManage",
            format!(
                r#"vm="$2"
[ -d "$vm" ] || {{ echo "Could not find a registered machine" >&2; exit 1; }}
case "$1" in
  showvminfo) printf 'CfgFile="%s/m.vbox"\nVMState="%s"\n"SATA-0-0"="%s-disque.vdi"\n' "$vm" "$(cat "$vm/etat")" "$vm" ;;
  controlvm) echo saved > "$vm/etat" ;;
  startvm) {start} ;;
esac"#
            ),
        ),
        (
            "prlctl",
            format!(
                r#"for vm; do :; done
[ -d "$vm" ] || {{ echo "Failed to get VM config" >&2; exit 1; }}
case "$1" in
  list) printf '[{{"State": "%s", "Home": "%s/", "Hardware": {{"hdd0": {{"image": "%s-disque.hdd"}}}}}}]\n' "$(cat "$vm/etat")" "$vm" "$vm" ;;
  suspend) echo suspended > "$vm/etat" ;;
  start) {start} ;;
esac"#
            ),
        ),
        (
            "vmrun",
            format!(
                r#"[ "$1" = -T ] || exit 9
vm="$(dirname "$4")"
case "$3" in
  list) echo "Total running VMs: 1"; cat "$FAUX_VMWARE" ;;
  suspend) echo suspended > "$vm/etat"; : > "$FAUX_VMWARE" ;;
  start) {start}; echo "$4" > "$FAUX_VMWARE" ;;
esac"#
            ),
        ),
    ];
    READY.call_once(|| {
        fs::create_dir_all(dir).unwrap();
        for (name, text) in scripts {
            let p = dir.join(name);
            fs::write(&p, format!("#!/bin/sh\n{text}\n")).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = std::env::var("PATH").unwrap();
        std::env::set_var("PATH", format!("{}:{path}", dir.display()));
        let running = dir.join("en-marche");
        fs::write(&running, "").unwrap();
        std::env::set_var("FAUX_VMWARE", running);
    });
}

/// `kept` est l'état écrit par la mise en pause, et `disk` un disque hors du
/// dossier de la machine.
#[cfg(unix)]
fn pauses_copies_and_starts(make: fn(&Path) -> Preparation, kept: &str, disk: &str) {
    fake_programs();
    let l = lab();
    let vm = l.root.join("Serveur web");
    fs::create_dir(&vm).unwrap();
    let out = l.root.join(format!("Serveur web-disque.{disk}"));
    fs::write(&out, "disque").unwrap();
    let text = format!("scsi0:0.fileName = \"{}\"\n", out.display());
    fs::write(vm.join("m.vmx"), text).unwrap();
    let set = |state: &str| {
        fs::write(vm.join("etat"), format!("{state}\n")).unwrap();
        let on = match state {
            "running" => vm.join("m.vmx").display().to_string(),
            _ => String::new(),
        };
        // Partagé entre les essais, qui tournent en même temps.
        if disk == "vmdk" {
            fs::write(std::env::var("FAUX_VMWARE").unwrap(), on).unwrap();
        }
    };
    let state = |p: &Path| fs::read_to_string(p.join("etat")).unwrap();
    set("running");
    let absent = l
        .app
        .add_preparation(&l.backup.id, make(Path::new("/absente")));
    assert!(matches!(
        absent,
        Err(Error::PreparationFailed {
            reason: Reason::Failed,
            ..
        })
    ));
    l.add(make(&vm));
    assert_eq!(l.run().unwrap().after, None);
    assert_eq!(state(&vm), "running\n");
    let back = l.restore();
    // Copiée pendant qu'elle était arrêtée, avec son disque rangé ailleurs.
    let copy = find(&back, "Serveur web").unwrap();
    assert_eq!(state(&copy), format!("{kept}\n"));
    let name = out.file_name().unwrap().to_str().unwrap();
    assert!(find(&back, name).is_some());

    // Une machine déjà arrêtée le reste.
    set("stopped");
    if kept == "saved" {
        set("poweroff");
    }
    let before = state(&vm);
    l.run().unwrap();
    assert_eq!(state(&vm), before);

    set("running");
    fs::write(vm.join("refuse"), "").unwrap();
    assert!(matches!(
        l.run().unwrap().after,
        Some(Error::PreparationFailed { .. })
    ));
}

#[test]
#[cfg(unix)]
#[ignore = "demande le programme restic"]
fn a_virtualbox_machine_is_saved_copied_and_started_again() {
    let make = |p: &Path| Preparation::Virtualbox {
        machine: p.display().to_string(),
    };
    pauses_copies_and_starts(make, "saved", "vdi");
}

#[test]
#[cfg(unix)]
#[ignore = "demande le programme restic"]
fn a_parallels_machine_is_suspended_copied_and_started_again() {
    let make = |p: &Path| Preparation::Parallels {
        machine: p.display().to_string(),
    };
    pauses_copies_and_starts(make, "suspended", "hdd");
}

#[test]
#[cfg(unix)]
#[ignore = "demande le programme restic"]
fn a_vmware_machine_is_suspended_copied_and_started_again() {
    let make = |p: &Path| Preparation::Vmware {
        file: p.join("m.vmx"),
    };
    pauses_copies_and_starts(make, "suspended", "vmdk");
}

fn sql(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{program} {args:?} : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn database(name: &str) -> Database {
    Database {
        database: name.into(),
        ..Database::default()
    }
}

#[test]
#[ignore = "demande le programme restic, et une base réelle si BACKUPME_MYSQL est défini"]
fn a_mysql_database_comes_back() {
    let Ok(name) = std::env::var("BACKUPME_MYSQL") else {
        return;
    };
    let l = lab();
    let run = |q: &str| sql("mysql", &["-N", "-e", q]);
    run(&format!(
        "DROP DATABASE IF EXISTS `{name}`; CREATE DATABASE `{name}` CHARACTER SET utf8mb4; \
         CREATE TABLE `{name}`.clients (id INT PRIMARY KEY, nom TEXT, photo BLOB) ENGINE=InnoDB; \
         INSERT INTO `{name}`.clients VALUES (1, 'Élodie 🚒', x'00ff0a'), (2, NULL, '')"
    ));
    let read = || run(&format!("SELECT id, nom, HEX(photo) FROM `{name}`.clients"));
    let before = read();
    let missing = Preparation::Mysql(database("base_absente"));
    assert!(l.app.add_preparation(&l.backup.id, missing).is_err());
    l.add(Preparation::Mysql(database(&name)));
    l.run().unwrap();
    run(&format!("DROP DATABASE `{name}`"));
    let file = find(&l.restore(), &format!("{name}.sql")).unwrap();
    run(&format!("source {}", file.display()));
    assert_eq!(read(), before);
}

#[test]
#[ignore = "demande le programme restic, et une base réelle si BACKUPME_POSTGRES est défini"]
fn a_postgres_database_comes_back() {
    let Ok(name) = std::env::var("BACKUPME_POSTGRES") else {
        return;
    };
    let l = lab();
    let run = |base: &str, q: &str| sql("psql", &["-w", "-At", "-d", base, "-c", q]);
    run("postgres", &format!("DROP DATABASE IF EXISTS \"{name}\""));
    run("postgres", &format!("CREATE DATABASE \"{name}\""));
    run(
        &name,
        "CREATE TABLE clients (id INT PRIMARY KEY, nom TEXT, photo BYTEA); \
         INSERT INTO clients VALUES (1, U&'\\00C9lodie', '\\x00ff0a'), (2, NULL, '')",
    );
    let read = || run(&name, "SELECT * FROM clients ORDER BY id");
    let before = read();
    let missing = Preparation::Postgres(database("base_absente"));
    assert!(l.app.add_preparation(&l.backup.id, missing).is_err());
    l.add(Preparation::Postgres(database(&name)));
    l.run().unwrap();
    run("postgres", &format!("DROP DATABASE \"{name}\""));
    let file = find(&l.restore(), &format!("{name}.dump")).unwrap();
    let file = file.display().to_string();
    sql(
        "pg_restore",
        &["-w", "--create", "--exit-on-error", "-d", "postgres", &file],
    );
    assert_eq!(read(), before);
}

#[test]
#[ignore = "demande le programme restic"]
fn a_busy_sqlite_database_comes_back() {
    let l = lab();
    let file = l.root.join("boutique.db");
    let base = rusqlite::Connection::open(&file).unwrap();
    base.execute_batch(
        "PRAGMA journal_mode = WAL; CREATE TABLE clients (nom TEXT); \
         INSERT INTO clients VALUES ('Élodie'); BEGIN; INSERT INTO clients VALUES ('pas finie')",
    )
    .unwrap();
    let missing = Preparation::Sqlite {
        file: l.root.join("absente.db"),
    };
    assert!(l.app.add_preparation(&l.backup.id, missing).is_err());
    let other = l.root.join("texte.db");
    fs::write(&other, "ceci n'est pas une base, mais un texte assez long").unwrap();
    let other = Preparation::Sqlite { file: other };
    assert!(l.app.add_preparation(&l.backup.id, other).is_err());
    l.add(Preparation::Sqlite { file });
    l.run().unwrap();
    let copy = find(&l.restore(), "boutique.db").unwrap();
    let copy = rusqlite::Connection::open(copy).unwrap();
    let names: String = copy
        .query_row("SELECT group_concat(nom) FROM clients", [], |r| r.get(0))
        .unwrap();
    assert_eq!(names, "Élodie");
}

#[test]
#[ignore = "demande le programme restic, et un serveur sans mot de passe si BACKUPME_REDIS est défini"]
fn a_redis_server_is_exported() {
    if std::env::var_os("BACKUPME_REDIS").is_none() {
        return;
    }
    let l = lab();
    sql("redis-cli", &["SET", "essai-backupme", "bonjour"]);
    let closed = Database {
        port: Some(1),
        ..Database::default()
    };
    let closed = Preparation::Redis(closed);
    assert!(l.app.add_preparation(&l.backup.id, closed).is_err());
    l.add(Preparation::Redis(Database::default()));
    l.run().unwrap();
    let copy = fs::read(find(&l.restore(), "redis.rdb").unwrap()).unwrap();
    assert!(copy.starts_with(b"REDIS") || copy.starts_with(b"VALKEY"));
    assert!(copy.windows(14).any(|w| w == b"essai-backupme"));
    sql("redis-cli", &["DEL", "essai-backupme"]);
}

/// `BACKUPME_FIREBIRD` : chemin d'une base à créer, sur le serveur local. Le mot
/// de passe de SYSDBA est celui de `~/.backupme/firebird`.
#[test]
#[ignore = "demande le programme restic, et un serveur si BACKUPME_FIREBIRD est défini"]
fn a_firebird_database_comes_back() {
    let Ok(path) = std::env::var("BACKUPME_FIREBIRD") else {
        return;
    };
    let home = std::env::var("HOME").unwrap();
    let password = fs::read_to_string(format!("{home}/.backupme/firebird")).unwrap();
    let password = password.trim();
    let isql = |base: &str, text: &str| {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("essai.sql");
        fs::write(&file, text).unwrap();
        let file = file.display().to_string();
        let mut args = vec![
            "-q",
            "-b",
            "-user",
            "SYSDBA",
            "-password",
            password,
            "-i",
            &file,
        ];
        if !base.is_empty() {
            args.push(base);
        }
        sql("isql-fb", &args)
    };
    isql(
        "",
        &format!(
            "CREATE DATABASE 'localhost:{path}' DEFAULT CHARACTER SET UTF8;\n\
             CREATE TABLE clients (nom VARCHAR(20));\nCOMMIT;\n\
             INSERT INTO clients VALUES ('bonjour');\nCOMMIT;\n"
        ),
    );
    let l = lab();
    let base = |p: &str| {
        Preparation::Firebird(Database {
            database: p.into(),
            user: "SYSDBA".into(),
            host: "localhost".into(),
            port: None,
        })
    };
    assert!(l
        .app
        .add_preparation(&l.backup.id, base("/absente.fdb"))
        .is_err());
    l.add(base(&path));
    l.run().unwrap();
    isql(&format!("localhost:{path}"), "DROP DATABASE;\n");
    let name = Path::new(&path).file_stem().unwrap().to_str().unwrap();
    let copy = find(&l.restore(), &format!("{name}.fbk")).unwrap();
    let server = format!("localhost:{path}");
    let copy = copy.display().to_string();
    sql(
        "gbak",
        &[
            "-c",
            "-user",
            "SYSDBA",
            "-password",
            password,
            &copy,
            &server,
        ],
    );
    let said = isql(&server, "SELECT nom FROM clients;\n");
    isql(&server, "DROP DATABASE;\n");
    assert!(said.contains("bonjour"), "{said}");
}

#[test]
#[ignore = "demande le programme restic, et un serveur si BACKUPME_MONGODB est défini"]
fn a_mongodb_database_comes_back() {
    let Ok(name) = std::env::var("BACKUPME_MONGODB") else {
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("clients.json");
    fs::write(&data, "{\"nom\": \"Élodie\"}\n").unwrap();
    let data = format!("--file={}", data.display());
    let base = format!("--db={name}");
    sql(
        "mongoimport",
        &["--drop", &base, "--collection=clients", &data],
    );
    let l = lab();
    let missing = Preparation::Mongodb(database("base_absente"));
    assert!(l.app.add_preparation(&l.backup.id, missing).is_err());
    l.add(Preparation::Mongodb(database(&name)));
    l.run().unwrap();
    let copy = find(&l.restore(), &format!("{name}.archive")).unwrap();
    let copy = format!("--archive={}", copy.display());
    let from = format!("--nsFrom={name}.*");
    let to = format!("--nsTo={name}_retour.*");
    sql("mongorestore", &["--drop", &copy, &from, &to]);
    let back = format!("--db={name}_retour");
    let said = sql("mongoexport", &[&back, "--collection=clients"]);
    assert!(said.contains("Élodie"), "{said}");
}

/// `BACKUPME_SQLSERVER` : nom du serveur, comme `.\SQLEXPRESS`.
#[test]
#[cfg(windows)]
#[ignore = "demande le programme restic, et un serveur si BACKUPME_SQLSERVER est défini"]
fn a_sql_server_database_comes_back() {
    let Ok(server) = std::env::var("BACKUPME_SQLSERVER") else {
        return;
    };
    let name = "essai ]clients";
    let run = |q: &str| sql("sqlcmd", &["-S", &server, "-E", "-C", "-b", "-W", "-Q", q]);
    run("IF DB_ID('essai ]clients') IS NOT NULL DROP DATABASE [essai ]]clients]");
    run("CREATE DATABASE [essai ]]clients]");
    run("CREATE TABLE [essai ]]clients].dbo.clients (nom NVARCHAR(20))");
    run("INSERT INTO [essai ]]clients].dbo.clients VALUES (N'bonjour')");
    let l = lab();
    let base = |n: &str| {
        Preparation::Sqlserver(Database {
            database: n.into(),
            host: server.clone(),
            ..Database::default()
        })
    };
    assert!(l
        .app
        .add_preparation(&l.backup.id, base("base_absente"))
        .is_err());
    l.add(base(name));
    l.run().unwrap();
    run("DROP DATABASE [essai ]]clients]");
    let copy = find(&l.restore(), "essai ]clients.bak").unwrap();
    // Le serveur lit avec son propre compte.
    let open = std::env::temp_dir().join("essai-backupme.bak");
    fs::copy(copy, &open).unwrap();
    let who = "*S-1-1-0:R";
    sql("icacls", &[&open.display().to_string(), "/grant", who]);
    run(&format!(
        "RESTORE DATABASE [essai ]]clients] FROM DISK = N'{}'",
        open.display()
    ));
    let said = run("SELECT nom FROM [essai ]]clients].dbo.clients");
    run("DROP DATABASE [essai ]]clients]");
    assert!(said.contains("bonjour"), "{said}");
}

/// `BACKUPME_HYPERV` : nom d'une machine qui existe.
#[test]
#[cfg(windows)]
#[ignore = "demande le programme restic, et Hyper-V si BACKUPME_HYPERV est défini"]
fn a_hyperv_machine_is_exported() {
    let Ok(name) = std::env::var("BACKUPME_HYPERV") else {
        return;
    };
    let l = lab();
    let machine = |m: &str| Preparation::Hyperv { machine: m.into() };
    assert!(l
        .app
        .add_preparation(&l.backup.id, machine("absente"))
        .is_err());
    l.add(machine(&name));
    l.run().unwrap();
    let copy = find(&l.restore(), &name).unwrap();
    assert!(copy.join("Virtual Machines").is_dir());
}

/// `BACKUPME_LIBVIRT` : nom d'une machine en marche, avec un disque que ce
/// compte ne peut pas lire.
#[test]
#[cfg(target_os = "linux")]
#[ignore = "demande le programme restic, et libvirt si BACKUPME_LIBVIRT est défini"]
fn a_libvirt_machine_is_saved_copied_and_started_again() {
    let Ok(name) = std::env::var("BACKUPME_LIBVIRT") else {
        return;
    };
    let virsh = |args: &[&str]| {
        let mut all = vec!["-q", "-c", "qemu:///system"];
        all.extend_from_slice(args);
        sql("virsh", &all)
    };
    let started = || virsh(&["domstats", "--state", &name]);
    assert_eq!(virsh(&["domstate", &name]), "running");
    let l = lab();
    let machine = |m: &str| Preparation::Libvirt { machine: m.into() };
    assert!(l
        .app
        .add_preparation(&l.backup.id, machine("absente"))
        .is_err());
    l.add(machine(&name));
    let id = virsh(&["domid", &name]);
    assert_eq!(l.run().unwrap().after, None);
    assert_eq!(virsh(&["domstate", &name]), "running", "{}", started());
    // Un nouveau numéro : elle a bien été arrêtée, puis remise en marche.
    assert_ne!(virsh(&["domid", &name]), id);
    let back = l.restore();
    let description = fs::read_to_string(find(&back, &format!("{name}.xml")).unwrap()).unwrap();
    assert!(description.contains("<domain"));
    let disk = find(&back, &format!("{name}.qcow2")).unwrap();
    sql("qemu-img", &["check", &disk.display().to_string()]);
}
