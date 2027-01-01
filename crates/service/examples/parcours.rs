//! Essai du service installé, avec les droits d'une personne ordinaire.
//!
//! `parcours <dossier vide>` crée une sauvegarde, la confie au service, la
//! lance, puis attend un lancement par l'horaire. Un fichier nommé
//! `moi/interdit.txt`, préparé avant et illisible pour cette personne, doit
//! manquer dans la sauvegarde : le service ne prête pas ses droits.
//!
//! `parcours <dossier vide> --ouvert` vérifie, sous Windows et avec les droits
//! d'un administrateur, qu'un fichier tenu ouvert est quand même sauvegardé.
//!
//! `parcours --autre` vérifie qu'un autre compte ne voit et ne lance rien.

#[cfg(windows)]
use backupme_core::preparation::Preparation;
use backupme_core::{
    backups::{Backups, Format, Launch, NewBackup, Outcome, Run, Secrets},
    client,
    protocol::{Command, Enrollment, Response, Secret, TaskList, TaskState},
    restic::{default_binary, Restic},
    schedule::Schedule,
    selection::Selection,
    settings::{Options, Preferences},
    vault::new_recovery_key,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Mutex},
    thread::sleep,
    time::{Duration, Instant},
};

type Outcomes<T> = Result<T, Box<dyn std::error::Error>>;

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
    fn delete(&self, id: &str) {
        self.0.lock().unwrap().remove(id);
    }
}

fn tasks(c: Command) -> Outcomes<TaskList> {
    match client::call(c)? {
        Response::Tasks(t) => Ok(t),
        other => Err(format!("{other:?}").into()),
    }
}

/// Attend une nouvelle exécution terminée.
fn next_run(app: &Backups, id: &str, known: usize, limit: u64) -> Outcomes<Run> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(limit) {
        let runs = app.get(id).map_err(|e| format!("{e:?}"))?.runs;
        let idle = tasks(Command::Tasks)?
            .tasks
            .iter()
            .all(|t| matches!(t.state, TaskState::Idle | TaskState::Retrying));
        if runs.len() > known && idle {
            return Ok(runs[0].clone());
        }
        sleep(Duration::from_millis(500));
    }
    Err(format!("rien après {limit} s : {:?}", tasks(Command::Tasks)?).into())
}

fn main() -> Outcomes<()> {
    let arg = std::env::args().nth(1).ok_or("dossier manquant")?;
    if arg == "--autre" {
        let seen = tasks(Command::Tasks)?;
        assert!(seen.tasks.is_empty(), "tâches d'un autre : {seen:?}");
        let id = std::env::args().nth(2).ok_or("identifiant manquant")?;
        let refused = client::call(Command::Run { id })?;
        assert!(matches!(refused, Response::Error { .. }), "{refused:?}");
        let allow = client::call(Command::AllowOpenFiles {
            account: seen.account,
            allow: true,
        })?;
        assert!(matches!(allow, Response::Error { .. }), "{allow:?}");
        println!("Un autre compte ne voit et ne lance rien.");
        return Ok(());
    }

    let mode = std::env::args().nth(2).unwrap_or_default();
    let root: PathBuf = Path::new(&arg).canonicalize()?;
    #[cfg(windows)]
    let root = PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\"));
    fs::create_dir_all(root.join("moi"))?;
    fs::write(root.join("moi").join("a.txt"), "à moi")?;
    let forbidden = root.join("moi").join("interdit.txt");
    if forbidden.exists() {
        assert!(
            fs::read(&forbidden).is_err(),
            "ce fichier devrait être interdit"
        );
    }

    let keys = Box::<Memory>::default();
    let data_dir = root.join("reglages");
    let app = Backups::new(data_dir.clone(), None, Restic::new(default_binary()), keys);
    let text = |e| format!("{e:?}");
    app.set_preferences(Preferences {
        wait_on_battery: false,
        ..Preferences::default()
    })
    .map_err(text)?;
    let new = NewBackup {
        server: None,
        format: Format::Vault,
        name: "Essai du service".into(),
        selection: Selection {
            rules: [(root.join("moi"), true)].into(),
            ..Selection::default()
        },
        destination: root.join("disque"),
        options: Options::default(),
    };
    let recovery = new_recovery_key().map_err(|e| format!("{e:?}"))?;
    let b = app
        .create(new, "une phrase pour l'essai", &recovery, "")
        .map_err(text)?;
    let enroll = |schedule| {
        tasks(Command::Enroll(Enrollment {
            id: b.id.clone(),
            data_dir: data_dir.clone(),
            key: Secret(app.computer_key(&b).unwrap_or_default()),
            schedule,
        }))
    };
    let check = |r: &Run, scheduled: bool| {
        let expected = if forbidden.exists() {
            Outcome::Incomplete
        } else {
            Outcome::Success
        };
        assert_eq!((r.outcome, r.scheduled), (expected, scheduled), "{r:?}");
        if forbidden.exists() {
            assert_eq!(r.problems.count, 1, "{r:?}");
        }
    };

    let me = enroll(Schedule::Manual)?.account;
    #[cfg(windows)]
    if mode == "--ouvert" {
        use std::os::windows::fs::OpenOptionsExt;
        let _held = fs::File::options()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(root.join("moi").join("a.txt"))?;
        let run = || -> Outcomes<Run> {
            let known = app.get(&b.id).map_err(text)?.runs.len();
            tasks(Command::Run { id: b.id.clone() })?;
            next_run(&app, &b.id, known, 120)
        };
        let without = run()?;
        assert_eq!(without.problems.count, 1, "{without:?}");
        assert!(
            tasks(Command::AllowOpenFiles {
                account: me,
                allow: true
            })?
            .open_files
        );
        let with = run()?;
        assert_eq!(with.outcome, Outcome::Success, "{with:?}");
        println!("Fichier ouvert sauvegardé : {with:?}");
        // Un programme choisi par la personne ne reçoit pas ces droits. Cette
        // question est réservée aux administrateurs, ce que nous sommes ici.
        let admin = "fsutil dirty query %SystemDrive%";
        let asked = std::process::Command::new("cmd")
            .args(["/C", admin])
            .output()?;
        assert!(asked.status.success(), "{asked:?}");
        app.add_preparation(
            &b.id,
            Preparation::Command {
                before: format!("{admin} && exit 1 || cd ."),
                after: String::new(),
            },
        )
        .map_err(text)?;
        // Nouveau fichier : restic ne relit pas celui qui n'a pas changé.
        let _new = fs::File::options()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(root.join("moi").join("b.txt"))?;
        let ordinary = run()?;
        assert_eq!(ordinary.outcome, Outcome::Incomplete, "{ordinary:?}");
        assert_eq!(ordinary.problems.count, 1, "{ordinary:?}");
        println!("Commande sans droits d'administrateur : {ordinary:?}");
        tasks(Command::Withdraw { id: b.id })?;
        return Ok(());
    }
    let _ = me;
    tasks(Command::Run { id: b.id.clone() })?;
    let run = next_run(&app, &b.id, 0, 90)?;
    check(&run, false);
    println!("{}", b.id);
    eprintln!("Lancée par le service, avec les droits de cette personne : {run:?}");

    // Ce qui a été écrit appartient à la personne, et la fenêtre peut continuer.
    let go = AtomicBool::new(false);
    app.run(&b.id, Launch::default(), &go, &mut |_| {})
        .map_err(text)?;

    let soon = jiff::ZonedDateTime::now().checked_add(jiff::ToSpan::minutes(1))?;
    let listed = enroll(Schedule::Hour {
        minute: soon.minute(),
    })?;
    eprintln!("Prévue : {:?}", listed.tasks[0].next);
    let run = next_run(&app, &b.id, 2, 180)?;
    check(&run, true);
    eprintln!("Lancée par l'horaire : {run:?}");
    if mode != "--garder" {
        assert!(tasks(Command::Withdraw { id: b.id })?.tasks.is_empty());
    }
    Ok(())
}
