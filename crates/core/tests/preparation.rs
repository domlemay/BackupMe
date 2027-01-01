//! Bases de données, machines virtuelles et commandes autour d'une sauvegarde.
//! Exige `BACKUPME_RESTIC`. Les bases réelles demandent `BACKUPME_MYSQL` et
//! `BACKUPME_POSTGRES`, des noms de bases que ce compte peut créer.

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

/// Un faux VBoxManage, qui garde l'état de sa machine dans un fichier.
#[cfg(unix)]
fn fake_virtualbox() -> &'static Path {
    use std::os::unix::fs::PermissionsExt;
    static READY: std::sync::Once = std::sync::Once::new();
    let dir = Path::new(concat!(env!("CARGO_TARGET_TMPDIR"), "/virtualbox"));
    READY.call_once(|| {
        fs::create_dir_all(dir).unwrap();
        let p = dir.join("VBoxManage");
        fs::write(
            &p,
            r#"#!/bin/sh
vm="$2"
[ -d "$vm" ] || { echo "Could not find a registered machine" >&2; exit 1; }
case "$1" in
  showvminfo) printf 'CfgFile="%s/m.vbox"\nVMState="%s"\n"SATA-0-0"="%s-disque.vdi"\n' "$vm" "$(cat "$vm/etat")" "$vm" ;;
  controlvm) echo saved > "$vm/etat" ;;
  startvm) [ -e "$vm/refuse" ] && { echo "no driver" >&2; exit 1; }; echo running > "$vm/etat" ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var("PATH").unwrap();
        std::env::set_var("PATH", format!("{}:{path}", dir.display()));
    });
    dir
}

#[test]
#[cfg(unix)]
#[ignore = "demande le programme restic"]
fn a_running_machine_is_saved_copied_and_started_again() {
    fake_virtualbox();
    let l = lab();
    let vm = l.root.join("Serveur web");
    fs::create_dir(&vm).unwrap();
    fs::write(vm.join("etat"), "running\n").unwrap();
    fs::write(l.root.join("Serveur web-disque.vdi"), "disque").unwrap();
    let machine = |p: &Path| Preparation::Virtualbox {
        machine: p.display().to_string(),
    };
    let absent = l
        .app
        .add_preparation(&l.backup.id, machine(Path::new("/absente")));
    assert!(matches!(
        absent,
        Err(Error::PreparationFailed {
            reason: Reason::Failed,
            ..
        })
    ));
    l.add(machine(&vm));
    assert_eq!(l.run().unwrap().after, None);
    let state = |p: &Path| fs::read_to_string(p.join("etat")).unwrap();
    assert_eq!(state(&vm), "running\n");
    let back = l.restore();
    // Copiée pendant qu'elle était arrêtée, avec son disque rangé ailleurs.
    assert_eq!(state(&find(&back, "Serveur web").unwrap()), "saved\n");
    assert!(find(&back, "Serveur web-disque.vdi").is_some());

    // Une machine déjà arrêtée le reste.
    fs::write(vm.join("etat"), "poweroff\n").unwrap();
    l.run().unwrap();
    assert_eq!(state(&vm), "poweroff\n");

    fs::write(vm.join("etat"), "running\n").unwrap();
    fs::write(vm.join("refuse"), "").unwrap();
    assert!(matches!(
        l.run().unwrap().after,
        Some(Error::PreparationFailed { .. })
    ));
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
